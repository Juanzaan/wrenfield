//! Updater core: manifest model, HTTPS fetch, install planning, verified file apply.
//!
//! [`UpdateManifest`] comes from a local JSON file (`update --check <manifest.json>`) or from
//! an HTTPS URL ([`fetch_manifest`], `update --check-url <https url>`); [`apply_update`] copies
//! from a local source directory (`--apply <source-dir>`). Planning and application are the
//! same whichever way the manifest arrived.
//!
//! Verification is SHA-256 (implemented below, no external crate) plus the declared size.
//! Manifest paths are treated as hostile: absolute paths, drive prefixes, `..` components,
//! components Win32 would normalize (trailing spaces/dots) and device names are rejected
//! before a file is read or written.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::packaging::{atomic_write, InstallationMarker};

/// One file in an update manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateFile {
    /// Slash-separated path relative to the install root.
    pub path: String,
    /// Lowercase hex SHA-256 of the file contents.
    pub sha256: String,
    pub size: u64,
}

fn default_min_version() -> String {
    "0.0.0".to_string()
}

/// A release manifest: the target version, the oldest install it may update, and the files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default = "default_min_version")]
    pub min_version: String,
    #[serde(default)]
    pub files: Vec<UpdateFile>,
}

impl UpdateManifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("update manifest: {e}"))
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("update manifest {}: {e}", path.display()),
            )
        })
    }
}

/// What an update check decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePlan {
    pub up_to_date: bool,
    /// Installed version is below the manifest's `min_version`: run the installer instead.
    pub blocked_by_min: bool,
    pub downloads: Vec<UpdateFile>,
}

impl UpdatePlan {
    pub fn total_bytes(&self) -> u64 {
        self.downloads.iter().map(|file| file.size).sum()
    }
}

/// What [`apply_update`] copied.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateReport {
    pub applied: Vec<String>,
    pub bytes: u64,
}

/// What [`fetch_and_apply`] decided and did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateOutcome {
    pub up_to_date: bool,
    pub blocked_by_min: bool,
    pub downloads: Vec<UpdateFile>,
    /// Files copied by the apply step (0 when no source directory was given).
    pub applied: usize,
}

