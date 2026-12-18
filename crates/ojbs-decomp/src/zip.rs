//! Minimal, seek-based ZIP/JAR reader.
//!
//! Only what the decompiler needs: central directory walk, per-entry local header,
//! stored and deflated members. Zip64 end-of-central-directory records are honoured
//! for archives whose directory offset needs them. CRC-32 is verified on extraction —
//! a corrupt member returns an error instead of feeding the parser garbage.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};

use crate::{Error, Result};

const EOCD_SIG: u32 = 0x0605_4b50;
const EOCD64_LOCATOR_SIG: u32 = 0x0706_4b50;
const EOCD64_SIG: u32 = 0x0606_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const LOCAL_SIG: u32 = 0x0403_4b50;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub local_offset: u64,
}

impl Entry {
    pub fn is_class(&self) -> bool {
        self.name.ends_with(".class")
    }

    /// `com/example/Foo.class` -> `com.example.Foo`.
    pub fn class_name(&self) -> Option<String> {
        if !self.is_class() {
            return None;
        }
        let stem = self.name.trim_end_matches(".class").replace('/', ".");
        if stem == "module-info" || stem.ends_with(".module-info") {
            return None;
        }
        Some(stem)
    }
}

pub struct ZipArchive {
    file: BufReader<File>,
    entries: Vec<Entry>,
}

impl ZipArchive {
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = File::open(path)?;
        let mut file = BufReader::with_capacity(1 << 20, file);
        let entries = read_directory(&mut file)?;
        Ok(Self { file, entries })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// Extracts a member by name and verifies its CRC.
    pub fn read_named(&mut self, name: &str) -> Result<Vec<u8>> {
        let index = self
            .find(name)
            .ok_or_else(|| Error::Zip(format!("no member named {name}")))?;
        self.read_index(index)
    }

    /// Extracts a member by index and verifies its CRC.
    pub fn read_index(&mut self, index: usize) -> Result<Vec<u8>> {
        let entry = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| Error::Zip(format!("member index {index} out of range")))?;

        self.file.seek(SeekFrom::Start(entry.local_offset))?;
        let mut local = [0u8; 30];
        self.file.read_exact(&mut local)?;
        if u32::from_le_bytes(local[0..4].try_into().unwrap()) != LOCAL_SIG {
            return Err(Error::Zip(format!("{}: bad local header", entry.name)));
        }
        let name_len = u16::from_le_bytes(local[26..28].try_into().unwrap()) as u64;
        let extra_len = u16::from_le_bytes(local[28..30].try_into().unwrap()) as u64;
        self.file
            .seek(SeekFrom::Start(entry.local_offset + 30 + name_len + extra_len))?;

        let limit = entry.compressed_size;
        // Read at most the declared size plus one byte. The extra byte is what makes
        // an under-declared member a mismatch error instead of an unbounded inflate;
        // a small deflate stream can otherwise expand into gigabytes before the
        // size check runs.
        let max_read = entry.uncompressed_size.saturating_add(1);
        let mut data = Vec::with_capacity(entry.uncompressed_size.min(64 << 20) as usize);
        match entry.method {
            0 => {
                let mut take = (&mut self.file).take(limit.min(max_read));
                take.read_to_end(&mut data)?;
            }
            8 => {
                let decoder = flate2::read::DeflateDecoder::new((&mut self.file).take(limit));
                let mut decoder = decoder.take(max_read);
                decoder.read_to_end(&mut data).map_err(|e| {
                    Error::Zip(format!("{}: inflate failed: {e}", entry.name))
                })?;
            }
            other => {
                return Err(Error::Zip(format!(
                    "{}: unsupported compression method {other}",
                    entry.name
                )))
            }
        }

        if data.len() as u64 != entry.uncompressed_size {
            return Err(Error::Zip(format!(
                "{}: size mismatch ({} != {})",
                entry.name,
                data.len(),
                entry.uncompressed_size
            )));
        }
        let crc = crc32fast::hash(&data);
        if crc != entry.crc32 {
            return Err(Error::Zip(format!(
                "{}: crc mismatch ({crc:08x} != {:08x})",
                entry.name, entry.crc32
            )));
        }
        Ok(data)
    }
}

// ------------------------------------------------------------------ writer

/// One member queued for output.
struct ZipOutEntry {
    name: String,
    method: u16,
    crc32: u32,
    compressed: Vec<u8>,
    uncompressed: u64,
}

/// Minimal ZIP/JAR writer: stored or deflated members, no zip64. The reader in
/// this module reads back everything it writes. Counts and sizes are checked
/// against the classic format limits before a header is emitted.
#[derive(Default)]
pub struct ZipWriter {
    entries: Vec<ZipOutEntry>,
    names: std::collections::HashSet<String>,
}

