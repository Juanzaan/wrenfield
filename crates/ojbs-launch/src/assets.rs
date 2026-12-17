//! Asset index and object store maintenance.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

use crate::version::AssetIndexRef;
use crate::{download, Error, Result};

pub const RESOURCE_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    pub objects: BTreeMap<String, AssetObject>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Ensure `assets/indexes/<id>.json` exists and parse it.
pub fn ensure_index(assets_dir: &Path, index: &AssetIndexRef) -> Result<AssetIndex> {
    let path = index_path(assets_dir, &index.id);
    match &index.url {
        Some(url) => {
            download::ensure_file(&path, url, index.sha1.as_deref(), index.size, true)?;
        }
        None => {
            if !path.is_file() {
                return Err(Error::Missing(format!(
                    "asset index {} is not cached and the version manifest has no url",
                    path.display()
                )));
            }
        }
    }
    let text = std::fs::read_to_string(&path)?;
    parse_index(&text)
}

pub fn parse_index(text: &str) -> Result<AssetIndex> {
    serde_json::from_str(text).map_err(|e| Error::Json {
        what: "asset index",
        detail: e.to_string(),
    })
}

pub fn index_path(assets_dir: &Path, id: &str) -> std::path::PathBuf {
    assets_dir.join("indexes").join(format!("{id}.json"))
}

pub fn object_path(assets_dir: &Path, hash: &str) -> std::path::PathBuf {
    let prefix = hash.get(..2).unwrap_or(hash);
    assets_dir.join("objects").join(prefix).join(hash)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AssetReport {
    pub total: usize,
    pub downloaded: usize,
    pub bytes_downloaded: u64,
}

/// Ensure every object referenced by the index exists under `assets/objects`.
/// `progress` receives `(done, total, downloaded)` after each object.
pub fn ensure_objects(
    assets_dir: &Path,
    index: &AssetIndex,
    progress: &mut dyn FnMut(usize, usize, usize),
) -> Result<AssetReport> {
    let total = index.objects.len();
    let mut report = AssetReport {
        total,
        ..Default::default()
    };
    for (done, object) in index.objects.values().enumerate() {
        let path = object_path(assets_dir, &object.hash);
        let url = format!("{RESOURCE_URL}/{}/{}", &object.hash[..2.min(object.hash.len())], object.hash);
        if download::ensure_file(&path, &url, Some(&object.hash), Some(object.size), false)? {
            report.downloaded += 1;
            report.bytes_downloaded += object.size;
        }
        progress(done + 1, total, report.downloaded);
    }
    Ok(report)
}

/// Resolve where a named asset lives (for callers that need virtual/legacy layout).
pub fn object_for<'a>(index: &'a AssetIndex, name: &str) -> Option<&'a AssetObject> {
    index.objects.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_layout_and_parse() {
        let idx = parse_index(r#"{"objects":{"minecraft/sounds/a.ogg":{"hash":"abcdef0123456789","size":42}}}"#).unwrap();
        let obj = object_for(&idx, "minecraft/sounds/a.ogg").unwrap();
        assert_eq!(obj.size, 42);
        let root = Path::new("C:/assets");
        assert_eq!(
            object_path(root, &obj.hash),
            root.join("objects").join("ab").join("abcdef0123456789")
        );
        let idx_ref = AssetIndexRef {
            id: "1.8".into(),
            sha1: None,
            size: None,
            url: None,
            total_size: None,
        };
        assert_eq!(index_path(root, &idx_ref.id), root.join("indexes").join("1.8.json"));
    }
}