/// Why an update could not be planned/applied.
#[derive(Debug)]
pub enum UpdateError {
    Io(io::Error),
    /// Manifest path escaped the install root (absolute, drive prefix, `..`, empty component).
    UnsafePath(String),
    /// The staged source file does not exist.
    MissingSource(String),
    SizeMismatch {
        path: String,
        expected: u64,
        actual: u64,
    },
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    /// Manifest URL was not HTTPS.
    InsecureUrl(String),
    /// The fetch failed: transport error or non-2xx status.
    Http { url: String, detail: String },
    /// The fetch did not complete within the timeout.
    Timeout { url: String, timeout_secs: u64 },
    /// The response body exceeded [`MAX_MANIFEST_BYTES`].
    ResponseTooLarge { url: String, limit: usize },
    /// The response was not a valid manifest.
    Manifest(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateError::Io(e) => write!(f, "io: {e}"),
            UpdateError::UnsafePath(path) => write!(f, "unsafe update path: {path}"),
            UpdateError::MissingSource(path) => write!(f, "staged source missing: {path}"),
            UpdateError::SizeMismatch { path, expected, actual } => {
                write!(f, "{path}: expected {expected} bytes, got {actual}")
            }
            UpdateError::HashMismatch { path, expected, actual } => {
                write!(f, "{path}: sha256 mismatch (expected {expected}, got {actual})")
            }
            UpdateError::InsecureUrl(url) => write!(f, "update url must be https: {url}"),
            UpdateError::Http { url, detail } => write!(f, "fetch {url}: {detail}"),
            UpdateError::Timeout { url, timeout_secs } => {
                write!(f, "fetch {url}: timed out after {timeout_secs}s")
            }
            UpdateError::ResponseTooLarge { url, limit } => {
                write!(f, "fetch {url}: response exceeds {limit} bytes")
            }
            UpdateError::Manifest(detail) => write!(f, "update manifest: {detail}"),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<io::Error> for UpdateError {
    fn from(error: io::Error) -> Self {
        UpdateError::Io(error)
    }
}

/// Decide what an install needs.
///
/// - installed >= manifest version: up to date, nothing to do.
/// - installed < `min_version`: blocked, the installer must run first.
/// - otherwise: every manifest file that is missing, the wrong size, or the wrong hash.
///
/// Files whose manifest path is unsafe are listed as downloads without touching the disk;
/// [`apply_update`] then rejects them.
pub fn plan_update(installed: &InstallationMarker, manifest: &UpdateManifest, dir: &Path) -> UpdatePlan {
    if version_cmp(&manifest.version, &installed.version) != Ordering::Greater {
        return UpdatePlan {
            up_to_date: true,
            blocked_by_min: false,
            downloads: Vec::new(),
        };
    }
    if version_cmp(&installed.version, &manifest.min_version) == Ordering::Less {
        return UpdatePlan {
            up_to_date: false,
            blocked_by_min: true,
            downloads: Vec::new(),
        };
    }

    let mut downloads = Vec::new();
    for file in &manifest.files {
        let needed = match safe_relative(&file.path) {
            Ok(relative) => {
                let path = dir.join(&relative);
                match fs::metadata(&path) {
                    Ok(meta) if meta.is_file() && meta.len() == file.size => {
                        match sha256_hex_of_file(&path) {
                            Ok(hash) => !hash.eq_ignore_ascii_case(&file.sha256),
                            Err(_) => true,
                        }
                    }
                    _ => true,
                }
            }
            Err(_) => true,
        };
        if needed {
            downloads.push(file.clone());
        }
    }
    UpdatePlan {
        up_to_date: false,
        blocked_by_min: false,
        downloads,
    }
}

/// Copy the planned files from `source_dir` into `dir`, verifying size and SHA-256 first and
/// replacing each destination atomically. The first bad file aborts the whole apply.
pub fn apply_update(
    plan: &UpdatePlan,
    source_dir: &Path,
    dir: &Path,
) -> Result<UpdateReport, UpdateError> {
    let mut report = UpdateReport::default();
    for file in &plan.downloads {
        let relative = safe_relative(&file.path)?;
        let source = source_dir.join(&relative);
        let bytes = fs::read(&source).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => UpdateError::MissingSource(file.path.clone()),
            _ => UpdateError::Io(e),
        })?;
        if bytes.len() as u64 != file.size {
            return Err(UpdateError::SizeMismatch {
                path: file.path.clone(),
                expected: file.size,
                actual: bytes.len() as u64,
            });
        }
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(&file.sha256) {
            return Err(UpdateError::HashMismatch {
                path: file.path.clone(),
                expected: file.sha256.clone(),
                actual,
            });
        }
        atomic_write(&dir.join(&relative), &bytes)?;
        report.bytes += bytes.len() as u64;
        report.applied.push(file.path.clone());
    }
    Ok(report)
}

// ---------------------------------------------------------------------------------------------
// HTTPS fetch.
// ---------------------------------------------------------------------------------------------

/// Response cap for a fetched manifest: 1 MiB is far above any real release manifest.
pub const MAX_MANIFEST_BYTES: usize = 1024 * 1024;

/// Timeout the CLI uses when fetching a manifest over HTTPS.
pub const DEFAULT_MANIFEST_TIMEOUT: Duration = Duration::from_secs(30);

const USER_AGENT: &str = "ojbs-launch/0.1 (Rust; Minecraft 1.8.9)";

/// Reject anything that is not an absolute HTTPS URL.
///
/// The manifest decides what gets downloaded and written, so it is never fetched over
/// plaintext HTTP (or a non-network scheme).
pub fn validate_https(url: &str) -> Result<(), UpdateError> {
    let trimmed = url.trim();
    let scheme_len = "https://".len();
    if !trimmed.to_ascii_lowercase().starts_with("https://") || trimmed.len() <= scheme_len {
        return Err(UpdateError::InsecureUrl(url.to_string()));
    }
    Ok(())
}

/// Fetch and parse a manifest over HTTPS, with a timeout and a 1 MiB response cap.
pub fn fetch_manifest(url: &str, timeout: Duration) -> Result<UpdateManifest, UpdateError> {
    validate_https(url)?;
    let response = ureq::get(url)
        .timeout(timeout)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| classify_http_error(url, timeout, error))?;
    // A redirect may leave HTTPS even though the first hop was secure.
    validate_https(response.get_url())?;
    if let Some(declared) = response
        .header("Content-Length")
        .and_then(|raw| raw.trim().parse::<u64>().ok())
    {
        if declared > MAX_MANIFEST_BYTES as u64 {
            return Err(UpdateError::ResponseTooLarge {
                url: url.to_string(),
                limit: MAX_MANIFEST_BYTES,
            });
        }
    }
    let bytes = read_capped(response.into_reader(), url, MAX_MANIFEST_BYTES)?;
    parse_manifest(url, &bytes)
}

