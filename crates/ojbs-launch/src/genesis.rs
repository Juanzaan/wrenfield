//! Launch Lunar Client's own Genesis runtime (`com.moonsworth.lunar.genesis.Genesis`).
//!
//! The recipe is the one documented in `research/137-lunar-client-qt-re.md` §3.2,
//! reproduced from the official launcher's argv by `IKyp0159/lunar-offline` (MIT):
//!
//! * JVM prelude: heap, Lunar's G1 flag set, the module opens/exports, the
//!   WebOSR properties, `-Dichor.*`, `-XX:+DisableAttachMechanism`, then `-cp`.
//! * Classpath order: the per-version mapping jar first, the common jars in a
//!   fixed order, `lunar.jar` last.
//! * Entry: `com.moonsworth.lunar.genesis.Genesis` with `--ichorClassPath`,
//!   `--ichorExternalFiles`, the WebOSR directories and the game arguments.
//! * Working directory: `~/.lunarclient/offline/multiver`.
//!
//! Everything tagged `[INFERRED]` below is reasoned from the argument names and
//! the document; the jar order, property names and Genesis argument order are
//! `[LOCAL]` to the research note.
//!
//! The Lunar installation is never modified permanently: for offline auth the
//! `accounts.json` entry is swapped with a backup + pending marker and restored
//! byte-for-byte when the process exits (see [`AccountsSwap`]).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::launch::Account;
use crate::{Error, Result};

/// Main class of Lunar's boot pipeline.
pub const GENESIS_MAIN_CLASS: &str = "com.moonsworth.lunar.genesis.Genesis";

/// Sub-version Lunar launches 1.8.9 as (`--version 1.8`, asset index `1.8`).
pub const GENESIS_SUBVERSION: &str = "1.8";

/// Lunar's 1.8 profile folder under `~/.lunarclient/profiles`.
pub const GENESIS_PROFILE: &str = "1.8";

/// Default window size the official launcher's recipe passes.
pub const GENESIS_WIDTH: u32 = 1280;
/// Default window height.
pub const GENESIS_HEIGHT: u32 = 720;

/// Value the official launcher passes when it has no XUID.
pub const NOT_SPECIFIED: &str = "not specified";

/// Port appended when `--server` carries only a host.
pub const DEFAULT_SERVER_PORT: u16 = 25565;

/// The `lwjgl64.dll` that marks a real natives directory (Windows install).
pub const NATIVES_MARKER_DLL: &str = "lwjgl64.dll";

/// The Ultralight resource folder that must sit next to the natives.
pub const NATIVES_RESOURCES_DIR: &str = "resources";

/// `-Dlunar.webosr.url` value: the UI is loaded relative to the UI directory.
pub const WEBOSR_URL: &str = "file:index.html";

/// Lunar's G1 flag set (`lo-detect/src/lib.rs:70-81` in the research note).
pub const GENESIS_JAVA_FLAGS: &[&str] = &[
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+UseG1GC",
    "-XX:G1NewSizePercent=20",
    "-XX:G1ReservePercent=20",
    "-XX:MaxGCPauseMillis=50",
    "-XX:G1HeapRegionSize=32M",
    "-XX:+DisableExplicitGC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:+UseStringDeduplication",
    "-XX:+OptimizeStringConcat",
];

/// JRE majors in Lunar's preference order: 1.8.9 runs on `jre17`.
pub const JRE_PREFERENCE: &[u32] = &[17, 21, 25];

/// Java executable name inside a JRE `bin/`. Lunar starts the windowed binary.
#[cfg(windows)]
pub const JAVA_EXE: &str = "javaw.exe";
/// Java executable name inside a JRE `bin/` on non-Windows hosts.
#[cfg(not(windows))]
pub const JAVA_EXE: &str = "java";

/// Backup of `accounts.json` kept while the offline entry is swapped in.
pub const ACCOUNTS_BACKUP_SUFFIX: &str = ".ojbs-bak";
/// Marker that a swap is in flight; a leftover marker is restored on the next run.
pub const ACCOUNTS_SWAP_MARKER: &str = "accounts.json.swap.pending";
/// The access token of the offline entry (`--accessToken 0`).
pub const OFFLINE_ACCESS_TOKEN: &str = "0";
/// Expiry written into the offline entry.
pub const OFFLINE_EXPIRES_AT: &str = "1970-01-01T00:00:00Z";

// ---------------------------------------------------------------------------
// Install discovery
// ---------------------------------------------------------------------------

/// One jar slot of the multiver classpath.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiverJarSpec {
    /// Human label for error messages.
    pub label: &'static str,
    /// File-name prefix, or the exact file name when it ends in `.jar`.
    pub pattern: String,
    /// A missing required jar is an error; a missing optional one is skipped.
    pub required: bool,
}

impl MultiverJarSpec {
    /// True for a `.jar` file name this slot owns (source/javadoc jars excluded).
    pub fn matches(&self, file_name: &str) -> bool {
        if !file_name.ends_with(".jar")
            || file_name.contains("-sources")
            || file_name.contains("-javadoc")
            || file_name.contains("-natives-")
        {
            return false;
        }
        if self.pattern.ends_with(".jar") {
            file_name == self.pattern
        } else {
            file_name.starts_with(&self.pattern)
        }
    }
}

/// `1.8` -> `1_8`, the spelling Lunar's file names use.
pub fn version_underscore(subversion: &str) -> String {
    subversion.replace('.', "_")
}

/// `lunar-platform-mappings-v1_8`, the per-version mapping jar stem.
pub fn version_mapping_jar_stem(subversion: &str) -> String {
    format!("lunar-platform-mappings-v{}", version_underscore(subversion))
}

/// `OptiFine_v1_8.jar`, the jar handed to `--ichorExternalFiles`.
pub fn optifine_external_name(subversion: &str) -> String {
    format!("OptiFine_v{}.jar", version_underscore(subversion))
}

/// Classpath slots in launch order: version mapping jar first, `lunar.jar` last.
///
/// `modern-` and the multi-version mapping jar are optional because not every
/// install ships them; every other slot is required.
pub fn multiver_jar_order(subversion: &str) -> Vec<MultiverJarSpec> {
    let spec = |label, pattern: String, required| MultiverJarSpec {
        label,
        pattern,
        required,
    };
    vec![
        spec("version mappings", version_mapping_jar_stem(subversion), true),
        spec("optifine bridge", "optifine-".to_string(), true),
        spec("common", "common-".to_string(), true),
        spec("legacy", "legacy-".to_string(), true),
        spec("modern", "modern-".to_string(), false),
        spec("language", "lunar-lang".to_string(), true),
        spec("genesis", "genesis-".to_string(), true),
        spec(
            "multi-version mappings",
            "lunar-platform-mappings-v26_2".to_string(),
            false,
        ),
        spec("lunar", "lunar.jar".to_string(), true),
    ]
}

/// Ordered classpath and Ichor external files read from a multiver folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiverLayout {
    /// Absolute jar paths in launch order.
    pub classpath: Vec<PathBuf>,
    /// Bare file names for `--ichorExternalFiles` (OptiFine's delta payload).
    pub external_files: Vec<String>,
}

/// Pick the multiver jars in [`multiver_jar_order`] order. Within one slot the
/// lexicographically greatest matching name wins, so a version bump keeps working
/// and the choice is deterministic.
pub fn multiver_layout(multiver: &Path, subversion: &str) -> Result<MultiverLayout> {
    let mut names: Vec<String> = std::fs::read_dir(multiver)
        .map_err(|_| {
            Error::Missing(format!(
                "Lunar multiver directory not readable: {}",
                multiver.display()
            ))
        })?
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();

    let mut classpath = Vec::new();
    for spec in multiver_jar_order(subversion) {
        let selected = names.iter().filter(|name| spec.matches(name)).max();
        match selected {
            Some(name) => classpath.push(multiver.join(name)),
            None if spec.required => {
                return Err(Error::Missing(format!(
                    "Lunar {} jar is missing from {}",
                    spec.label,
                    multiver.display()
                )))
            }
            None => {}
        }
    }
    if classpath.is_empty() {
        return Err(Error::Missing(format!(
            "no Lunar jars in {}",
            multiver.display()
        )));
    }

    let optifine = optifine_external_name(subversion);
    let external_files = if multiver.join(&optifine).is_file() {
        vec![optifine]
    } else {
        Vec::new()
    };
    Ok(MultiverLayout {
        classpath,
        external_files,
    })
}

