//! Profile archive rules: path validation, zip build and bounded zip import
//! (`research/147` §1.4 and §1.8).
//!
//! Caps, from `alqlrsbtzbuumk.java:46-51`:
//!
//! | Constant | Value | Meaning |
//! |---|---|---|
//! | profile name | 20 chars | display name sent with the share |
//! | files | 200 | entries in one share |
//! | per file | 1 MiB | uncompressed member size |
//! | total | 8 MiB | all members together |
//! | path | 256 bytes | relative path with `/` separators |
//! | path segments | 8 | `/`-separated components |
//!
//! Import re-checks every cap, rejects duplicates case-insensitively, refuses
//! symlink and directory entries, keeps every path relative under the
//! destination (zip-slip), verifies CRC-32 and inflates with a hard output bound
//! so a lying header cannot expand into a bomb.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

use super::filter::filter_for_import;
use super::{
    ProfileShareError, ShareFile, MAX_DOWNLOAD_BYTES, MAX_SHARE_FILES, MAX_SHARE_FILE_BYTES,
    MAX_SHARE_PATH_BYTES, MAX_SHARE_PATH_SEGMENTS, MAX_SHARE_TOTAL_BYTES,
};

/// Extensions a shared profile file may have (`uqqkasdkioklvf`).
pub const ALLOWED_SHARE_EXTENSIONS: [&str; 2] = ["json", "txt"];

const ZIP_LOCAL_SIG: u32 = 0x0403_4b50;
const ZIP_CENTRAL_SIG: u32 = 0x0201_4b50;
const ZIP_EOCD_SIG: u32 = 0x0605_4b50;
const ZIP_METHOD_STORED: u16 = 0;
const ZIP_METHOD_DEFLATED: u16 = 8;
const ZIP_FLAG_ENCRYPTED: u16 = 0x0001;
const ZIP_UNIX_REGULAR_FILE: u32 = 0o100_644;
const ZIP_FILE_TYPE_MASK: u32 = 0o170_000;
const ZIP_FILE_TYPE_REGULAR: u32 = 0o100_000;
const ZIP_MAX_COMMENT: usize = u16::MAX as usize;
const ZIP_FIXED_LOCAL: usize = 30;
const ZIP_FIXED_CENTRAL: usize = 46;
const ZIP_FIXED_EOCD: usize = 22;
/// Fixed DOS timestamp (1980-01-01) so builds are byte-for-byte deterministic.
const ZIP_DOS_TIME: u16 = 0;
const ZIP_DOS_DATE: u16 = 0x21;

// ---------------------------------------------------------------------------
// Path rules
// ---------------------------------------------------------------------------

/// Why a relative profile path was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharePathError {
    Empty,
    TooLong,
    TooManySegments,
    EmptySegment,
    DotSegment,
    NotPrintable,
    ForbiddenCharacter(char),
    LeadingSpace,
    TrailingSpace,
    TrailingDot,
    ReservedName,
    MissingExtension,
    UnsupportedExtension,
}

impl fmt::Display for SharePathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SharePathError::Empty => write!(f, "path is empty"),
            SharePathError::TooLong => {
                write!(f, "path is longer than {MAX_SHARE_PATH_BYTES} bytes")
            }
            SharePathError::TooManySegments => {
                write!(f, "path has more than {MAX_SHARE_PATH_SEGMENTS} segments")
            }
            SharePathError::EmptySegment => write!(f, "path has an empty segment"),
            SharePathError::DotSegment => write!(f, "path contains `.` or `..`"),
            SharePathError::NotPrintable => write!(f, "path contains a non-printable ASCII character"),
            SharePathError::ForbiddenCharacter(ch) => {
                write!(f, "path contains the forbidden character {ch:?}")
            }
            SharePathError::LeadingSpace => write!(f, "a segment starts with a space"),
            SharePathError::TrailingSpace => write!(f, "a segment ends with a space"),
            SharePathError::TrailingDot => write!(f, "a segment ends with a dot"),
            SharePathError::ReservedName => write!(f, "a segment is a reserved Windows device name"),
            SharePathError::MissingExtension => write!(f, "path has no extension"),
            SharePathError::UnsupportedExtension => {
                write!(f, "extension must be one of {ALLOWED_SHARE_EXTENSIONS:?}")
            }
        }
    }
}

impl std::error::Error for SharePathError {}