/// [`fetch_manifest`] with the transport injected, for tests and alternate HTTP stacks.
///
/// `transport` receives the URL and returns the raw response body, or an error string. The
/// URL is still required to be HTTPS and the body is still capped and parsed.
pub fn fetch_manifest_with(
    transport: impl Fn(&str) -> Result<Vec<u8>, String>,
    url: &str,
) -> Result<UpdateManifest, UpdateError> {
    validate_https(url)?;
    let bytes = transport(url).map_err(|detail| UpdateError::Http {
        url: url.to_string(),
        detail,
    })?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(UpdateError::ResponseTooLarge {
            url: url.to_string(),
            limit: MAX_MANIFEST_BYTES,
        });
    }
    parse_manifest(url, &bytes)
}

/// Fetch a manifest, plan it against the install marker in `dir`, and apply from `source_dir`.
///
/// Applying does not persist the marker: the caller owns that (the CLI writes it after a
/// successful apply, which keeps `fetch_and_apply` free of hidden state changes).
pub fn fetch_and_apply(
    url: &str,
    dir: &Path,
    source_dir: Option<&Path>,
) -> Result<UpdateOutcome, UpdateError> {
    let manifest = fetch_manifest(url, DEFAULT_MANIFEST_TIMEOUT)?;
    let marker = InstallationMarker::load(&dir.join(crate::packaging::MARKER_FILE))?
        .unwrap_or_else(InstallationMarker::empty);
    plan_outcome(&marker, &manifest, dir, source_dir)
}

/// Plan against `installed`, then apply the planned files from `source_dir` when given.
///
/// A blocked or up-to-date plan never applies; it is reported as-is.
pub fn plan_outcome(
    installed: &InstallationMarker,
    manifest: &UpdateManifest,
    dir: &Path,
    source_dir: Option<&Path>,
) -> Result<UpdateOutcome, UpdateError> {
    let plan = plan_update(installed, manifest, dir);
    let applied = match source_dir {
        Some(source) if !plan.up_to_date && !plan.blocked_by_min => {
            apply_update(&plan, source, dir)?.applied.len()
        }
        _ => 0,
    };
    Ok(UpdateOutcome {
        up_to_date: plan.up_to_date,
        blocked_by_min: plan.blocked_by_min,
        downloads: plan.downloads,
        applied,
    })
}

fn parse_manifest(url: &str, bytes: &[u8]) -> Result<UpdateManifest, UpdateError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| UpdateError::Manifest(format!("{url}: not utf-8: {e}")))?;
    UpdateManifest::parse(text).map_err(|e| UpdateError::Manifest(format!("{url}: {e}")))
}

/// Read at most `limit` bytes; one byte past the limit is enough to know it is too big.
fn read_capped(reader: impl Read, url: &str, limit: usize) -> Result<Vec<u8>, UpdateError> {
    let mut reader = reader.take(limit as u64 + 1);
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(|e| UpdateError::Http {
        url: url.to_string(),
        detail: e.to_string(),
    })?;
    if bytes.len() > limit {
        return Err(UpdateError::ResponseTooLarge {
            url: url.to_string(),
            limit,
        });
    }
    Ok(bytes)
}

fn classify_http_error(url: &str, timeout: Duration, error: ureq::Error) -> UpdateError {
    if is_timeout(&error) {
        return UpdateError::Timeout {
            url: url.to_string(),
            timeout_secs: timeout.as_secs(),
        };
    }
    UpdateError::Http {
        url: url.to_string(),
        detail: error.to_string(),
    }
}