/// First natives directory with [`NATIVES_MARKER_DLL`] and [`NATIVES_RESOURCES_DIR`],
/// else the first with the DLL. Directories are sorted for determinism.
pub fn select_natives_dir(natives_root: &Path) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(natives_root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs.iter()
        .find(|dir| {
            dir.join(NATIVES_MARKER_DLL).is_file() && dir.join(NATIVES_RESOURCES_DIR).is_dir()
        })
        .or_else(|| {
            dirs.iter()
                .find(|dir| dir.join(NATIVES_MARKER_DLL).is_file())
        })
        .cloned()
}

/// Newest UI bundle among `(modified, name, path)` entries; ties break on the name.
pub fn pick_newest_ui(
    mut candidates: Vec<(SystemTime, String, PathBuf)>,
) -> Option<PathBuf> {
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    candidates.pop().map(|(_, _, path)| path)
}

/// Newest `<ui>/<sha1>` directory that has `index.html` and `static/index.js`.
/// The `ui/` parent itself never qualifies.
pub fn select_ui_dir(ui_root: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(ui_root).ok()?;
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir()
            || !path.join("index.html").is_file()
            || !path.join("static").join("index.js").is_file()
        {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH);
        candidates.push((modified, entry.file_name().to_string_lossy().into_owned(), path));
    }
    pick_newest_ui(candidates)
}

/// Everything discovered under one Lunar installation, read-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenesisInstall {
    pub lunar_dir: PathBuf,
    pub multiver_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub ui_dir: PathBuf,
    pub textures_dir: PathBuf,
    pub jit_dir: PathBuf,
    /// `~/.lunarclient/profiles/1.8` (the official launcher's profile dir).
    pub profile_dir: PathBuf,
    /// `~/.lunarclient/settings/game/accounts.json`.
    pub accounts_path: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub external_files: Vec<String>,
}

/// Discover the Lunar install for `subversion`. Missing directories are errors
/// naming what the official launcher would have written.
pub fn discover_for(lunar_dir: &Path, subversion: &str) -> Result<GenesisInstall> {
    let multiver_dir = lunar_dir.join("offline").join("multiver");
    if !multiver_dir.is_dir() {
        return Err(Error::Missing(format!(
            "Lunar install not found: {} (run the official Lunar launcher once)",
            multiver_dir.display()
        )));
    }
    let layout = multiver_layout(&multiver_dir, subversion)?;
    let natives_dir = select_natives_dir(&multiver_dir.join("natives")).ok_or_else(|| {
        Error::Missing(format!(
            "no Lunar natives directory ({} + {}/) under {}",
            NATIVES_MARKER_DLL,
            NATIVES_RESOURCES_DIR,
            multiver_dir.join("natives").display()
        ))
    })?;
    let ui_dir = select_ui_dir(&lunar_dir.join("ui")).ok_or_else(|| {
        Error::Missing(format!(
            "no Lunar UI bundle (index.html + static/index.js) under {}",
            lunar_dir.join("ui").display()
        ))
    })?;
    Ok(GenesisInstall {
        lunar_dir: lunar_dir.to_path_buf(),
        multiver_dir,
        natives_dir,
        ui_dir,
        textures_dir: lunar_dir.join("textures"),
        jit_dir: lunar_dir.join("jit"),
        profile_dir: lunar_dir.join("profiles").join(GENESIS_PROFILE),
        accounts_path: lunar_dir.join("settings").join("game").join("accounts.json"),
        classpath: layout.classpath,
        external_files: layout.external_files,
    })
}

/// [`discover_for`] for the 1.8 sub-version.
pub fn discover(lunar_dir: &Path) -> Result<GenesisInstall> {
    discover_for(lunar_dir, GENESIS_SUBVERSION)
}

// ---------------------------------------------------------------------------
// Java runtime
// ---------------------------------------------------------------------------

/// Parse the major version out of a JDK `release` file (`JAVA_VERSION="17.0.21"`).
pub fn parse_release_java_version(text: &str) -> Option<u32> {
    crate::jre::parse_release_major(text)
}

/// Rank JRE candidates: 17 first, then 21, 25, any other known major (highest
/// first), unknown majors last. Ties break on the path.
pub fn rank_jre_candidates(
    mut candidates: Vec<(Option<u32>, PathBuf)>,
) -> Option<PathBuf> {
    use std::cmp::Reverse;

    fn group(major: Option<u32>) -> (usize, Reverse<u32>) {
        match major {
            Some(m) if m == JRE_PREFERENCE[0] => (0, Reverse(m)),
            Some(m) if m == JRE_PREFERENCE[1] => (1, Reverse(m)),
            Some(m) if m == JRE_PREFERENCE[2] => (2, Reverse(m)),
            Some(m) => (3, Reverse(m)),
            None => (4, Reverse(0)),
        }
    }
    candidates.sort_by(|a, b| {
        group(a.0)
            .cmp(&group(b.0))
            .then_with(|| a.1.cmp(&b.1))
    });
    candidates.into_iter().next().map(|(_, path)| path)
}

/// Java executable for a JRE home (`<home>/bin/<JAVA_EXE>`).
pub fn java_in_home(home: &Path) -> PathBuf {
    home.join("bin").join(JAVA_EXE)
}

/// Resolve the Java runtime for Genesis. `--java` wins (a file is used as-is, a
/// directory is treated as a JRE home); otherwise Lunar's own JREs are ranked by
/// [`JRE_PREFERENCE`], then `JAVA_HOME`.
pub fn find_genesis_java(lunar_dir: &Path, explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        let java = if path.is_dir() {
            java_in_home(path)
        } else {
            path.to_path_buf()
        };
        if java.is_file() {
            return Ok(java);
        }
        return Err(Error::Missing(format!(
            "--java path does not exist: {}",
            java.display()
        )));
    }

    let mut candidates = Vec::new();
    if let Ok(entries) = std::fs::read_dir(lunar_dir.join("jre")) {
        for entry in entries.flatten() {
            let home = entry.path();
            let java = java_in_home(&home);
            if !java.is_file() {
                continue;
            }
            let major = std::fs::read_to_string(home.join("release"))
                .ok()
                .and_then(|text| parse_release_java_version(&text))
                .or_else(|| crate::jre::java_major(&java));
            candidates.push((major, java));
        }
    }
    if let Some(java) = rank_jre_candidates(candidates) {
        return Ok(java);
    }
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let java = java_in_home(Path::new(&home));
        if java.is_file() {
            return Ok(java);
        }
    }
    Err(Error::Missing(format!(
        "no Java runtime found for Genesis: pass --java, install Lunar's JRE under {}, or set JAVA_HOME",
        lunar_dir.join("jre").display()
    )))
}

// ---------------------------------------------------------------------------
// Offline accounts.json swap
// ---------------------------------------------------------------------------

/// The legacy offline entry Lunar's own launcher writes for a `--accessToken 0`
/// run. Keys mirror the official store (`research/137` §3.3).
pub fn offline_account_entry(account: &Account) -> Value {
    json!({
        "accessToken": OFFLINE_ACCESS_TOKEN,
        "accessTokenExpiresAt": OFFLINE_EXPIRES_AT,
        "eligibleForMigration": false,
        "hasMultipleProfiles": false,
        "legacy": true,
        "persistent": false,
        "localId": account.uuid,
        "refreshToken": "",
        "minecraftProfile": {"id": account.uuid, "name": account.username},
        "remoteId": "",
        "type": "Xbox",
        "username": account.username,
    })
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;

    let parent = path.parent().ok_or_else(|| {
        Error::Missing(format!("accounts path has no parent: {}", path.display()))
    })?;
    std::fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Missing(format!("accounts path has no file name: {}", path.display())))?;
    let temp = parent.join(format!(".{name}.ojbs-tmp"));
    {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    // rename replaces on Unix; Windows refuses an existing target.
    if std::fs::rename(&temp, path).is_err() {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        if let Err(error) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(&temp);
            return Err(Error::Io(error));
        }
    }
    Ok(())
}