impl ZipWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Adds one member, deflating it when that is smaller than storing it.
    /// Duplicate names are rejected: a jar with two members of one name is
    /// ambiguous for every reader.
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<()> {
        if name.is_empty() {
            return Err(Error::Zip("member name is empty".into()));
        }
        if name.len() > u16::MAX as usize {
            return Err(Error::Zip(format!(
                "member name is {} bytes, limit is {}",
                name.len(),
                u16::MAX
            )));
        }
        if data.len() > u32::MAX as usize {
            return Err(Error::Zip(format!(
                "{name}: member is {} bytes, the non-zip64 limit is {}",
                data.len(),
                u32::MAX
            )));
        }
        if self.entries.len() >= u16::MAX as usize {
            return Err(Error::Zip(format!(
                "archive already has {} members, the non-zip64 limit is {}",
                self.entries.len(),
                u16::MAX
            )));
        }
        if !self.names.insert(name.to_string()) {
            return Err(Error::Zip(format!("duplicate member {name}")));
        }

        use flate2::write::DeflateEncoder;
        use flate2::Compression;
        use std::io::Write as _;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data)?;
        let deflated = encoder.finish()?;
        let (method, payload) = if deflated.len() < data.len() {
            (8u16, deflated)
        } else {
            (0u16, data.to_vec())
        };
        if payload.len() > u32::MAX as usize {
            return Err(Error::Zip(format!("{name}: compressed member is too large")));
        }
        self.entries.push(ZipOutEntry {
            name: name.to_string(),
            method,
            crc32: crc32fast::hash(data),
            compressed: payload,
            uncompressed: data.len() as u64,
        });
        Ok(())
    }

    /// Serializes local headers, central directory and end record.
    pub fn finish(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut offsets = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            let offset = u32::try_from(out.len())
                .map_err(|_| Error::Zip("archive exceeds the non-zip64 size limit".into()))?;
            offsets.push(offset);
            out.extend_from_slice(&LOCAL_SIG.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&entry.method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0u16.to_le_bytes()); // date
            out.extend_from_slice(&entry.crc32.to_le_bytes());
            out.extend_from_slice(&(entry.compressed.len() as u32).to_le_bytes());
            out.extend_from_slice(&(entry.uncompressed as u32).to_le_bytes());
            out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(entry.name.as_bytes());
            out.extend_from_slice(&entry.compressed);
        }
        let directory_offset = u32::try_from(out.len())
            .map_err(|_| Error::Zip("archive exceeds the non-zip64 size limit".into()))?;
        for (entry, offset) in self.entries.iter().zip(&offsets) {
            out.extend_from_slice(&CENTRAL_SIG.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version made by
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&entry.method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0u16.to_le_bytes()); // date
            out.extend_from_slice(&entry.crc32.to_le_bytes());
            out.extend_from_slice(&(entry.compressed.len() as u32).to_le_bytes());
            out.extend_from_slice(&(entry.uncompressed as u32).to_le_bytes());
            out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(&0u16.to_le_bytes()); // comment len
            out.extend_from_slice(&0u16.to_le_bytes()); // disk start
            out.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            out.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            out.extend_from_slice(&offset.to_le_bytes());
            out.extend_from_slice(entry.name.as_bytes());
        }
        let directory_size = u32::try_from(out.len())
            .map_err(|_| Error::Zip("archive exceeds the non-zip64 size limit".into()))?
            - directory_offset;
        out.extend_from_slice(&EOCD_SIG.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk
        out.extend_from_slice(&0u16.to_le_bytes()); // directory disk
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&directory_size.to_le_bytes());
        out.extend_from_slice(&directory_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        Ok(out)
    }

    pub fn write_to(&self, path: impl AsRef<std::path::Path>) -> Result<()> {
        std::fs::write(path, self.finish()?)?;
        Ok(())
    }
}

