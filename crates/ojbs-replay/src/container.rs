//! Where the entries come from: a zip archive or an already-extracted folder.
//!
//! `convert <in.mcpr|dir> <out>` takes either, so both are behind one interface
//! and the reader never has to know which it got. Directory reads are guarded
//! against traversal: an entry name with `..`, a drive letter or a leading
//! separator never reaches `Path::join`.

use std::path::{Component, Path, PathBuf};

use crate::error::{ReplayError, Result};
use crate::limits::Limits;
use crate::zip::ZipArchive;

/// Which kind of source was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    Zip,
    Directory,
}

impl ContainerKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Directory => "directory",
        }
    }
}

/// A replay's entries, wherever they live.
#[derive(Debug, Clone)]
pub enum Container {
    Zip(ZipArchive),
    Dir { root: PathBuf, entries: Vec<String> },
}

impl Container {
    /// Open a `.mcpr` / `.rewind` archive, or a folder holding one unpacked.
    pub fn open(path: impl AsRef<Path>, limits: &Limits) -> Result<Self> {
        let path = path.as_ref();
        let meta = std::fs::metadata(path).map_err(|e| {
            ReplayError::Io(std::io::Error::new(
                e.kind(),
                format!("{}: {e}", path.display()),
            ))
        })?;
        if meta.is_dir() {
            let entries = list_dir(path, limits)?;
            Ok(Self::Dir {
                root: path.to_path_buf(),
                entries,
            })
        } else {
            Ok(Self::Zip(ZipArchive::open(path, limits)?))
        }
    }

    pub fn kind(&self) -> ContainerKind {
        match self {
            Self::Zip(_) => ContainerKind::Zip,
            Self::Dir { .. } => ContainerKind::Directory,
        }
    }

    /// Every entry name, sorted, `/`-separated.
    pub fn names(&self) -> Vec<String> {
        match self {
            Self::Zip(archive) => {
                let mut names = archive.names();
                names.sort();
                names
            }
            Self::Dir { entries, .. } => entries.clone(),
        }
    }

    pub fn len(&self) -> usize {
        self.names().len()
    }

    pub fn is_empty(&self) -> bool {
        self.names().is_empty()
    }

    pub fn has(&self, name: &str) -> bool {
        self.names().iter().any(|entry| entry == name)
    }

    /// Read one entry, or `None` when it is absent.
    pub fn read(&self, name: &str, limits: &Limits) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Zip(archive) => archive.read_opt(name, limits),
            Self::Dir { root, entries } => {
                if !entries.iter().any(|entry| entry == name) {
                    return Ok(None);
                }
                let path = safe_join(root, name)?;
                let meta = std::fs::metadata(&path)?;
                limits.check(
                    "entry",
                    usize::try_from(meta.len()).unwrap_or(usize::MAX),
                    limits.max_packet_stream_bytes.max(limits.max_metadata_bytes),
                )?;
                Ok(Some(std::fs::read(&path)?))
            }
        }
    }

    /// Read one entry, failing when it is absent.
    pub fn read_required(&self, name: &str, limits: &Limits) -> Result<Vec<u8>> {
        self.read(name, limits)?
            .ok_or_else(|| ReplayError::Zip(format!("no member named {name}")))
    }

    /// Read every entry under `prefix` (e.g. `packs/`), name included.
    pub fn read_prefixed(&self, prefix: &str, limits: &Limits) -> Result<Vec<(String, Vec<u8>)>> {
        let mut out = Vec::new();
        for name in self.names() {
            if !name.starts_with(prefix) || name.ends_with('/') {
                continue;
            }
            if let Some(bytes) = self.read(&name, limits)? {
                out.push((name, bytes));
            }
        }
        Ok(out)
    }
}

/// Join an entry name onto a root, refusing anything that could escape it.
fn safe_join(root: &Path, name: &str) -> Result<PathBuf> {
    let candidate = Path::new(name);
    for component in candidate.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => {}
            other => {
                return Err(ReplayError::Zip(format!(
                    "entry name {name:?} contains {other:?}; refusing to leave the replay folder"
                )))
            }
        }
    }
    Ok(root.join(candidate))
}

/// Walk a directory into sorted, `/`-separated relative names.
fn list_dir(root: &Path, limits: &Limits) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        let mut children: Vec<_> = std::fs::read_dir(&dir)?.collect::<std::io::Result<Vec<_>>>()?;
        children.sort_by_key(|entry| entry.file_name());
        for child in children {
            let name = child.file_name().to_string_lossy().into_owned();
            let relative = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let file_type = child.file_type()?;
            if file_type.is_dir() {
                stack.push((child.path(), relative));
            } else if file_type.is_file() {
                if out.len() >= limits.max_entries {
                    return Err(ReplayError::Bounds {
                        what: "directory entries",
                        len: out.len() + 1,
                        max: limits.max_entries,
                    });
                }
                out.push(relative);
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traversal_is_refused() {
        let root = Path::new("C:/replays");
        assert!(safe_join(root, "metadata.json").is_ok());
        assert!(safe_join(root, "snapshots/0/packets.dat").is_ok());
        assert!(safe_join(root, "../escape").is_err());
        assert!(safe_join(root, "a/../../b").is_err());
        assert!(safe_join(root, "/abs").is_err());
    }
}