/// Restore a swap that a crash left behind, using the backup + marker written by
/// [`AccountsSwap::install`]. Safe to call when nothing is pending.
pub fn recover_pending_swap(accounts_path: &Path) -> Result<()> {
    let marker = accounts_path.with_file_name(ACCOUNTS_SWAP_MARKER);
    if !marker.is_file() {
        return Ok(());
    }
    let backup = accounts_path.with_file_name(format!(
        "accounts.json{ACCOUNTS_BACKUP_SUFFIX}"
    ));
    let created = std::fs::read_to_string(&marker)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| value.get("created").and_then(Value::as_bool))
        .unwrap_or(false);
    if backup.is_file() {
        let original = std::fs::read(&backup)?;
        atomic_write(accounts_path, &original)?;
        std::fs::remove_file(&backup)?;
    } else if created {
        // The original file did not exist: undo by deleting the one we made.
        if accounts_path.is_file() {
            std::fs::remove_file(accounts_path)?;
        }
    }
    std::fs::remove_file(&marker)?;
    Ok(())
}

/// Backup / swap / restore of Lunar's `accounts.json` around one Genesis run.
///
/// Exactly what happens:
/// 1. A leftover swap from a crashed run is restored first ([`recover_pending_swap`]).
/// 2. The original bytes are read and copied to `accounts.json.ojbs-bak`.
/// 3. `accounts.json.swap.pending` is written with `{"created": <original absent>}`.
/// 4. The offline entry is merged into `accounts` (other entries kept) and made
///    active, written through a temp file + rename.
/// 5. [`Self::restore`] (also on `Drop`) writes the original bytes back
///    atomically and removes the marker and backup. An absent original file is
///    deleted again.
///
/// With `keep` the modified file is left in place, the marker is removed and the
/// backup stays as `accounts.json.ojbs-bak` for a manual restore.
#[derive(Debug)]
pub struct AccountsSwap {
    path: PathBuf,
    original: Option<Vec<u8>>,
    keep: bool,
    restored: bool,
}

impl AccountsSwap {
    /// Swap the offline entry in. Errors leave the file untouched.
    pub fn install(path: &Path, account: &Account, keep: bool) -> Result<Self> {
        recover_pending_swap(path)?;
        let original = if path.is_file() {
            Some(std::fs::read(path)?)
        } else {
            None
        };
        let mut root: Value = match &original {
            Some(bytes) => serde_json::from_slice(bytes).map_err(|error| Error::Json {
                what: "accounts.json",
                detail: error.to_string(),
            })?,
            None => json!({"accounts": {}}),
        };
        let entry = offline_account_entry(account);
        let local_id = account.uuid.clone();
        {
            let object = root.as_object_mut().ok_or_else(|| Error::Json {
                what: "accounts.json",
                detail: "root is not an object".to_string(),
            })?;
            let accounts = object
                .entry("accounts")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| Error::Json {
                    what: "accounts.json",
                    detail: "accounts is not an object".to_string(),
                })?;
            accounts.insert(local_id.clone(), entry);
            object.insert("activeAccountLocalId".to_string(), json!(local_id));
        }

        if let Some(bytes) = &original {
            let backup = path.with_file_name(format!(
                "accounts.json{ACCOUNTS_BACKUP_SUFFIX}"
            ));
            atomic_write(&backup, bytes)?;
        }
        let marker = path.with_file_name(ACCOUNTS_SWAP_MARKER);
        let marker_json = serde_json::to_string(&json!({"created": original.is_none()}))
            .map_err(|error| Error::Json {
                what: "accounts swap marker",
                detail: error.to_string(),
            })?;
        atomic_write(&marker, marker_json.as_bytes())?;
        let encoded = serde_json::to_vec_pretty(&root).map_err(|error| Error::Json {
            what: "accounts.json",
            detail: error.to_string(),
        })?;
        atomic_write(path, &encoded)?;
        Ok(Self {
            path: path.to_path_buf(),
            original,
            keep,
            restored: false,
        })
    }

    /// Put the original file back (idempotent). With `keep` only the marker is
    /// dropped, so the offline entry stays.
    pub fn restore(&mut self) -> Result<()> {
        if self.restored {
            return Ok(());
        }
        self.restored = true;
        let marker = self.path.with_file_name(ACCOUNTS_SWAP_MARKER);
        let backup = self
            .path
            .with_file_name(format!("accounts.json{ACCOUNTS_BACKUP_SUFFIX}"));
        if self.keep {
            if marker.is_file() {
                std::fs::remove_file(marker)?;
            }
            return Ok(());
        }
        match &self.original {
            Some(bytes) => atomic_write(&self.path, bytes)?,
            None => {
                if self.path.is_file() {
                    std::fs::remove_file(&self.path)?;
                }
            }
        }
        if marker.is_file() {
            std::fs::remove_file(&marker)?;
        }
        if backup.is_file() {
            std::fs::remove_file(&backup)?;
        }
        Ok(())
    }

    /// True when the offline entry was deliberately left in place.
    pub fn kept(&self) -> bool {
        self.keep
    }
}

impl Drop for AccountsSwap {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

// ---------------------------------------------------------------------------
// Request / plan
// ---------------------------------------------------------------------------

/// Everything one Genesis launch needs.
#[derive(Debug, Clone)]
pub struct GenesisRequest {
    pub lunar_dir: PathBuf,
    /// Working directory of the game process and `--gameDir`.
    pub game_dir: PathBuf,
    /// `--assetsDir`; defaults to `<game_dir>/assets`.
    pub assets_dir: Option<PathBuf>,
    pub java: Option<PathBuf>,
    pub account: Account,
    pub xmx: String,
    /// `-Xms`; defaults to the `-Xmx` value.
    pub xms: Option<String>,
    pub extra_jvm_args: Vec<String>,
    pub agent_path: Option<PathBuf>,
    pub agent_options: Option<String>,
    /// Quickplay server, passed as `--server host:port`.
    pub server: Option<String>,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub xuid: String,
    pub installation_id: String,
    pub ipc_port: u16,
    /// Lunar sub-version: `1.8` for 1.8.9.
    pub subversion: String,
}

impl GenesisRequest {
    /// Request with the official launcher's defaults.
    pub fn new(lunar_dir: PathBuf, game_dir: PathBuf, account: Account) -> Self {
        Self {
            lunar_dir,
            game_dir,
            assets_dir: None,
            java: None,
            account,
            xmx: "2G".to_string(),
            xms: None,
            extra_jvm_args: Vec::new(),
            agent_path: None,
            agent_options: None,
            server: None,
            width: GENESIS_WIDTH,
            height: GENESIS_HEIGHT,
            fullscreen: false,
            xuid: NOT_SPECIFIED.to_string(),
            installation_id: NOT_SPECIFIED.to_string(),
            ipc_port: 0,
            subversion: GENESIS_SUBVERSION.to_string(),
        }
    }
}

/// A resolved Genesis command.
#[derive(Debug, Clone)]
pub struct GenesisPlan {
    pub java: PathBuf,
    /// JVM arguments, main class and Genesis arguments (no executable).
    pub args: Vec<String>,
    /// Working directory: the multiver folder.
    pub cwd: PathBuf,
    pub main_class: String,
    pub classpath: Vec<PathBuf>,
    pub natives_dir: PathBuf,
    pub ui_dir: PathBuf,
    pub accounts_path: PathBuf,
    /// True when `--accessToken 0` needs the offline entry in `accounts.json`.
    pub offline_auth: bool,
    pub account: Account,
}

impl GenesisPlan {
    /// Java executable followed by every argument, one entry each.
    pub fn argv(&self) -> Vec<String> {
        let mut argv = vec![self.java.display().to_string()];
        argv.extend(self.args.iter().cloned());
        argv
    }

    /// One argument per line, ready for `--dry-run`.
    pub fn argv_lines(&self) -> Vec<String> {
        self.argv()
    }

    /// Display form (no quoting; the argv vector is the real thing).
    pub fn command_line(&self) -> String {
        self.argv().join(" ")
    }
}

/// Normalise a `--server` value to `host:port` (default port appended).
pub fn normalize_server(server: &str) -> String {
    let trimmed = server.trim();
    if trimmed.is_empty() || trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:{DEFAULT_SERVER_PORT}")
    }
}

