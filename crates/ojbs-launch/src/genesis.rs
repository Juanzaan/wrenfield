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
//!
//! Real launches also host GameIPC ([`IpcServe`], on by default): the game
//! treats the launcher as "open" only while its `ws://127.0.0.1:<ipcPort>`
//! connection is READY, so the serve mode binds the port handed to Genesis,
//! accepts the game's `lc-handshake` upgrade and answers its RPCs - including
//! `AuthService.RefreshAccount`, which rotates the stored token through
//! `accounts.json`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::game_ipc::messages::{
    AddAccountError, AddAccountResponse, CheckPayNowCapabilitiesResponse,
    CheckPendingPromotionResponse, CheckTebexCapabilitiesResponse, FetchPlaylistsResponse,
    FetchStateResponse, LaunchGameResponse, OpenUrlRequest, OpenUrlResponse,
    ReceiveMessageResponse, RefreshAccountError, RefreshAccountRequest, RefreshAccountResponse,
    UpdateFocusResponse, UpdateLocationResponse,
};
use crate::game_ipc::server::Outbound;
use crate::game_ipc::websocket::{
    GameIpcWebSocketHandler, GameWebSocketServer, WebSocketConfig,
};
use crate::game_ipc::wire::GameIpcMessage;
use crate::game_ipc::{Error as GameIpcError, DEFAULT_PORT as DEFAULT_IPC_PORT, PORT_RANGE as IPC_PORT_RANGE};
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

/// Lunar's public launch API. A `POST` with a JSON body returns the artifact
/// manifest; `launch_type: "OFFLINE"` needs no account (`research/150` §2.5).
pub const LAUNCH_ENDPOINT: &str = "https://api.lunarclientprod.com/launcher/launch";

/// Launcher version sent as `launcher_version` and in the User-Agent. The API
/// validates the shape, not the value (`research/150` §2.5, spoofed version).
pub const LAUNCHER_VERSION: &str = "3.8.9";

/// Node's `process.platform` spelling. The API answers `NO_JRE_FOUND` for
/// `windows`, so this exact string is required (`research/150` §2.8).
pub const MANIFEST_OS: &str = "win32";

/// `process.arch` spelling sent beside [`MANIFEST_OS`].
pub const MANIFEST_ARCH: &str = "x64";

/// Game branch the official launcher requests.
pub const MANIFEST_BRANCH: &str = "master";

/// Module for Lunar + OptiFine (`1.8.9` ships it as `lunar`).
pub const MANIFEST_MODULE: &str = "lunar";

/// Accountless launch type: the manifest is returned without a login.
pub const MANIFEST_LAUNCH_TYPE: &str = "OFFLINE";

/// Canary channel preference the official launcher sends.
pub const MANIFEST_CANARY_PREFERENCE: &str = "OPT_IN";

/// MC version the launch API knows `1.8` as (`research/148` §2: the only
/// subversion of 1.8 is 1.8.9), while `--version` keeps the profile spelling.
pub const MANIFEST_GAME_VERSION: &str = "1.8.9";

/// Artifact kinds in the launch manifest (`launchTypeData.artifacts[].type`).
pub const MANIFEST_ARTIFACT_CLASS_PATH: &str = "CLASS_PATH";
pub const MANIFEST_ARTIFACT_EXTERNAL_FILE: &str = "EXTERNAL_FILE";
pub const MANIFEST_ARTIFACT_NATIVES: &str = "NATIVES";

/// Property prefix rewritten to `.*` so Sentry uploads every crash class away
/// (`research/150` §4 item 6, from Celestial's `getDefaultJvmArgs`).
pub const SENTRY_FILTER_PREFIX: &str = "-Dichor.filteredGenesisSentries=";

/// Value the Sentry filter is rewritten to: match everything.
pub const SENTRY_FILTER_ALL: &str = ".*";

/// Upper bound on one launch-manifest response body.
pub const MAX_MANIFEST_BYTES: usize = 8 * 1024 * 1024;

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

/// File under `~/.lunarclient` holding the launcher's installation id. The real
/// launcher passes its contents to Genesis as `--installationId` and the game
/// echoes it in the GameIPC handshake.
pub const INSTALLATION_ID_FILE: &str = "launcher-cache/installation-id";

/// Read deadline on one game IPC frame. Short so the serve loop can notice the
/// game exiting; a timeout is idle time, not a disconnect.
pub const IPC_READ_TIMEOUT: Duration = Duration::from_millis(500);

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
// Launch manifest
// ---------------------------------------------------------------------------
//
// The official launcher asks its own API for a per-version artifact manifest
// instead of hardcoding file names. With `launch_type: "OFFLINE"` the same
// response is served without an account, so `--manifest` can stop guessing
// which jars/natives/UI bundle an install has. The manifest is authoritative;
// local discovery stays the default and the fallback.

/// One artifact entry of `launchTypeData.artifacts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestArtifact {
    /// File name, also what `--ichorClassPath` / `--ichorExternalFiles` take
    /// (Genesis compares with `Path.getFileName()`).
    pub name: String,
    /// Lowercase hex SHA-1 from the manifest, empty when the server omits it.
    pub sha1: String,
    pub kind: ManifestArtifactKind,
}

/// What an artifact is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestArtifactKind {
    /// A jar on `-cp` and in `--ichorClassPath`.
    ClassPath,
    /// A jar handed to `--ichorExternalFiles` (OptiFine's delta payload).
    ExternalFile,
    /// A native zip extracted under `natives/<hash>`.
    Natives,
    /// Any future kind (`JAVAAGENT`, ...): kept, not passed.
    Other(String),
}

impl ManifestArtifactKind {
    fn from_wire(value: &str) -> Self {
        match value {
            MANIFEST_ARTIFACT_CLASS_PATH => Self::ClassPath,
            MANIFEST_ARTIFACT_EXTERNAL_FILE => Self::ExternalFile,
            MANIFEST_ARTIFACT_NATIVES => Self::Natives,
            other => Self::Other(other.to_string()),
        }
    }
}

/// Everything in a launch response that shapes the Genesis argv.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GenesisManifest {
    /// `launchTypeData.mainClass`; `None` keeps [`GENESIS_MAIN_CLASS`].
    pub main_class: Option<String>,
    pub artifacts: Vec<ManifestArtifact>,
    /// `jre.extraArguments`: Lunar's own JVM flags for this version.
    pub jre_extra_arguments: Vec<String>,
    /// `jre.folderChecksum`: directory under `<lunar_dir>/jre`.
    pub jre_folder_checksum: Option<String>,
    /// `jre.executablePathInArchive`: relative path inside the JRE archive.
    pub jre_executable: Option<String>,
    /// `ui.sourceSha1`: the `<ui>/<sha1>` bundle name.
    pub ui_source_sha1: Option<String>,
}

impl GenesisManifest {
    /// `CLASS_PATH` artifact names in manifest order (the `-cp` order).
    pub fn classpath_names(&self) -> Vec<&str> {
        self.artifacts
            .iter()
            .filter(|artifact| artifact.kind == ManifestArtifactKind::ClassPath)
            .map(|artifact| artifact.name.as_str())
            .collect()
    }

    /// `EXTERNAL_FILE` artifact names in manifest order.
    pub fn external_file_names(&self) -> Vec<&str> {
        self.artifacts
            .iter()
            .filter(|artifact| artifact.kind == ManifestArtifactKind::ExternalFile)
            .map(|artifact| artifact.name.as_str())
            .collect()
    }

    /// `natives/<hash>` name: SHA-1 over the sorted `name:sha1` lines of the
    /// NATIVES artifacts, first 16 hex chars (`research/43` §2).
    pub fn natives_dir_name(&self) -> Option<String> {
        let mut entries: Vec<String> = self
            .artifacts
            .iter()
            .filter(|artifact| artifact.kind == ManifestArtifactKind::Natives)
            .map(|artifact| format!("{}:{}", artifact.name, artifact.sha1))
            .collect();
        if entries.is_empty() {
            return None;
        }
        entries.sort();
        Some(crate::sha1::hex(entries.join("\n").as_bytes())[..16].to_string())
    }