fn read_directory(file: &mut BufReader<File>) -> Result<Vec<Entry>> {
    let size = file.seek(SeekFrom::End(0))?;
    if size < 22 {
        return Err(Error::Zip("file is too small to be a zip".into()));
    }
    let tail_len = size.min(66_000) as usize;
    file.seek(SeekFrom::Start(size - tail_len as u64))?;
    let mut tail = vec![0u8; tail_len];
    file.read_exact(&mut tail)?;

    let eocd_pos = find_eocd(&tail)
        .ok_or_else(|| Error::Zip("end-of-central-directory record not found".into()))?;

    let mut count = u16::from_le_bytes(tail[eocd_pos + 10..eocd_pos + 12].try_into().unwrap()) as u64;
    let mut dir_offset =
        u32::from_le_bytes(tail[eocd_pos + 16..eocd_pos + 20].try_into().unwrap()) as u64;

    // Zip64: the 32-bit fields saturate at 0xFFFF/0xFFFFFFFF and a locator follows.
    if dir_offset == 0xFFFF_FFFF || count == 0xFFFF {
        if let Some((cd_entries, cd_offset)) = read_zip64(file, size, eocd_pos, &tail)? {
            count = cd_entries;
            dir_offset = cd_offset;
        }
    }

    if dir_offset > size {
        return Err(Error::Zip(format!(
            "central directory offset {dir_offset} is past the end of the file ({size} bytes)"
        )));
    }
    // Each central directory entry needs at least its 46-byte fixed header. The
    // count is attacker-controlled (a zip64 record carries u64), so it is checked
    // against the file before it is allowed to size anything.
    let directory_bytes = size - dir_offset;
    if count
        .checked_mul(46)
        .map_or(true, |need| need > directory_bytes)
    {
        return Err(Error::Zip(format!(
            "central directory declares {count} entries but only {directory_bytes} bytes remain"
        )));
    }
    file.seek(SeekFrom::Start(dir_offset))?;
    let mut header = [0u8; 46];
    // Grow with the entries actually present instead of trusting the declaration.
    let mut entries = Vec::with_capacity(count.min(1024) as usize);
    for index in 0..count {
        file.read_exact(&mut header).map_err(|e| {
            Error::Zip(format!("central directory truncated at entry {index}: {e}"))
        })?;
        if u32::from_le_bytes(header[0..4].try_into().unwrap()) != CENTRAL_SIG {
            return Err(Error::Zip(format!(
                "bad central directory signature at entry {index}"
            )));
        }
        let method = u16::from_le_bytes(header[10..12].try_into().unwrap());
        let crc32 = u32::from_le_bytes(header[16..20].try_into().unwrap());
        let compressed_size = u32::from_le_bytes(header[20..24].try_into().unwrap()) as u64;
        let uncompressed_size = u32::from_le_bytes(header[24..28].try_into().unwrap()) as u64;
        let name_len = u16::from_le_bytes(header[28..30].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(header[30..32].try_into().unwrap()) as usize;
        let comment_len = u16::from_le_bytes(header[32..34].try_into().unwrap()) as usize;
        let local_offset = u32::from_le_bytes(header[42..46].try_into().unwrap()) as u64;

        let mut name = vec![0u8; name_len];
        file.read_exact(&mut name)?;
        let mut extra = vec![0u8; extra_len];
        if extra_len > 0 {
            file.read_exact(&mut extra)?;
        }
        if comment_len > 0 {
            file.seek(SeekFrom::Current(comment_len as i64))?;
        }
        let name = String::from_utf8_lossy(&name).into_owned();

        // The zip64 extended-information extra field may override any saturated field.
        let (compressed_size, uncompressed_size, local_offset) =
            apply_zip64_extra(&extra, compressed_size, uncompressed_size, local_offset);

        entries.push(Entry {
            name,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_offset,
        });
    }
    Ok(entries)
}

/// Finds the end-of-central-directory record in the file tail.
///
/// The signature can also appear inside the archive comment (or in data before the
/// record), so a candidate is preferred when its comment length reaches exactly the
/// end of the file. If no candidate is self-consistent, the last one with a complete
/// fixed record is returned, which keeps archives with appended junk readable.
fn find_eocd(tail: &[u8]) -> Option<usize> {
    let mut fallback = None;
    for i in (0..tail.len().saturating_sub(3)).rev() {
        if u32::from_le_bytes(tail[i..i + 4].try_into().unwrap()) != EOCD_SIG {
            continue;
        }
        // The fixed record is 22 bytes; a bare signature is not a record.
        if i + 22 > tail.len() {
            continue;
        }
        let comment_len = u16::from_le_bytes(tail[i + 20..i + 22].try_into().unwrap()) as usize;
        if i + 22 + comment_len == tail.len() {
            return Some(i);
        }
        fallback.get_or_insert(i);
    }
    fallback
}

fn read_zip64(
    file: &mut BufReader<File>,
    size: u64,
    eocd_pos: usize,
    tail: &[u8],
) -> Result<Option<(u64, u64)>> {
    // The locator sits 20 bytes before the classic EOCD record.
    let Some(locator_in_tail) = eocd_pos.checked_sub(20) else {
        return Ok(None);
    };
    if u32::from_le_bytes(tail[locator_in_tail..locator_in_tail + 4].try_into().unwrap())
        != EOCD64_LOCATOR_SIG
    {
        return Ok(None);
    }
    let eocd64_offset =
        u64::from_le_bytes(tail[locator_in_tail + 8..locator_in_tail + 16].try_into().unwrap());
    if eocd64_offset >= size {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(eocd64_offset))?;
    let mut record = [0u8; 56];
    file.read_exact(&mut record)?;
    if u32::from_le_bytes(record[0..4].try_into().unwrap()) != EOCD64_SIG {
        return Ok(None);
    }
    let count = u64::from_le_bytes(record[32..40].try_into().unwrap());
    let offset = u64::from_le_bytes(record[48..56].try_into().unwrap());
    Ok(Some((count, offset)))
}

fn apply_zip64_extra(
    extra: &[u8],
    compressed: u64,
    uncompressed: u64,
    local_offset: u64,
) -> (u64, u64, u64) {
    let mut cursor = 0usize;
    while cursor + 4 <= extra.len() {
        let id = u16::from_le_bytes(extra[cursor..cursor + 2].try_into().unwrap());
        let size = u16::from_le_bytes(extra[cursor + 2..cursor + 4].try_into().unwrap()) as usize;
        let body = &extra[cursor + 4..(cursor + 4 + size).min(extra.len())];
        if id == 0x0001 {
            let mut at = 0usize;
            let mut next = |current: u64| -> u64 {
                if current == 0xFFFF_FFFF || current == 0xFFFF {
                    if at + 8 <= body.len() {
                        let v = u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                        at += 8;
                        return v;
                    }
                }
                current
            };
            let uncompressed = next(uncompressed);
            let compressed = next(compressed);
            let local_offset = next(local_offset);
            return (compressed, uncompressed, local_offset);
        }
        cursor += 4 + size;
    }
    (compressed, uncompressed, local_offset)
}

/// Convenience: open a file and stream every `.class` member to `visit`.
pub fn for_each_class<F>(path: impl AsRef<std::path::Path>, mut visit: F) -> Result<usize>
where
    F: FnMut(&Entry, Vec<u8>) -> Result<()>,
{
    let mut archive = ZipArchive::open(path)?;
    let mut seen = 0usize;
    let entries: Vec<Entry> = archive.entries().to_vec();
    for (index, entry) in entries.iter().enumerate() {
        if !entry.is_class() {
            continue;
        }
        let data = archive.read_index(index)?;
        visit(entry, data)?;
        seen += 1;
    }
    Ok(seen)
}

/// Kept for callers that want the error type without importing `io` themselves.
pub fn io_error(e: io::Error) -> Error {
    Error::Io(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_path(tag: &str) -> std::path::PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("ojbs-zip-{tag}-{}-{n}.bin", std::process::id()))
    }

    fn deflate(payload: &[u8]) -> Vec<u8> {
        use flate2::write::DeflateEncoder;
        use flate2::Compression;
        use std::io::Write as _;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(payload).expect("deflate");
        encoder.finish().expect("deflate finish")
    }

    /// One deflated member whose central directory declares `declared` as the
    /// uncompressed size regardless of what the stream actually inflates to.
    fn zip_with_declared_size(name: &str, payload: &[u8], declared: u32) -> Vec<u8> {
        let compressed = deflate(payload);
        let crc = crc32fast::hash(payload);
        let mut out = Vec::new();

        out.extend_from_slice(&LOCAL_SIG.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&8u16.to_le_bytes()); // deflate
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&declared.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&compressed);

        let cd_offset = out.len() as u32;
        out.extend_from_slice(&CENTRAL_SIG.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version made by
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&8u16.to_le_bytes()); // deflate
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&declared.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out.extend_from_slice(&0u16.to_le_bytes()); // disk start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // local header offset
        out.extend_from_slice(name.as_bytes());
        let cd_size = out.len() as u32 - cd_offset;

        out.extend_from_slice(&EOCD_SIG.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk
        out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
        out.extend_from_slice(&1u16.to_le_bytes()); // entries here
        out.extend_from_slice(&1u16.to_le_bytes()); // entries total
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }

    #[test]
    fn member_inflating_past_its_declared_size_is_an_error() {
        let payload = vec![0u8; 1 << 20];
        // Declared 0 while the stream inflates a megabyte: the old check was skipped
        // for a zero size and the whole member was allocated.
        let path = temp_path("bomb");
        std::fs::write(&path, zip_with_declared_size("bomb.class", &payload, 0)).expect("write");
        let mut archive = ZipArchive::open(&path).expect("archive opens");
        let result = archive.read_index(0);
        let _ = std::fs::remove_file(&path);
        assert!(result.is_err(), "a member larger than declared must be rejected");

        // An honest size still extracts, so the bound is not a blanket refusal.
        let path = temp_path("honest");
        std::fs::write(
            &path,
            zip_with_declared_size("ok.class", b"hello", 5),
        )
        .expect("write");
        let mut archive = ZipArchive::open(&path).expect("archive opens");
        let data = archive.read_index(0).expect("honest member extracts");
        let _ = std::fs::remove_file(&path);
        assert_eq!(data, b"hello");
    }

    #[test]
    fn eocd_signature_inside_a_comment_does_not_hide_the_directory() {
        // A comment that starts with the EOCD signature: the naive last-match search
        // reads the comment as the record and reports an empty archive.
        let mut bytes = zip_with_declared_size("a.class", b"x", 1);
        let eocd = bytes.len() - 22;
        let mut comment = EOCD_SIG.to_le_bytes().to_vec();
        comment.extend_from_slice(&[0u8; 30]);
        bytes[eocd + 20..eocd + 22].copy_from_slice(&(comment.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&comment);

        let path = temp_path("comment");
        std::fs::write(&path, &bytes).expect("write fixture");
        let mut archive = ZipArchive::open(&path).expect("archive opens");
        assert_eq!(archive.len(), 1, "the real directory is behind the comment");
        assert_eq!(archive.read_index(0).expect("member extracts"), b"x");
        let _ = std::fs::remove_file(&path);
    }

    /// A zip64 archive whose directory declares `count` entries and an empty
    /// central directory at offset 0.
    fn zip64_with_count(count: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&EOCD64_SIG.to_le_bytes());
        out.extend_from_slice(&44u64.to_le_bytes()); // size of the rest of the record
        out.extend_from_slice(&45u16.to_le_bytes()); // version made by
        out.extend_from_slice(&45u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u32.to_le_bytes()); // this disk
        out.extend_from_slice(&0u32.to_le_bytes()); // central directory disk
        out.extend_from_slice(&count.to_le_bytes()); // entries on this disk
        out.extend_from_slice(&count.to_le_bytes()); // entries total
        out.extend_from_slice(&0u64.to_le_bytes()); // directory size
        out.extend_from_slice(&0u64.to_le_bytes()); // directory offset

        out.extend_from_slice(&EOCD64_LOCATOR_SIG.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // disk with the zip64 record
        out.extend_from_slice(&0u64.to_le_bytes()); // zip64 record offset
        out.extend_from_slice(&1u32.to_le_bytes()); // total disks

        out.extend_from_slice(&EOCD_SIG.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn zip64_entry_count_is_bounded_before_allocation() {
        let path = temp_path("zip64-count");
        std::fs::write(&path, zip64_with_count(u64::MAX)).expect("write fixture");
        let result = ZipArchive::open(&path);
        let _ = std::fs::remove_file(&path);
        assert!(result.is_err(), "a u64::MAX entry count must not size a Vec");
    }

    #[test]
    fn writer_round_trips_through_the_reader() {
        let path = temp_path("writer");
        let mut writer = ZipWriter::new();
        writer.add("a/First.class", b"first payload").expect("add");
        writer
            .add("a/Second.class", &vec![7u8; 4096])
            .expect("add");
        writer.add("resource.txt", b"hello").expect("add");
        writer.write_to(&path).expect("write");

        let mut archive = ZipArchive::open(&path).expect("open");
        assert_eq!(archive.len(), 3);
        let index = archive.find("a/Second.class").expect("present");
        assert_eq!(archive.read_index(index).expect("read"), vec![7u8; 4096]);
        let index = archive.find("resource.txt").expect("present");
        assert_eq!(archive.read_index(index).expect("read"), b"hello");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn writer_rejects_duplicate_names() {
        let mut writer = ZipWriter::new();
        writer.add("a.class", b"one").expect("add");
        assert!(writer.add("a.class", b"two").is_err());
    }

    #[test]
    fn truncated_eocd_is_an_error_not_a_panic() {
        // The signature alone at the end of the file: a search finds it, but the
        // fixed 22-byte record behind it is not there.
        let mut bytes = vec![0u8; 22];
        bytes.extend_from_slice(&EOCD_SIG.to_le_bytes());
        let path = temp_path("truncated-eocd");
        std::fs::write(&path, &bytes).expect("write fixture");
        let result = ZipArchive::open(&path);
        let _ = std::fs::remove_file(&path);
        assert!(result.is_err(), "a 4-byte EOCD signature is not a directory");
    }
}