fn genesis_arguments(req: &GenesisRequest, install: &GenesisInstall, assets_dir: &Path) -> Vec<String> {
    let mut args = Vec::new();
    let push = |args: &mut Vec<String>, flag: &str, value: &str| {
        args.push(flag.to_string());
        args.push(value.to_string());
    };
    push(&mut args, "--workingDirectory", ".");
    push(
        &mut args,
        "--classpathDir",
        &install.multiver_dir.display().to_string(),
    );
    // OptiFine's delta payload is external: it is not on -cp. The flag is only
    // passed when the install ships the jar.
    if !install.external_files.is_empty() {
        push(&mut args, "--ichorExternalFiles", &install.external_files.join(","));
    }
    let ichor_names: Vec<String> = install
        .classpath
        .iter()
        .filter_map(|jar| jar.file_name().map(|name| name.to_string_lossy().into_owned()))
        .collect();
    push(&mut args, "--ichorClassPath", &ichor_names.join(","));
    push(
        &mut args,
        "--webosrDir",
        &install.natives_dir.display().to_string(),
    );
    push(
        &mut args,
        "--texturesDir",
        &install.textures_dir.display().to_string(),
    );
    push(&mut args, "--jitDir", &install.jit_dir.display().to_string());
    push(&mut args, "--uiDir", &install.ui_dir.display().to_string());
    push(&mut args, "--version", &req.subversion);
    push(&mut args, "--gameDir", &req.game_dir.display().to_string());
    push(&mut args, "--assetsDir", &assets_dir.display().to_string());
    push(&mut args, "--assetIndex", &req.subversion);
    push(&mut args, "--uuid", &req.account.uuid);
    push(&mut args, "--xuid", &req.xuid);
    push(&mut args, "--accessToken", &req.account.access_token);
    push(&mut args, "--userProperties", &req.account.user_properties);
    push(&mut args, "--username", &req.account.username);
    push(&mut args, "--userType", &req.account.user_type);
    push(&mut args, "--versionType", "release");
    push(&mut args, "--installationId", &req.installation_id);
    push(&mut args, "--width", &req.width.to_string());
    push(&mut args, "--height", &req.height.to_string());
    push(&mut args, "--ipcPort", &req.ipc_port.to_string());
    if req.fullscreen {
        args.push("--fullscreen".to_string());
    }
    if let Some(server) = req.server.as_deref().map(normalize_server) {
        if !server.is_empty() {
            push(&mut args, "--server", &server);
        }
    }
    args
}

/// Assemble the exact Genesis argv for one request. Reads the install; spawns nothing.
pub fn build_plan(req: &GenesisRequest) -> Result<GenesisPlan> {
    if req.account.username.is_empty() {
        return Err(Error::Missing("account username is empty".to_string()));
    }
    let install = discover_for(&req.lunar_dir, &req.subversion)?;
    let java = find_genesis_java(&req.lunar_dir, req.java.as_deref())?;
    let assets_dir = req
        .assets_dir
        .clone()
        .unwrap_or_else(|| req.game_dir.join("assets"));

    let mut args: Vec<String> = Vec::new();
    args.push(format!("-Xms{}", req.xms.as_deref().unwrap_or(&req.xmx)));
    args.push(format!("-Xmx{}", req.xmx));
    args.extend(GENESIS_JAVA_FLAGS.iter().map(|flag| flag.to_string()));
    args.push("-Dlog4j2.formatMsgNoLookups=true".to_string());
    args.push("--add-modules".to_string());
    args.push("jdk.naming.dns".to_string());
    args.push("--add-exports".to_string());
    args.push("jdk.naming.dns/com.sun.jndi.dns=java.naming".to_string());
    args.push("--add-opens".to_string());
    args.push("java.base/java.io=ALL-UNNAMED".to_string());
    args.push(format!("-Dlunar.webosr.url={WEBOSR_URL}"));
    args.push(format!(
        "-Djava.library.path={}",
        install.natives_dir.display()
    ));
    args.push("-Dichor.usingIsolatedProfiles=true".to_string());
    args.push(format!(
        "-Dichor.fabric.localModPath={}",
        install.profile_dir.join("mods").display()
    ));
    args.push("-XX:+DisableAttachMechanism".to_string());
    let log4j_config = install.profile_dir.join("logs").join("config.xml");
    if log4j_config.is_file() {
        args.push(format!(
            "-Dlog4j.configurationFile={}",
            log4j_config.display()
        ));
    }
    args.push(format!(
        "-Dichor.logsFile={}",
        install.profile_dir.join("logs").join("ichor-boot.log").display()
    ));
    // Agents are JVM options: after the fixed properties, before -cp.
    if let Some(agent) = &req.agent_path {
        if !agent.is_file() {
            return Err(Error::Missing(format!(
                "agent DLL not found: {}",
                agent.display()
            )));
        }
        let mut arg = format!("-agentpath:{}", agent.display());
        if let Some(options) = req.agent_options.as_deref().filter(|options| !options.is_empty()) {
            arg.push('=');
            arg.push_str(options);
        }
        args.push(arg);
    }
    args.extend(req.extra_jvm_args.iter().cloned());
    let classpath_string = std::env::join_paths(install.classpath.iter())
        .map_err(|error| Error::Missing(format!("invalid classpath entry: {error}")))?
        .to_string_lossy()
        .into_owned();
    args.push("-cp".to_string());
    args.push(classpath_string);
    args.push(GENESIS_MAIN_CLASS.to_string());
    args.extend(genesis_arguments(req, &install, &assets_dir));

    Ok(GenesisPlan {
        java,
        args,
        cwd: install.multiver_dir.clone(),
        main_class: GENESIS_MAIN_CLASS.to_string(),
        classpath: install.classpath,
        natives_dir: install.natives_dir,
        ui_dir: install.ui_dir,
        accounts_path: install.accounts_path,
        offline_auth: req.account.access_token == OFFLINE_ACCESS_TOKEN,
        account: req.account.clone(),
    })
}

// ---------------------------------------------------------------------------
// Process
// ---------------------------------------------------------------------------

/// A spawned Genesis JVM whose identity is the `Child` handle itself: waiting
/// uses the handle, never a PID lookup, so a recycled PID cannot be waited on.
#[derive(Debug)]
pub struct TrackedChild {
    child: Child,
    pid: u32,
}

impl TrackedChild {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// The handle still names the process we spawned.
    pub fn identity_ok(&self) -> bool {
        self.child.id() == self.pid
    }

    /// True while the process runs (non-blocking).
    pub fn is_running(&mut self) -> Result<bool> {
        Ok(self.child.try_wait()?.is_none())
    }

    pub fn wait(&mut self) -> Result<ExitStatus> {
        self.child.wait().map_err(Error::Io)
    }
}

/// Spawn a Genesis plan with inherited stdio, like [`crate::launch::spawn`].
pub fn spawn(plan: &GenesisPlan) -> Result<TrackedChild> {
    let child = Command::new(&plan.java)
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(Error::Io)?;
    let pid = child.id();
    Ok(TrackedChild { child, pid })
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

/// `ojbs-launch genesis` flags. `main.rs` parses its own global flags; this is
/// the sub-command's own set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenesisCli {
    pub dry_run: bool,
    pub agent: Option<PathBuf>,
    pub agent_options: Option<String>,
    pub java: Option<PathBuf>,
    pub server: Option<String>,
    pub keep_accounts: bool,
    pub username: Option<String>,
    pub uuid: Option<String>,
    pub access_token: Option<String>,
    pub game_dir: Option<PathBuf>,
    pub lunar_dir: Option<PathBuf>,
    pub xmx: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fullscreen: bool,
    pub extra_jvm_args: Vec<String>,
}