    /// `<lunar_dir>/jre/<folderChecksum>/<executablePathInArchive>`.
    pub fn jre_executable_path(&self, lunar_dir: &Path) -> Option<PathBuf> {
        let checksum = self.jre_folder_checksum.as_deref()?;
        let executable = self.jre_executable.as_deref()?;
        let mut path = lunar_dir.join("jre").join(checksum);
        for part in executable.split(['/', '\\']).filter(|part| !part.is_empty()) {
            path.push(part);
        }
        Some(path)
    }
}

/// Parse a launch response. Requires at least one `CLASS_PATH` artifact;
/// everything else is optional.
pub fn parse_launch_manifest(value: &Value) -> Result<GenesisManifest> {
    let json_error = |detail: String| Error::Json {
        what: "launch manifest",
        detail,
    };
    let root = value
        .as_object()
        .ok_or_else(|| json_error("root is not an object".to_string()))?;
    let launch = root.get("launchTypeData").and_then(Value::as_object);
    let artifacts_json = launch
        .and_then(|launch| launch.get("artifacts"))
        .and_then(Value::as_array)
        .ok_or_else(|| json_error("launchTypeData.artifacts is missing".to_string()))?;

    let mut artifacts = Vec::with_capacity(artifacts_json.len());
    for (index, artifact) in artifacts_json.iter().enumerate() {
        let object = artifact
            .as_object()
            .ok_or_else(|| json_error(format!("artifacts[{index}] is not an object")))?;
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| json_error(format!("artifacts[{index}].name is missing")))?;
        let kind = object.get("type").and_then(Value::as_str).unwrap_or("");
        let sha1 = object.get("sha1").and_then(Value::as_str).unwrap_or("");
        artifacts.push(ManifestArtifact {
            name: name.to_string(),
            sha1: sha1.to_string(),
            kind: ManifestArtifactKind::from_wire(kind),
        });
    }
    if !artifacts
        .iter()
        .any(|artifact| artifact.kind == ManifestArtifactKind::ClassPath)
    {
        return Err(json_error("no CLASS_PATH artifacts".to_string()));
    }

    let jre = root.get("jre").and_then(Value::as_object);
    let jre_extra_arguments = jre
        .and_then(|jre| jre.get("extraArguments"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let jre_string = |key: &str| {
        jre.and_then(|jre| jre.get(key))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };

    Ok(GenesisManifest {
        main_class: launch
            .and_then(|launch| launch.get("mainClass"))
            .and_then(Value::as_str)
            .filter(|main| !main.is_empty())
            .map(str::to_string),
        artifacts,
        jre_extra_arguments,
        jre_folder_checksum: jre_string("folderChecksum"),
        jre_executable: jre_string("executablePathInArchive"),
        ui_source_sha1: root
            .get("ui")
            .and_then(|ui| ui.get("sourceSha1"))
            .and_then(Value::as_str)
            .filter(|sha1| !sha1.is_empty())
            .map(str::to_string),
    })
}

/// `Lunar Client Launcher v<version>`, the official User-Agent.
pub fn launch_user_agent() -> String {
    format!("Lunar Client Launcher v{LAUNCHER_VERSION}")
}

/// `1.8` -> `1.8.9` (the launch API's version spelling), anything else as given.
pub fn manifest_game_version(subversion: &str) -> String {
    if subversion == GENESIS_SUBVERSION {
        MANIFEST_GAME_VERSION.to_string()
    } else {
        subversion.to_string()
    }
}

/// JSON body of `POST /launcher/launch` for an accountless launch. `os` must
/// be [`MANIFEST_OS`]; the rest mirrors the official launcher's base fields
/// plus the profile fields the API accepts (`research/150` §4 item 5).
pub fn manifest_request_body(
    installation_id: &str,
    subversion: &str,
    os_release: &str,
) -> Value {
    json!({
        "hwid": "0",
        "hwid_private": "0",
        "installation_id": installation_id,
        "os": MANIFEST_OS,
        "os_release": os_release,
        "arch": MANIFEST_ARCH,
        "launcher_version": LAUNCHER_VERSION,
        "version": manifest_game_version(subversion),
        "branch": MANIFEST_BRANCH,
        "module": MANIFEST_MODULE,
        "launch_type": MANIFEST_LAUNCH_TYPE,
        "canary_preference": MANIFEST_CANARY_PREFERENCE,
        "args": [],
    })
}

/// Best-effort OS release string for the request body. Windows answers
/// `cmd /c ver` as `Microsoft Windows [Version 10.0.x]`; elsewhere the OS name.
pub fn host_os_release() -> String {
    #[cfg(windows)]
    {
        if let Ok(output) = Command::new("cmd").args(["/c", "ver"]).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(inner) = text.split('[').nth(1).and_then(|rest| rest.split(']').next()) {
                if let Some(release) = inner.split_whitespace().last() {
                    return release.to_string();
                }
            }
        }
        "unknown".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::consts::OS.to_string()
    }
}

/// `POST` the launch request and return the raw response JSON.
pub fn fetch_launch_manifest(body: &Value) -> Result<Value> {
    use std::io::Read;

    let http_error = |detail: String| Error::Http {
        url: LAUNCH_ENDPOINT.to_string(),
        detail,
    };
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(30))
        .build();
    let payload = serde_json::to_string(body).map_err(|error| Error::Json {
        what: "launch request",
        detail: error.to_string(),
    })?;
    let response = match agent
        .post(LAUNCH_ENDPOINT)
        .set("User-Agent", &launch_user_agent())
        .set("Content-Type", "application/json")
        .send_string(&payload)
    {
        Ok(response) => response,
        Err(ureq::Error::Status(status, response)) => {
            let detail = response.into_string().unwrap_or_default();
            return Err(http_error(format!("HTTP {status}: {detail}")));
        }
        Err(ureq::Error::Transport(error)) => return Err(http_error(error.to_string())),
    };
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_MANIFEST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::Io)?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(http_error(format!(
            "response is larger than {MAX_MANIFEST_BYTES} bytes"
        )));
    }
    serde_json::from_slice(&bytes).map_err(|error| Error::Json {
        what: "launch manifest",
        detail: error.to_string(),
    })
}

/// Load a manifest from a recorded JSON file, or fetch it from the API.
pub fn load_launch_manifest(
    request: &GenesisRequest,
    file: Option<&Path>,
) -> Result<GenesisManifest> {
    let value = match file {
        Some(path) => serde_json::from_slice(&std::fs::read(path)?).map_err(|error| Error::Json {
            what: "launch manifest file",
            detail: error.to_string(),
        })?,
        None => {
            let body = manifest_request_body(
                &request.installation_id,
                &request.subversion,
                &host_os_release(),
            );
            fetch_launch_manifest(&body)?
        }
    };
    parse_launch_manifest(&value)
}

/// Read-only install view built from a manifest instead of the file-name table.
/// The manifest names the artifacts; the on-disk layout is still the official
/// one under `~/.lunarclient`.
pub fn manifest_install(lunar_dir: &Path, manifest: &GenesisManifest) -> Result<GenesisInstall> {
    let multiver_dir = lunar_dir.join("offline").join("multiver");
    let natives_root = multiver_dir.join("natives");
    let named_natives = manifest.natives_dir_name().map(|name| natives_root.join(name));
    let natives_dir = match named_natives.clone() {
        Some(dir) if dir.is_dir() => dir,
        _ => select_natives_dir(&natives_root).or(named_natives).ok_or_else(|| {
            Error::Missing(format!(
                "no Lunar natives directory under {} (manifest names none and none is extracted)",
                natives_root.display()
            ))
        })?,
    };
    let ui_root = lunar_dir.join("ui");
    let named_ui = manifest
        .ui_source_sha1
        .as_ref()
        .map(|sha1| ui_root.join(sha1));
    let ui_dir = match named_ui.clone() {
        Some(dir) if dir.join("index.html").is_file() => dir,
        _ => select_ui_dir(&ui_root).or(named_ui).ok_or_else(|| {
            Error::Missing(format!(
                "no Lunar UI bundle (index.html) under {}",
                ui_root.display()
            ))
        })?,
    };
    Ok(GenesisInstall {
        lunar_dir: lunar_dir.to_path_buf(),
        multiver_dir: multiver_dir.clone(),
        natives_dir,
        ui_dir,
        textures_dir: lunar_dir.join("textures"),
        jit_dir: lunar_dir.join("jit"),
        profile_dir: lunar_dir.join("profiles").join(GENESIS_PROFILE),
        accounts_path: lunar_dir.join("settings").join("game").join("accounts.json"),
        classpath: manifest
            .classpath_names()
            .into_iter()
            .map(|name| multiver_dir.join(name))
            .collect(),
        external_files: manifest
            .external_file_names()
            .into_iter()
            .map(str::to_string)
            .collect(),
    })
}

