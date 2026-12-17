//! Download and install a Mojang Java runtime (default `jre-legacy`, Java 8) into
//! `<mc_root>/runtime/<component>` so the launcher works on machines without Java.
//!
//! Index: <https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json>
//! Each platform maps component names to manifest entries; the manifest lists every
//! file (directories, raw downloads with URL + SHA-1 + size, executable bit).

use std::collections::HashMap;
use std::path::{Component as PathComponent, Path, PathBuf};

use serde::Deserialize;

use crate::{download, Error, Result};

const RUNTIME_INDEX_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const DEFAULT_COMPONENT: &str = "jre-legacy";

#[derive(Debug, Deserialize)]
struct RuntimeIndex {
    #[serde(flatten)]
    platforms: HashMap<String, HashMap<String, Vec<RuntimeEntry>>>,
}

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: ManifestRef,
    #[serde(default)]
    version: Option<VersionInfo>,
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestRef {
    url: String,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct VersionInfo {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, ManifestFile>,
}

#[derive(Debug, Deserialize)]
struct ManifestFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    executable: bool,
    #[serde(default)]
    downloads: Option<ManifestDownloads>,
}

#[derive(Debug, Deserialize)]
struct ManifestDownloads {
    #[serde(default)]
    raw: Option<ManifestDownload>,
}

#[derive(Debug, Deserialize)]
struct ManifestDownload {
    url: String,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct RuntimeReport {
    pub component: String,
    pub version: String,
    pub platform: String,
    pub dir: PathBuf,
    pub java: PathBuf,
    pub files_checked: usize,
    pub files_downloaded: usize,
    pub directories: usize,
}

/// Platform key used by Mojang's runtime index for the current OS/arch.
pub fn platform_key() -> &'static str {
    if cfg!(target_os = "windows") {
        if cfg!(target_arch = "aarch64") {
            "windows-arm64"
        } else if cfg!(target_pointer_width = "64") {
            "windows-x64"
        } else {
            "windows-x86"
        }
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "mac-os-arm64"
        } else {
            "mac-os"
        }
    } else if cfg!(target_arch = "aarch64") {
        "linux-arm64"
    } else if cfg!(target_arch = "x86") {
        "linux-i386"
    } else {
        "linux"
    }
}

/// Resolve a manifest entry relative to `root`, refusing absolute paths, drive prefixes and
/// `..` components (defence against a malformed manifest writing outside the runtime dir).
pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf> {
    let mut out = root.to_path_buf();
    if relative.starts_with('/') || relative.starts_with('\\') {
        return Err(Error::Verify(format!(
            "runtime manifest path must be relative: {relative}"
        )));
    }
    for part in relative.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(Error::Verify(format!(
                "runtime manifest path escapes runtime dir: {relative}"
            )));
        }
        let candidate = Path::new(part);
        let mut comps = candidate.components();
        match (comps.next(), comps.next()) {
            (Some(PathComponent::Normal(_)), None) => out.push(part),
            _ => {
                return Err(Error::Verify(format!(
                    "invalid runtime manifest path: {relative}"
                )))
            }
        }
    }
    Ok(out)
}

fn java_exe_name() -> &'static str {
    if cfg!(windows) {
        "bin/java.exe"
    } else {
        "bin/java"
    }
}

