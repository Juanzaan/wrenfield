//! Release layout for the ojbs launcher install tree.
//!
//! The installer owns one directory, `%APPDATA%\ojbs` by default (or `--dir`):
//!
//! ```text
//! ojbs\
//!   installation.json            version marker written by the installer
//!   bin\
//!     ojbs-launch.exe
//!     ojbs-launch-gui.exe
//!     ojbs_agent.dll
//!     ojbs-hud.exe
//!     ojbs-accounts.exe
//!   lib\helper\                  embedded Java 8 helper classes (package tree kept)
//!   assets\                      launcher-owned assets only; game assets stay in .minecraft
//!     lunar-ui\                  Lunar-derived UI fonts and hero art (optional payload)
//!   config\launcher.json         launcher configuration
//!   logs\
//! ```
//!
//! Everything here is a description plus small file helpers: planning is a pure function of
//! the directory, the list of files already present and the stored [`InstallationMarker`], so
//! the tests exercise it against a temp dir without touching the real install.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Version marker at the install root.
pub const MARKER_FILE: &str = "installation.json";
/// Launcher configuration inside the install tree.
pub const CONFIG_FILE: &str = "config/launcher.json";
/// Placeholder README in the assets folder.
pub const ASSETS_README: &str = "assets/README.txt";

/// Binaries shipped in `bin/`.
pub const BIN_FILES: &[&str] = &[
    "ojbs-launch.exe",
    "ojbs-launch-gui.exe",
    "ojbs_agent.dll",
    "ojbs-hud.exe",
    "ojbs-accounts.exe",
];

/// Helper classes shipped in `lib/helper/` (source: `java/ojbs-helper/out/`).
pub const HELPER_CLASSES: &[&str] = &[
    "OjbsHelper.class",
    "OjbsScreen.class",
    "OjbsWorld.class",
    "ojbs/ingame/Boot.class",
    "ojbs/ingame/Boot$ByteLoader.class",
];

/// Root of the Lunar-derived UI assets inside the install tree (source: `assets/lunar-ui/`).
pub const LUNAR_UI_ROOT: &str = "assets/lunar-ui";

/// Lunar-derived UI files shipped under [`LUNAR_UI_ROOT`], mirroring the crate asset tree.
///
/// The fonts are registered at runtime by the GUI and the BMP is its Home hero art; the
/// payload carries them next to the launcher so the release install resolves them from
/// `assets/lunar-ui/` without the crate source tree.
pub const LUNAR_UI_FILES: &[&str] = &[
    "ui/assets/DMSans-Regular.ttf",
    "ui/assets/DMSans-Medium.ttf",
    "ui/assets/DMSans-SemiBold.ttf",
    "ui/assets/DMSans-Bold.ttf",
    "resources/app.asar/dist/assets/home-container.bmp",
];

/// Directories created by the installer.
pub const LAYOUT_DIRS: &[&str] = &["bin", "lib", "lib/helper", "assets", "config", "logs"];

/// Default `config/launcher.json` written on first install (never overwritten afterwards).
pub const DEFAULT_CONFIG_JSON: &str = r#"{
  "version": 1,
  "profileName": "Default",
  "versionId": "1.8.9",
  "memoryMb": 2048
}
"#;

/// Placeholder README for `assets/`: our own text, no third-party asset content.
pub const ASSETS_README_TEXT: &str = "\
ojbs assets

This folder holds launcher-owned assets only. Game assets (textures, sounds,
language files) are read at launch from the user's own .minecraft installation
or an --assets-dir override and are never redistributed with the launcher.

Everything in this tree is original to ojbs: no third-party asset files or text.
";

/// Launcher version, straight from the crate manifest.
pub fn product_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// User-Agent for release-related HTTP (update manifests, download mirrors).
pub fn user_agent() -> String {
    format!("ojbs-launch/{} (Rust; Minecraft 1.8.9)", product_version())
}

/// `%APPDATA%\ojbs`, or `<temp>\ojbs` when APPDATA is not set.
pub fn default_root() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(appdata) if !appdata.trim().is_empty() => PathBuf::from(appdata).join("ojbs"),
        _ => std::env::temp_dir().join("ojbs"),
    }
}

/// Resolved directories inside the install root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherPaths {
    pub root: PathBuf,
    pub bin: PathBuf,
    pub lib: PathBuf,
    pub assets: PathBuf,
    pub config: PathBuf,
    pub logs: PathBuf,
}