impl GenesisCli {
    /// Parse the tokens after `genesis`.
    pub fn parse(args: impl IntoIterator<Item = String>) -> std::result::Result<Self, String> {
        let mut cli = Self::default();
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let mut value = |name: &str| -> std::result::Result<String, String> {
                args.next()
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match flag.as_str() {
                "--dry-run" => cli.dry_run = true,
                "--agent" => cli.agent = Some(PathBuf::from(value("--agent")?)),
                "--agent-options" => cli.agent_options = Some(value("--agent-options")?),
                "--java" => cli.java = Some(PathBuf::from(value("--java")?)),
                "--server" => cli.server = Some(value("--server")?),
                "--keep-accounts" => cli.keep_accounts = true,
                "--username" => cli.username = Some(value("--username")?),
                "--uuid" => cli.uuid = Some(value("--uuid")?),
                "--access-token" => cli.access_token = Some(value("--access-token")?),
                "--game-dir" => cli.game_dir = Some(PathBuf::from(value("--game-dir")?)),
                "--lunar-dir" => cli.lunar_dir = Some(PathBuf::from(value("--lunar-dir")?)),
                "--xmx" => cli.xmx = Some(value("--xmx")?),
                "--width" => {
                    cli.width = Some(
                        value("--width")?
                            .parse::<u32>()
                            .map_err(|_| "--width needs an integer".to_string())?,
                    )
                }
                "--height" => {
                    cli.height = Some(
                        value("--height")?
                            .parse::<u32>()
                            .map_err(|_| "--height needs an integer".to_string())?,
                    )
                }
                "--fullscreen" => cli.fullscreen = true,
                "--jvm-arg" => cli.extra_jvm_args.push(value("--jvm-arg")?),
                other => return Err(format!("unknown genesis argument: {other}")),
            }
        }
        Ok(cli)
    }

    /// Build the request for this CLI, resolving identity like the main launcher:
    /// explicit values win, then an offline identity named `Player`.
    pub fn to_request(
        &self,
        lunar_dir: &Path,
        game_dir: &Path,
    ) -> GenesisRequest {
        let username = self
            .username
            .clone()
            .unwrap_or_else(|| "Player".to_string());
        let uuid = self.uuid.clone().unwrap_or_else(|| {
            ojbs_accounts::lunar_alt::offline_uuid(&username)
        });
        let account = Account {
            username,
            uuid,
            access_token: self.access_token.clone().unwrap_or_else(|| "0".to_string()),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        };
        let mut request = GenesisRequest::new(lunar_dir.to_path_buf(), game_dir.to_path_buf(), account);
        request.java = self.java.clone();
        request.agent_path = self.agent.clone();
        request.agent_options = self.agent_options.clone();
        request.server = self.server.clone();
        request.extra_jvm_args = self.extra_jvm_args.clone();
        request.width = self.width.unwrap_or(GENESIS_WIDTH);
        request.height = self.height.unwrap_or(GENESIS_HEIGHT);
        request.fullscreen = self.fullscreen;
        if let Some(xmx) = &self.xmx {
            request.xmx = xmx.clone();
        }
        request
    }

    pub fn usage() -> &'static str {
        "ojbs-launch genesis [--dry-run] [--agent <dll>] [--agent-options <opts>]\n\
         \x20                   [--java <path>] [--server <host>] [--keep-accounts]\n\
         \x20                   [--username <name>] [--uuid <32hex>] [--access-token <tok>]\n\
         \x20                   [--game-dir <dir>] [--lunar-dir <dir>] [--xmx <size>]\n\
         \x20                   [--width <px>] [--height <px>] [--fullscreen] [--jvm-arg <arg>]"
    }
}

/// Result of [`execute`].
#[derive(Debug)]
pub struct GenesisRun {
    pub plan: GenesisPlan,
    pub pid: Option<u32>,
    /// Exit status text when the process was actually spawned and waited on.
    pub status: Option<String>,
    /// Exit code success; `None` for a dry run.
    pub success: Option<bool>,
}

/// Run the CLI: dry-run logs the argv, real mode swaps the offline account,
/// spawns, waits and restores.
pub fn execute(
    cli: &GenesisCli,
    default_lunar_dir: &Path,
    default_game_dir: &Path,
    log: &mut dyn FnMut(&str),
) -> std::result::Result<GenesisRun, String> {
    let lunar_dir = cli.lunar_dir.clone().unwrap_or_else(|| default_lunar_dir.to_path_buf());
    let game_dir = cli.game_dir.clone().unwrap_or_else(|| default_game_dir.to_path_buf());
    let request = cli.to_request(&lunar_dir, &game_dir);
    let plan = build_plan(&request).map_err(|error| error.to_string())?;

    if cli.dry_run {
        for line in plan.argv_lines() {
            log(&line);
        }
        return Ok(GenesisRun {
            plan,
            pid: None,
            status: None,
            success: None,
        });
    }

    let mut swap = if plan.offline_auth {
        let swap = AccountsSwap::install(&plan.accounts_path, &plan.account, cli.keep_accounts)
            .map_err(|error| error.to_string())?;
        log(&format!(
            "accounts    offline entry {} swapped in ({})",
            plan.account.username,
            if cli.keep_accounts {
                "kept after exit"
            } else {
                "restored after exit"
            }
        ));
        Some(swap)
    } else {
        None
    };

    let mut child = match spawn(&plan) {
        Ok(child) => child,
        Err(error) => {
            if let Some(swap) = swap.as_mut() {
                let _ = swap.restore();
            }
            return Err(format!("spawn: {error}"));
        }
    };
    let pid = child.pid();
    log(&format!("started     pid {pid}"));
    let status = child.wait().map_err(|error| format!("wait: {error}"))?;
    if let Some(swap) = swap.as_mut() {
        swap.restore().map_err(|error| error.to_string())?;
    }
    log(&format!("exit        {status}"));
    Ok(GenesisRun {
        plan,
        pid: Some(pid),
        status: Some(status.to_string()),
        success: Some(status.success()),
    })
}