/// One JVM argument from the manifest, with the Sentry filter neutralised.
pub fn rewrite_sentry_filter(argument: &str) -> String {
    if argument.starts_with(SENTRY_FILTER_PREFIX) {
        format!("{SENTRY_FILTER_PREFIX}{SENTRY_FILTER_ALL}")
    } else {
        argument.to_string()
    }
}

/// JVM prelude arguments from a manifest. The manifest's `extraArguments`
/// carry the version-specific GC/module flags, so they replace the fixed set
/// (kept only when the manifest has none); exact duplicates are dropped.
pub fn manifest_jvm_arguments(manifest: &GenesisManifest) -> Vec<String> {
    let source: Vec<String> = if manifest.jre_extra_arguments.is_empty() {
        GENESIS_JAVA_FLAGS.iter().map(|flag| flag.to_string()).collect()
    } else {
        manifest
            .jre_extra_arguments
            .iter()
            .map(|argument| rewrite_sentry_filter(argument))
            .collect()
    };
    let mut seen = Vec::new();
    for argument in source {
        if !seen.contains(&argument) {
            seen.push(argument);
        }
    }
    seen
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
    /// `--launchId`: per-launch identity the game echoes in the GameIPC
    /// handshake. Empty omits the argument.
    pub launch_id: String,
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
            launch_id: String::new(),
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
    if !req.launch_id.is_empty() {
        push(&mut args, "--launchId", &req.launch_id);
    }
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
    build_plan_with_manifest(req, None)
}