impl LauncherPaths {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            bin: root.join("bin"),
            lib: root.join("lib"),
            assets: root.join("assets"),
            config: root.join("config"),
            logs: root.join("logs"),
            root,
        }
    }

    pub fn discover() -> Self {
        Self::at(default_root())
    }

    pub fn config_file(&self) -> PathBuf {
        self.config.join("launcher.json")
    }

    pub fn layout(&self) -> InstallLayout {
        InstallLayout::new(&self.root)
    }
}

impl Default for LauncherPaths {
    fn default() -> Self {
        Self::discover()
    }
}

/// One file the installer copies from a payload root into the install tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutFile {
    /// Path relative to the payload root (release bundle or build output).
    pub source: PathBuf,
    /// Path relative to the install root.
    pub dest: PathBuf,
}

/// The install tree rooted at one directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallLayout {
    root: PathBuf,
}

impl InstallLayout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn marker_path(&self) -> PathBuf {
        self.root.join(MARKER_FILE)
    }

    pub fn dirs(&self) -> Vec<PathBuf> {
        LAYOUT_DIRS.iter().map(|dir| self.root.join(dir)).collect()
    }

    /// Files copied from a payload root, with the package tree preserved for helper classes.
    pub fn payload_files(&self) -> Vec<LayoutFile> {
        let mut files = Vec::new();
        for name in BIN_FILES {
            files.push(LayoutFile {
                source: Path::new("bin").join(name),
                dest: Path::new("bin").join(name),
            });
        }
        for class in HELPER_CLASSES {
            files.push(LayoutFile {
                source: Path::new("java").join("ojbs-helper").join("out").join(class),
                dest: Path::new("lib").join("helper").join(class),
            });
        }
        // Lunar UI assets keep their tree on both sides: the GUI resolves them under
        // `assets/lunar-ui/` relative to the executable.
        for asset in LUNAR_UI_FILES {
            files.push(LayoutFile {
                source: Path::new(LUNAR_UI_ROOT).join(asset),
                dest: Path::new(LUNAR_UI_ROOT).join(asset),
            });
        }
        files
    }

    /// Files generated by the installer itself (path, contents).
    pub fn generated_files(&self) -> Vec<(PathBuf, &'static str)> {
        vec![
            (PathBuf::from(ASSETS_README), ASSETS_README_TEXT),
            (PathBuf::from(CONFIG_FILE), DEFAULT_CONFIG_JSON),
        ]
    }

    /// Every file the layout owns, relative to the install root (marker excluded).
    pub fn files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self
            .payload_files()
            .into_iter()
            .map(|file| file.dest)
            .collect();
        files.extend(self.generated_files().into_iter().map(|(path, _)| path));
        files
    }

    /// Layout signature stored in the marker: sorted, slash-separated file names.
    pub fn manifest(&self) -> Vec<String> {
        let mut names: Vec<String> = self.files().iter().map(|path| slash(path)).collect();
        names.sort();
        names
    }
}

/// One step of an install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallAction {
    /// Create (or keep) a directory. Absolute path.
    CreateDir(PathBuf),
    /// Copy a payload file into the install tree.
    CopyFile { source: PathBuf, dest: PathBuf },
    /// Write a generated file (placeholder README, default config).
    WriteFile { path: PathBuf, contents: &'static str },
    /// Write the version marker last.
    WriteMarker {
        path: PathBuf,
        marker: InstallationMarker,
    },
}

/// Version marker stored at the install root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallationMarker {
    pub version: String,
    pub installed_at_ms: u64,
    #[serde(default)]
    pub layout: Vec<String>,
}

impl InstallationMarker {
    pub fn new(version: impl Into<String>, installed_at_ms: u64, layout: Vec<String>) -> Self {
        Self {
            version: version.into(),
            installed_at_ms,
            layout,
        }
    }

    /// Marker for "this install" with the current wall clock.
    pub fn now(version: impl Into<String>, layout: Vec<String>) -> Self {
        let installed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0);
        Self::new(version, installed_at_ms, layout)
    }

    /// Marker for an unknown/legacy install; compares as version 0.0.0.
    pub fn empty() -> Self {
        Self::new("0.0.0", 0, Vec::new())
    }

    pub fn is_current(&self, version: &str) -> bool {
        self.version == version
    }

    /// Load the marker; a missing file is `Ok(None)`, a corrupt file is an error.
    pub fn load(path: &Path) -> io::Result<Option<Self>> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", path.display())))
    }

    /// Atomic save: temp sibling, then rename over the destination.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        atomic_write(path, &json)
    }
}