/// ureq 2 has no timeout error kind: a timeout arrives as an I/O error whose source is
/// `io::ErrorKind::TimedOut` (connect, read or overall deadline). Walk the source chain.
fn is_timeout(error: &ureq::Error) -> bool {
    let ureq::Error::Transport(transport) = error else {
        return false;
    };
    if transport.kind() != ureq::ErrorKind::Io {
        return false;
    }
    let mut source: Option<&(dyn std::error::Error + 'static)> =
        std::error::Error::source(transport);
    while let Some(current) = source {
        if let Some(io) = current.downcast_ref::<io::Error>() {
            return matches!(
                io.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            );
        }
        source = current.source();
    }
    false
}

/// Validate a manifest path and turn it into a relative `PathBuf`.
///
/// Rejects: empty paths, absolute paths (`/x`, `\x`, `\\server`, `\\?\C:\x`), Windows drive
/// prefixes (`C:x`, `C:\x`), empty components (`a//b`, trailing `/`), `.` and `..` components,
/// NUL and any component containing `:`.
///
/// Win32 is stricter than string equality: it strips trailing spaces and dots from every
/// component (`".. "` resolves to `..`, `"a."` to `a`) and treats the device names (`CON`,
/// `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`, with or without an extension) as
/// devices in every directory. Those forms are rejected too, before the path is joined to
/// the install root.
pub fn safe_relative(raw: &str) -> Result<PathBuf, UpdateError> {
    if raw.is_empty() {
        return Err(UpdateError::UnsafePath(raw.to_string()));
    }
    if raw.contains('\0') {
        return Err(UpdateError::UnsafePath(raw.to_string()));
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(UpdateError::UnsafePath(raw.to_string()));
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(UpdateError::UnsafePath(raw.to_string()));
    }
    // A manifest path longer than any real install layout is hostile, and a path built from
    // it would overflow Win32's path buffer.
    if normalized.len() > MAX_RELATIVE_PATH_BYTES {
        return Err(UpdateError::UnsafePath(raw.to_string()));
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part.contains(':') || part.len() > MAX_COMPONENT_BYTES {
            return Err(UpdateError::UnsafePath(raw.to_string()));
        }
        // Trailing spaces and dots change meaning in CreateFileW: reject anything Win32
        // would normalize rather than guessing what it resolves to.
        let trimmed = part.trim_end_matches([' ', '.']);
        if trimmed.is_empty() || trimmed != part {
            return Err(UpdateError::UnsafePath(raw.to_string()));
        }
        if is_windows_device_name(part) {
            return Err(UpdateError::UnsafePath(raw.to_string()));
        }
        out.push(part);
    }
    Ok(out)
}

/// Longest manifest path accepted: far above any real install layout, and short enough that
/// install root + entry stays inside Win32's path buffer.
const MAX_RELATIVE_PATH_BYTES: usize = 1024;

/// NTFS/Win32 limit for one path component; a longer name cannot be created anyway.
const MAX_COMPONENT_BYTES: usize = 255;

/// Win32 device names open a device instead of a file in every directory (`CON`, `con.txt`,
/// `COM1.log`, ...). The stem before the first dot is what the OS compares.
fn is_windows_device_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part);
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    upper.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && upper.as_bytes()[3].is_ascii_digit()
        && upper.as_bytes()[3] != b'0'
}