/// Validates one relative shared path: non-empty, at most 256 bytes and 8
/// `/`-separated segments; every segment printable ASCII without
/// `< > : " / \ | ? *`, no leading/trailing space, no trailing dot, not a
/// Windows device name; extension `json` or `txt`.
pub fn validate_share_path(path: &str) -> Result<(), SharePathError> {
    if path.is_empty() {
        return Err(SharePathError::Empty);
    }
    if path.len() > MAX_SHARE_PATH_BYTES {
        return Err(SharePathError::TooLong);
    }
    let segments: Vec<&str> = path.split('/').collect();
    if segments.len() > MAX_SHARE_PATH_SEGMENTS {
        return Err(SharePathError::TooManySegments);
    }
    for segment in &segments {
        validate_segment(segment)?;
    }
    let last = segments.last().copied().unwrap_or("");
    let extension = last.rsplit_once('.').map(|(_, extension)| extension);
    match extension {
        None => Err(SharePathError::MissingExtension),
        Some(extension) if ALLOWED_SHARE_EXTENSIONS.contains(&extension) => Ok(()),
        Some(_) => Err(SharePathError::UnsupportedExtension),
    }
}

fn validate_segment(segment: &str) -> Result<(), SharePathError> {
    if segment.is_empty() {
        return Err(SharePathError::EmptySegment);
    }
    if segment == "." || segment == ".." {
        return Err(SharePathError::DotSegment);
    }
    for ch in segment.chars() {
        if !matches!(ch, ' '..='~') {
            return Err(SharePathError::NotPrintable);
        }
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return Err(SharePathError::ForbiddenCharacter(ch));
        }
    }
    if segment.starts_with(' ') {
        return Err(SharePathError::LeadingSpace);
    }
    if segment.ends_with(' ') {
        return Err(SharePathError::TrailingSpace);
    }
    if segment.ends_with('.') {
        return Err(SharePathError::TrailingDot);
    }
    if is_reserved_windows_name(segment) {
        return Err(SharePathError::ReservedName);
    }
    Ok(())
}

fn is_reserved_windows_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    for prefix in ["COM", "LPT"] {
        if let Some(digit) = stem.strip_prefix(prefix) {
            if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() {
                return true;
            }
        }
    }
    false
}

/// Convenience boolean form of [`validate_share_path`].
pub fn is_valid_share_path(path: &str) -> bool {
    validate_share_path(path).is_ok()
}

// ---------------------------------------------------------------------------
// File-set validation (shared by upload and zip build)
// ---------------------------------------------------------------------------