/// Plan an install.
///
/// `present` lists files already in the tree (relative to `dir`, or absolute below it).
/// Files are copied when missing, and everything is copied again when the stored marker's
/// version or layout differs from this build. The marker is always the last action.
pub fn plan_install(dir: &Path, present: &[&str]) -> Vec<InstallAction> {
    let layout = InstallLayout::new(dir);
    let present = present_set(dir, present);
    let version = product_version();
    let manifest = layout.manifest();

    // A corrupt marker is treated as stale: re-copy rather than trust it.
    let recopy = match InstallationMarker::load(&layout.marker_path()) {
        Ok(Some(marker)) => marker.version != version || marker.layout != manifest,
        Ok(None) => false,
        Err(_) => true,
    };

    let mut actions = Vec::new();
    for dir in layout.dirs() {
        actions.push(InstallAction::CreateDir(dir));
    }
    for file in layout.payload_files() {
        if recopy || !present.contains(&slash(&file.dest)) {
            actions.push(InstallAction::CopyFile {
                source: file.source,
                dest: dir.join(file.dest),
            });
        }
    }
    for (path, contents) in layout.generated_files() {
        let key = slash(&path);
        // The config is user data: create it once, never overwrite it on a version bump.
        let needed = if path == std::path::Path::new(CONFIG_FILE) {
            !present.contains(&key)
        } else {
            recopy || !present.contains(&key)
        };
        if needed {
            actions.push(InstallAction::WriteFile {
                path: dir.join(path),
                contents,
            });
        }
    }
    actions.push(InstallAction::WriteMarker {
        path: layout.marker_path(),
        marker: InstallationMarker::now(version, manifest),
    });
    actions
}

/// Files from the layout (and the marker) that are missing under `dir`, slash-separated.
pub fn verify_install(dir: &Path) -> Vec<String> {
    let layout = InstallLayout::new(dir);
    let mut missing = Vec::new();
    for file in layout.files() {
        if !dir.join(&file).is_file() {
            missing.push(slash(&file));
        }
    }
    if !layout.marker_path().is_file() {
        missing.push(MARKER_FILE.to_string());
    }
    missing.sort();
    missing
}

/// What [`apply_install`] actually did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstallReport {
    pub created_dirs: usize,
    pub copied: Vec<PathBuf>,
    pub written: Vec<PathBuf>,
    /// Payload files that were not found under the payload root.
    pub skipped: Vec<PathBuf>,
    pub marker_written: bool,
}

impl InstallReport {
    pub fn summary(&self) -> String {
        format!(
            "{} dirs, {} copied, {} written, {} skipped",
            self.created_dirs,
            self.copied.len(),
            self.written.len(),
            self.skipped.len()
        )
    }
}

/// Execute a plan. `payload_root` is searched for each copy source: first the relative path
/// as-is (release bundle), then just the file name (flat build output).
pub fn apply_install(actions: &[InstallAction], payload_root: Option<&Path>) -> io::Result<InstallReport> {
    let mut report = InstallReport::default();
    for action in actions {
        match action {
            InstallAction::CreateDir(dir) => {
                fs::create_dir_all(dir)?;
                report.created_dirs += 1;
            }
            InstallAction::CopyFile { source, dest } => {
                let found = payload_root.and_then(|root| locate_payload(root, source));
                match found {
                    Some(path) => {
                        let bytes = fs::read(&path)?;
                        atomic_write(dest, &bytes)?;
                        report.copied.push(dest.clone());
                    }
                    None => report.skipped.push(dest.clone()),
                }
            }
            InstallAction::WriteFile { path, contents } => {
                atomic_write(path, contents.as_bytes())?;
                report.written.push(path.clone());
            }
            InstallAction::WriteMarker { path, marker } => {
                marker.save(path)?;
                report.marker_written = true;
            }
        }
    }
    Ok(report)
}

fn locate_payload(root: &Path, source: &Path) -> Option<PathBuf> {
    let direct = root.join(source);
    if direct.is_file() {
        return Some(direct);
    }
    let flat = root.join(source.file_name()?);
    if flat.is_file() {
        return Some(flat);
    }
    None
}