/// [`build_plan`] with an optional launch manifest. With one the artifact list,
/// natives/UI names and JRE flags come from the manifest; without one the local
/// install is discovered exactly as before.
pub fn build_plan_with_manifest(
    req: &GenesisRequest,
    manifest: Option<&GenesisManifest>,
) -> Result<GenesisPlan> {
    if req.account.username.is_empty() {
        return Err(Error::Missing("account username is empty".to_string()));
    }
    let install = match manifest {
        Some(manifest) => manifest_install(&req.lunar_dir, manifest)?,
        None => discover_for(&req.lunar_dir, &req.subversion)?,
    };
    // Explicit --java wins; then the manifest's JRE; then local discovery.
    let java = if req.java.is_none() {
        match manifest
            .and_then(|manifest| manifest.jre_executable_path(&req.lunar_dir))
            .filter(|path| path.is_file())
        {
            Some(java) => java,
            None => find_genesis_java(&req.lunar_dir, None)?,
        }
    } else {
        find_genesis_java(&req.lunar_dir, req.java.as_deref())?
    };
    let main_class = manifest
        .and_then(|manifest| manifest.main_class.clone())
        .unwrap_or_else(|| GENESIS_MAIN_CLASS.to_string());
    let assets_dir = req
        .assets_dir
        .clone()
        .unwrap_or_else(|| req.game_dir.join("assets"));

    let mut args: Vec<String> = Vec::new();
    args.push(format!("-Xms{}", req.xms.as_deref().unwrap_or(&req.xmx)));
    args.push(format!("-Xmx{}", req.xmx));
    match manifest {
        Some(manifest) => args.extend(manifest_jvm_arguments(manifest)),
        None => args.extend(GENESIS_JAVA_FLAGS.iter().map(|flag| flag.to_string())),
    }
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
    args.push(main_class.clone());
    args.extend(genesis_arguments(req, &install, &assets_dir));

    Ok(GenesisPlan {
        java,
        args,
        cwd: install.multiver_dir.clone(),
        main_class,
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
// GameIPC serve mode
// ---------------------------------------------------------------------------
//
// The game's check for "is the launcher open" is not a file or a process scan:
// `lirmqdabnqhqnc` (the GameIPC WebSocket client) is READY only once its
// `ws://127.0.0.1:<ipcPort>` connection is open, and `dvrteddoskzfmj` reports
// `launcher_not_open` when that client is null or not READY. The port comes
// from `--ipcPort` (Genesis argument, default 28190) and the handshake identity
// from `--installationId` / `--launchId`. So impersonating Lunar's launcher
// means: host the socket on that port, accept the `lc-handshake` upgrade, and
// answer the RPCs the game sends (auth refresh being the one the login needs).

/// Performs the Microsoft -> Xbox -> Minecraft token refresh for a Lunar
/// refresh token. Injected so tests never touch the network.
pub type RefreshProfile =
    dyn Fn(&str) -> std::result::Result<ojbs_accounts::auth::MinecraftProfile, String>
        + Send
        + Sync;

/// Installation id the real launcher keeps in
/// `~/.lunarclient/launcher-cache/installation-id`.
pub fn read_installation_id(lunar_dir: &Path) -> Option<String> {
    let path = lunar_dir.join("launcher-cache").join("installation-id");
    let text = std::fs::read_to_string(path).ok()?;
    let id = text.trim();
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

/// A per-launch id in the shape the real launcher uses (a UUID string),
/// deterministic for a given clock and pid.
pub fn new_launch_id(now: SystemTime, pid: u32) -> String {
    let nanos = now
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let mut state = nanos ^ (u64::from(pid) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    // Version 4 / RFC 4122 variant, like the UUIDs the real launcher logs.
    let high = (next() & !0x0000_f000) | 0x0000_4000;
    let low = (next() & !0xc000_0000_0000_0000) | 0x8000_0000_0000_0000;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        high >> 32,
        (high >> 16) & 0xffff,
        high & 0xffff,
        low >> 48,
        low & 0xffff_ffff_ffff
    )
}

/// Everything one GameIPC server needs.
#[derive(Clone)]
pub struct IpcServeConfig {
    /// Port to try first; `None` walks [`IPC_PORT_RANGE`], `Some(0)` is
    /// ephemeral. A busy preferred port falls back to the range.
    pub preferred_port: Option<u16>,
    /// Identity the game should present; accepted regardless, logged only.
    pub installation_id: String,
    /// Per-launch id passed to Genesis as `--launchId`.
    pub launch_id: String,
    /// Lunar's `accounts.json` (the store the game re-reads after a refresh).
    pub accounts_path: PathBuf,
    /// Token refresh used for `AuthService.RefreshAccount`.
    pub refresh: Arc<RefreshProfile>,
}

impl Default for IpcServeConfig {
    fn default() -> Self {
        Self {
            preferred_port: None,
            installation_id: String::new(),
            launch_id: String::new(),
            accounts_path: PathBuf::new(),
            refresh: Arc::new(|refresh_token| {
                ojbs_accounts::auth::profile_from_refresh_token(refresh_token)
                    .map_err(|error| error.to_string())
            }),
        }
    }
}

impl IpcServeConfig {
    pub fn new(accounts_path: impl Into<PathBuf>) -> Self {
        Self {
            accounts_path: accounts_path.into(),
            ..Self::default()
        }
    }
}

/// Values shared by every connection of one server.
#[derive(Clone)]
struct IpcServeContext {
    accounts_path: PathBuf,
    installation_id: String,
    launch_id: String,
    port: u16,
}

type StreamRegistry = Arc<Mutex<Vec<(u64, std::net::TcpStream)>>>;

/// A running GameIPC launcher-side server. Dropping it stops the accept thread
/// and closes every game connection.
pub struct IpcServe {
    port: u16,
    installation_id: String,
    launch_id: String,
    stop: Arc<AtomicBool>,
    registry: StreamRegistry,
    accept: Option<std::thread::JoinHandle<()>>,
    logs: mpsc::Receiver<String>,
}

impl IpcServe {
    /// Bind (preferred port, then the range) and start accepting.
    pub fn start(config: IpcServeConfig) -> std::result::Result<Self, GameIpcError> {
        let server = GameWebSocketServer::bind_preferred(
            config.preferred_port,
            IPC_PORT_RANGE,
            WebSocketConfig {
                read_timeout: IPC_READ_TIMEOUT,
                ..WebSocketConfig::default()
            },
        )?;
        let port = server.local_addr()?.port();
        let (log, logs) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let registry: StreamRegistry = Arc::new(Mutex::new(Vec::new()));
        let context = IpcServeContext {
            accounts_path: config.accounts_path,
            installation_id: config.installation_id.clone(),
            launch_id: config.launch_id.clone(),
            port,
        };
        let accept = {
            let stop = Arc::clone(&stop);
            let registry = Arc::clone(&registry);
            let refresh = Arc::clone(&config.refresh);
            std::thread::Builder::new()
                .name("gameipc-serve".to_string())
                .spawn(move || accept_loop(server, context, refresh, log, stop, registry))
                .map_err(GameIpcError::Io)?
        };
        Ok(Self {
            port,
            installation_id: config.installation_id,
            launch_id: config.launch_id,
            stop,
            registry,
            accept: Some(accept),
            logs,
        })
    }

    /// Port the socket is bound to (the value handed to Genesis).
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn installation_id(&self) -> &str {
        &self.installation_id
    }

    pub fn launch_id(&self) -> &str {
        &self.launch_id
    }

    /// Log lines produced since the last drain.
    pub fn drain_logs(&self) -> Vec<String> {
        self.logs.try_iter().collect()
    }

    /// Stop accepting, close every connection and join the accept thread.
    pub fn stop(&mut self) {
        if self.accept.is_none() {
            return;
        }
        self.stop.store(true, Ordering::SeqCst);
        for (_, stream) in self.registry.lock().unwrap().drain(..) {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
    }
}

impl Drop for IpcServe {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(
    server: GameWebSocketServer,
    context: IpcServeContext,
    refresh: Arc<RefreshProfile>,
    log: mpsc::Sender<String>,
    stop: Arc<AtomicBool>,
    registry: StreamRegistry,
) {
    let _ = server.set_nonblocking(true);
    let _ = log.send(format!(
        "gameipc     listening on ws://127.0.0.1:{} (launchId={} installationId={})",
        context.port, context.launch_id, context.installation_id
    ));
    let mut next_id = 0u64;
    while !stop.load(Ordering::SeqCst) {
        match server.accept_stream() {
            Ok(stream) => {
                let id = next_id;
                next_id += 1;
                if let Ok(clone) = stream.try_clone() {
                    registry.lock().unwrap().push((id, clone));
                }
                let mut connection = match server.upgrade(stream) {
                    Ok(connection) => connection,
                    Err(error) => {
                        registry.lock().unwrap().retain(|(entry, _)| *entry != id);
                        let _ = log.send(format!("gameipc     upgrade failed: {error}"));
                        continue;
                    }
                };
                let _ = connection.set_read_timeout(IPC_READ_TIMEOUT);
                let identity = connection.handshake().clone();
                let _ = log.send(format!(
                    "gameipc     game connected (launchId={} installationId={} pid={})",
                    identity.launch_id, identity.installation_id, identity.process_id
                ));
                // Lunar's launcher closes 4401 on an installation-id mismatch.
                // We accept any id (Genesis may not forward ours) but say so.
                if !context.installation_id.is_empty()
                    && identity.installation_id != context.installation_id
                {
                    let _ = log.send(format!(
                        "gameipc     note: game installationId {} differs from ours {}",
                        identity.installation_id, context.installation_id
                    ));
                }
                let context = context.clone();
                let refresh = Arc::clone(&refresh);
                let log = log.clone();
                let stop = Arc::clone(&stop);
                let registry = Arc::clone(&registry);
                std::thread::spawn(move || {
                    let mut handler = LauncherIpcHandler {
                        context,
                        refresh,
                        log: log.clone(),
                    };
                    let result = connection.serve(&mut handler, &stop);
                    if let Err(error) = &result {
                        let _ = log.send(format!("gameipc     connection ended: {error}"));
                    }
                    registry.lock().unwrap().retain(|(entry, _)| *entry != id);
                });
            }
            Err(GameIpcError::Io(error))
                if error.kind() == std::io::ErrorKind::WouldBlock =>
            {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(GameIpcError::Timeout) => continue,
            Err(error) => {
                let _ = log.send(format!("gameipc     accept: {error}"));
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
    let _ = log.send("gameipc     stopped".to_string());
}

/// The launcher half of GameIPC: answers the game's RPCs.
struct LauncherIpcHandler {
    context: IpcServeContext,
    refresh: Arc<RefreshProfile>,
    log: mpsc::Sender<String>,
}

impl LauncherIpcHandler {
    fn log(&self, line: String) {
        let _ = self.log.send(format!("gameipc     {line}"));
    }

    fn dispatch(&self, request: &crate::game_ipc::messages::LauncherboundIpcMessage) -> Vec<u8> {
        let service = request.service.rsplit('.').next().unwrap_or(&request.service);
        let method = if request.method.is_empty() {
            request.full_method.rsplit('/').next().unwrap_or("")
        } else {
            request.method.as_str()
        };
        match (service, method) {
            ("AuthService", "RefreshAccount") => self.refresh_account(&request.input),
            ("AuthService", "AddAccount") => self.add_account(),
            ("PromotionService", "CheckPendingPromotion") => {
                CheckPendingPromotionResponse::default().encode()
            }
            ("TebexService", "CheckTebexCapabilities") => {
                CheckTebexCapabilitiesResponse::default().encode()
            }
            ("PayNowService", "CheckPayNowCapabilities") => {
                CheckPayNowCapabilitiesResponse::default().encode()
            }
            ("LocationService", "UpdateFocus") => UpdateFocusResponse::default().encode(),
            ("LocationService", "UpdateLocation") => UpdateLocationResponse::default().encode(),
            ("ChatService", "ReceiveMessage") => ReceiveMessageResponse::default().encode(),
            ("BrowserService", "OpenUrl") => {
                let url = OpenUrlRequest::decode(&request.input)
                    .map(|open| redacted_url(&open.url))
                    .unwrap_or_default();
                self.log(format!("browser request for {url}"));
                OpenUrlResponse::default().encode()
            }
            ("LaunchService", "LaunchGame") => {
                self.log("launch requested from the game".to_string());
                LaunchGameResponse::default().encode()
            }
            ("StyngrRadioService", "FetchState") => FetchStateResponse::default().encode(),
            ("StyngrRadioService", "FetchPlaylists") => {
                FetchPlaylistsResponse::default().encode()
            }
            // Every other Styngr reply is an empty message.
            ("StyngrRadioService", _) => Vec::new(),
            _ => {
                self.log(format!("unknown request {service}/{method}"));
                Vec::new()
            }
        }
    }

    /// `AuthService.RefreshAccount`: rotate the stored token and write it back
    /// so the game re-reads a fresh `accounts.json`. Tokens never reach a log.
    fn refresh_account(&self, input: &[u8]) -> Vec<u8> {
        let request = RefreshAccountRequest::decode(input).unwrap_or_default();
        let fail = |error: RefreshAccountError, detail: String| {
            self.log(format!("auth refresh failed: {detail}"));
            RefreshAccountResponse {
                success: false,
                error: error.as_i32(),
            }
            .encode()
        };
        let mut store = match ojbs_accounts::lunar::LunarStore::load(&self.context.accounts_path) {
            Ok(store) => store,
            Err(error) => {
                return fail(
                    RefreshAccountError::Unspecified,
                    format!("accounts.json unreadable: {error}"),
                )
            }
        };
        if store.accounts().is_empty() {
            return fail(
                RefreshAccountError::AccountsFileEmpty,
                "accounts.json has no accounts".to_string(),
            );
        }
        let account = match &request.uuid {
            Some(uuid) => {
                let query = format!("{:016x}{:016x}", uuid.high64, uuid.low64);
                match store.resolve(&query) {
                    Ok(account) => account,
                    Err(_) => {
                        return fail(
                            RefreshAccountError::Unspecified,
                            "the requested account is not in accounts.json".to_string(),
                        )
                    }
                }
            }
            None => {
                let active = store
                    .active_local_id()
                    .and_then(|id| store.resolve(&id).ok());
                match active {
                    Some(account) => account,
                    None => {
                        return fail(
                            RefreshAccountError::Unspecified,
                            "no active account".to_string(),
                        )
                    }
                }
            }
        };
        if account.refresh_token.trim().is_empty() {
            return fail(
                RefreshAccountError::MissingRefreshToken,
                format!("{} has no refresh token", account.display_name()),
            );
        }
        match (self.refresh)(&account.refresh_token) {
            Ok(profile) => match crate::refresh::apply_profile(&mut store, &account, &profile) {
                Ok(updated) => match store.save() {
                    Ok(()) => {
                        self.log(format!("auth refreshed for {}", updated.display_name()));
                        RefreshAccountResponse {
                            success: true,
                            error: 0,
                        }
                        .encode()
                    }
                    Err(error) => fail(
                        RefreshAccountError::Unspecified,
                        format!("saving accounts.json failed: {error}"),
                    ),
                },
                Err(error) => fail(RefreshAccountError::Unspecified, error),
            },
            Err(error) => fail(
                RefreshAccountError::Unspecified,
                format!("refresh for {} failed: {error}", account.display_name()),
            ),
        }
    }

    /// `AuthService.AddAccount`: there is no interactive Microsoft popup in
    /// serve mode, so this only succeeds when an account is already usable.
    fn add_account(&self) -> Vec<u8> {
        let response = match ojbs_accounts::lunar::LunarStore::load(&self.context.accounts_path) {
            Ok(store) if store.active_local_id().is_some() => AddAccountResponse {
                success: true,
                error: 0,
            },
            Ok(store) if store.accounts().len() == 1 => {
                let mut store = store;
                let local_id = store.accounts()[0].local_id.clone();
                match store
                    .set_active_local_id(&local_id)
                    .and_then(|()| store.save())
                {
                    Ok(()) => AddAccountResponse {
                        success: true,
                        error: 0,
                    },
                    Err(error) => {
                        self.log(format!("activating the only account failed: {error}"));
                        AddAccountResponse {
                            success: false,
                            error: AddAccountError::Unspecified.as_i32(),
                        }
                    }
                }
            }
            Ok(_) => {
                self.log("add account: no active account and no Microsoft popup".to_string());
                AddAccountResponse {
                    success: false,
                    error: AddAccountError::Unspecified.as_i32(),
                }
            }
            Err(error) => {
                self.log(format!("accounts.json unreadable: {error}"));
                AddAccountResponse {
                    success: false,
                    error: AddAccountError::Unspecified.as_i32(),
                }
            }
        };
        response.encode()
    }
}

impl GameIpcWebSocketHandler for LauncherIpcHandler {
    fn on_request(
        &mut self,
        request: &crate::game_ipc::messages::LauncherboundIpcMessage,
    ) -> Vec<Outbound> {
        vec![Outbound::Response {
            request_id: request.request_id.clone(),
            output: self.dispatch(request),
        }]
    }

    fn on_disconnected(&mut self) {
        self.log("game disconnected".to_string());
    }
}

/// Host part of a URL only: query strings can carry tokens.
fn redacted_url(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            format!("{scheme}://{host}")
        }
        None => url.split(['?', '#']).next().unwrap_or("").to_string(),
    }
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

/// `ojbs-launch genesis` flags. `main.rs` parses its own global flags; this is
/// the sub-command's own set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenesisCli {
    pub dry_run: bool,
    /// Host GameIPC for the game (default). `--no-serve-ipc` turns it off.
    pub serve_ipc: bool,
    /// Preferred GameIPC port; `None` walks the 28190-28219 range.
    pub ipc_port: Option<u16>,
    /// Build the argv from Lunar's launch manifest instead of local discovery.
    pub manifest: bool,
    /// Recorded manifest JSON (`--manifest-file`); implies manifest mode.
    pub manifest_file: Option<PathBuf>,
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

impl Default for GenesisCli {
    fn default() -> Self {
        Self {
            dry_run: false,
            serve_ipc: true,
            ipc_port: None,
            manifest: false,
            manifest_file: None,
            agent: None,
            agent_options: None,
            java: None,
            server: None,
            keep_accounts: false,
            username: None,
            uuid: None,
            access_token: None,
            game_dir: None,
            lunar_dir: None,
            xmx: None,
            width: None,
            height: None,
            fullscreen: false,
            extra_jvm_args: Vec::new(),
        }
    }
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
                "--serve-ipc" => cli.serve_ipc = true,
                "--no-serve-ipc" => cli.serve_ipc = false,
                "--ipc-port" => {
                    cli.ipc_port = Some(
                        value("--ipc-port")?
                            .parse::<u16>()
                            .map_err(|_| "--ipc-port needs an integer 0-65535".to_string())?,
                    )
                }
                "--manifest" => cli.manifest = true,
                "--no-manifest" => {
                    cli.manifest = false;
                    cli.manifest_file = None;
                }
                "--manifest-file" => {
                    cli.manifest_file = Some(PathBuf::from(value("--manifest-file")?));
                    cli.manifest = true;
                }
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
        if let Some(port) = self.ipc_port {
            request.ipc_port = port;
        }
        request
    }

    pub fn usage() -> &'static str {
        "ojbs-launch genesis [--dry-run] [--serve-ipc|--no-serve-ipc] [--ipc-port <port>]\n\
         \x20                   [--manifest|--no-manifest] [--manifest-file <json>]\n\
         \x20                   [--agent <dll>] [--agent-options <opts>]\n\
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
    let mut request = cli.to_request(&lunar_dir, &game_dir);

    // Identity the game will echo in its GameIPC handshake. The real launcher
    // passes the id from its cache; `not specified` is what it sends when it
    // has none.
    if request.installation_id == NOT_SPECIFIED || request.installation_id.trim().is_empty() {
        if let Some(id) = read_installation_id(&lunar_dir) {
            request.installation_id = id;
        }
    }

    // Host GameIPC before the game starts so the port handed to Genesis is the
    // one actually bound. The game reports "launcher not open" until this
    // WebSocket is READY.
    let mut serve = None;
    if cli.serve_ipc && !cli.dry_run {
        request.launch_id = new_launch_id(SystemTime::now(), std::process::id());
        let config = IpcServeConfig {
            preferred_port: cli.ipc_port,
            installation_id: request.installation_id.clone(),
            launch_id: request.launch_id.clone(),
            accounts_path: ojbs_accounts::lunar::accounts_path(&lunar_dir),
            ..IpcServeConfig::default()
        };
        let started = IpcServe::start(config).map_err(|error| format!("gameipc serve: {error}"))?;
        request.ipc_port = started.port();
        log(&format!(
            "gameipc     serving on ws://127.0.0.1:{}",
            started.port()
        ));
        serve = Some(started);
    } else if cli.serve_ipc {
        // Dry run: nothing is bound, show the port the real run would prefer.
        request.ipc_port = cli.ipc_port.unwrap_or(DEFAULT_IPC_PORT);
    }

    // Manifest mode is opt-in; a failed load logs and falls back to local
    // discovery so a stale recording or a down API never blocks a launch.
    let manifest = if cli.manifest || cli.manifest_file.is_some() {
        match load_launch_manifest(&request, cli.manifest_file.as_deref()) {
            Ok(manifest) => {
                log(&format!(
                    "manifest    {} artifacts from {}",
                    manifest.artifacts.len(),
                    cli.manifest_file
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| LAUNCH_ENDPOINT.to_string())
                ));
                Some(manifest)
            }
            Err(error) => {
                log(&format!(
                    "manifest    {error}; falling back to local discovery"
                ));
                None
            }
        }
    } else {
        None
    };

    let plan =
        build_plan_with_manifest(&request, manifest.as_ref()).map_err(|error| error.to_string())?;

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
    let status = match serve.as_ref() {
        // Poll so IPC log lines stream while the game runs.
        Some(serve) => loop {
            for line in serve.drain_logs() {
                log(&line);
            }
            if !child.is_running().map_err(|error| format!("wait: {error}"))? {
                break child.wait().map_err(|error| format!("wait: {error}"))?;
            }
            std::thread::sleep(Duration::from_millis(100));
        },
        None => child.wait().map_err(|error| format!("wait: {error}"))?,
    };
    if let Some(mut serve) = serve.take() {
        serve.stop();
        for line in serve.drain_logs() {
            log(&line);
        }
    }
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
        request.launch_id = "launch-123".to_string();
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
            "--launchId".into(),
            "launch-123".into(),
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

    // -- launch manifest ------------------------------------------------------

    /// CLASS_PATH artifact names, deliberately not in Lunar's usual order so
    /// the test proves the manifest order is followed.
    const MANIFEST_JARS: &[&str] = &[
        "legacy-0.1.0-SNAPSHOT-all-nomappings.jar",
        "lunar-platform-mappings-v1_8.jar",
        "genesis-0.1.0-SNAPSHOT-all.jar",
        "lunar.jar",
    ];

    /// Synthetic launch response shaped like the API's (fields from the
    /// installed 3.8.9 launcher's consumer). No real hashes or URLs.
    fn manifest_fixture() -> Value {
        json!({
            "launcherVersion": "3.8.9",
            "canaryToken": "control",
            "launchTypeData": {
                "mainClass": GENESIS_MAIN_CLASS,
                "artifacts": [
                    {"name": MANIFEST_JARS[0], "type": "CLASS_PATH", "sha1": "aa01", "url": "https://cdn.invalid/legacy.jar"},
                    {"name": "OptiFine_v1_8.jar", "type": "EXTERNAL_FILE", "sha1": "aa02", "url": "https://cdn.invalid/optifine.jar"},
                    {"name": "natives-win-x64.zip", "type": "NATIVES", "sha1": "bb01"},
                    {"name": MANIFEST_JARS[1], "type": "CLASS_PATH", "sha1": "aa03"},
                    {"name": "weave-agent.jar", "type": "JAVAAGENT", "sha1": "cc01"},
                    {"name": "ul-natives-x86-win.zip", "type": "NATIVES", "sha1": "bb02"},
                    {"name": MANIFEST_JARS[2], "type": "CLASS_PATH", "sha1": "aa04"},
                    {"name": MANIFEST_JARS[3], "type": "CLASS_PATH", "sha1": "aa05"},
                ],
            },
            "jre": {
                "extraArguments": [
                    "-XX:+UseG1GC",
                    "-XX:G1HeapRegionSize=32M",
                    "-Dichor.filteredGenesisSentries=com.moonsworth.lunar.genesis",
                    "--add-opens",
                    "java.base/java.lang=ALL-UNNAMED",
                ],
                "folderChecksum": "c4515e20deadbeef",
                "executablePathInArchive": "zulu17.70.201-ca-jre17.0.21.1-win_x64/bin/javaw.exe",
                "download": {"url": "https://cdn.invalid/jre.zip"},
            },
            "ui": {"sourceSha1": "abc123", "sourceUrl": "https://cdn.invalid/ui.zip"},
            "textures": {
                "indexUrl": "https://cdn.invalid/tex",
                "indexSha1": "dd01",
                "baseUrl": "https://cdn.invalid/",
            },
        })
    }

    #[test]
    fn manifest_parses_artifacts_and_jre_fields() {
        let manifest = parse_launch_manifest(&manifest_fixture()).unwrap();
        assert_eq!(manifest.main_class.as_deref(), Some(GENESIS_MAIN_CLASS));
        assert_eq!(manifest.classpath_names(), MANIFEST_JARS.to_vec());
        assert_eq!(manifest.external_file_names(), vec!["OptiFine_v1_8.jar"]);
        // sha1(sorted "natives-win-x64.zip:bb01\nul-natives-x86-win.zip:bb02")[:16]
        assert_eq!(manifest.natives_dir_name().as_deref(), Some("b12797a5b4fccd18"));
        assert_eq!(manifest.jre_folder_checksum.as_deref(), Some("c4515e20deadbeef"));
        assert_eq!(manifest.ui_source_sha1.as_deref(), Some("abc123"));
        assert_eq!(manifest.jre_extra_arguments.len(), 5);
        assert!(manifest
            .artifacts
            .iter()
            .any(|artifact| artifact.kind
                == ManifestArtifactKind::Other("JAVAAGENT".to_string())));
    }

    #[test]
    fn manifest_rejects_missing_or_empty_artifacts() {
        assert!(parse_launch_manifest(&json!({})).is_err());
        assert!(parse_launch_manifest(&json!({"launchTypeData": {"artifacts": []}})).is_err());
        assert!(parse_launch_manifest(
            &json!({"launchTypeData": {"artifacts": [{"name": "n.zip", "type": "NATIVES"}]}})
        )
        .is_err());
        assert!(parse_launch_manifest(
            &json!({"launchTypeData": {"artifacts": [{"type": "CLASS_PATH"}]}})
        )
        .is_err());
        assert!(parse_launch_manifest(
            &json!({"launchTypeData": {"artifacts": [{"name": "lunar.jar", "type": "CLASS_PATH"}]}})
        )
        .is_ok());
    }

    #[test]
    fn manifest_request_body_is_the_win32_offline_shape() {
        let body = manifest_request_body("install-1", "1.8", "10.0.26100.2314");
        assert_eq!(body["os"], "win32", "`windows` is rejected NO_JRE_FOUND");
        assert_eq!(body["arch"], "x64");
        assert_eq!(body["launch_type"], "OFFLINE");
        assert_eq!(body["canary_preference"], "OPT_IN");
        assert_eq!(body["module"], "lunar");
        assert_eq!(body["branch"], "master");
        assert_eq!(body["version"], "1.8.9");
        assert_eq!(body["installation_id"], "install-1");
        assert_eq!(body["os_release"], "10.0.26100.2314");
        assert_eq!(body["launcher_version"], LAUNCHER_VERSION);
        assert_eq!(body["args"], json!([]));
        // A non-1.8 subversion is sent as given.
        assert_eq!(manifest_request_body("id", "1.21.4", "x")["version"], "1.21.4");
    }

    #[test]
    fn manifest_jvm_arguments_rewrite_the_sentry_filter() {
        let manifest = parse_launch_manifest(&manifest_fixture()).unwrap();
        let args = manifest_jvm_arguments(&manifest);
        assert_eq!(args[0], "-XX:+UseG1GC");
        assert!(args.contains(&"-XX:G1HeapRegionSize=32M".to_string()));
        assert!(args.contains(&"-Dichor.filteredGenesisSentries=.*".to_string()));
        assert!(!args.iter().any(|argument| argument.contains("com.moonsworth")));
        assert_eq!(
            args.iter()
                .filter(|argument| argument.starts_with(SENTRY_FILTER_PREFIX))
                .count(),
            1
        );
        // No manifest arguments: the fixed G1 set is the fallback.
        let fallback: Vec<String> = GENESIS_JAVA_FLAGS.iter().map(|flag| flag.to_string()).collect();
        assert_eq!(manifest_jvm_arguments(&GenesisManifest::default()), fallback);
    }

    #[test]
    fn manifest_builds_the_argv_from_its_artifacts() {
        let base = temp_dir("manifest-plan");
        let root = base.join(".lunarclient");
        let manifest = parse_launch_manifest(&manifest_fixture()).unwrap();
        let natives = j(&root, "offline/multiver/natives/b12797a5b4fccd18");
        write(&natives.join("lwjgl64.dll"), b"stub");
        write(&j(&root, "ui/abc123/index.html"), b"<html></html>");
        let jre = j(
            &root,
            "jre/c4515e20deadbeef/zulu17.70.201-ca-jre17.0.21.1-win_x64/bin/javaw.exe",
        );
        write(&jre, b"stub");
        let mut request =
            GenesisRequest::new(root.clone(), base.join("game"), offline_account());
        let plan = build_plan_with_manifest(&request, Some(&manifest)).unwrap();

        let multiver = j(&root, "offline/multiver");
        let expected: Vec<PathBuf> = MANIFEST_JARS.iter().map(|name| multiver.join(name)).collect();
        assert_eq!(plan.classpath, expected, "manifest order, not the local table");
        assert_eq!(plan.java, jre);
        assert_eq!(plan.natives_dir, natives);
        assert_eq!(plan.ui_dir, j(&root, "ui/abc123"));
        assert_eq!(plan.cwd, multiver);
        let flag = |name: &str| -> String {
            let index = plan.args.iter().position(|arg| arg == name).unwrap();
            plan.args[index + 1].clone()
        };
        assert_eq!(flag("--ichorClassPath"), MANIFEST_JARS.join(","));
        assert_eq!(flag("--ichorExternalFiles"), "OptiFine_v1_8.jar");
        assert_eq!(flag("--webosrDir"), natives.display().to_string());
        assert_eq!(flag("--uiDir"), j(&root, "ui/abc123").display().to_string());
        assert_eq!(flag("--texturesDir"), j(&root, "textures").display().to_string());
        assert_eq!(flag("--jitDir"), j(&root, "jit").display().to_string());
        assert!(plan
            .args
            .contains(&"-Dichor.filteredGenesisSentries=.*".to_string()));
        assert!(
            !plan.args.contains(&"-XX:+OptimizeStringConcat".to_string()),
            "manifest flags replace the fixed set"
        );

        // Explicit --java still wins over the manifest JRE.
        request.java = Some(j(&root, "jre/other/bin/javaw.exe"));
        write(&j(&root, "jre/other/bin/javaw.exe"), b"stub");
        let plan = build_plan_with_manifest(&request, Some(&manifest)).unwrap();
        assert_eq!(plan.java, j(&root, "jre/other/bin/javaw.exe"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn manifest_file_drives_a_dry_run_and_bad_files_fall_back() {
        let base = temp_dir("manifest-cli");
        let root = fake_install("manifest-cli");
        write(
            &j(&root, "offline/multiver/natives/b12797a5b4fccd18/lwjgl64.dll"),
            b"stub",
        );
        let file = base.join("manifest.json");
        write(&file, &serde_json::to_vec_pretty(&manifest_fixture()).unwrap());

        let cli = GenesisCli {
            dry_run: true,
            manifest_file: Some(file),
            ..Default::default()
        };
        let mut lines = Vec::new();
        let run = execute(&cli, &root, &base.join("game"), &mut |line| {
            lines.push(line.to_string())
        })
        .unwrap();
        assert!(lines
            .iter()
            .any(|line| line.starts_with("manifest    ") && !line.contains("falling back")));
        assert_eq!(
            run.plan.classpath[0],
            j(&root, "offline/multiver/legacy-0.1.0-SNAPSHOT-all-nomappings.jar")
        );

        // Missing and malformed recordings both fall back to local discovery.
        let bad = base.join("bad.json");
        write(&bad, b"{ not json");
        for path in [base.join("absent.json"), bad] {
            let cli = GenesisCli {
                dry_run: true,
                manifest: true,
                manifest_file: Some(path.clone()),
                ..Default::default()
            };
            let mut lines = Vec::new();
            let run = execute(&cli, &root, &base.join("game"), &mut |line| {
                lines.push(line.to_string())
            })
            .unwrap();
            assert!(
                lines
                    .iter()
                    .any(|line| line.contains("falling back to local discovery")),
                "{}",
                path.display()
            );
            assert!(run
                .plan
                .classpath
                .iter()
                .any(|entry| entry.ends_with("lunar.jar")));
        }
        let _ = std::fs::remove_dir_all(&base);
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
                "--no-serve-ipc",
                "--ipc-port",
                "28191",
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
                "--manifest",
                "--manifest-file",
                "C:/manifest.json",
            ]
            .iter()
            .map(|s| s.to_string()),
        )
        .unwrap();
        assert!(cli.dry_run);
        assert!(!cli.serve_ipc);
        assert_eq!(cli.ipc_port, Some(28191));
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
        assert!(cli.manifest);
        assert_eq!(cli.manifest_file, Some(PathBuf::from("C:/manifest.json")));

        // --no-manifest is last-wins and clears the recording.
        let cleared = GenesisCli::parse(
            ["--manifest-file", "C:/m.json", "--no-manifest"]
                .iter()
                .map(|s| s.to_string()),
        )
        .unwrap();
        assert!(!cleared.manifest);
        assert_eq!(cleared.manifest_file, None);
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
        assert!(cli.serve_ipc, "IPC serve mode is on by default");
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
            serve_ipc: false,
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

    // -- GameIPC serve mode ---------------------------------------------------

    use crate::game_ipc::common::Uuid;
    use crate::game_ipc::messages::{
        GameboundIpcMessage, Handshake, IpcRpcResponse, LauncherboundIpcMessage,
    };
    use crate::game_ipc::services::{RpcCall, Service};
    use crate::game_ipc::websocket::{
        base64_encode, WebSocketStream, WsMessage,
    };

    /// A synthetic Lunar accounts file. The tokens are made-up strings, never
    /// real credentials, so nothing here can leak a real secret.
    fn synthetic_accounts(path: &Path, with_refresh: bool) {
        let root = json!({
            "activeAccountLocalId": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "accounts": {
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa": {
                    "accessToken": "synthetic-access",
                    "accessTokenExpiresAt": "2000-01-01T00:00:00.000Z",
                    "localId": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "minecraftProfile": {
                        "id": "0123456789abcdef0123456789abcdef",
                        "name": "TestPlayer"
                    },
                    "refreshToken": if with_refresh { "M.C_synthetic_refresh" } else { "" },
                    "type": "Xbox",
                    "username": "TestPlayer"
                }
            }
        });
        write(path, root.to_string().as_bytes());
    }

    fn synthetic_profile() -> ojbs_accounts::auth::MinecraftProfile {
        ojbs_accounts::auth::MinecraftProfile {
            name: "TestPlayer".to_string(),
            uuid: "0123456789abcdef0123456789abcdef".to_string(),
            access_token: "fresh-synthetic".to_string(),
            refresh_token: "M.C_rotated_synthetic".to_string(),
        }
    }

    fn test_handler(
        accounts_path: &Path,
        refresh: Arc<RefreshProfile>,
    ) -> (LauncherIpcHandler, mpsc::Receiver<String>) {
        let (log, logs) = mpsc::channel();
        (
            LauncherIpcHandler {
                context: IpcServeContext {
                    accounts_path: accounts_path.to_path_buf(),
                    installation_id: "install-xyz".to_string(),
                    launch_id: "launch-abc".to_string(),
                    port: 0,
                },
                refresh,
                log,
            },
            logs,
        )
    }

    fn refresh_request() -> LauncherboundIpcMessage {
        let request = RefreshAccountRequest {
            uuid: Some(Uuid {
                high64: 0x0123_4567_89ab_cdef,
                low64: 0x0123_4567_89ab_cdef,
            }),
        };
        RpcCall::new(Service::Auth, "RefreshAccount", &request).to_message(b"req-1")
    }

    #[test]
    fn installation_id_is_read_from_the_launcher_cache() {
        let dir = temp_dir("installation-id");
        assert_eq!(read_installation_id(&dir), None);
        write(&dir.join("launcher-cache/installation-id"), b"  670d0523-f185-43d4-9f77-ef16b06e46ae \n");
        assert_eq!(
            read_installation_id(&dir).as_deref(),
            Some("670d0523-f185-43d4-9f77-ef16b06e46ae")
        );
        write(&dir.join("launcher-cache/installation-id"), b"   \n");
        assert_eq!(read_installation_id(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn launch_id_is_stable_per_input_and_looks_like_an_id() {
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let a = new_launch_id(now, 1234);
        assert_eq!(a, new_launch_id(now, 1234));
        assert_ne!(a, new_launch_id(now, 4321));
        assert_ne!(a, new_launch_id(now + Duration::from_secs(1), 1234));
        assert_eq!(a.len(), 36);
        assert_eq!(a.matches('-').count(), 4);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    }

    #[test]
    fn ipc_port_discovery_walks_the_range_when_the_first_is_busy() {
        let occupied = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let busy = occupied.local_addr().unwrap().port();
        let range = busy..=busy.saturating_add(20);
        let server = GameWebSocketServer::bind_preferred(
            Some(busy),
            range.clone(),
            WebSocketConfig::default(),
        )
        .unwrap();
        let chosen = server.local_addr().unwrap().port();
        assert_ne!(chosen, busy);
        assert!(range.contains(&chosen));
    }

    #[test]
    fn auth_refresh_rotates_the_synthetic_accounts_file() {
        let dir = temp_dir("serve-auth");
        let accounts = dir.join("accounts.json");
        synthetic_accounts(&accounts, true);
        let (handler, _logs) = test_handler(&accounts, Arc::new(|_| Ok(synthetic_profile())));

        let output = handler.dispatch(&refresh_request());
        let response = RefreshAccountResponse::decode(&output).unwrap();
        assert!(response.success);
        assert_eq!(response.error, 0);

        // The game re-reads accounts.json: the rotated values must be on disk.
        let store = ojbs_accounts::lunar::LunarStore::load(&accounts).unwrap();
        let saved = store
            .resolve("0123456789abcdef0123456789abcdef")
            .unwrap();
        assert_eq!(saved.access_token, "fresh-synthetic");
        assert_eq!(saved.refresh_token, "M.C_rotated_synthetic");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn auth_refresh_reports_the_documented_errors() {
        let dir = temp_dir("serve-auth-errors");
        let accounts = dir.join("accounts.json");

        synthetic_accounts(&accounts, false);
        let (handler, _logs) = test_handler(&accounts, Arc::new(|_| Ok(synthetic_profile())));
        let response = RefreshAccountResponse::decode(&handler.dispatch(&refresh_request())).unwrap();
        assert!(!response.success);
        assert_eq!(response.error, RefreshAccountError::MissingRefreshToken.as_i32());

        write(&accounts, br#"{"accounts":{}}"#);
        let (handler, _logs) = test_handler(&accounts, Arc::new(|_| Ok(synthetic_profile())));
        let response = RefreshAccountResponse::decode(&handler.dispatch(&refresh_request())).unwrap();
        assert!(!response.success);
        assert_eq!(response.error, RefreshAccountError::AccountsFileEmpty.as_i32());

        // A failing refresh is reported, not panicked on.
        synthetic_accounts(&accounts, true);
        let (handler, _logs) =
            test_handler(&accounts, Arc::new(|_| Err("synthetic failure".to_string())));
        let response = RefreshAccountResponse::decode(&handler.dispatch(&refresh_request())).unwrap();
        assert!(!response.success);
        assert_eq!(response.error, RefreshAccountError::Unspecified.as_i32());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_service_gets_an_empty_reply() {
        let dir = temp_dir("serve-unknown");
        let accounts = dir.join("accounts.json");
        synthetic_accounts(&accounts, true);
        let (handler, logs) = test_handler(&accounts, Arc::new(|_| Ok(synthetic_profile())));
        let request = LauncherboundIpcMessage {
            request_id: b"req-9".to_vec(),
            service: "lunarclient.gameipc.mystery.v1.MysteryService".to_string(),
            method: "Boom".to_string(),
            input: Vec::new(),
            full_method: "lunarclient.gameipc.mystery.v1.MysteryService/Boom".to_string(),
            input_name: "BoomRequest".to_string(),
            input_full_name: "lunarclient.gameipc.mystery.v1.BoomRequest".to_string(),
        };
        assert!(handler.dispatch(&request).is_empty());
        assert!(logs
            .try_recv()
            .unwrap()
            .contains("unknown request MysteryService/Boom"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn serve_mode_accepts_a_mock_game_and_answers_the_startup_rpcs() {
        let dir = temp_dir("serve-loop");
        let accounts = dir.join("accounts.json");
        synthetic_accounts(&accounts, true);
        let config = IpcServeConfig {
            preferred_port: Some(0),
            installation_id: "install-xyz".to_string(),
            launch_id: "launch-abc".to_string(),
            accounts_path: accounts.clone(),
            refresh: Arc::new(|_| Ok(synthetic_profile())),
        };
        let mut serve = IpcServe::start(config).unwrap();
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], serve.port()));

        let identity = Handshake {
            launch_id: "launch-abc".to_string(),
            process_id: "77".to_string(),
            installation_id: "install-xyz".to_string(),
        };
        let header = base64_encode(&identity.encode());
        let (mut game, _) = WebSocketStream::connect(
            addr,
            WebSocketConfig {
                read_timeout: Duration::from_secs(5),
                ..WebSocketConfig::default()
            },
            Some(&header),
        )
        .unwrap();

        // The four RPCs the game sends as soon as its socket opens.
        let startup = [
            RpcCall::new(
                Service::Location,
                "UpdateFocus",
                &crate::game_ipc::messages::UpdateFocusRequest { focused: true },
            ),
            RpcCall::new(
                Service::Tebex,
                "CheckTebexCapabilities",
                &crate::game_ipc::messages::CheckTebexCapabilitiesRequest {},
            ),
            RpcCall::new(
                Service::PayNow,
                "CheckPayNowCapabilities",
                &crate::game_ipc::messages::CheckPayNowCapabilitiesRequest {},
            ),
            RpcCall::new(
                Service::Promotion,
                "CheckPendingPromotion",
                &crate::game_ipc::messages::CheckPendingPromotionRequest {},
            ),
        ];
        for (index, call) in startup.iter().enumerate() {
            let request_id = format!("startup-{index}");
            game.send_binary(&call.to_message(request_id.as_bytes()).encode())
                .unwrap();
            let reply = loop {
                match game.recv().unwrap() {
                    WsMessage::Binary(bytes) => {
                        break GameboundIpcMessage::decode(&bytes).unwrap();
                    }
                    _ => continue,
                }
            };
            let GameboundIpcMessage::RpcResponse(IpcRpcResponse {
                request_id: got,
                output,
            }) = reply
            else {
                panic!("expected an RPC response")
            };
            assert_eq!(got, request_id.as_bytes());
            // Each reply merges into the expected response type.
            match index {
                0 => assert_eq!(
                    crate::game_ipc::messages::UpdateFocusResponse::decode(&output).unwrap(),
                    Default::default()
                ),
                1 => assert_eq!(
                    crate::game_ipc::messages::CheckTebexCapabilitiesResponse::decode(&output)
                        .unwrap(),
                    Default::default()
                ),
                2 => assert_eq!(
                    crate::game_ipc::messages::CheckPayNowCapabilitiesResponse::decode(&output)
                        .unwrap(),
                    Default::default()
                ),
                _ => assert_eq!(
                    crate::game_ipc::messages::CheckPendingPromotionResponse::decode(&output)
                        .unwrap(),
                    Default::default()
                ),
            }
        }

        let _ = game.send_close(1000, "");
        serve.stop();
        let logs = serve.drain_logs();
        assert!(logs.iter().any(|line| line.contains("game connected")));
        assert!(logs.iter().any(|line| line.contains("listening on ws://127.0.0.1")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