/// Pick the preferred entry for `platform` + `component` from an index document.
fn select_entry(index: &RuntimeIndex, platform: &str, component: &str) -> Result<(ManifestRef, String)> {
    let components = index.platforms.get(platform).ok_or_else(|| {
        Error::Missing(format!(
            "runtime index has no platform '{platform}' (available: {})",
            index
                .platforms
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })?;
    let entries = components.get(component).ok_or_else(|| {
        Error::Missing(format!(
            "runtime index has no component '{component}' for {platform}"
        ))
    })?;
    let entry = entries.first().ok_or_else(|| {
        Error::Missing(format!(
            "runtime index lists no builds for {platform}/{component}"
        ))
    })?;
    let version = entry
        .version
        .as_ref()
        .map(|v| v.name.clone())
        .unwrap_or_default();
    Ok((entry.manifest.clone(), version))
}

/// Ensure the component runtime is installed under `<mc_root>/runtime/<component>` and return
/// the path to its `bin/java(.exe)`.
pub fn ensure_runtime(
    mc_root: &Path,
    component: &str,
    log: &mut dyn FnMut(&str),
) -> Result<RuntimeReport> {
    let platform = platform_key();
    let index_bytes = download::fetch_bytes(RUNTIME_INDEX_URL)?;
    let index: RuntimeIndex = serde_json::from_slice(&index_bytes)
        .map_err(|e| Error::Json { what: "runtime index", detail: e.to_string() })?;
    let (manifest_ref, version) = select_entry(&index, platform, component)?;
    log(&format!(
        "runtime: {component} {version} for {platform} -> {}",
        manifest_ref.url
    ));

    let manifest_bytes = download::fetch_bytes(&manifest_ref.url)?;
    if let Some(want) = manifest_ref.size {
        if manifest_bytes.len() as u64 != want {
            return Err(Error::Verify(format!(
                "{}: expected {want} bytes, got {}",
                manifest_ref.url,
                manifest_bytes.len()
            )));
        }
    }
    if let Some(want) = &manifest_ref.sha1 {
        let got = crate::sha1::hex(&manifest_bytes);
        if !got.eq_ignore_ascii_case(want) {
            return Err(Error::Verify(format!(
                "{}: sha1 mismatch (expected {want}, got {got})",
                manifest_ref.url
            )));
        }
    }
    let manifest: RuntimeManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| Error::Json { what: "runtime manifest", detail: e.to_string() })?;

    let dest = mc_root.join("runtime").join(component);
    std::fs::create_dir_all(&dest)?;

    let mut files_checked = 0usize;
    let mut files_downloaded = 0usize;
    let mut directories = 0usize;
    let total = manifest.files.len();
    let mut entries: Vec<(&String, &ManifestFile)> = manifest.files.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));

    for (index, (raw_name, entry)) in entries.iter().enumerate() {
        let path = safe_join(&dest, raw_name)?;
        match entry.kind.as_str() {
            "directory" => {
                std::fs::create_dir_all(&path)?;
                directories += 1;
            }
            "file" => {
                let download = entry
                    .downloads
                    .as_ref()
                    .and_then(|d| d.raw.as_ref())
                    .ok_or_else(|| {
                        Error::Missing(format!("runtime manifest file has no raw download: {raw_name}"))
                    })?;
                if download::ensure_file(
                    &path,
                    &download.url,
                    download.sha1.as_deref(),
                    download.size,
                    true,
                )? {
                    files_downloaded += 1;
                }
                #[cfg(unix)]
                if entry.executable {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
                }
                #[cfg(not(unix))]
                let _ = entry.executable;
                files_checked += 1;
            }
            other => {
                return Err(Error::Verify(format!(
                    "unknown runtime manifest entry type '{other}' for {raw_name}"
                )))
            }
        }
        if index + 1 == total || (index + 1) % 50 == 0 {
            log(&format!(
                "runtime: {}/{total} entries, {files_downloaded} files downloaded",
                index + 1
            ));
        }
    }

    let java = safe_join(&dest, java_exe_name())?;
    if !java.is_file() {
        return Err(Error::Missing(format!(
            "runtime {component} installed but {} is missing",
            java.display()
        )));
    }
    Ok(RuntimeReport {
        component: component.to_string(),
        version,
        platform: platform.to_string(),
        dir: dest,
        java,
        files_checked,
        files_downloaded,
        directories,
    })
}

/// Ensure Mojang's `jre-legacy` (Java 8) runtime is installed and return its report.
pub fn ensure_jre_legacy(mc_root: &Path, log: &mut dyn FnMut(&str)) -> Result<RuntimeReport> {
    ensure_runtime(mc_root, DEFAULT_COMPONENT, log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_rejects_traversal_and_absolute() {
        let root = Path::new("C:/runtime/jre-legacy");
        assert_eq!(
            safe_join(root, "bin/java.exe").unwrap(),
            root.join("bin").join("java.exe")
        );
        assert!(safe_join(root, "../evil.dll").is_err());
        assert!(safe_join(root, "bin/../../evil").is_err());
        assert!(safe_join(root, "/etc/passwd").is_err());
        assert!(safe_join(root, "C:/Windows/system32").is_err());
    }

    #[test]
    fn parses_index_and_selects_entry() {
        let json = r#"{
            "windows-x64": {
                "jre-legacy": [{
                    "availability": {"group": 0, "progress": 100},
                    "manifest": {"sha1": "abc", "size": 7, "url": "https://example.invalid/manifest.json"},
                    "version": {"name": "8u51-test", "released": "2025-01-01T00:00:00+00:00"}
                }]
            },
            "linux": {"jre-legacy": []}
        }"#;
        let index: RuntimeIndex = serde_json::from_str(json).unwrap();
        let (manifest, version) = select_entry(&index, "windows-x64", "jre-legacy").unwrap();
        assert_eq!(manifest.url, "https://example.invalid/manifest.json");
        assert_eq!(version, "8u51-test");
        assert!(select_entry(&index, "windows-x64", "java-runtime-gamma").is_err());
        assert!(select_entry(&index, "mac-os", "jre-legacy").is_err());
        assert!(select_entry(&index, "linux", "jre-legacy").is_err());
    }

    #[test]
    fn parses_manifest_entries() {
        let json = r#"{
            "files": {
                "bin": {"type": "directory"},
                "bin/java.exe": {
                    "downloads": {"raw": {"sha1": "aa", "size": 3, "url": "https://example.invalid/java.exe"}},
                    "executable": true,
                    "type": "file"
                }
            }
        }"#;
        let manifest: RuntimeManifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.files.len(), 2);
        assert_eq!(manifest.files["bin"].kind, "directory");
        let exe = &manifest.files["bin/java.exe"];
        assert!(exe.executable);
        assert_eq!(exe.downloads.as_ref().unwrap().raw.as_ref().unwrap().size, Some(3));
    }
}
