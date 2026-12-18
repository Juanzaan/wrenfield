//! Installed Minecraft version discovery for the Home version dropdown and Settings picker
//! (report §4.5): directories under `<mc_root>\versions\*` that contain `<id>.json`.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

/// `<mc_root>\versions`.
pub fn versions_dir(mc_root: &Path) -> PathBuf {
    mc_root.join("versions")
}

/// Compare dotted version ids numerically where possible (`1.8.9` < `1.12.2` < `1.20.1`),
/// falling back to a case-insensitive string compare for non-numeric suffixes.
pub fn version_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = numeric_chunks(a);
    let mut bi = numeric_chunks(b);
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) => {
                let ord = match (&x, &y) {
                    (Chunk::Num(n), Chunk::Num(m)) => n.cmp(m),
                    _ => x.as_str().to_ascii_lowercase().cmp(&y.as_str().to_ascii_lowercase()),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(_), None) => return Ordering::Greater,
            (None, Some(_)) => return Ordering::Less,
            (None, None) => return a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()),
        }
    }
}

enum Chunk {
    Num(u64),
    Text(String),
}

impl Chunk {
    fn as_str(&self) -> String {
        match self {
            Chunk::Num(n) => n.to_string(),
            Chunk::Text(s) => s.clone(),
        }
    }
}

fn numeric_chunks(s: &str) -> impl Iterator<Item = Chunk> + '_ {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut digits = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() {
                    digits.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Chunk::Num(digits.parse::<u64>().unwrap_or(u64::MAX)));
        } else if c == '.' || c == '-' || c == '_' {
            chars.next();
        } else {
            let mut text = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' || d == '-' || d == '_' {
                    break;
                }
                text.push(d);
                chars.next();
            }
            out.push(Chunk::Text(text));
        }
    }
    out.into_iter()
}

/// Scan `<mc_root>\versions` for directories containing `<id>.json`. Sorted by version order.
/// Missing or unreadable directory → empty list.
pub fn installed_versions(mc_root: &Path) -> Vec<String> {
    let dir = versions_dir(mc_root);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(id) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if id.trim().is_empty() {
            continue;
        }
        if path.join(format!("{id}.json")).is_file() {
            ids.push(id.to_string());
        }
    }
    ids.sort_by(|a, b| version_cmp(a, b));
    ids
}

/// Installed versions with `current` appended when it is not present, so the UI can always
/// show and keep the configured version id even if its files are missing.
pub fn with_current(installed: Vec<String>, current: &str) -> Vec<String> {
    let current = current.trim();
    let mut out = installed;
    if !current.is_empty() && !out.iter().any(|v| v == current) {
        out.push(current.to_string());
        out.sort_by(|a, b| version_cmp(a, b));
    }
    out
}

/// Step through a version list from `current` by `delta` (+1/-1), wrapping around.
pub fn step_version(versions: &[String], current: &str, delta: i32) -> Option<String> {
    if versions.is_empty() {
        return None;
    }
    let len = versions.len() as i32;
    let pos = versions.iter().position(|v| v == current).unwrap_or(0) as i32;
    let next = ((pos + delta) % len + len) % len;
    versions.get(next as usize).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-versions-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn scans_version_dirs_with_matching_json_only() {
        let tmp = TempDir::new("scan");
        let versions = versions_dir(&tmp.0);
        fs::create_dir_all(versions.join("1.8.9")).unwrap();
        fs::write(versions.join("1.8.9").join("1.8.9.json"), b"{}").unwrap();
        fs::create_dir_all(versions.join("1.12.2")).unwrap();
        fs::write(versions.join("1.12.2").join("1.12.2.json"), b"{}").unwrap();
        fs::create_dir_all(versions.join("20.1")).unwrap();
        fs::write(versions.join("20.1").join("20.1.json"), b"{}").unwrap();
        // Missing json, wrong json name, and a loose file are all ignored.
        fs::create_dir_all(versions.join("empty-dir")).unwrap();
        fs::create_dir_all(versions.join("mismatch")).unwrap();
        fs::write(versions.join("mismatch").join("other.json"), b"{}").unwrap();
        fs::write(versions.join("loose.json"), b"{}").unwrap();

        assert_eq!(installed_versions(&tmp.0), vec!["1.8.9", "1.12.2", "20.1"]);
        assert!(installed_versions(&tmp.0.join("absent")).is_empty());
    }

    #[test]
    fn with_current_appends_and_sorts_and_step_wraps() {
        let installed = vec!["1.8.9".to_string(), "1.12.2".to_string()];
        assert_eq!(with_current(installed.clone(), "1.8.9"), installed);
        assert_eq!(
            with_current(installed.clone(), "1.20.1"),
            vec!["1.8.9", "1.12.2", "1.20.1"]
        );
        assert_eq!(with_current(installed.clone(), "  "), installed);
        assert_eq!(with_current(Vec::new(), "1.8.9"), vec!["1.8.9"]);

        let list = vec!["1.8.9".to_string(), "1.12.2".to_string(), "1.20.1".to_string()];
        assert_eq!(step_version(&list, "1.8.9", 1).as_deref(), Some("1.12.2"));
        assert_eq!(step_version(&list, "1.8.9", -1).as_deref(), Some("1.20.1"));
        assert_eq!(step_version(&list, "1.20.1", 1).as_deref(), Some("1.8.9"));
        assert_eq!(step_version(&list, "unknown", 1).as_deref(), Some("1.12.2"));
        assert_eq!(step_version(&[], "1.8.9", 1), None);
    }

    #[test]
    fn natural_version_order_handles_numeric_segments() {
        let mut v = vec!["1.12.2", "1.8.9", "1.20.1", "1.8.9-forge", "1.8.10"];
        v.sort_by(|a, b| version_cmp(a, b));
        assert_eq!(v, vec!["1.8.9", "1.8.9-forge", "1.8.10", "1.12.2", "1.20.1"]);
    }
}