/// Checks the 200 x 1 MiB / 8 MiB caps, the path rules and case-insensitive
/// uniqueness before anything is sent or written.
pub fn validate_share_files(files: &[ShareFile]) -> Result<(), ProfileShareError> {
    if files.len() > MAX_SHARE_FILES {
        return Err(ProfileShareError::TooManyFiles { count: files.len(), max: MAX_SHARE_FILES });
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut total = 0usize;
    for file in files {
        validate_share_path(&file.path)
            .map_err(|reason| ProfileShareError::InvalidPath { path: file.path.clone(), reason })?;
        if !seen.insert(file.path.to_ascii_lowercase()) {
            return Err(ProfileShareError::DuplicatePath { path: file.path.clone() });
        }
        let size = file.content.len();
        if size > MAX_SHARE_FILE_BYTES {
            return Err(ProfileShareError::FileTooLarge {
                path: file.path.clone(),
                size,
                max: MAX_SHARE_FILE_BYTES,
            });
        }
        total = total.saturating_add(size);
        if total > MAX_SHARE_TOTAL_BYTES {
            return Err(ProfileShareError::TotalTooLarge { size: total, max: MAX_SHARE_TOTAL_BYTES });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Zip writer
// ---------------------------------------------------------------------------

/// Builds a deterministic zip of the profile files (deflate, sorted by path,
/// regular-file attributes, no directory entries). The caps are checked first.
pub fn build_share_zip(files: &[ShareFile]) -> Result<Vec<u8>, ProfileShareError> {
    validate_share_files(files)?;
    let mut sorted: Vec<&ShareFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));

    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for file in &sorted {
        let data = file.content.as_bytes();
        let crc = crc32fast::hash(data);
        let compressed = deflate(data)?;
        let name = file.path.as_bytes();
        let stored_size = u32::try_from(data.len())
            .map_err(|_| ProfileShareError::FileTooLarge {
                path: file.path.clone(),
                size: data.len(),
                max: MAX_SHARE_FILE_BYTES,
            })?;
        let compressed_size = u32::try_from(compressed.len())
            .map_err(|_| ProfileShareError::Zip("compressed member exceeds 4 GiB".to_string()))?;
        let local_offset = u32::try_from(out.len())
            .map_err(|_| ProfileShareError::Zip("archive exceeds 4 GiB".to_string()))?;
        let name_len = u16::try_from(name.len())
            .map_err(|_| ProfileShareError::InvalidPath {
                path: file.path.clone(),
                reason: SharePathError::TooLong,
            })?;

        // Local file header.
        push_u32(&mut out, ZIP_LOCAL_SIG);
        push_u16(&mut out, 20); // version needed
        push_u16(&mut out, 0); // flags
        push_u16(&mut out, ZIP_METHOD_DEFLATED);
        push_u16(&mut out, ZIP_DOS_TIME);
        push_u16(&mut out, ZIP_DOS_DATE);
        push_u32(&mut out, crc);
        push_u32(&mut out, compressed_size);
        push_u32(&mut out, stored_size);
        push_u16(&mut out, name_len);
        push_u16(&mut out, 0); // extra
        out.extend_from_slice(name);
        out.extend_from_slice(&compressed);

        // Central directory record.
        push_u32(&mut central, ZIP_CENTRAL_SIG);
        push_u16(&mut central, (3 << 8) | 20); // made by: Unix, v2.0
        push_u16(&mut central, 20);
        push_u16(&mut central, 0);
        push_u16(&mut central, ZIP_METHOD_DEFLATED);
        push_u16(&mut central, ZIP_DOS_TIME);
        push_u16(&mut central, ZIP_DOS_DATE);
        push_u32(&mut central, crc);
        push_u32(&mut central, compressed_size);
        push_u32(&mut central, stored_size);
        push_u16(&mut central, name_len);
        push_u16(&mut central, 0); // extra
        push_u16(&mut central, 0); // comment
        push_u16(&mut central, 0); // disk
        push_u16(&mut central, 0); // internal attributes
        push_u32(&mut central, ZIP_UNIX_REGULAR_FILE << 16);
        push_u32(&mut central, local_offset);
        central.extend_from_slice(name);
    }

    let central_offset = u32::try_from(out.len())
        .map_err(|_| ProfileShareError::Zip("archive exceeds 4 GiB".to_string()))?;
    let central_size = u32::try_from(central.len())
        .map_err(|_| ProfileShareError::Zip("central directory exceeds 4 GiB".to_string()))?;
    let count = u16::try_from(sorted.len())
        .map_err(|_| ProfileShareError::TooManyFiles { count: sorted.len(), max: MAX_SHARE_FILES })?;
    out.extend_from_slice(&central);

    // End of central directory.
    push_u32(&mut out, ZIP_EOCD_SIG);
    push_u16(&mut out, 0); // disk
    push_u16(&mut out, 0); // central directory disk
    push_u16(&mut out, count);
    push_u16(&mut out, count);
    push_u32(&mut out, central_size);
    push_u32(&mut out, central_offset);
    push_u16(&mut out, 0); // comment
    Ok(out)
}

fn deflate(data: &[u8]) -> Result<Vec<u8>, ProfileShareError> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .map_err(|error| ProfileShareError::Zip(error.to_string()))?;
    encoder.finish().map_err(|error| ProfileShareError::Zip(error.to_string()))
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

// ---------------------------------------------------------------------------
// Zip reader / import
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CentralEntry {
    name: String,
    method: u16,
    crc32: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_offset: u64,
}

/// Imports a downloaded share zip: validates every member, extracts the
/// selected paths with all caps and the CRC check, applies the sensitive-key
/// merge against `local_files` (path -> the importer's own file text), and
/// returns the files sorted by path.
pub fn import_share_zip(
    archive: &[u8],
    selected_paths: &[String],
    local_files: &BTreeMap<String, String>,
) -> Result<Vec<ShareFile>, ProfileShareError> {
    if archive.len() > MAX_DOWNLOAD_BYTES {
        return Err(ProfileShareError::ArchiveTooLarge {
            size: archive.len(),
            max: MAX_DOWNLOAD_BYTES,
        });
    }
    if selected_paths.is_empty() {
        return Err(ProfileShareError::NoFilesSelected);
    }
    if selected_paths.len() > MAX_SHARE_FILES {
        return Err(ProfileShareError::TooManyFiles {
            count: selected_paths.len(),
            max: MAX_SHARE_FILES,
        });
    }
    let mut selected: BTreeSet<&str> = BTreeSet::new();
    for path in selected_paths {
        validate_share_path(path)
            .map_err(|reason| ProfileShareError::InvalidPath { path: path.clone(), reason })?;
        if !selected.insert(path.as_str()) {
            return Err(ProfileShareError::DuplicatePath { path: path.clone() });
        }
    }

    let eocd_at = find_eocd(archive)?;
    let disk = read_u16(archive, eocd_at + 4)?;
    let central_disk = read_u16(archive, eocd_at + 6)?;
    let entries_on_disk = read_u16(archive, eocd_at + 8)?;
    let entries_total = read_u16(archive, eocd_at + 10)?;
    let central_size = read_u32(archive, eocd_at + 12)? as usize;
    let central_offset = read_u32(archive, eocd_at + 16)? as usize;
    if disk != 0 || central_disk != 0 || entries_on_disk != entries_total {
        return Err(ProfileShareError::UnsupportedArchive(
            "multi-disk archives are not supported".to_string(),
        ));
    }
    if entries_total == u16::MAX || central_size == u32::MAX as usize || central_offset == u32::MAX as usize {
        return Err(ProfileShareError::UnsupportedArchive("zip64 archives are not supported".to_string()));
    }
    if entries_total as usize > MAX_SHARE_FILES {
        return Err(ProfileShareError::TooManyFiles {
            count: entries_total as usize,
            max: MAX_SHARE_FILES,
        });
    }
    let central_end = central_offset
        .checked_add(central_size)
        .filter(|end| *end <= eocd_at)
        .ok_or_else(|| ProfileShareError::Zip("central directory runs past the end record".to_string()))?;

    let entries = read_central_directory(archive, central_offset, central_end, entries_total as usize)?;

    let mut imported: Vec<ShareFile> = Vec::new();
    let mut total = 0usize;
    for path in selected_paths {
        let entry = entries
            .get(path)
            .ok_or_else(|| ProfileShareError::MissingSelectedFile { path: path.clone() })?;
        if entry.uncompressed_size > MAX_SHARE_FILE_BYTES as u64 {
            return Err(ProfileShareError::FileTooLarge {
                path: entry.name.clone(),
                size: usize::try_from(entry.uncompressed_size).unwrap_or(usize::MAX),
                max: MAX_SHARE_FILE_BYTES,
            });
        }
        let data = extract_entry(archive, entry, central_offset)?;
        total = total.saturating_add(data.len());
        if total > MAX_SHARE_TOTAL_BYTES {
            return Err(ProfileShareError::TotalTooLarge { size: total, max: MAX_SHARE_TOTAL_BYTES });
        }
        let content = String::from_utf8(data).map_err(|_| ProfileShareError::InvalidUtf8 {
            path: entry.name.clone(),
        })?;
        let local_value = local_files
            .get(&entry.name)
            .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
        let filtered = filter_for_import(&entry.name, &content, local_value.as_ref())?;
        imported.push(ShareFile { path: entry.name.clone(), content: filtered });
    }
    imported.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(imported)
}

fn read_central_directory(
    archive: &[u8],
    central_offset: usize,
    central_end: usize,
    expected: usize,
) -> Result<BTreeMap<String, CentralEntry>, ProfileShareError> {
    let mut entries: BTreeMap<String, CentralEntry> = BTreeMap::new();
    let mut seen_case_insensitive: BTreeSet<String> = BTreeSet::new();
    let mut at = central_offset;
    for _ in 0..expected {
        if at + ZIP_FIXED_CENTRAL > central_end {
            return Err(ProfileShareError::Zip("truncated central directory".to_string()));
        }
        if read_u32(archive, at)? != ZIP_CENTRAL_SIG {
            return Err(ProfileShareError::Zip("bad central directory signature".to_string()));
        }
        let flags = read_u16(archive, at + 8)?;
        let method = read_u16(archive, at + 10)?;
        let crc32 = read_u32(archive, at + 16)?;
        let compressed_size = read_u32(archive, at + 20)? as u64;
        let uncompressed_size = read_u32(archive, at + 24)? as u64;
        let name_len = read_u16(archive, at + 28)? as usize;
        let extra_len = read_u16(archive, at + 30)? as usize;
        let comment_len = read_u16(archive, at + 32)? as usize;
        let external_attrs = read_u32(archive, at + 38)?;
        let local_offset = read_u32(archive, at + 42)? as u64;
        if compressed_size == u32::MAX as u64
            || uncompressed_size == u32::MAX as u64
            || local_offset == u32::MAX as u64
        {
            return Err(ProfileShareError::UnsupportedArchive(
                "zip64 members are not supported".to_string(),
            ));
        }
        let next = at
            .checked_add(ZIP_FIXED_CENTRAL)
            .and_then(|value| value.checked_add(name_len))
            .and_then(|value| value.checked_add(extra_len))
            .and_then(|value| value.checked_add(comment_len))
            .filter(|next| *next <= central_end)
            .ok_or_else(|| ProfileShareError::Zip("central record runs past the directory".to_string()))?;
        let name_bytes = archive
            .get(at + ZIP_FIXED_CENTRAL..at + ZIP_FIXED_CENTRAL + name_len)
            .ok_or_else(|| ProfileShareError::Zip("truncated member name".to_string()))?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| ProfileShareError::Zip("member name is not UTF-8".to_string()))?;
        at = next;

        if flags & ZIP_FLAG_ENCRYPTED != 0 {
            return Err(ProfileShareError::UnsupportedArchive(format!(
                "{name:?} is encrypted"
            )));
        }
        if !matches!(method, ZIP_METHOD_STORED | ZIP_METHOD_DEFLATED) {
            return Err(ProfileShareError::UnsupportedArchive(format!(
                "{name:?} uses compression method {method}"
            )));
        }
        if name.ends_with('/') {
            return Err(ProfileShareError::UnsupportedArchive(format!(
                "directory entry {name:?}"
            )));
        }
        let unix_mode = external_attrs >> 16;
        if unix_mode & ZIP_FILE_TYPE_MASK != 0
            && unix_mode & ZIP_FILE_TYPE_MASK != ZIP_FILE_TYPE_REGULAR
        {
            return Err(ProfileShareError::UnsupportedArchive(format!(
                "{name:?} is not a regular file (unix mode {:o})",
                unix_mode
            )));
        }
        validate_share_path(&name)
            .map_err(|reason| ProfileShareError::InvalidPath { path: name.clone(), reason })?;
        if !seen_case_insensitive.insert(name.to_ascii_lowercase()) {
            return Err(ProfileShareError::DuplicatePath { path: name });
        }
        entries.insert(
            name.clone(),
            CentralEntry {
                name,
                method,
                crc32,
                compressed_size,
                uncompressed_size,
                local_offset,
            },
        );
    }
    if at != central_end {
        return Err(ProfileShareError::Zip(
            "central directory size does not match its records".to_string(),
        ));
    }
    Ok(entries)
}

fn extract_entry(
    archive: &[u8],
    entry: &CentralEntry,
    central_offset: usize,
) -> Result<Vec<u8>, ProfileShareError> {
    let local = usize::try_from(entry.local_offset)
        .map_err(|_| ProfileShareError::Zip("local header offset is out of range".to_string()))?;
    if local + ZIP_FIXED_LOCAL > central_offset {
        return Err(ProfileShareError::Zip(format!(
            "{}: local header overlaps the central directory",
            entry.name
        )));
    }
    if read_u32(archive, local)? != ZIP_LOCAL_SIG {
        return Err(ProfileShareError::Zip(format!("{}: bad local header", entry.name)));
    }
    let name_len = read_u16(archive, local + 26)? as usize;
    let extra_len = read_u16(archive, local + 28)? as usize;
    let data_start = local
        .checked_add(ZIP_FIXED_LOCAL)
        .and_then(|value| value.checked_add(name_len))
        .and_then(|value| value.checked_add(extra_len))
        .ok_or_else(|| ProfileShareError::Zip("local header is out of range".to_string()))?;
    let local_name = archive
        .get(local + ZIP_FIXED_LOCAL..local + ZIP_FIXED_LOCAL + name_len)
        .ok_or_else(|| ProfileShareError::Zip("truncated local member name".to_string()))?;
    if local_name != entry.name.as_bytes() {
        return Err(ProfileShareError::Zip(format!(
            "{}: local header name does not match the central directory",
            entry.name
        )));
    }
    let compressed = usize::try_from(entry.compressed_size)
        .map_err(|_| ProfileShareError::Zip("member size is out of range".to_string()))?;
    let data_end = data_start
        .checked_add(compressed)
        .filter(|end| *end <= central_offset)
        .ok_or_else(|| ProfileShareError::Zip(format!("{}: member data runs past the archive", entry.name)))?;
    let raw = &archive[data_start..data_end];

    let data = match entry.method {
        ZIP_METHOD_STORED => {
            if entry.compressed_size != entry.uncompressed_size {
                return Err(ProfileShareError::Zip(format!(
                    "{}: stored member sizes disagree",
                    entry.name
                )));
            }
            raw.to_vec()
        }
        ZIP_METHOD_DEFLATED => {
            let limit = entry.uncompressed_size.saturating_add(1);
            let mut decoder = DeflateDecoder::new(raw).take(limit);
            let mut data = Vec::with_capacity(
                usize::try_from(entry.uncompressed_size.min(MAX_SHARE_FILE_BYTES as u64))
                    .unwrap_or(MAX_SHARE_FILE_BYTES),
            );
            decoder
                .read_to_end(&mut data)
                .map_err(|error| ProfileShareError::Zip(format!("{}: inflate failed: {error}", entry.name)))?;
            data
        }
        _ => {
            return Err(ProfileShareError::UnsupportedArchive(
                "compression method was not validated".to_string(),
            ))
        }
    };
    if data.len() > MAX_SHARE_FILE_BYTES {
        return Err(ProfileShareError::FileTooLarge {
            path: entry.name.clone(),
            size: data.len(),
            max: MAX_SHARE_FILE_BYTES,
        });
    }
    if data.len() as u64 != entry.uncompressed_size {
        return Err(ProfileShareError::Zip(format!(
            "{}: inflated {} bytes but the header says {}",
            entry.name,
            data.len(),
            entry.uncompressed_size
        )));
    }
    if crc32fast::hash(&data) != entry.crc32 {
        return Err(ProfileShareError::Zip(format!("{}: CRC-32 mismatch", entry.name)));
    }
    Ok(data)
}

fn find_eocd(archive: &[u8]) -> Result<usize, ProfileShareError> {
    if archive.len() < ZIP_FIXED_EOCD {
        return Err(ProfileShareError::Zip("shorter than an end-of-central-directory record".to_string()));
    }
    let last = archive.len() - ZIP_FIXED_EOCD;
    let first = last.saturating_sub(ZIP_MAX_COMMENT);
    for at in (first..=last).rev() {
        if read_u32(archive, at) == Ok(ZIP_EOCD_SIG) {
            let comment_len = read_u16(archive, at + 20)? as usize;
            if at + ZIP_FIXED_EOCD + comment_len == archive.len() {
                return Ok(at);
            }
        }
    }
    Err(ProfileShareError::Zip("no end-of-central-directory record".to_string()))
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16, ProfileShareError> {
    let slice = bytes
        .get(at..at + 2)
        .ok_or_else(|| ProfileShareError::Zip(format!("truncated u16 at {at}")))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, ProfileShareError> {
    let slice = bytes
        .get(at..at + 4)
        .ok_or_else(|| ProfileShareError::Zip(format!("truncated u32 at {at}")))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_share::filter_for_export;

    struct RawEntry<'a> {
        name: &'a str,
        data: &'a [u8],
        method: u16,
        external_attrs: u32,
        flags: u16,
        crc: Option<u32>,
        declared_uncompressed: Option<u32>,
    }

    impl<'a> RawEntry<'a> {
        fn stored(name: &'a str, data: &'a [u8]) -> Self {
            Self {
                name,
                data,
                method: ZIP_METHOD_STORED,
                external_attrs: ZIP_UNIX_REGULAR_FILE << 16,
                flags: 0,
                crc: None,
                declared_uncompressed: None,
            }
        }
    }

    /// A hand-built zip so hostile shapes (symlinks, bad CRCs, lying headers)
    /// can be tested directly.
    fn raw_zip(entries: &[RawEntry<'_>]) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        for entry in entries {
            let offset = out.len() as u32;
            let crc = entry.crc.unwrap_or_else(|| crc32fast::hash(entry.data));
            let uncompressed = entry.declared_uncompressed.unwrap_or(entry.data.len() as u32);
            let compressed = entry.data.len() as u32;
            push_u32(&mut out, ZIP_LOCAL_SIG);
            push_u16(&mut out, 20);
            push_u16(&mut out, entry.flags);
            push_u16(&mut out, entry.method);
            push_u16(&mut out, ZIP_DOS_TIME);
            push_u16(&mut out, ZIP_DOS_DATE);
            push_u32(&mut out, crc);
            push_u32(&mut out, compressed);
            push_u32(&mut out, uncompressed);
            push_u16(&mut out, entry.name.len() as u16);
            push_u16(&mut out, 0);
            out.extend_from_slice(entry.name.as_bytes());
            out.extend_from_slice(entry.data);

            push_u32(&mut central, ZIP_CENTRAL_SIG);
            push_u16(&mut central, (3 << 8) | 20);
            push_u16(&mut central, 20);
            push_u16(&mut central, entry.flags);
            push_u16(&mut central, entry.method);
            push_u16(&mut central, ZIP_DOS_TIME);
            push_u16(&mut central, ZIP_DOS_DATE);
            push_u32(&mut central, crc);
            push_u32(&mut central, compressed);
            push_u32(&mut central, uncompressed);
            push_u16(&mut central, entry.name.len() as u16);
            push_u16(&mut central, 0);
            push_u16(&mut central, 0);
            push_u16(&mut central, 0);
            push_u16(&mut central, 0);
            push_u32(&mut central, entry.external_attrs);
            push_u32(&mut central, offset);
            central.extend_from_slice(entry.name.as_bytes());
        }
        let central_offset = out.len() as u32;
        let central_size = central.len() as u32;
        out.extend_from_slice(&central);
        push_u32(&mut out, ZIP_EOCD_SIG);
        push_u16(&mut out, 0);
        push_u16(&mut out, 0);
        push_u16(&mut out, entries.len() as u16);
        push_u16(&mut out, entries.len() as u16);
        push_u32(&mut out, central_size);
        push_u32(&mut out, central_offset);
        push_u16(&mut out, 0);
        out
    }

    fn selected(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_string()).collect()
    }

    #[test]
    fn path_rules_match_the_client() {
        for good in [
            "general.json",
            "mods/1.json",
            "a/b/c/d/e/f/g/h.txt",
            "My Profile/staff_mods.json",
            "x-1.txt",
        ] {
            assert!(validate_share_path(good).is_ok(), "{good:?}");
        }
        for bad in [
            "",
            "../x.json",
            "/abs.json",
            "a\\b.json",
            "a//b.json",
            "a/./b.json",
            "a/../b.json",
            "a/b.md",
            "a/b",
            "CON.json",
            "nul.txt",
            "com1.json",
            "lpt9.txt",
            "a/ b.json",
            "a/b /c.json",
            "a/b./c.json",
            "a/<>.json",
            "a/\u{7f}.json",
            "a/é.json",
            "a/b/c/d/e/f/g/h/i.json",
        ] {
            assert!(validate_share_path(bad).is_err(), "{bad:?}");
        }
        assert!(validate_share_path(&format!("{}.json", "a".repeat(252))).is_err());
        assert!(validate_share_path(&format!("{}.json", "a".repeat(251))).is_ok());
    }

    #[test]
    fn build_then_import_round_trips_a_subset() {
        let files = vec![
            ShareFile::new("general.json", r#"{"keep":1}"#),
            ShareFile::new("mods.json", r#"{"mod":true}"#),
            ShareFile::new("sound_settings.txt", "volume 50\n"),
        ];
        let zip = build_share_zip(&files).unwrap();
        let imported = import_share_zip(&zip, &selected(&["sound_settings.txt"]), &BTreeMap::new()).unwrap();
        assert_eq!(imported, vec![ShareFile::new("sound_settings.txt", "volume 50\n")]);

        let all = import_share_zip(
            &zip,
            &selected(&["general.json", "mods.json", "sound_settings.txt"]),
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(all.len(), 3);
        let general = all.iter().find(|file| file.path == "general.json").unwrap();
        assert_eq!(general.content, r#"{"keep":1}"#);
    }

    #[test]
    fn import_merges_local_sensitive_values() {
        let shared = filter_for_export("general.json", r#"{"verifyTransfers":false,"keep":1}"#).unwrap();
        let zip = build_share_zip(&[ShareFile::new("general.json", shared)]).unwrap();
        let mut local = BTreeMap::new();
        local.insert("general.json".to_string(), r#"{"verifyTransfers":true}"#.to_string());
        let imported = import_share_zip(&zip, &selected(&["general.json"]), &local).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&imported[0].content).unwrap();
        assert_eq!(parsed["verifyTransfers"], serde_json::json!(true));
        assert_eq!(parsed["keep"], serde_json::json!(1));
    }

    #[test]
    fn build_enforces_count_size_and_uniqueness_caps() {
        let many: Vec<ShareFile> = (0..=MAX_SHARE_FILES)
            .map(|i| ShareFile::new(format!("f{i}.json"), "{}"))
            .collect();
        assert!(matches!(build_share_zip(&many), Err(ProfileShareError::TooManyFiles { .. })));

        let big = vec![ShareFile::new("big.json", "a".repeat(MAX_SHARE_FILE_BYTES + 1))];
        assert!(matches!(build_share_zip(&big), Err(ProfileShareError::FileTooLarge { .. })));

        let total: Vec<ShareFile> = (0..9)
            .map(|i| ShareFile::new(format!("f{i}.txt"), "a".repeat(MAX_SHARE_FILE_BYTES)))
            .collect();
        assert!(matches!(build_share_zip(&total), Err(ProfileShareError::TotalTooLarge { .. })));

        let duplicate = vec![ShareFile::new("a.json", "{}"), ShareFile::new("A.json", "{}")];
        assert!(matches!(build_share_zip(&duplicate), Err(ProfileShareError::DuplicatePath { .. })));

        let bad = vec![ShareFile::new("../a.json", "{}")];
        assert!(matches!(build_share_zip(&bad), Err(ProfileShareError::InvalidPath { .. })));
    }

    #[test]
    fn import_requires_a_selection_that_exists() {
        let zip = build_share_zip(&[ShareFile::new("a.json", "{}")]).unwrap();
        assert_eq!(
            import_share_zip(&zip, &[], &BTreeMap::new()),
            Err(ProfileShareError::NoFilesSelected)
        );
        assert!(matches!(
            import_share_zip(&zip, &selected(&["b.json"]), &BTreeMap::new()),
            Err(ProfileShareError::MissingSelectedFile { .. })
        ));
    }

    #[test]
    fn import_rejects_symlinks_directories_and_unsupported_members() {
        // A unix symlink entry.
        let zip = raw_zip(&[RawEntry {
            external_attrs: 0o120_777 << 16,
            ..RawEntry::stored("link.json", b"")
        }]);
        assert!(matches!(import_share_zip(&zip, &selected(&["link.json"]), &BTreeMap::new()), Err(ProfileShareError::UnsupportedArchive(_))));

        // A directory entry.
        let zip = raw_zip(&[RawEntry::stored("dir/", b"")]);
        assert!(matches!(import_share_zip(&zip, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::UnsupportedArchive(_))));

        // An encrypted member.
        let zip = raw_zip(&[RawEntry { flags: ZIP_FLAG_ENCRYPTED, ..RawEntry::stored("a.json", b"{}") }]);
        assert!(matches!(import_share_zip(&zip, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::UnsupportedArchive(_))));

        // An unknown compression method.
        let zip = raw_zip(&[RawEntry { method: 99, ..RawEntry::stored("a.json", b"{}") }]);
        assert!(matches!(import_share_zip(&zip, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::UnsupportedArchive(_))));
    }

    #[test]
    fn import_rejects_bad_paths_and_duplicates() {
        let zip = raw_zip(&[RawEntry::stored("../evil.json", b"{}")]);
        assert!(matches!(import_share_zip(&zip, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::InvalidPath { .. })));
        // The selected path itself is validated before the archive is opened.
        assert!(matches!(import_share_zip(&zip, &selected(&["../evil.json"]), &BTreeMap::new()), Err(ProfileShareError::InvalidPath { .. })));

        let zip = raw_zip(&[
            RawEntry::stored("a.json", b"{}"),
            RawEntry::stored("A.json", b"{}"),
        ]);
        assert!(matches!(import_share_zip(&zip, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::DuplicatePath { .. })));
    }

    #[test]
    fn import_verifies_crc_and_structure() {
        let zip = raw_zip(&[RawEntry { crc: Some(0), ..RawEntry::stored("a.json", b"{}") }]);
        assert!(matches!(import_share_zip(&zip, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::Zip(_))));

        let zip = build_share_zip(&[ShareFile::new("a.json", "{}")]).unwrap();
        let truncated = &zip[..zip.len() - 5];
        assert!(matches!(import_share_zip(truncated, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::Zip(_))));

        assert!(matches!(import_share_zip(b"not a zip", &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::Zip(_))));
    }

    #[test]
    fn import_bounds_inflation_even_with_lying_headers() {
        // Claims 2 MiB: refused before inflating.
        let data = deflate(&[0u8; 16]).unwrap();
        let zip = raw_zip(&[RawEntry {
            method: ZIP_METHOD_DEFLATED,
            declared_uncompressed: Some(MAX_SHARE_FILE_BYTES as u32 + 1),
            ..RawEntry::stored("bomb.json", &data)
        }]);
        assert!(matches!(import_share_zip(&zip, &selected(&["bomb.json"]), &BTreeMap::new()), Err(ProfileShareError::FileTooLarge { .. })));

        // Claims 100 bytes but expands past that: the bounded read stops at 101
        // and the size mismatch fails the import instead of growing unbounded.
        let bomb = deflate(&vec![0u8; 4096]).unwrap();
        let zip = raw_zip(&[RawEntry {
            method: ZIP_METHOD_DEFLATED,
            declared_uncompressed: Some(100),
            ..RawEntry::stored("bomb.json", &bomb)
        }]);
        assert!(matches!(import_share_zip(&zip, &selected(&["bomb.json"]), &BTreeMap::new()), Err(ProfileShareError::Zip(_))));
    }

    #[test]
    fn import_enforces_the_total_cap_across_members() {
        let chunk = vec![0u8; MAX_SHARE_FILE_BYTES];
        let compressed = deflate(&chunk).unwrap();
        let names: Vec<String> = (0..9).map(|i| format!("f{i}.txt")).collect();
        let entries: Vec<RawEntry<'_>> = names
            .iter()
            .map(|name| RawEntry {
                name,
                data: &compressed,
                method: ZIP_METHOD_DEFLATED,
                external_attrs: ZIP_UNIX_REGULAR_FILE << 16,
                flags: 0,
                crc: Some(crc32fast::hash(&chunk)),
                declared_uncompressed: Some(MAX_SHARE_FILE_BYTES as u32),
            })
            .collect();
        let zip = raw_zip(&entries);
        let paths: Vec<&str> = names.iter().map(String::as_str).collect();
        assert!(matches!(import_share_zip(&zip, &selected(&paths), &BTreeMap::new()), Err(ProfileShareError::TotalTooLarge { .. })));
    }

    #[test]
    fn import_rejects_more_than_the_entry_cap() {
        let names: Vec<String> = (0..=MAX_SHARE_FILES).map(|i| format!("f{i}.json")).collect();
        let entries: Vec<RawEntry<'_>> = names
            .iter()
            .map(|name| RawEntry::stored(name, b"{}"))
            .collect();
        let zip = raw_zip(&entries);
        assert!(matches!(import_share_zip(&zip, &selected(&["f0.json"]), &BTreeMap::new()), Err(ProfileShareError::TooManyFiles { .. })));
    }

    #[test]
    fn import_rejects_an_oversized_download() {
        let huge = vec![0u8; MAX_DOWNLOAD_BYTES + 1];
        assert!(matches!(import_share_zip(&huge, &selected(&["a.json"]), &BTreeMap::new()), Err(ProfileShareError::ArchiveTooLarge { .. })));
    }
}