/// Compare dotted numeric versions ("1.10.0" > "1.9.9"). Pre-release/build suffixes after
/// `-`/`+` are ignored and missing components count as zero.
pub fn version_cmp(left: &str, right: &str) -> Ordering {
    let a = version_parts(left);
    let b = version_parts(right);
    let len = a.len().max(b.len());
    for index in 0..len {
        let x = a.get(index).copied().unwrap_or(0);
        let y = b.get(index).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

fn version_parts(raw: &str) -> Vec<u64> {
    raw.trim()
        .split(|c| c == '-' || c == '+')
        .next()
        .unwrap_or("")
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4), pure Rust.
// ---------------------------------------------------------------------------------------------

const K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
    0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
    0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
    0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
    0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
    0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
    0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
    0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
    0xc671_78f2,
];

/// SHA-256 digest of a byte slice.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c,
        0x1f83_d9ab, 0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);

    let mut message = Vec::with_capacity(data.len() + 72);
    message.extend_from_slice(data);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                chunk[4 * index],
                chunk[4 * index + 1],
                chunk[4 * index + 2],
                chunk[4 * index + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (index, word) in state.iter().enumerate() {
        out[4 * index..4 * index + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Lowercase hex SHA-256 of a byte slice.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut text = String::with_capacity(64);
    for byte in sha256(data) {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// Lowercase hex SHA-256 of a file, read in full (release payloads are small).
pub fn sha256_hex_of_file(path: &Path) -> io::Result<String> {
    Ok(sha256_hex(&fs::read(path)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};

    static NEXT_ID: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, AtomicOrdering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-updater-{}-{}-{}",
                std::process::id(),
                tag,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn marker(version: &str) -> InstallationMarker {
        InstallationMarker::new(version, 1, Vec::new())
    }

    fn file(path: &str, contents: &[u8]) -> UpdateFile {
        UpdateFile {
            path: path.to_string(),
            sha256: sha256_hex(contents),
            size: contents.len() as u64,
        }
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn sha256_handles_padding_boundaries() {
        // 55, 56 and 64 bytes all land in different padding cases.
        for len in [55usize, 56, 63, 64, 65, 119, 120] {
            let data = vec![b'x'; len];
            assert_eq!(sha256_hex(&data).len(), 64);
        }
        let file = TempDir::new("sha-file");
        let path = file.path().join("payload.bin");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(sha256_hex_of_file(&path).unwrap(), sha256_hex(b"abc"));
    }

    #[test]
    fn versions_compare_numerically() {
        assert_eq!(version_cmp("1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(version_cmp("1.10.0", "1.9.9"), Ordering::Greater);
        assert_eq!(version_cmp("0.1", "0.1.0"), Ordering::Equal);
        assert_eq!(version_cmp("2", "10"), Ordering::Less);
        assert_eq!(version_cmp("1.2.3-beta", "1.2.3"), Ordering::Equal);
    }

    #[test]
    fn manifest_parses_and_loads() {
        let text = r#"{
            "version": "0.2.0",
            "min_version": "0.1.0",
            "files": [
                { "path": "bin/ojbs-launch.exe", "sha256": "aa", "size": 3 }
            ]
        }"#;
        let manifest = UpdateManifest::parse(text).unwrap();
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.min_version, "0.1.0");
        assert_eq!(manifest.files.len(), 1);

        let without_min = UpdateManifest::parse(r#"{"version":"0.2.0"}"#).unwrap();
        assert_eq!(without_min.min_version, "0.0.0");
        assert!(without_min.files.is_empty());

        let tmp = TempDir::new("manifest");
        let path = tmp.path().join("update.json");
        fs::write(&path, text).unwrap();
        assert_eq!(UpdateManifest::load(&path).unwrap(), manifest);
        assert!(UpdateManifest::parse("not json").is_err());
    }

    #[test]
    fn plan_is_up_to_date_when_installed_is_not_older() {
        let manifest = UpdateManifest {
            version: "0.2.0".to_string(),
            min_version: "0.1.0".to_string(),
            files: vec![file("bin/a.exe", b"a")],
        };
        let plan = plan_update(&marker("0.2.0"), &manifest, Path::new("unused"));
        assert!(plan.up_to_date);
        assert!(!plan.blocked_by_min);
        assert!(plan.downloads.is_empty());

        let newer = plan_update(&marker("0.3.0"), &manifest, Path::new("unused"));
        assert!(newer.up_to_date);
    }

    #[test]
    fn plan_is_blocked_below_min_version() {
        let manifest = UpdateManifest {
            version: "0.3.0".to_string(),
            min_version: "0.2.0".to_string(),
            files: vec![file("bin/a.exe", b"a")],
        };
        let plan = plan_update(&marker("0.1.0"), &manifest, Path::new("unused"));
        assert!(!plan.up_to_date);
        assert!(plan.blocked_by_min);
        assert!(plan.downloads.is_empty());
    }

    #[test]
    fn plan_lists_missing_wrong_size_and_wrong_hash_files() {
        let tmp = TempDir::new("plan-files");
        let good = b"good";
        fs::create_dir_all(tmp.path().join("bin")).unwrap();
        fs::write(tmp.path().join("bin/good.exe"), good).unwrap();
        fs::write(tmp.path().join("bin/size.exe"), b"short").unwrap();
        fs::write(tmp.path().join("bin/hash.exe"), b"tampered").unwrap();

        let manifest = UpdateManifest {
            version: "0.2.0".to_string(),
            min_version: "0.1.0".to_string(),
            files: vec![
                file("bin/good.exe", good),
                file("bin/missing.exe", b"missing"),
                UpdateFile { path: "bin/size.exe".into(), sha256: sha256_hex(b"exact-size"), size: 10 },
                UpdateFile { path: "bin/hash.exe".into(), sha256: sha256_hex(b"expected"), size: 8 },
            ],
        };
        let plan = plan_update(&marker("0.1.0"), &manifest, tmp.path());
        let paths: Vec<&str> = plan.downloads.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["bin/missing.exe", "bin/size.exe", "bin/hash.exe"]);
        assert_eq!(plan.total_bytes(), 7 + 10 + 8);
    }

    #[test]
    fn unsafe_manifest_paths_are_planned_then_rejected()
    {
        let tmp = TempDir::new("unsafe-plan");
        let manifest = UpdateManifest {
            version: "0.2.0".to_string(),
            min_version: "0.1.0".to_string(),
            files: vec![file("../evil.txt", b"evil")],
        };
        let plan = plan_update(&marker("0.1.0"), &manifest, tmp.path());
        assert_eq!(plan.downloads.len(), 1);
        let err = apply_update(&plan, tmp.path(), tmp.path()).unwrap_err();
        assert!(matches!(err, UpdateError::UnsafePath(_)), "got {err:?}");
    }

    #[test]
    fn apply_copies_verified_files_atomically() {
        let install = TempDir::new("apply-install");
        let source = TempDir::new("apply-source");
        fs::create_dir_all(source.path().join("bin")).unwrap();
        let payload = b"new launcher";
        fs::write(source.path().join("bin/ojbs-launch.exe"), payload).unwrap();
        fs::create_dir_all(install.path().join("bin")).unwrap();
        fs::write(install.path().join("bin/ojbs-launch.exe"), b"old").unwrap();

        let manifest = UpdateManifest {
            version: "0.2.0".to_string(),
            min_version: "0.1.0".to_string(),
            files: vec![file("bin/ojbs-launch.exe", payload)],
        };
        let plan = plan_update(&marker("0.1.0"), &manifest, install.path());
        assert_eq!(plan.downloads.len(), 1);
        let report = apply_update(&plan, source.path(), install.path()).unwrap();
        assert_eq!(report.applied, vec!["bin/ojbs-launch.exe"]);
        assert_eq!(report.bytes, payload.len() as u64);
        assert_eq!(
            fs::read(install.path().join("bin/ojbs-launch.exe")).unwrap(),
            payload
        );
        assert!(!install.path().join("bin/ojbs-launch.exe.tmp").exists());
    }

    #[test]
    fn apply_rejects_hash_and_size_mismatches() {
        let install = TempDir::new("apply-bad-install");
        let source = TempDir::new("apply-bad-source");
        fs::write(source.path().join("a.bin"), b"tampered").unwrap();
        let manifest = UpdateManifest {
            version: "0.2.0".to_string(),
            min_version: "0.1.0".to_string(),
            files: vec![UpdateFile {
                path: "a.bin".into(),
                sha256: sha256_hex(b"expected"),
                size: 8,
            }],
        };
        let plan = plan_update(&marker("0.1.0"), &manifest, install.path());
        let err = apply_update(&plan, source.path(), install.path()).unwrap_err();
        assert!(matches!(err, UpdateError::HashMismatch { .. }), "got {err:?}");

        let wrong_size = UpdatePlan {
            up_to_date: false,
            blocked_by_min: false,
            downloads: vec![UpdateFile {
                path: "a.bin".into(),
                sha256: sha256_hex(b"tampered"),
                size: 99,
            }],
        };
        let err = apply_update(&wrong_size, source.path(), install.path()).unwrap_err();
        assert!(matches!(err, UpdateError::SizeMismatch { .. }), "got {err:?}");

        let missing = UpdatePlan {
            up_to_date: false,
            blocked_by_min: false,
            downloads: vec![file("nope.bin", b"x")],
        };
        let err = apply_update(&missing, source.path(), install.path()).unwrap_err();
        assert!(matches!(err, UpdateError::MissingSource(_)), "got {err:?}");
    }

    #[test]
    fn safe_relative_rejects_escapes_and_accepts_nested_paths() {
        assert_eq!(
            safe_relative("bin/ojbs-launch.exe").unwrap(),
            Path::new("bin").join("ojbs-launch.exe")
        );
        assert_eq!(
            safe_relative("lib\\helper\\A.class").unwrap(),
            Path::new("lib").join("helper").join("A.class")
        );
        for bad in [
            "",
            "..",
            "../evil",
            "a/../evil",
            "a/..",
            "a/./b",
            "/absolute",
            "\\absolute",
            "//server/share",
            "C:\\evil",
            "C:evil",
            "a//b",
            "a/",
            "a\0b",
            "a/b:c",
        ] {
            assert!(safe_relative(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn safe_relative_rejects_windows_normalized_traversal_and_device_names() {
        // Win32 strips trailing spaces and dots from every component, so ".. " resolves to
        // ".." in CreateFileW and escapes the install root despite the exact-match check.
        for bad in [
            ".. /evil",
            "a/.. /b",
            ".. ./evil",
            "../evil",
            "a /b",
            "a./b",
            "a.../b",
            " /evil",
            "a/ ",
            "a/.",
            "a/..",
        ] {
            assert!(safe_relative(bad).is_err(), "{bad:?} must be rejected");
        }
        // Reserved device names open a device, not a file, in every directory.
        for bad in [
            "CON", "con.txt", "a/PRN", "aux.log", "NUL", "COM1", "com9.dll", "LPT1.log", "a/lpt9",
        ] {
            assert!(safe_relative(bad).is_err(), "{bad:?} must be rejected");
        }
        // UNC and extended-length prefixes are absolute once backslashes are normalized.
        for bad in [r"\\?\C:\evil", r"\\.\pipe\x", r"\\server\share"] {
            assert!(safe_relative(bad).is_err(), "{bad:?} must be rejected");
        }
        // Ordinary names still pass, including dots inside a name and COM10+.
        for good in [
            "bin/ojbs-launch.exe",
            "lib/helper/Boot$ByteLoader.class",
            "a.b/c.d",
            "COM10",
            "console.txt",
        ] {
            assert!(safe_relative(good).is_ok(), "{good:?} must be accepted");
        }
    }

    const GOOD_MANIFEST: &str = r#"{
        "version": "0.2.0",
        "min_version": "0.1.0",
        "files": [{ "path": "bin/a.exe", "sha256": "aa", "size": 3 }]
    }"#;

    #[test]
    fn fetch_rejects_non_https_urls_before_the_transport_runs() {
        for bad in [
            "http://example.com/update.json",
            "file:///update.json",
            "ftp://example.com/update.json",
            "example.com/update.json",
            "https://",
            "",
        ] {
            let err = fetch_manifest_with(
                |_| panic!("transport must not run for {bad:?}"),
                bad,
            )
            .unwrap_err();
            assert!(matches!(err, UpdateError::InsecureUrl(_)), "{bad:?}: got {err:?}");
        }
        assert!(validate_https("https://example.com/update.json").is_ok());
        assert!(validate_https("HTTPS://example.com/update.json").is_ok());
    }

    #[test]
    fn fetch_parses_a_manifest_through_the_transport() {
        let manifest = fetch_manifest_with(
            |url| {
                assert_eq!(url, "https://example.com/update.json");
                Ok(GOOD_MANIFEST.as_bytes().to_vec())
            },
            "https://example.com/update.json",
        )
        .unwrap();
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.min_version, "0.1.0");
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].path, "bin/a.exe");
        assert_eq!(manifest.files[0].sha256, "aa");
        assert_eq!(manifest.files[0].size, 3);
    }

    #[test]
    fn fetch_caps_the_response_size() {
        let err = fetch_manifest_with(
            |_| Ok(vec![b'x'; MAX_MANIFEST_BYTES + 1]),
            "https://example.com/update.json",
        )
        .unwrap_err();
        assert!(
            matches!(err, UpdateError::ResponseTooLarge { limit, .. } if limit == MAX_MANIFEST_BYTES),
            "got {err:?}"
        );

        // Exactly at the cap is still read (it just fails to parse here).
        let err = fetch_manifest_with(
            |_| Ok(vec![b' '; MAX_MANIFEST_BYTES]),
            "https://example.com/update.json",
        )
        .unwrap_err();
        assert!(matches!(err, UpdateError::Manifest(_)), "got {err:?}");
    }

    #[test]
    fn fetch_rejects_malformed_json_and_non_utf8() {
        let err = fetch_manifest_with(
            |_| Ok(b"not json".to_vec()),
            "https://example.com/update.json",
        )
        .unwrap_err();
        assert!(matches!(err, UpdateError::Manifest(_)), "got {err:?}");

        let err = fetch_manifest_with(
            |_| Ok(vec![0xff, 0xfe, 0x00]),
            "https://example.com/update.json",
        )
        .unwrap_err();
        assert!(matches!(err, UpdateError::Manifest(_)), "got {err:?}");

        // Well-formed JSON, wrong shape.
        let err = fetch_manifest_with(
            |_| Ok(br#"{"files": 3}"#.to_vec()),
            "https://example.com/update.json",
        )
        .unwrap_err();
        assert!(matches!(err, UpdateError::Manifest(_)), "got {err:?}");
    }

    #[test]
    fn transport_failures_map_to_http_errors() {
        let err = fetch_manifest_with(
            |url| Err(format!("connect to {url}: refused")),
            "https://example.com/update.json",
        )
        .unwrap_err();
        match err {
            UpdateError::Http { url, detail } => {
                assert_eq!(url, "https://example.com/update.json");
                assert!(detail.contains("refused"), "{detail}");
            }
            other => panic!("expected http error, got {other:?}"),
        }
    }

    #[test]
    fn timeout_errors_map_to_timeout() {
        let timed_out: ureq::Error =
            io::Error::new(io::ErrorKind::TimedOut, "read timed out").into();
        match classify_http_error(
            "https://example.com/update.json",
            Duration::from_secs(5),
            timed_out,
        ) {
            UpdateError::Timeout { url, timeout_secs } => {
                assert_eq!(url, "https://example.com/update.json");
                assert_eq!(timeout_secs, 5);
            }
            other => panic!("expected timeout, got {other:?}"),
        }

        let refused: ureq::Error =
            io::Error::new(io::ErrorKind::ConnectionRefused, "refused").into();
        assert!(matches!(
            classify_http_error("https://example.com/u.json", Duration::from_secs(5), refused),
            UpdateError::Http { .. }
        ));
    }

    #[test]
    fn outcome_plans_and_applies() {
        let install = TempDir::new("outcome-install");
        let source = TempDir::new("outcome-source");
        fs::write(source.path().join("a.bin"), b"new").unwrap();
        let manifest = UpdateManifest {
            version: "0.2.0".to_string(),
            min_version: "0.1.0".to_string(),
            files: vec![file("a.bin", b"new")],
        };

        let up_to_date = plan_outcome(&marker("0.2.0"), &manifest, install.path(), None).unwrap();
        assert!(up_to_date.up_to_date);
        assert!(!up_to_date.blocked_by_min);
        assert!(up_to_date.downloads.is_empty());
        assert_eq!(up_to_date.applied, 0);

        let blocked =
            plan_outcome(&marker("0.0.9"), &manifest, install.path(), Some(source.path())).unwrap();
        assert!(!blocked.up_to_date);
        assert!(blocked.blocked_by_min);
        assert!(blocked.downloads.is_empty());
        assert_eq!(blocked.applied, 0, "a blocked plan must not apply");
        assert!(!install.path().join("a.bin").exists());

        let planned = plan_outcome(&marker("0.1.0"), &manifest, install.path(), None).unwrap();
        assert!(!planned.up_to_date);
        assert_eq!(planned.downloads.len(), 1);
        assert_eq!(planned.applied, 0, "no source dir means plan only");
        assert!(!install.path().join("a.bin").exists());

        let applied =
            plan_outcome(&marker("0.1.0"), &manifest, install.path(), Some(source.path())).unwrap();
        assert_eq!(applied.downloads.len(), 1);
        assert_eq!(applied.applied, 1);
        assert_eq!(fs::read(install.path().join("a.bin")).unwrap(), b"new");

        let after = plan_outcome(&marker("0.1.0"), &manifest, install.path(), None).unwrap();
        assert!(after.downloads.is_empty(), "the applied file now matches");
    }

    #[test]
    fn fetch_and_apply_rejects_insecure_urls_before_touching_disk() {
        let dir = TempDir::new("fetch-apply-insecure");
        let err = fetch_and_apply("http://example.com/update.json", dir.path(), None).unwrap_err();
        assert!(matches!(err, UpdateError::InsecureUrl(_)), "got {err:?}");
    }
}