/// Slash-separated, install-root-relative form of `path`.
fn slash(path: &Path) -> String {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().replace('\\', "/")),
            Component::ParentDir => Some("..".to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn present_set(dir: &Path, present: &[&str]) -> BTreeSet<String> {
    present
        .iter()
        .map(|raw| {
            let path = Path::new(raw);
            let relative = path.strip_prefix(dir).unwrap_or(path);
            slash(relative)
        })
        .collect()
}

/// Atomic write: unique temp sibling in the same directory, then replace the destination.
///
/// The temp name carries the pid and a counter so two writers to the same path never share
/// one (a fixed `<name>.tmp` let each rename the other's half-written file). Replacement on
/// Windows is `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`: the destination is never removed
/// first, so a failed replace leaves the old file intact.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = temp_sibling(path)?;
    let result = (|| {
        fs::write(&tmp, bytes)?;
        replace_file(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Counter half of the temp name; process-wide so concurrent writers in one process differ.
static NEXT_TEMP_ID: AtomicU32 = AtomicU32::new(0);

/// `<name>.<pid>.<id>.tmp` next to `path`.
fn temp_sibling(path: &Path) -> io::Result<PathBuf> {
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let mut tmp_name = file_name.to_os_string();
    tmp_name.push(format!(".{}.{id}.tmp", std::process::id()));
    Ok(path.with_file_name(tmp_name))
}

#[cfg(windows)]
fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    /// A concurrent writer replacing the same destination holds it for a moment; the
    /// collision surfaces as ERROR_ACCESS_DENIED or ERROR_SHARING_VIOLATION.
    const ATTEMPTS: u32 = 20;
    const RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(5);

    let mut last = None;
    for attempt in 0..ATTEMPTS {
        match move_file_ex(from, to) {
            Ok(()) => return Ok(()),
            Err(e)
                if matches!(e.raw_os_error(), Some(5) | Some(32)) && attempt + 1 < ATTEMPTS =>
            {
                last = Some(e);
                std::thread::sleep(RETRY_DELAY);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("replace failed")))
}

#[cfg(windows)]
fn move_file_ex(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

    fn wide_z(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }
    let from_w = wide_z(from);
    let to_w = wide_z(to);
    let ok = unsafe {
        MoveFileExW(
            from_w.as_ptr(),
            to_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_ID: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-packaging-{}-{}-{}",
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

    fn present_from_layout(dir: &Path) -> Vec<String> {
        InstallLayout::new(dir)
            .files()
            .into_iter()
            .map(|path| slash(&path))
            .collect()
    }

    /// Every file a full plan copies: binaries, helper classes and Lunar UI assets.
    fn payload_count() -> usize {
        BIN_FILES.len() + HELPER_CLASSES.len() + LUNAR_UI_FILES.len()
    }

    #[test]
    fn layout_names_every_release_file() {
        let layout = InstallLayout::new(Path::new("C:/ojbs"));
        let files: Vec<String> = layout.files().iter().map(|p| slash(p)).collect();
        for name in BIN_FILES {
            assert!(files.contains(&format!("bin/{name}")), "missing bin/{name}");
        }
        assert!(files.contains(&"lib/helper/OjbsHelper.class".to_string()));
        assert!(files.contains(&"lib/helper/ojbs/ingame/Boot$ByteLoader.class".to_string()));
        for asset in LUNAR_UI_FILES {
            assert!(files.contains(&format!("{LUNAR_UI_ROOT}/{asset}")), "missing {asset}");
        }
        assert!(files.contains(&ASSETS_README.to_string()));
        assert!(files.contains(&CONFIG_FILE.to_string()));
        assert_eq!(layout.dirs().len(), LAYOUT_DIRS.len());
        assert_eq!(layout.marker_path(), Path::new("C:/ojbs").join(MARKER_FILE));
    }

    #[test]
    fn concurrent_writers_to_one_path_never_lose_the_destination() {
        let tmp = TempDir::new("atomic-race");
        let path = tmp.path().join("shared.bin");
        let payload = vec![b'a'; 256 * 1024];
        let other = vec![b'b'; 256 * 1024];
        for round in 0..25 {
            let (p1, p2) = (path.clone(), path.clone());
            let (a, b) = (payload.clone(), other.clone());
            let h1 = std::thread::spawn(move || atomic_write(&p1, &a));
            let h2 = std::thread::spawn(move || atomic_write(&p2, &b));
            h1.join().unwrap().unwrap_or_else(|e| panic!("writer 1, round {round}: {e}"));
            h2.join().unwrap().unwrap_or_else(|e| panic!("writer 2, round {round}: {e}"));
            let got = fs::read(&path).unwrap();
            assert!(got == payload || got == other, "round {round}: torn destination");
            let leftovers: Vec<String> = fs::read_dir(tmp.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name != "shared.bin")
                .collect();
            assert!(leftovers.is_empty(), "round {round}: temp leftovers {leftovers:?}");
        }
    }

    #[test]
    fn product_version_and_user_agent_come_from_the_manifest() {
        assert_eq!(product_version(), env!("CARGO_PKG_VERSION"));
        let agent = user_agent();
        assert!(agent.starts_with("ojbs-launch/"));
        assert!(agent.contains(env!("CARGO_PKG_VERSION")));
        assert!(agent.contains("Minecraft 1.8.9"));
    }

    #[test]
    fn plans_dirs_copies_generated_files_and_marker_on_empty_dir() {
        let tmp = TempDir::new("plan-empty");
        let actions = plan_install(tmp.path(), &[]);

        let dirs = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::CreateDir(_)))
            .count();
        assert_eq!(dirs, LAYOUT_DIRS.len());
        let copies = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::CopyFile { .. }))
            .count();
        assert_eq!(copies, payload_count());
        let writes = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::WriteFile { .. }))
            .count();
        assert_eq!(writes, 2);
        match actions.last() {
            Some(InstallAction::WriteMarker { marker, .. }) => {
                assert_eq!(marker.version, product_version());
                assert!(marker.installed_at_ms > 0);
            }
            other => panic!("marker must be the last action, got {other:?}"),
        }
    }

    #[test]
    fn complete_current_install_only_rewrites_the_marker() {
        let tmp = TempDir::new("plan-current");
        let layout = InstallLayout::new(tmp.path());
        for file in layout.files() {
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"x").unwrap();
        }
        InstallationMarker::now(product_version(), layout.manifest())
            .save(&layout.marker_path())
            .unwrap();

        let present = present_from_layout(tmp.path());
        let refs: Vec<&str> = present.iter().map(String::as_str).collect();
        let actions = plan_install(tmp.path(), &refs);

        assert!(!actions.iter().any(|a| matches!(a, InstallAction::CopyFile { .. })));
        assert!(!actions.iter().any(|a| matches!(a, InstallAction::WriteFile { .. })));
        assert!(matches!(actions.last(), Some(InstallAction::WriteMarker { .. })));
    }

    #[test]
    fn stale_marker_recopies_everything_but_keeps_user_config() {
        let tmp = TempDir::new("plan-stale");
        let layout = InstallLayout::new(tmp.path());
        for file in layout.files() {
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"x").unwrap();
        }
        InstallationMarker::new("0.0.1", 1, Vec::new())
            .save(&layout.marker_path())
            .unwrap();

        let present = present_from_layout(tmp.path());
        let refs: Vec<&str> = present.iter().map(String::as_str).collect();
        let actions = plan_install(tmp.path(), &refs);

        let copies = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::CopyFile { .. }))
            .count();
        assert_eq!(copies, payload_count());
        assert!(actions.iter().any(|a| matches!(
            a,
            InstallAction::CopyFile { dest, .. }
                if dest.ends_with(Path::new(LUNAR_UI_ROOT).join(LUNAR_UI_FILES[0]))
        )));
        let writes: Vec<&'static str> = actions
            .iter()
            .filter_map(|a| match a {
                InstallAction::WriteFile { contents, .. } => Some(*contents),
                _ => None,
            })
            .collect();
        assert_eq!(writes, vec![ASSETS_README_TEXT], "config must not be overwritten");

        // Applying the stale plan leaves the user's config exactly as it was.
        let payload = TempDir::new("plan-stale-payload");
        let report = apply_install(&actions, Some(payload.path())).unwrap();
        assert!(report.marker_written);
        assert_eq!(fs::read(tmp.path().join(CONFIG_FILE)).unwrap(), b"x");
    }

    #[test]
    fn layout_change_alone_recopies_payload_but_keeps_user_config() {
        let tmp = TempDir::new("plan-layout-stale");
        let layout = InstallLayout::new(tmp.path());
        for file in layout.files() {
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"x").unwrap();
        }
        // Current version, but a marker written before the Lunar UI assets joined the layout.
        let old_layout: Vec<String> = layout
            .manifest()
            .into_iter()
            .filter(|name| !name.starts_with(LUNAR_UI_ROOT))
            .collect();
        InstallationMarker::now(product_version(), old_layout)
            .save(&layout.marker_path())
            .unwrap();

        let present = present_from_layout(tmp.path());
        let refs: Vec<&str> = present.iter().map(String::as_str).collect();
        let actions = plan_install(tmp.path(), &refs);

        let copies = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::CopyFile { .. }))
            .count();
        assert_eq!(copies, payload_count());
        let writes: Vec<PathBuf> = actions
            .iter()
            .filter_map(|a| match a {
                InstallAction::WriteFile { path, .. } => Some(path.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(writes, vec![tmp.path().join(ASSETS_README)]);
    }

    #[test]
    fn corrupt_marker_counts_as_stale() {
        let tmp = TempDir::new("plan-corrupt");
        let layout = InstallLayout::new(tmp.path());
        fs::write(layout.marker_path(), b"{ not json").unwrap();
        let actions = plan_install(tmp.path(), &[]);
        assert!(actions.iter().any(|a| matches!(a, InstallAction::WriteMarker { .. })));
        let copies = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::CopyFile { .. }))
            .count();
        assert_eq!(copies, payload_count());
    }

    #[test]
    fn present_paths_accept_windows_separators_and_absolute_paths() {
        let tmp = TempDir::new("plan-present");
        let name = "bin/ojbs-launch.exe";
        let absolute = tmp.path().join("bin").join("ojbs-launch.exe");
        let absolute_s = absolute.to_string_lossy().into_owned();
        let backslash = name.replace('/', "\\");
        let actions = plan_install(tmp.path(), &[&absolute_s, &backslash]);
        let copies = actions
            .iter()
            .filter(|a| matches!(a, InstallAction::CopyFile { .. }))
            .count();
        assert_eq!(copies, payload_count() - 1);
    }

    #[test]
    fn marker_round_trips_and_reports_missing_and_corrupt() {
        let tmp = TempDir::new("marker");
        let path = tmp.path().join(MARKER_FILE);
        assert_eq!(InstallationMarker::load(&path).unwrap(), None);

        let marker = InstallationMarker::new("1.2.3", 42, vec!["bin/a.exe".to_string()]);
        marker.save(&path).unwrap();
        assert_eq!(InstallationMarker::load(&path).unwrap(), Some(marker.clone()));
        assert!(marker.is_current("1.2.3"));
        assert!(!marker.is_current("1.2.4"));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\": \"1.2.3\""));

        fs::write(&path, b"not json").unwrap();
        assert!(InstallationMarker::load(&path).is_err());
    }

    #[test]
    fn verify_lists_missing_files_until_the_tree_is_complete() {
        let tmp = TempDir::new("verify");
        let layout = InstallLayout::new(tmp.path());
        let missing = verify_install(tmp.path());
        assert_eq!(missing.len(), layout.files().len() + 1);
        assert!(missing.contains(&MARKER_FILE.to_string()));
        assert!(missing.contains(&"bin/ojbs-launch.exe".to_string()));

        for file in layout.files() {
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"x").unwrap();
        }
        InstallationMarker::now(product_version(), layout.manifest())
            .save(&layout.marker_path())
            .unwrap();
        assert!(verify_install(tmp.path()).is_empty());
    }

    #[test]
    fn applies_a_plan_from_a_payload_root_and_skips_missing_payload() {
        let tmp = TempDir::new("apply-install");
        let payload = TempDir::new("apply-payload");
        fs::create_dir_all(payload.path().join("bin")).unwrap();
        fs::write(payload.path().join("bin").join("ojbs-launch.exe"), b"exe").unwrap();
        fs::write(payload.path().join("ojbs_agent.dll"), b"dll").unwrap();

        let actions = plan_install(tmp.path(), &[]);
        let report = apply_install(&actions, Some(payload.path())).unwrap();

        assert!(report.marker_written);
        assert_eq!(report.created_dirs, LAYOUT_DIRS.len());
        assert_eq!(report.copied.len(), 2);
        assert_eq!(
            report.skipped.len(),
            payload_count() - 2
        );
        assert_eq!(report.written.len(), 2);
        assert_eq!(fs::read(tmp.path().join("bin/ojbs-launch.exe")).unwrap(), b"exe");
        assert_eq!(fs::read(tmp.path().join("bin/ojbs_agent.dll")).unwrap(), b"dll");
        assert!(tmp.path().join(CONFIG_FILE).is_file());
        assert!(tmp.path().join(ASSETS_README).is_file());
        assert!(tmp.path().join(MARKER_FILE).is_file());
        assert!(InstallationMarker::load(&tmp.path().join(MARKER_FILE))
            .unwrap()
            .is_some());
    }

    #[test]
    fn copies_lunar_ui_assets_with_relative_paths_and_marks_them() {
        let tmp = TempDir::new("lunar-copy");
        let payload = TempDir::new("lunar-payload");
        for asset in LUNAR_UI_FILES {
            let source = payload.path().join(LUNAR_UI_ROOT).join(asset);
            fs::create_dir_all(source.parent().unwrap()).unwrap();
            fs::write(&source, asset.as_bytes()).unwrap();
        }

        let actions = plan_install(tmp.path(), &[]);
        let report = apply_install(&actions, Some(payload.path())).unwrap();

        for asset in LUNAR_UI_FILES {
            let relative = Path::new(LUNAR_UI_ROOT).join(asset);
            let dest = tmp.path().join(&relative);
            assert!(report.copied.contains(&dest), "not copied: {}", relative.display());
            assert_eq!(fs::read(&dest).unwrap(), asset.as_bytes());
        }
        assert!(!report
            .skipped
            .iter()
            .any(|path| path.starts_with(tmp.path().join(LUNAR_UI_ROOT))));

        let marker = InstallationMarker::load(&InstallLayout::new(tmp.path()).marker_path())
            .unwrap()
            .unwrap();
        for asset in LUNAR_UI_FILES {
            assert!(marker.layout.contains(&format!("{LUNAR_UI_ROOT}/{asset}")));
        }
    }

    #[test]
    fn missing_lunar_ui_source_is_skipped_not_fatal() {
        let tmp = TempDir::new("lunar-missing");
        let payload = TempDir::new("lunar-missing-payload");

        let actions = plan_install(tmp.path(), &[]);
        let report = apply_install(&actions, Some(payload.path())).unwrap();

        assert!(report.marker_written);
        for asset in LUNAR_UI_FILES {
            let relative = Path::new(LUNAR_UI_ROOT).join(asset);
            let dest = tmp.path().join(&relative);
            assert!(report.skipped.contains(&dest), "not skipped: {}", relative.display());
            assert!(!dest.exists());
        }
        // The rest of the install still lands; the missing optional assets never fail it.
        assert!(tmp.path().join(CONFIG_FILE).is_file());
        assert!(tmp.path().join(MARKER_FILE).is_file());
    }

    #[test]
    fn verify_reports_a_deleted_lunar_ui_asset() {
        let tmp = TempDir::new("lunar-verify");
        let layout = InstallLayout::new(tmp.path());
        for file in layout.files() {
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"x").unwrap();
        }
        InstallationMarker::now(product_version(), layout.manifest())
            .save(&layout.marker_path())
            .unwrap();
        assert!(verify_install(tmp.path()).is_empty());

        let victim = Path::new(LUNAR_UI_ROOT).join(LUNAR_UI_FILES[0]);
        fs::remove_file(tmp.path().join(&victim)).unwrap();
        assert_eq!(verify_install(tmp.path()), vec![slash(&victim)]);
    }

    #[test]
    fn launcher_paths_mirror_the_layout() {
        let paths = LauncherPaths::at("C:/data/ojbs");
        assert_eq!(paths.bin, Path::new("C:/data/ojbs/bin"));
        assert_eq!(paths.lib, Path::new("C:/data/ojbs/lib"));
        assert_eq!(paths.assets, Path::new("C:/data/ojbs/assets"));
        assert_eq!(paths.logs, Path::new("C:/data/ojbs/logs"));
        assert_eq!(paths.config_file(), Path::new("C:/data/ojbs/config/launcher.json"));
        assert_eq!(paths.layout().root(), Path::new("C:/data/ojbs"));
    }
}