/// Entry point for `main.rs`: `genesis::run_cli(std::env::args().skip(2))`.
/// Uses `%APPDATA%\.lunarclient` and the Lunar launcher's game directory.
pub fn run_cli(args: impl IntoIterator<Item = String>) -> std::result::Result<(), String> {
    let cli = GenesisCli::parse(args)?;
    let lunar_dir = ojbs_accounts::lunar::default_lunar_dir();
    let game_dir = crate::profile::load(crate::profile::launcher_settings_path(&lunar_dir))
        .game_directory
        .unwrap_or_else(|| {
            std::env::var("APPDATA")
                .map(|appdata| PathBuf::from(appdata).join(".minecraft"))
                .unwrap_or_else(|_| PathBuf::from(".minecraft"))
        });
    let mut log = |line: &str| println!("{line}");
    let run = execute(&cli, &lunar_dir, &game_dir, &mut log)?;
    if cli.dry_run {
        return Ok(());
    }
    match (&run.success, &run.status) {
        (Some(false), Some(status)) => Err(format!("game exited with {status}")),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-genesis-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// One path below `root`, from a `/`-separated relative string.
    fn j(root: &Path, rel: &str) -> PathBuf {
        let mut path = root.to_path_buf();
        for part in rel.split('/') {
            path.push(part);
        }
        path
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Multiver jar names in launch order (no optional v26_2).
    const JAR_NAMES: &[&str] = &[
        "lunar-platform-mappings-v1_8.jar",
        "optifine-0.1.0-SNAPSHOT-all.jar",
        "common-0.1.0-SNAPSHOT-all-nomappings.jar",
        "legacy-0.1.0-SNAPSHOT-all-nomappings.jar",
        "modern-0.1.0-SNAPSHOT-all-nomappings.jar",
        "lunar-lang.jar",
        "genesis-0.1.0-SNAPSHOT-all.jar",
        "lunar.jar",
    ];

    /// A fake but complete Lunar tree; returns the Lunar root.
    fn fake_install(tag: &str) -> PathBuf {
        let root = temp_dir(tag).join(".lunarclient");
        let multiver = j(&root, "offline/multiver");
        for name in JAR_NAMES {
            write(&multiver.join(name), b"stub");
        }
        write(&multiver.join("OptiFine_v1_8.jar"), b"stub");
        write(&multiver.join("natives/0e4661c1c807b877/lwjgl64.dll"), b"stub");
        write(
            &multiver.join("natives/0e4661c1c807b877/resources/icudt67l.dat"),
            b"stub",
        );
        write(&root.join("ui/abc123/index.html"), b"<html></html>");
        write(&root.join("ui/abc123/static/index.js"), b"// ui");
        write(&root.join("textures/.keep"), b"");
        write(&root.join("jit/.keep"), b"");
        write(&root.join("profiles/1.8/logs/.keep"), b"");
        write(&root.join("settings/game/accounts.json"), b"{\"accounts\":{}}");
        write(&root.join("jre/hash/bin/javaw.exe"), b"stub");
        write(&root.join("jre/hash/release"), b"JAVA_VERSION=\"17.0.21\"\n");
        root
    }

    fn offline_account() -> Account {
        Account {
            username: "Tester".to_string(),
            uuid: ojbs_accounts::lunar_alt::offline_uuid("Tester"),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }

    fn golden_request(root: &Path, game_dir: &Path, agent: Option<PathBuf>) -> GenesisRequest {
        let mut request = GenesisRequest::new(root.to_path_buf(), game_dir.to_path_buf(), offline_account());
        request.java = Some(j(root, "jre/hash/bin/javaw.exe"));
        request.agent_path = agent;
        request.agent_options = Some("verbose".to_string());
        request.xmx = "2G".to_string();
        request.width = 1280;
        request.height = 720;
        request.server = Some("mc.example.net".to_string());
        request
    }

    #[test]
    fn argv_golden_every_arg_in_order() {
        let base = temp_dir("golden");
        let root = fake_install("golden");
        let game_dir = base.join("game dir");
        std::fs::create_dir_all(&game_dir).unwrap();
        let agent = base.join("agent.dll");
        write(&agent, b"stub");
        let request = golden_request(&root, &game_dir, Some(agent.clone()));
        let plan = build_plan(&request).unwrap();

        let multiver = j(&root, "offline/multiver");
        let natives = j(&root, "offline/multiver/natives/0e4661c1c807b877");
        let ui = j(&root, "ui/abc123");
        let classpath: Vec<PathBuf> = JAR_NAMES.iter().map(|name| multiver.join(name)).collect();
        let cp_string = std::env::join_paths(&classpath)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let ichor_names = JAR_NAMES.join(",");
        let s = |path: &Path| path.display().to_string();

        let mut expected: Vec<String> = vec![
            "-Xms2G".into(),
            "-Xmx2G".into(),
        ];
        expected.extend(GENESIS_JAVA_FLAGS.iter().map(|flag| flag.to_string()));
        expected.extend(vec![
            "-Dlog4j2.formatMsgNoLookups=true".into(),
            "--add-modules".into(),
            "jdk.naming.dns".into(),
            "--add-exports".into(),
            "jdk.naming.dns/com.sun.jndi.dns=java.naming".into(),
            "--add-opens".into(),
            "java.base/java.io=ALL-UNNAMED".into(),
            "-Dlunar.webosr.url=file:index.html".into(),
            format!("-Djava.library.path={}", s(&natives)),
            "-Dichor.usingIsolatedProfiles=true".into(),
            format!("-Dichor.fabric.localModPath={}", s(&j(&root, "profiles/1.8/mods"))),
            "-XX:+DisableAttachMechanism".into(),
            format!("-Dichor.logsFile={}", s(&j(&root, "profiles/1.8/logs/ichor-boot.log"))),
            format!("-agentpath:{}=verbose", s(&agent)),
            "-cp".into(),
            cp_string.clone(),
            GENESIS_MAIN_CLASS.into(),
            "--workingDirectory".into(),
            ".".into(),
            "--classpathDir".into(),
            s(&multiver),
            "--ichorExternalFiles".into(),
            "OptiFine_v1_8.jar".into(),
            "--ichorClassPath".into(),
            ichor_names,
            "--webosrDir".into(),
            s(&natives),
            "--texturesDir".into(),
            s(&j(&root, "textures")),
            "--jitDir".into(),
            s(&j(&root, "jit")),
            "--uiDir".into(),
            s(&ui),
            "--version".into(),
            "1.8".into(),
            "--gameDir".into(),
            s(&game_dir),
            "--assetsDir".into(),
            s(&game_dir.join("assets")),
            "--assetIndex".into(),
            "1.8".into(),
            "--uuid".into(),
            offline_account().uuid,
            "--xuid".into(),
            NOT_SPECIFIED.into(),
            "--accessToken".into(),
            "0".into(),
            "--userProperties".into(),
            "{}".into(),
            "--username".into(),
            "Tester".into(),
            "--userType".into(),
            "legacy".into(),
            "--versionType".into(),
            "release".into(),
            "--installationId".into(),
            NOT_SPECIFIED.into(),
            "--width".into(),
            "1280".into(),
            "--height".into(),
            "720".into(),
            "--ipcPort".into(),
            "0".into(),
            "--server".into(),
            "mc.example.net:25565".into(),
        ]);
        assert_eq!(plan.args, expected);
        assert_eq!(plan.main_class, GENESIS_MAIN_CLASS);
        assert_eq!(plan.cwd, multiver);
        assert_eq!(plan.argv().first().unwrap(), &s(&j(&root, "jre/hash/bin/javaw.exe")));
        assert_eq!(plan.argv().len(), plan.args.len() + 1);
        // Quoting: a path with a space is one argv element, never split.
        let game_index = plan.args.iter().position(|arg| arg == "--gameDir").unwrap();
        assert_eq!(plan.args[game_index + 1], s(&game_dir));
        assert!(plan.args[game_index + 1].contains(' '));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn classpath_order_mapping_first_lunar_last() {
        let root = fake_install("cp-order");
        let layout = multiver_layout(&j(&root, "offline/multiver"), "1.8").unwrap();
        let names: Vec<String> = layout
            .classpath
            .iter()
            .map(|jar| jar.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, JAR_NAMES.to_vec());
        assert_eq!(names.first().unwrap(), "lunar-platform-mappings-v1_8.jar");
        assert_eq!(names.last().unwrap(), "lunar.jar");
        assert_eq!(layout.external_files, vec!["OptiFine_v1_8.jar".to_string()]);

        // An optional multi-version mapping jar slots in before lunar.jar.
        write(
            &j(&root, "offline/multiver/lunar-platform-mappings-v26_2.jar"),
            b"stub",
        );
        let layout = multiver_layout(&j(&root, "offline/multiver"), "1.8").unwrap();
        let names: Vec<String> = layout
            .classpath
            .iter()
            .map(|jar| jar.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names[names.len() - 2], "lunar-platform-mappings-v26_2.jar");
        assert_eq!(names.last().unwrap(), "lunar.jar");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn ichor_external_files_is_skipped_without_optifine() {
        let root = fake_install("no-optifine-external");
        std::fs::remove_file(j(&root, "offline/multiver/OptiFine_v1_8.jar")).unwrap();
        let mut request = GenesisRequest::new(
            root.clone(),
            root.parent().unwrap().join("game"),
            offline_account(),
        );
        request.java = Some(j(&root, "jre/hash/bin/javaw.exe"));
        let plan = build_plan(&request).unwrap();
        assert!(!plan.args.contains(&"--ichorExternalFiles".to_string()));
        assert!(plan
            .args
            .iter()
            .filter(|arg| *arg == "--ichorClassPath")
            .count()
            == 1);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn missing_required_jar_is_an_error() {
        let root = fake_install("missing-jar");
        std::fs::remove_file(j(&root, "offline/multiver/lunar.jar")).unwrap();
        let error = multiver_layout(&j(&root, "offline/multiver"), "1.8").unwrap_err();
        assert!(error.to_string().contains("lunar jar"), "{error}");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn missing_install_is_an_error() {
        let dir = temp_dir("missing-install");
        let error = discover(&dir).unwrap_err();
        assert!(error.to_string().contains("Lunar install not found"), "{error}");
        assert!(matches!(error, Error::Missing(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn natives_selection_prefers_resources_then_dll() {
        let dir = temp_dir("natives");
        let root = dir.join("natives");
        write(&root.join("aaa/lwjgl64.dll"), b"stub");
        write(&root.join("bbb/lwjgl64.dll"), b"stub");
        write(&root.join("bbb/resources/icudt67l.dat"), b"stub");
        write(&root.join("ccc/other.dll"), b"stub");
        assert_eq!(select_natives_dir(&root), Some(root.join("bbb")));

        std::fs::remove_dir_all(root.join("bbb")).unwrap();
        assert_eq!(
            select_natives_dir(&root),
            Some(root.join("aaa")),
            "no resources: first directory with the DLL"
        );

        std::fs::remove_dir_all(root.join("aaa")).unwrap();
        assert_eq!(select_natives_dir(&root), None);
        assert_eq!(select_natives_dir(&dir.join("absent")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_selection_skips_the_parent_and_needs_both_files() {
        let dir = temp_dir("ui");
        let root = dir.join("ui");
        write(&root.join("parent/index.html"), b"");
        write(&root.join("bad1/index.html"), b"");
        write(&root.join("bad2/static/index.js"), b"");
        write(&root.join("good/index.html"), b"");
        write(&root.join("good/static/index.js"), b"");
        assert_eq!(select_ui_dir(&root), Some(root.join("good")));
        assert_eq!(select_ui_dir(&dir.join("absent")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn newest_ui_wins() {
        let t0 = UNIX_EPOCH;
        let t1 = t0 + std::time::Duration::from_secs(10);
        let candidates = vec![
            (t1, "old".to_string(), PathBuf::from("B")),
            (t0, "new".to_string(), PathBuf::from("A")),
        ];
        assert_eq!(pick_newest_ui(candidates), Some(PathBuf::from("B")));
        // Equal timestamps: the lexicographically greatest name wins.
        let tie = vec![
            (t0, "aaa".to_string(), PathBuf::from("A")),
            (t0, "zzz".to_string(), PathBuf::from("Z")),
        ];
        assert_eq!(pick_newest_ui(tie), Some(PathBuf::from("Z")));
        assert_eq!(pick_newest_ui(Vec::new()), None);
    }

    #[test]
    fn webosr_props_and_dirs_are_exact() {
        let root = fake_install("webosr");
        let game_dir = root.parent().unwrap().join("game");
        let mut request = GenesisRequest::new(root.clone(), game_dir, offline_account());
        request.java = Some(j(&root, "jre/hash/bin/javaw.exe"));
        let plan = build_plan(&request).unwrap();
        let natives = j(&root, "offline/multiver/natives/0e4661c1c807b877");
        assert!(plan.args.contains(&"-Dlunar.webosr.url=file:index.html".to_string()));
        assert!(plan.args.contains(&format!("-Djava.library.path={}", natives.display())));
        let flag = |name: &str| -> String {
            let index = plan.args.iter().position(|arg| arg == name).unwrap();
            plan.args[index + 1].clone()
        };
        assert_eq!(flag("--webosrDir"), natives.display().to_string());
        assert_eq!(flag("--uiDir"), j(&root, "ui/abc123").display().to_string());
        assert_eq!(flag("--texturesDir"), j(&root, "textures").display().to_string());
        assert_eq!(flag("--jitDir"), j(&root, "jit").display().to_string());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn agentpath_sits_between_properties_and_cp() {
        let base = temp_dir("agent");
        let root = fake_install("agent");
        let agent = base.join("agent.dll");
        write(&agent, b"stub");
        let request = golden_request(&root, &base.join("game"), Some(agent.clone()));
        let plan = build_plan(&request).unwrap();
        let agent_index = plan
            .args
            .iter()
            .position(|arg| arg.starts_with("-agentpath:"))
            .unwrap();
        assert_eq!(plan.args[agent_index], format!("-agentpath:{}=verbose", agent.display()));
        let cp_index = plan.args.iter().position(|arg| arg == "-cp").unwrap();
        assert!(agent_index < cp_index);
        assert!(agent_index > plan
            .args
            .iter()
            .position(|arg| arg.starts_with("-Dichor.logsFile="))
            .unwrap());
        assert_eq!(
            plan.args.iter().filter(|arg| arg.starts_with("-agentpath:")).count(),
            1
        );
        // Without options the arg has no trailing '='.
        let mut plain = request.clone();
        plain.agent_options = None;
        let plan = build_plan(&plain).unwrap();
        assert!(plan.args.contains(&format!("-agentpath:{}", agent.display())));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_agent_dll_is_an_error() {
        let root = fake_install("agent-missing");
        let request = golden_request(
            &root,
            &root.parent().unwrap().join("game"),
            Some(PathBuf::from("C:/no/agent.dll")),
        );
        let error = build_plan(&request).unwrap_err();
        assert!(error.to_string().contains("agent DLL not found"), "{error}");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn jre_preference_is_17_then_21_then_25_then_highest() {
        let p = |name: &str| PathBuf::from(name);
        assert_eq!(
            rank_jre_candidates(vec![
                (Some(21), p("21")),
                (Some(17), p("17")),
                (Some(25), p("25")),
                (None, p("unknown")),
                (Some(8), p("8")),
            ]),
            Some(p("17"))
        );
        assert_eq!(
            rank_jre_candidates(vec![(Some(25), p("25")), (Some(21), p("21"))]),
            Some(p("21"))
        );
        assert_eq!(
            rank_jre_candidates(vec![(Some(25), p("25")), (Some(11), p("11"))]),
            Some(p("25"))
        );
        assert_eq!(
            rank_jre_candidates(vec![(Some(8), p("8")), (None, p("unknown"))]),
            Some(p("8"))
        );
        assert_eq!(rank_jre_candidates(Vec::new()), None);
    }

    #[test]
    fn release_file_parses_to_a_major() {
        assert_eq!(parse_release_java_version("JAVA_VERSION=\"17.0.21\"\n"), Some(17));
        assert_eq!(parse_release_java_version("JAVA_VERSION=\"21.0.1\"\n"), Some(21));
        assert_eq!(parse_release_java_version("JAVA_VERSION=\"1.8.0_51\"\n"), Some(8));
        assert_eq!(parse_release_java_version("no version here"), None);
    }

    #[test]
    fn explicit_java_file_and_home_both_work() {
        let dir = temp_dir("java-explicit");
        let home = dir.join("jre");
        write(&java_in_home(&home), b"stub");
        assert_eq!(
            find_genesis_java(&dir, Some(&home)).unwrap(),
            java_in_home(&home)
        );
        let exe = home.join("bin").join("custom-java");
        write(&exe, b"stub");
        assert_eq!(find_genesis_java(&dir, Some(&exe)).unwrap(), exe);
        let error = find_genesis_java(&dir, Some(&dir.join("absent"))).unwrap_err();
        assert!(error.to_string().contains("--java path does not exist"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lunar_jre_is_discovered_when_not_explicit() {
        let root = fake_install("jre-discover");
        let java = find_genesis_java(&root, None).unwrap();
        assert_eq!(java, j(&root, "jre/hash/bin/javaw.exe"));
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn server_value_normalizes_to_host_and_port() {
        assert_eq!(normalize_server("mc.example.net"), "mc.example.net:25565");
        assert_eq!(normalize_server("mc.example.net:25566"), "mc.example.net:25566");
        assert_eq!(normalize_server("  mc.example.net  "), "mc.example.net:25565");
        assert_eq!(normalize_server(""), "");
    }

    #[test]
    fn log4j_config_only_when_the_profile_has_one() {
        let root = fake_install("log4j");
        let game = root.parent().unwrap().join("game");
        let mut request = GenesisRequest::new(root.clone(), game, offline_account());
        request.java = Some(j(&root, "jre/hash/bin/javaw.exe"));
        let plan = build_plan(&request).unwrap();
        assert!(!plan.args.iter().any(|arg| arg.starts_with("-Dlog4j.configurationFile=")));
        write(&j(&root, "profiles/1.8/logs/config.xml"), b"<Configuration/>");
        let plan = build_plan(&request).unwrap();
        assert!(plan.args.contains(&format!(
            "-Dlog4j.configurationFile={}",
            j(&root, "profiles/1.8/logs/config.xml").display()
        )));
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    // -- accounts.json swap ---------------------------------------------------

    fn accounts_fixture(dir: &Path) -> (PathBuf, Vec<u8>) {
        let path = dir.join("settings/game/accounts.json");
        let original = br#"{
  "activeAccountLocalId": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "accounts": {
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa": {
      "accessToken": "real-token",
      "username": "RealPlayer"
    }
  }
}"#
        .to_vec();
        write(&path, &original);
        (path, original)
    }

    #[test]
    fn accounts_swap_backs_up_and_restores_byte_for_byte() {
        let dir = temp_dir("accounts-roundtrip");
        let (path, original) = accounts_fixture(&dir);
        let account = offline_account();
        {
            let mut swap = AccountsSwap::install(&path, &account, false).unwrap();
            assert!(!swap.kept());
            let swapped: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(swapped["accounts"][&account.uuid]["accessToken"], "0");
            assert_eq!(
                swapped["accounts"][&account.uuid]["minecraftProfile"]["name"],
                "Tester"
            );
            assert_eq!(swapped["activeAccountLocalId"], account.uuid);
            assert_eq!(
                swapped["accounts"]["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"]["accessToken"],
                "real-token",
                "other accounts are kept while the entry is swapped in"
            );
            assert!(path.with_file_name(format!("accounts.json{ACCOUNTS_BACKUP_SUFFIX}")).is_file());
            assert!(path.with_file_name(ACCOUNTS_SWAP_MARKER).is_file());
            swap.restore().unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), original);
            assert!(!path.with_file_name(ACCOUNTS_SWAP_MARKER).exists());
            assert!(!path.with_file_name(format!("accounts.json{ACCOUNTS_BACKUP_SUFFIX}")).exists());
        }
        // Drop after an explicit restore is a no-op.
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dropping_the_guard_restores_the_file() {
        let dir = temp_dir("accounts-drop");
        let (path, original) = accounts_fixture(&dir);
        {
            let _swap = AccountsSwap::install(&path, &offline_account(), false).unwrap();
            assert_ne!(std::fs::read(&path).unwrap(), original);
        }
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keep_accounts_leaves_the_offline_entry() {
        let dir = temp_dir("accounts-keep");
        let (path, original) = accounts_fixture(&dir);
        let account = offline_account();
        {
            let mut swap = AccountsSwap::install(&path, &account, true).unwrap();
            assert!(swap.kept());
            swap.restore().unwrap();
        }
        let kept: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(kept["accounts"][&account.uuid]["accessToken"], "0");
        assert_ne!(std::fs::read(&path).unwrap(), original);
        assert!(!path.with_file_name(ACCOUNTS_SWAP_MARKER).exists());
        assert!(
            path.with_file_name(format!("accounts.json{ACCOUNTS_BACKUP_SUFFIX}")).is_file(),
            "the backup stays for a manual restore"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn crash_marker_restores_the_previous_run() {
        let dir = temp_dir("accounts-crash");
        let (path, original) = accounts_fixture(&dir);
        let backup = path.with_file_name(format!("accounts.json{ACCOUNTS_BACKUP_SUFFIX}"));
        let marker = path.with_file_name(ACCOUNTS_SWAP_MARKER);
        write(&backup, &original);
        write(&marker, br#"{"created":false}"#);
        write(&path, br#"{"accounts":{},"activeAccountLocalId":"deadbeef"}"#);
        recover_pending_swap(&path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!marker.exists());
        assert!(!backup.exists());

        // A marker for a file that did not exist removes the created one.
        write(&marker, br#"{"created":true}"#);
        write(&path, br#"{"accounts":{}}"#);
        recover_pending_swap(&path).unwrap();
        assert!(!path.exists());
        assert!(!marker.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn absent_accounts_file_is_created_then_removed() {
        let dir = temp_dir("accounts-absent");
        let path = dir.join("settings/game/accounts.json");
        {
            let _swap = AccountsSwap::install(&path, &offline_account(), false).unwrap();
            assert!(path.is_file());
        }
        assert!(!path.exists(), "an absent file is deleted again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_accounts_json_is_refused_untouched() {
        let dir = temp_dir("accounts-invalid");
        let path = dir.join("accounts.json");
        write(&path, b"not json");
        let error = AccountsSwap::install(&path, &offline_account(), false).unwrap_err();
        assert!(matches!(error, Error::Json { .. }), "{error:?}");
        assert_eq!(std::fs::read(&path).unwrap(), b"not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // -- CLI ------------------------------------------------------------------

    #[test]
    fn cli_parses_every_documented_flag() {
        let cli = GenesisCli::parse(
            [
                "--dry-run",
                "--agent",
                "C:/agent.dll",
                "--agent-options",
                "verbose=1",
                "--java",
                "C:/jre/bin/java.exe",
                "--server",
                "mc.example.net",
                "--keep-accounts",
                "--username",
                "Tester",
                "--uuid",
                "0123456789abcdef0123456789abcdef",
                "--access-token",
                "abc",
                "--game-dir",
                "C:/game",
                "--lunar-dir",
                "C:/lunar",
                "--xmx",
                "4G",
                "--width",
                "1920",
                "--height",
                "1080",
                "--fullscreen",
                "--jvm-arg",
                "-Dfoo=bar",
            ]
            .iter()
            .map(|s| s.to_string()),
        )
        .unwrap();
        assert!(cli.dry_run);
        assert_eq!(cli.agent, Some(PathBuf::from("C:/agent.dll")));
        assert_eq!(cli.agent_options.as_deref(), Some("verbose=1"));
        assert_eq!(cli.java, Some(PathBuf::from("C:/jre/bin/java.exe")));
        assert_eq!(cli.server.as_deref(), Some("mc.example.net"));
        assert!(cli.keep_accounts);
        assert_eq!(cli.username.as_deref(), Some("Tester"));
        assert_eq!(cli.uuid.as_deref(), Some("0123456789abcdef0123456789abcdef"));
        assert_eq!(cli.access_token.as_deref(), Some("abc"));
        assert_eq!(cli.game_dir, Some(PathBuf::from("C:/game")));
        assert_eq!(cli.lunar_dir, Some(PathBuf::from("C:/lunar")));
        assert_eq!(cli.xmx.as_deref(), Some("4G"));
        assert_eq!(cli.width, Some(1920));
        assert_eq!(cli.height, Some(1080));
        assert!(cli.fullscreen);
        assert_eq!(cli.extra_jvm_args, vec!["-Dfoo=bar".to_string()]);
    }

    #[test]
    fn cli_rejects_unknown_flags_and_missing_values() {
        let parse = |args: &[&str]| GenesisCli::parse(args.iter().map(|s| s.to_string()));
        assert!(parse(&["--nope"]).unwrap_err().contains("unknown genesis argument"));
        assert!(parse(&["--agent"]).unwrap_err().contains("needs a value"));
        assert!(parse(&["--width", "wide"]).unwrap_err().contains("needs an integer"));
        assert!(parse(&["--width", "0"]).is_ok());
    }

    #[test]
    fn cli_request_defaults_are_the_official_identity() {
        let cli = GenesisCli::default();
        let request = cli.to_request(Path::new("C:/lunar"), Path::new("C:/game"));
        assert_eq!(request.account.username, "Player");
        assert_eq!(request.account.access_token, "0");
        assert_eq!(request.account.user_type, "legacy");
        assert_eq!(request.account.uuid, ojbs_accounts::lunar_alt::offline_uuid("Player"));
        assert_eq!(request.width, GENESIS_WIDTH);
        assert_eq!(request.height, GENESIS_HEIGHT);
        assert_eq!(request.xuid, NOT_SPECIFIED);
        assert_eq!(request.installation_id, NOT_SPECIFIED);
        assert_eq!(request.ipc_port, 0);
        assert_eq!(request.subversion, "1.8");
    }

    #[test]
    fn dry_run_prints_argv_and_never_spawns() {
        let base = temp_dir("dry-run");
        let root = fake_install("dry-run");
        // A text file named java.exe: spawning it fails, so Ok proves no spawn.
        let bogus_java = base.join("java.exe");
        write(&bogus_java, b"not a program");
        let cli = GenesisCli {
            dry_run: true,
            java: Some(bogus_java.clone()),
            ..Default::default()
        };
        let game_dir = base.join("game");
        let mut lines = Vec::new();
        let run = execute(&cli, &root, &game_dir, &mut |line| lines.push(line.to_string())).unwrap();
        assert!(run.pid.is_none());
        assert!(run.status.is_none());
        assert!(run.success.is_none());
        assert_eq!(lines.first().unwrap(), &bogus_java.display().to_string());
        assert!(lines.contains(&GENESIS_MAIN_CLASS.to_string()));
        assert!(lines.contains(&"-cp".to_string()));
        assert_eq!(lines.len(), run.plan.args.len() + 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn failed_spawn_restores_the_accounts_file() {
        let base = temp_dir("spawn-fail");
        let root = fake_install("spawn-fail");
        let (path, original) = accounts_fixture(&root);
        let bogus_java = base.join("java.exe");
        write(&bogus_java, b"not a program");
        let cli = GenesisCli {
            java: Some(bogus_java),
            ..Default::default()
        };
        let mut lines = Vec::new();
        let error = execute(&cli, &root, &base.join("game"), &mut |line| lines.push(line.to_string()))
            .unwrap_err();
        assert!(error.contains("spawn"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(!path.with_file_name(ACCOUNTS_SWAP_MARKER).exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
