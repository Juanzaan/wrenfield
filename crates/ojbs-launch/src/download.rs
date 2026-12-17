//! HTTP downloads with size/SHA-1 verification and atomic replacement.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crate::sha1;
use crate::{Error, Result};

const USER_AGENT: &str = "ojbs-launch/0.1 (Rust; Minecraft 1.8.9)";

pub fn fetch_bytes(url: &str) -> Result<Vec<u8>> {
    let response = ureq::get(url)
        .timeout(Duration::from_secs(120))
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| Error::Http {
            url: url.to_string(),
            detail: e.to_string(),
        })?;
    let mut buf = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut buf)
        .map_err(|e| Error::Http {
            url: url.to_string(),
            detail: e.to_string(),
        })?;
    Ok(buf)
}

/// True when the file exists and its size matches. An unknown size never counts as a match:
/// callers that omit it must verify by hash or re-download, never accept "any file".
pub fn size_matches(path: &Path, size: Option<u64>) -> bool {
    let Some(want) = size else {
        return false;
    };
    path.is_file() && fs::metadata(path).map(|m| m.len() == want).unwrap_or(false)
}

/// Strict check: size and SHA-1 both verified when present in the manifest.
pub fn file_matches(path: &Path, sha1_hex: Option<&str>, size: Option<u64>) -> bool {
    if !size_matches(path, size) {
        return false;
    }
    if let Some(want) = sha1_hex {
        match sha1::hex_of_file(path) {
            Ok(got) => got.eq_ignore_ascii_case(want),
            Err(_) => false,
        }
    } else {
        true
    }
}

/// Ensure a file exists; download, verify and atomically move it into place if missing or
/// mismatched. Set `strict` to hash existing files (libraries/jars); assets skip the hash
/// when the cached size already matches, which keeps warm launches fast.
pub fn ensure_file(
    path: &Path,
    url: &str,
    sha1_hex: Option<&str>,
    size: Option<u64>,
    strict: bool,
) -> Result<bool> {
    let okay = if strict {
        file_matches(path, sha1_hex, size)
    } else {
        size_matches(path, size)
    };
    if okay {
        return Ok(false);
    }

    let bytes = fetch_bytes(url)?;
    if let Some(want) = size {
        if bytes.len() as u64 != want {
            return Err(Error::Verify(format!(
                "{url}: expected {want} bytes, got {}",
                bytes.len()
            )));
        }
    }
    if let Some(want) = sha1_hex {
        let got = sha1::hex(&bytes);
        if !got.eq_ignore_ascii_case(want) {
            return Err(Error::Verify(format!(
                "{url}: sha1 mismatch (expected {want}, got {got})"
            )));
        }
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = temp_sibling(path);
    fs::write(&tmp, &bytes)?;
    if let Err(first) = fs::rename(&tmp, path) {
        // std::fs::rename replaces an existing file on Windows, but a locked destination can
        // still fail. Retry after removing it; always clean up the temp sibling on failure.
        let removed = path.exists() && fs::remove_file(path).is_ok();
        if !removed || fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(Error::Io(first));
        }
    }
    Ok(true)
}

fn temp_sibling(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().map(|s| s.to_os_string()).unwrap_or_default();
    name.push(".ojbs-tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_matches_requires_a_known_size() {
        let dir = std::env::temp_dir().join(format!("ojbs-download-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("payload.bin");
        fs::write(&file, b"12345").unwrap();
        assert!(size_matches(&file, Some(5)));
        assert!(!size_matches(&file, Some(4)));
        assert!(
            !size_matches(&file, None),
            "an unknown size must not accept any existing file"
        );
        assert!(!size_matches(&dir.join("missing.bin"), Some(5)));
        let _ = fs::remove_dir_all(&dir);
    }
}
