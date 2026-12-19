//! Lunar sound system model: id map, sound options, kill sounds, playlist.
//!
//! Ports the platform-free pieces of Lunar's sound engine (dossier 75): the
//! legacy/modern [`SoundIdMap`] with its symmetric alias groups, the
//! [`SoundOption`] value model (`none` / `file:` / `custom:` / resource id plus a
//! volume slider), the six-slot kill-sound configuration with its 15 s kill cache
//! and projectile tracking, the chat-pattern kill parser on top of
//! [`crate::chat_patterns`], and the music playlist (five Christmas tracks, jams).
//!
//! Everything is bounded and fails closed: a hostile or corrupt JSON file can
//! only ever fill a fixed amount of memory, and a malformed value is an error or
//! is dropped, never a panic. Nothing here touches the filesystem beyond the
//! explicit `from_path` helpers, and nothing needs a game session.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::chat_patterns::{sanitize_label, PatternSet};

// ---------------------------------------------------------------------------
// Caps and constants
// ---------------------------------------------------------------------------

/// Most keys accepted from one `sound_id_map.json`.
pub const MAX_ID_MAP_KEYS: usize = 4096;
/// Most aliases accepted for one id-map key.
pub const MAX_ALIASES_PER_KEY: usize = 32;
/// Most alias edges accepted across the whole id map.
pub const MAX_ALIAS_EDGES: usize = 65_536;
/// Longest sound id accepted, in chars.
pub const MAX_SOUND_ID_CHARS: usize = 128;
/// Lunar's per-sound-file size cap: 1 MiB.
pub const MAX_SOUND_FILE_BYTES: u64 = 1_048_576;
/// Extensions accepted for sound-option files.
pub const SOUND_FILE_EXTENSIONS: [&str; 3] = ["mp3", "wav", "ogg"];
/// Extensions accepted for kill-sound files (no ogg there).
pub const KILL_SOUND_EXTENSIONS: [&str; 2] = ["mp3", "wav"];
/// Kill cache lifetime: a kill is remembered for 15 s.
pub const KILL_CACHE_TTL_MS: u64 = 15_000;
/// Most names the kill cache keeps.
pub const MAX_KILL_CACHE_ENTRIES: usize = 256;
/// Most projectiles tracked at once.
pub const MAX_TRACKED_PROJECTILES: usize = 64;
/// A projectile spawned this close to the local player counts as ours.
pub const PROJECTILE_TRACK_RADIUS: f64 = 3.0;
/// Button sounds are debounced by 50 ms.
pub const UI_SOUND_DEBOUNCE_MS: u64 = 50;
/// Most jam records accepted from `jams.json`.
pub const MAX_JAM_TRACKS: usize = 512;
/// Most filters accepted from `kill-sound-chat-patterns.json`.
pub const MAX_KILL_FILTERS: usize = 64;
/// Most patterns compiled per kill-sound filter.
pub const MAX_KILL_PATTERNS_PER_FILTER: usize = 64;
/// Shared sound directory under the Lunar install.
pub const SHARED_SOUNDS_DIR: &str = "sounds";
/// Kill-sound directory under a profile.
pub const KILL_SOUNDS_DIR: &str = "killsounds";

/// The `none` sound option value.
pub const SOUND_OPTION_NONE: &str = "none";
/// Prefix of a sound option pointing into the shared sounds directory.
pub const SOUND_OPTION_FILE: &str = "file:";
/// Prefix of a sound option pointing into a mod's own directory.
pub const SOUND_OPTION_CUSTOM: &str = "custom:";
/// Default per-sound volume from Lunar's option builder.
pub const DEFAULT_SOUND_OPTION_VOLUME: u8 = 25;
/// Default kill-slot volume.
pub const DEFAULT_KILL_SOUND_VOLUME: u8 = 100;
/// Default general Lunar sounds volume.
pub const DEFAULT_LUNAR_SOUNDS_VOLUME: u8 = 100;

/// Named group the kill-sound templates expand `<target>` to.
const TARGET_GROUP: &str = r"(?<target>\b[a-zA-Z0-9_-]{3,16}\b)";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Why a sound model could not be loaded.
#[derive(Debug)]
pub enum SoundError {
    Io(io::Error),
    Json(serde_json::Error),
    Pattern(crate::chat_patterns::PatternError),
    CapExceeded { what: &'static str, count: usize, max: usize },
    InvalidId { id: String, reason: String },
    InvalidFile { name: String, reason: String },
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundError::Io(e) => write!(f, "sound io error: {e}"),
            SoundError::Json(e) => write!(f, "malformed sound json: {e}"),
            SoundError::Pattern(e) => write!(f, "sound pattern error: {e}"),
            SoundError::CapExceeded { what, count, max } => {
                write!(f, "{what}: {count} exceeds the cap of {max}")
            }
            SoundError::InvalidId { id, reason } => {
                write!(f, "invalid sound id {id:?}: {reason}")
            }
            SoundError::InvalidFile { name, reason } => {
                write!(f, "invalid sound file {name:?}: {reason}")
            }
        }
    }
}

impl std::error::Error for SoundError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SoundError::Io(e) => Some(e),
            SoundError::Json(e) => Some(e),
            SoundError::Pattern(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for SoundError {
    fn from(value: io::Error) -> Self {
        SoundError::Io(value)
    }
}

impl From<serde_json::Error> for SoundError {
    fn from(value: serde_json::Error) -> Self {
        SoundError::Json(value)
    }
}

impl From<crate::chat_patterns::PatternError> for SoundError {
    fn from(value: crate::chat_patterns::PatternError) -> Self {
        SoundError::Pattern(value)
    }
}

// ---------------------------------------------------------------------------
// Sound id map
// ---------------------------------------------------------------------------

/// `assets/lunar/sound/sound_id_map.json`: legacy <-> modern sound id equivalence.
///
/// Two views are kept, matching Lunar's loader:
///
/// - [`SoundIdMap::aliases`] is the literal key -> alias list, order preserved.
/// - [`SoundIdMap::alias_group`] is the symmetric equivalence group: for
///   `a -> [b]` both `a` and `b` see the other, and a three-alias key puts all
///   four members in each member's set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundIdMap {
    aliases: BTreeMap<String, Vec<String>>,
    groups: BTreeMap<String, BTreeSet<String>>,
}

impl SoundIdMap {
    /// Parse the id map from JSON text. Bounded by [`MAX_ID_MAP_KEYS`],
    /// [`MAX_ALIASES_PER_KEY`] and [`MAX_ALIAS_EDGES`]; a wrong root shape or an
    /// unusable id is an error, a non-string alias inside an array is dropped.
    pub fn from_json(text: &str) -> Result<Self, SoundError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root: serde_json::Value = serde_json::from_str(text)?;
        let serde_json::Value::Object(map) = root else {
            return Err(SoundError::InvalidId {
                id: String::new(),
                reason: "sound id map must be a JSON object".to_string(),
            });
        };
        if map.len() > MAX_ID_MAP_KEYS {
            return Err(SoundError::CapExceeded {
                what: "sound id map keys",
                count: map.len(),
                max: MAX_ID_MAP_KEYS,
            });
        }
        let mut aliases: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut edges = 0usize;
        for (key, value) in map {
            let key = normalize_sound_id(&key)?;
            let serde_json::Value::Array(items) = value else {
                return Err(SoundError::InvalidId {
                    id: key,
                    reason: "alias list must be an array".to_string(),
                });
            };
            if items.len() > MAX_ALIASES_PER_KEY {
                return Err(SoundError::CapExceeded {
                    what: "aliases for one sound id",
                    count: items.len(),
                    max: MAX_ALIASES_PER_KEY,
                });
            }
            let mut list: Vec<String> = Vec::with_capacity(items.len());
            for item in items {
                let Some(alias) = item.as_str() else {
                    continue;
                };
                let alias = normalize_sound_id(alias)?;
                if alias != key && !list.contains(&alias) {
                    list.push(alias);
                }
            }
            edges = edges.saturating_add(list.len());
            if edges > MAX_ALIAS_EDGES {
                return Err(SoundError::CapExceeded {
                    what: "sound alias edges",
                    count: edges,
                    max: MAX_ALIAS_EDGES,
                });
            }
            aliases.insert(key, list);
        }
        let mut groups: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (key, list) in &aliases {
            let mut members = list.clone();
            members.push(key.clone());
            for member in &members {
                let group = groups.entry(member.clone()).or_default();
                for other in &members {
                    if other != member {
                        group.insert(other.clone());
                    }
                }
            }
        }
        Ok(Self { aliases, groups })
    }

    /// Load and parse `sound_id_map.json` from disk.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, SoundError> {
        let text = fs::read_to_string(path)?;
        Self::from_json(&text)
    }

    /// The literal alias list for one id, in file order (empty when absent).
    pub fn aliases(&self, id: &str) -> &[String] {
        self.aliases.get(id).map_or(&[][..], Vec::as_slice)
    }

    /// The symmetric equivalence group for one id, if it appears in the map.
    pub fn alias_group(&self, id: &str) -> Option<&BTreeSet<String>> {
        self.groups.get(id)
    }

    /// Every id the map knows about, key or alias, in sorted order.
    pub fn known_ids(&self) -> impl Iterator<Item = &String> {
        self.groups.keys()
    }

    /// Lunar's resolution rule: the id itself when registered, else the first
    /// registered alias in file order, else `None`.
    pub fn resolve(&self, id: &str, registered: &BTreeSet<String>) -> Option<String> {
        if registered.contains(id) {
            return Some(id.to_string());
        }
        for alias in self.aliases(id) {
            if registered.contains(alias) {
                return Some(alias.clone());
            }
        }
        None
    }

    /// True when a search query hits the id or any member of its alias group.
    pub fn matches_query(&self, id: &str, query: &str) -> bool {
        let query = query.to_ascii_lowercase();
        if id.to_ascii_lowercase().contains(&query) {
            return true;
        }
        self.groups
            .get(id)
            .map_or(false, |group| group.iter().any(|member| member.to_ascii_lowercase().contains(&query)))
    }

    /// Number of ids with an explicit alias list.
    pub fn len(&self) -> usize {
        self.aliases.len()
    }

    pub fn is_empty(&self) -> bool {
        self.aliases.is_empty()
    }

    /// Total alias edges across every key.
    pub fn alias_edges(&self) -> usize {
        self.aliases.values().map(Vec::len).sum()
    }
}

/// Trim an id and reject blank, over-long or control-laden values.
fn normalize_sound_id(id: &str) -> Result<String, SoundError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(SoundError::InvalidId { id: String::new(), reason: "empty id".to_string() });
    }
    if id.chars().count() > MAX_SOUND_ID_CHARS {
        return Err(SoundError::InvalidId {
            id: id.chars().take(32).collect(),
            reason: format!("longer than {MAX_SOUND_ID_CHARS} chars"),
        });
    }
    if id.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(SoundError::InvalidId {
            id: id.to_string(),
            reason: "whitespace or control characters".to_string(),
        });
    }
    Ok(id.to_string())
}

// ---------------------------------------------------------------------------
// Sound option
// ---------------------------------------------------------------------------

/// What a [`SoundOption`] value points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundOptionKind {
    /// `none`: no sound.
    None,
    /// `file:<name>`: a file in the shared `sounds` directory.
    File(String),
    /// `custom:<name>`: a file in the owning mod's sound directory.
    Custom(String),
    /// Anything else is a resource id (`minecraft:...`, `lunar:...`).
    Resource(String),
}

/// One configurable sound: a value string plus its volume slider.
///
/// Serialises as `{"value": "...", "volume": 25}`; a bare string is accepted on
/// input and gets the default volume. Volume is clamped to `0..=100`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SoundOption {
    pub value: String,
    pub volume: u8,
}

impl Default for SoundOption {
    fn default() -> Self {
        Self { value: SOUND_OPTION_NONE.to_string(), volume: DEFAULT_SOUND_OPTION_VOLUME }
    }
}

impl SoundOption {
    /// Build an option, clamping the volume.
    pub fn new(value: impl Into<String>, volume: u8) -> Self {
        Self { value: value.into(), volume: volume.min(100) }
    }

    /// Classify the value string.
    pub fn kind(&self) -> SoundOptionKind {
        let value = self.value.trim();
        if value.is_empty() || value == SOUND_OPTION_NONE {
            SoundOptionKind::None
        } else if let Some(name) = value.strip_prefix(SOUND_OPTION_FILE) {
            SoundOptionKind::File(name.to_string())
        } else if let Some(name) = value.strip_prefix(SOUND_OPTION_CUSTOM) {
            SoundOptionKind::Custom(name.to_string())
        } else {
            SoundOptionKind::Resource(value.to_string())
        }
    }

    /// True for `file:` and `custom:` values.
    pub fn is_file_like(&self) -> bool {
        matches!(self.kind(), SoundOptionKind::File(_) | SoundOptionKind::Custom(_))
    }

    /// The bare file name for `file:` / `custom:` values.
    pub fn file_name(&self) -> Option<&str> {
        let value = self.value.trim();
        value
            .strip_prefix(SOUND_OPTION_FILE)
            .or_else(|| value.strip_prefix(SOUND_OPTION_CUSTOM))
            .filter(|name| !name.is_empty())
    }

    /// The resource id for resource values.
    pub fn resource_id(&self) -> Option<&str> {
        match self.kind() {
            SoundOptionKind::Resource(_) => Some(self.value.trim()),
            _ => None,
        }
    }

    /// Directory a file-backed option reads from; `None` for `none` / resources.
    pub fn directory(&self, shared_dir: &Path, custom_dir: &Path) -> Option<PathBuf> {
        match self.kind() {
            SoundOptionKind::File(_) => Some(shared_dir.to_path_buf()),
            SoundOptionKind::Custom(_) => Some(custom_dir.to_path_buf()),
            _ => None,
        }
    }

    /// Volume as a `0.0..=1.0` multiplier.
    pub fn volume_scale(&self) -> f32 {
        self.volume.min(100) as f32 / 100.0
    }

    /// Clamp the stored volume.
    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume.min(100);
    }

    /// Validate the file name for a `file:` / `custom:` option: allowed
    /// extension, no path separators, within the size cap.
    pub fn validate_file(&self, size: u64) -> Result<(), SoundError> {
        match self.file_name() {
            Some(name) => SoundCatalog::validate_sound_file(name, size),
            None => Err(SoundError::InvalidFile {
                name: self.value.clone(),
                reason: "not a file-backed sound option".to_string(),
            }),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawSoundOption {
    Value(String),
    Full {
        #[serde(default)]
        value: String,
        #[serde(default)]
        volume: Option<i64>,
    },
}

impl<'de> Deserialize<'de> for SoundOption {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawSoundOption::deserialize(deserializer)?;
        Ok(match raw {
            RawSoundOption::Value(value) => {
                SoundOption { value, volume: DEFAULT_SOUND_OPTION_VOLUME }
            }
            RawSoundOption::Full { value, volume } => SoundOption {
                value,
                volume: clamp_volume(volume.unwrap_or(DEFAULT_SOUND_OPTION_VOLUME as i64)),
            },
        })
    }
}

fn clamp_volume(volume: i64) -> u8 {
    volume.clamp(0, 100) as u8
}

// ---------------------------------------------------------------------------
// Sound catalog and file rules
// ---------------------------------------------------------------------------

/// One shipped Lunar sound asset (dossier 75 section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarSoundAsset {
    /// Path under `assets/lunar/`.
    pub path: &'static str,
    /// Size in bytes on the shipped install.
    pub bytes: u32,
}

/// Every audio asset Lunar ships under `assets/lunar/sound`, in dossier order.
pub const LUNAR_SOUND_ASSETS: [LunarSoundAsset; 14] = [
    LunarSoundAsset { path: "sound/friend_message.ogg", bytes: 20_829 },
    LunarSoundAsset { path: "sound/heartbeat.ogg", bytes: 11_868 },
    LunarSoundAsset { path: "sound/transition.ogg", bytes: 20_015 },
    LunarSoundAsset { path: "sound/voice_up.ogg", bytes: 10_819 },
    LunarSoundAsset { path: "sound/voice_down.ogg", bytes: 10_301 },
    LunarSoundAsset { path: "sound/spray/spraySound1.ogg", bytes: 9_335 },
    LunarSoundAsset { path: "sound/spray/spraySound2.ogg", bytes: 10_085 },
    LunarSoundAsset { path: "sound/spray/spraySound3.ogg", bytes: 10_077 },
    LunarSoundAsset { path: "sound/spray/spraySound4.ogg", bytes: 10_923 },
    LunarSoundAsset { path: "sound/jingle_bells.ogg", bytes: 1_786_856 },
    LunarSoundAsset { path: "sound/jingle_through_the_snow.ogg", bytes: 2_108_545 },
    LunarSoundAsset { path: "sound/silent_night.ogg", bytes: 1_534_821 },
    LunarSoundAsset { path: "sound/twelve_days_of_christmas.ogg", bytes: 3_153_475 },
    LunarSoundAsset { path: "sound/we_wish_you.ogg", bytes: 2_274_631 },
];

/// The sound catalog: shipped assets and the file-name rules shared by every
/// sound option, kill sound and playlist entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SoundCatalog;

impl SoundCatalog {
    /// Shipped Lunar audio assets with their expected sizes.
    pub fn lunar_assets() -> &'static [LunarSoundAsset] {
        &LUNAR_SOUND_ASSETS
    }

    /// Lowercased extension after the last dot, if any.
    pub fn extension(name: &str) -> Option<String> {
        let (_, ext) = name.rsplit_once('.')?;
        if ext.is_empty() {
            return None;
        }
        Some(ext.to_ascii_lowercase())
    }

    /// True for a plain file name (no separators, no `..`) with an extension
    /// accepted by sound options.
    pub fn is_sound_file_name(name: &str) -> bool {
        is_plain_file_name(name)
            && Self::extension(name)
                .map_or(false, |ext| SOUND_FILE_EXTENSIONS.contains(&ext.as_str()))
    }

    /// True for a plain file name with an extension accepted by kill sounds.
    pub fn is_kill_sound_file_name(name: &str) -> bool {
        is_plain_file_name(name)
            && Self::extension(name)
                .map_or(false, |ext| KILL_SOUND_EXTENSIONS.contains(&ext.as_str()))
    }

    /// Validate a sound-option file: plain name, mp3/wav/ogg, non-empty and at
    /// most [`MAX_SOUND_FILE_BYTES`].
    pub fn validate_sound_file(name: &str, size: u64) -> Result<(), SoundError> {
        Self::validate(name, size, true)
    }

    /// Validate a kill-sound file: plain name, mp3/wav, non-empty and at most
    /// [`MAX_SOUND_FILE_BYTES`].
    pub fn validate_kill_sound_file(name: &str, size: u64) -> Result<(), SoundError> {
        Self::validate(name, size, false)
    }

    fn validate(name: &str, size: u64, sound_option: bool) -> Result<(), SoundError> {
        let accepted = if sound_option {
            Self::is_sound_file_name(name)
        } else {
            Self::is_kill_sound_file_name(name)
        };
        if !accepted {
            return Err(SoundError::InvalidFile {
                name: name.to_string(),
                reason: if sound_option {
                    "expected a plain mp3, wav or ogg file name".to_string()
                } else {
                    "expected a plain mp3 or wav file name".to_string()
                },
            });
        }
        if size == 0 {
            return Err(SoundError::InvalidFile {
                name: name.to_string(),
                reason: "empty file".to_string(),
            });
        }
        if size > MAX_SOUND_FILE_BYTES {
            return Err(SoundError::InvalidFile {
                name: name.to_string(),
                reason: format!("{size} bytes exceeds the 1 MiB cap"),
            });
        }
        Ok(())
    }
}

fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_SOUND_ID_CHARS
        // A colon is a drive/stream separator: `Path::join("C:x.wav")` replaces the
        // base directory on Windows, so it can never be part of a plain file name.
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && !name.starts_with("..")
        && !name.chars().any(|c| c.is_control())
}

// ---------------------------------------------------------------------------
// Kill sounds
// ---------------------------------------------------------------------------

/// The six kill-sound slots, in Lunar's enum order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KillSoundType {
    PlayerKill,
    MeleeKill,
    BowKill,
    RodKill,
    ThrowableKill,
    BedwarsWin,
}

impl KillSoundType {
    /// Every slot, in enum order.
    pub const ALL: [KillSoundType; 6] = [
        KillSoundType::PlayerKill,
        KillSoundType::MeleeKill,
        KillSoundType::BowKill,
        KillSoundType::RodKill,
        KillSoundType::ThrowableKill,
        KillSoundType::BedwarsWin,
    ];

    /// Lowercase config key (`player_kill`, ...).
    pub fn id(self) -> &'static str {
        match self {
            KillSoundType::PlayerKill => "player_kill",
            KillSoundType::MeleeKill => "melee_kill",
            KillSoundType::BowKill => "bow_kill",
            KillSoundType::RodKill => "rod_kill",
            KillSoundType::ThrowableKill => "throwable_kill",
            KillSoundType::BedwarsWin => "bedwars_win",
        }
    }

    /// Human label used by the settings menu.
    pub fn display_name(self) -> &'static str {
        match self {
            KillSoundType::PlayerKill => "Player Kill",
            KillSoundType::MeleeKill => "Melee Kill",
            KillSoundType::BowKill => "Bow Kill",
            KillSoundType::RodKill => "Rod Kill",
            KillSoundType::ThrowableKill => "Throwable Kill",
            KillSoundType::BedwarsWin => "Bed Wars Win",
        }
    }

    /// Fallback sound id when no file has been configured.
    pub fn default_sound(self) -> &'static str {
        match self {
            KillSoundType::PlayerKill => "minecraft:random.orb",
            KillSoundType::MeleeKill => "minecraft:random.successful_hit",
            KillSoundType::BowKill => "minecraft:random.bowhit",
            KillSoundType::RodKill => "minecraft:random.bow",
            KillSoundType::ThrowableKill => "minecraft:random.bow",
            KillSoundType::BedwarsWin => "minecraft:entity.player.levelup",
        }
    }

    /// Tolerant key parse: case, dashes and spaces fold; unknown keys are `None`.
    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase().replace(['-', ' '], "_");
        match normalized.as_str() {
            "player_kill" | "player" | "kill" => Some(KillSoundType::PlayerKill),
            "melee_kill" | "melee" => Some(KillSoundType::MeleeKill),
            "bow_kill" | "bow" | "arrow" => Some(KillSoundType::BowKill),
            "rod_kill" | "rod" | "fishing_rod" => Some(KillSoundType::RodKill),
            "throwable_kill" | "throwable" | "snowball" | "egg" => {
                Some(KillSoundType::ThrowableKill)
            }
            "bedwars_win" | "bedwars" | "win" => Some(KillSoundType::BedwarsWin),
            _ => None,
        }
    }
}

impl fmt::Display for KillSoundType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl Default for KillSoundType {
    fn default() -> Self {
        KillSoundType::PlayerKill
    }
}

/// Per-slot kill-sound settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KillSoundSettings {
    /// File in the profile's `killsounds` directory; empty falls back to the id.
    pub file_name: String,
    /// 0..=100.
    pub volume: u8,
    pub enabled: bool,
}

impl Default for KillSoundSettings {
    fn default() -> Self {
        Self { file_name: String::new(), volume: DEFAULT_KILL_SOUND_VOLUME, enabled: true }
    }
}

impl KillSoundSettings {
    /// Volume as a `0.0..=1.0` multiplier.
    pub fn volume_scale(&self) -> f32 {
        self.volume.min(100) as f32 / 100.0
    }

    /// Clamp the stored volume.
    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume.min(100);
    }
}

/// The six-slot kill-sound configuration. Serialises as an object keyed by
/// slot id (`{"player_kill": {...}, ...}`); unknown keys are dropped on load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillSoundConfig {
    pub enabled: bool,
    pub slots: BTreeMap<KillSoundType, KillSoundSettings>,
}

impl Default for KillSoundConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            slots: KillSoundType::ALL
                .iter()
                .map(|kind| (*kind, KillSoundSettings::default()))
                .collect(),
        }
    }
}

impl KillSoundConfig {
    /// Settings for one slot (always present after `default`).
    pub fn slot(&self, kind: KillSoundType) -> Option<&KillSoundSettings> {
        self.slots.get(&kind)
    }

    /// Mutable settings for one slot, creating the default if absent.
    pub fn slot_mut(&mut self, kind: KillSoundType) -> &mut KillSoundSettings {
        self.slots.entry(kind).or_default()
    }

    /// Sound to play for a slot, if the slot is enabled and the feature is on.
    pub fn sound_for(&self, kind: KillSoundType) -> Option<(&str, f32)> {
        if !self.enabled {
            return None;
        }
        let settings = self.slots.get(&kind)?;
        if !settings.enabled {
            return None;
        }
        let id = if settings.file_name.is_empty() {
            kind.default_sound()
        } else {
            settings.file_name.as_str()
        };
        Some((id, settings.volume_scale()))
    }
}

impl Serialize for KillSoundConfig {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.slots.len() + 1))?;
        map.serialize_entry("enabled", &self.enabled)?;
        for (kind, settings) in &self.slots {
            map.serialize_entry(kind.id(), settings)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for KillSoundConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
        let mut config = KillSoundConfig::default();
        for (key, value) in raw {
            if key == "enabled" {
                if let Some(enabled) = value.as_bool() {
                    config.enabled = enabled;
                }
                continue;
            }
            let Some(kind) = KillSoundType::parse(&key) else {
                continue;
            };
            if let Ok(settings) = serde_json::from_value::<KillSoundSettings>(value) {
                config.slots.insert(kind, settings);
            }
        }
        Ok(config)
    }
}

/// What kind of kill a tracked event was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KillEvent {
    Melee,
    Bow,
    Rod,
    Throwable,
    Player,
}

impl KillEvent {
    /// Kill-sound slot this event resolves to.
    pub fn slot(self) -> KillSoundType {
        match self {
            KillEvent::Melee => KillSoundType::MeleeKill,
            KillEvent::Bow => KillSoundType::BowKill,
            KillEvent::Rod => KillSoundType::RodKill,
            KillEvent::Throwable => KillSoundType::ThrowableKill,
            KillEvent::Player => KillSoundType::PlayerKill,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CachedKill {
    event: KillEvent,
    inserted_ms: u64,
}

/// 15 s name -> kill-event cache. The projectile/title paths insert, the chat
/// path takes (lookup + invalidate), and every access prunes expired entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillCache {
    ttl_ms: u64,
    max_entries: usize,
    entries: BTreeMap<String, CachedKill>,
}

impl Default for KillCache {
    fn default() -> Self {
        Self { ttl_ms: KILL_CACHE_TTL_MS, max_entries: MAX_KILL_CACHE_ENTRIES, entries: BTreeMap::new() }
    }
}

impl KillCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Explicit limits, for tests and hostile-input harnesses.
    pub fn with_limits(ttl_ms: u64, max_entries: usize) -> Self {
        Self { ttl_ms, max_entries: max_entries.max(1), entries: BTreeMap::new() }
    }

    /// Remember a kill under a player name. Blank names are ignored. When full,
    /// the oldest insertion is evicted.
    pub fn insert(&mut self, name: &str, event: KillEvent, now_ms: u64) -> bool {
        self.prune(now_ms);
        let Some(name) = clean_player_name(name) else {
            return false;
        };
        if self.entries.len() >= self.max_entries && !self.entries.contains_key(&name) {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, cached)| cached.inserted_ms)
                .map(|(key, _)| key.clone())
            {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(name, CachedKill { event, inserted_ms: now_ms });
        true
    }

    /// Look a name up and invalidate it in one step (the chat path).
    pub fn take(&mut self, name: &str, now_ms: u64) -> Option<KillEvent> {
        self.prune(now_ms);
        let name = clean_player_name(name)?;
        self.entries.remove(&name).map(|cached| cached.event)
    }

    /// Look a name up without removing it.
    pub fn get(&mut self, name: &str, now_ms: u64) -> Option<KillEvent> {
        self.prune(now_ms);
        let name = clean_player_name(name)?;
        self.entries.get(&name).map(|cached| cached.event)
    }

    /// Drop every entry at or past the TTL.
    pub fn prune(&mut self, now_ms: u64) {
        let ttl = self.ttl_ms;
        self.entries.retain(|_, cached| now_ms.saturating_sub(cached.inserted_ms) < ttl);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn ttl_ms(&self) -> u64 {
        self.ttl_ms
    }
}

/// Projectile families the kill tracker distinguishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectileKind {
    Arrow,
    FishingRod,
    Throwable,
}

impl ProjectileKind {
    /// Kill event emitted when this projectile hits.
    pub fn kill_event(self) -> KillEvent {
        match self {
            ProjectileKind::Arrow => KillEvent::Bow,
            ProjectileKind::FishingRod => KillEvent::Rod,
            ProjectileKind::Throwable => KillEvent::Throwable,
        }
    }

    /// Tolerant parse from an entity class or type name.
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if name.contains("arrow") {
            Some(ProjectileKind::Arrow)
        } else if name.contains("fish") || name.contains("bobber") {
            Some(ProjectileKind::FishingRod)
        } else if name.contains("snowball")
            || name.contains("egg")
            || name.contains("pearl")
            || name.contains("potion")
            || name.contains("throwable")
        {
            Some(ProjectileKind::Throwable)
        } else {
            None
        }
    }
}

/// Projectile ids fired by (or spawned next to) the local player, bounded FIFO.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectileTracker {
    tracked: VecDeque<(i32, ProjectileKind)>,
}

impl ProjectileTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Track a spawn when the projectile was fired by the local player or
    /// spawned within [`PROJECTILE_TRACK_RADIUS`] blocks of them. Returns true
    /// when it was tracked.
    pub fn on_spawn(
        &mut self,
        entity_id: i32,
        kind: ProjectileKind,
        fired_by_local: bool,
        distance_to_local: f64,
    ) -> bool {
        if !fired_by_local && !(distance_to_local.is_finite() && distance_to_local <= PROJECTILE_TRACK_RADIUS)
        {
            return false;
        }
        if let Some(index) = self.tracked.iter().position(|(id, _)| *id == entity_id) {
            self.tracked[index].1 = kind;
            return true;
        }
        if self.tracked.len() >= MAX_TRACKED_PROJECTILES {
            self.tracked.pop_front();
        }
        self.tracked.push_back((entity_id, kind));
        true
    }

    /// Resolve and forget a projectile on hit.
    pub fn on_hit(&mut self, entity_id: i32) -> Option<ProjectileKind> {
        self.remove(entity_id)
    }

    /// Resolve and forget a projectile on removal.
    pub fn on_remove(&mut self, entity_id: i32) -> Option<ProjectileKind> {
        self.remove(entity_id)
    }

    fn remove(&mut self, entity_id: i32) -> Option<ProjectileKind> {
        let index = self.tracked.iter().position(|(id, _)| *id == entity_id)?;
        self.tracked.remove(index).map(|(_, kind)| kind)
    }

    pub fn contains(&self, entity_id: i32) -> bool {
        self.tracked.iter().any(|(id, _)| *id == entity_id)
    }

    pub fn len(&self) -> usize {
        self.tracked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracked.is_empty()
    }

    pub fn clear(&mut self) {
        self.tracked.clear();
    }
}

/// A parsed vanilla death message: who died and, when the death named one, who
/// did it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathMessage {
    pub victim: String,
    pub killer: Option<String>,
}

/// Markers that separate the victim from the rest of a death message, longest
/// first so the specific form wins over the generic one.
const DEATH_MARKERS: &[&str] = &[
    " went off with a bang due to a firework fired from ",
    " was roasted in dragon's breath by ",
    " fell too far and was finished by ",
    " was stung to death by ",
    " was frozen to death by ",
    " was doomed to fall by ",
    " tried to swim in lava to escape ",
    " didn't want to live in the same world as ",
    " walked into the danger zone due to ",
    " was shot by a skull from ",
    " was squashed by ",
    " was fireballed by ",
    " was pummelled by ",
    " was skewered by ",
    " was impaled by ",
    " was smashed by ",
    " was blown up by ",
    " whilst fighting ",
    " whilst trying to escape ",
    " whilst trying to hurt ",
    " died because of ",
    " was slain by ",
    " was shot by ",
    " was killed by ",
];

impl DeathMessage {
    /// Parse a rendered death message. Returns `None` when no known marker is
    /// present, so an unrelated chat line never becomes a kill.
    pub fn parse(line: &str) -> Option<Self> {
        let line = strip_chat_formatting(line);
        for marker in DEATH_MARKERS {
            let Some(position) = line.find(marker) else {
                continue;
            };
            let victim = last_player_name(&line[..position])?;
            let rest = &line[position + marker.len()..];
            return Some(Self { victim, killer: clean_killer(rest) });
        }
        // Environmental deaths ("Steve fell from a high place") have no known
        // marker: keep the victim and only trust an explicit " by " for a killer.
        let first = line.split_whitespace().next()?;
        if first.ends_with(':') || !is_player_name(first) {
            return None;
        }
        let rest = &line[first.len()..];
        let killer = rest.rfind(" by ").and_then(|position| last_player_name(&rest[position + 4..]));
        Some(Self { victim: first.to_string(), killer })
    }

    /// True when the named killer is the local player (case-insensitive).
    pub fn killer_is(&self, name: &str) -> bool {
        self.killer
            .as_deref()
            .map_or(false, |killer| killer.eq_ignore_ascii_case(name.trim()))
    }
}

/// Longest death message kept, in chars.
const MAX_DEATH_MESSAGE_CHARS: usize = 256;

/// Strip Minecraft colour codes and control characters without the short
/// label cap, so a full death message survives intact.
fn strip_chat_formatting(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(MAX_DEATH_MESSAGE_CHARS));
    let mut count = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
            continue;
        }
        if c.is_control() {
            continue;
        }
        if count >= MAX_DEATH_MESSAGE_CHARS {
            break;
        }
        out.push(c);
        count += 1;
    }
    out.trim().to_string()
}

fn clean_killer(rest: &str) -> Option<String> {
    let mut text = rest;
    for cut in [" using ", " with ", " and ", " for ", " to escape "] {
        if let Some(position) = text.find(cut) {
            text = &text[..position];
        }
    }
    if let Some(position) = text.rfind(" by ") {
        text = &text[position + 4..];
    }
    let trimmed = text.trim_end_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    last_player_name(trimmed)
}

fn last_player_name(text: &str) -> Option<String> {
    text.split_whitespace().rev().find_map(|token| {
        let token = token.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        if is_player_name(token) {
            Some(token.to_string())
        } else {
            None
        }
    })
}

fn is_player_name(name: &str) -> bool {
    let len = name.chars().count();
    (3..=16).contains(&len) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn clean_player_name(name: &str) -> Option<String> {
    let clean = sanitize_label(name);
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

/// Where a kill-sound chat filter applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KillPatternType {
    /// Any server.
    #[default]
    All,
    /// Hypixel only.
    Hypixel,
    /// Every server except Hypixel.
    Other,
}

impl KillPatternType {
    /// Lunar's rule: `ALL`, or `HYPIXEL == isHypixel` (so `OTHER` means not Hypixel).
    pub fn applies(self, is_hypixel: bool) -> bool {
        match self {
            KillPatternType::All => true,
            KillPatternType::Hypixel => is_hypixel,
            KillPatternType::Other => !is_hypixel,
        }
    }

    /// Tolerant parse of the JSON `type` field.
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_uppercase().as_str() {
            "HYPIXEL" => KillPatternType::Hypixel,
            "OTHER" => KillPatternType::Other,
            _ => KillPatternType::All,
        }
    }
}

/// One entry of `kill-sound-chat-patterns.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KillSoundFilter {
    pub name: String,
    pub patterns: Vec<String>,
    #[serde(rename = "type", deserialize_with = "deserialize_pattern_type")]
    pub kind: KillPatternType,
    pub game_types: Vec<String>,
}

impl KillSoundFilter {
    /// True when this filter applies to the current server and game type.
    pub fn applies(&self, is_hypixel: bool, game_type: Option<&str>) -> bool {
        if !self.kind.applies(is_hypixel) {
            return false;
        }
        if self.game_types.is_empty() {
            return true;
        }
        game_type.map_or(false, |current| {
            self.game_types.iter().any(|wanted| wanted.eq_ignore_ascii_case(current))
        })
    }
}

fn deserialize_pattern_type<'de, D: Deserializer<'de>>(deserializer: D) -> Result<KillPatternType, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::String(text) => KillPatternType::parse(&text),
        _ => KillPatternType::All,
    })
}

/// A hit from [`CompiledKillPatterns::match_line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillPatternHit {
    /// Name of the filter that matched.
    pub filter: String,
    /// The player named by the `<target>` group (empty when the pattern has none).
    pub target: String,
}

/// Loaded `kill-sound-chat-patterns.json` filters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KillSoundPatterns {
    filters: Vec<KillSoundFilter>,
}

impl KillSoundPatterns {
    /// Parse the filter array. Bounded by [`MAX_KILL_FILTERS`] and
    /// [`MAX_KILL_PATTERNS_PER_FILTER`]; over-cap input is an error.
    pub fn from_json(text: &str) -> Result<Self, SoundError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let filters: Vec<KillSoundFilter> = serde_json::from_str(text)?;
        if filters.len() > MAX_KILL_FILTERS {
            return Err(SoundError::CapExceeded {
                what: "kill-sound filters",
                count: filters.len(),
                max: MAX_KILL_FILTERS,
            });
        }
        for filter in &filters {
            if filter.patterns.len() > MAX_KILL_PATTERNS_PER_FILTER {
                return Err(SoundError::CapExceeded {
                    what: "patterns in one kill-sound filter",
                    count: filter.patterns.len(),
                    max: MAX_KILL_PATTERNS_PER_FILTER,
                });
            }
        }
        Ok(Self { filters })
    }

    /// Load the filter file from disk.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, SoundError> {
        let text = fs::read_to_string(path)?;
        Self::from_json(&text)
    }

    pub fn filters(&self) -> &[KillSoundFilter] {
        &self.filters
    }

    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
    }

    /// Substitute the placeholders and compile every filter for one local
    /// player name. Compilation is bounded: each filter is a [`PatternSet`].
    pub fn compile(&self, local_name: &str) -> Result<CompiledKillPatterns, SoundError> {
        let mut entries = Vec::with_capacity(self.filters.len());
        for filter in &self.filters {
            if filter.patterns.is_empty() {
                continue;
            }
            let mut specs = Vec::with_capacity(filter.patterns.len());
            for template in &filter.patterns {
                let regex = substitute_kill_pattern(template, local_name);
                let has_target = template.contains("<target>");
                let mut spec = serde_json::Map::new();
                spec.insert("regex".to_string(), serde_json::Value::String(regex));
                spec.insert("kind".to_string(), serde_json::Value::String("kill_sound".to_string()));
                if has_target {
                    spec.insert(
                        "groupLabel".to_string(),
                        serde_json::Value::String("target".to_string()),
                    );
                }
                specs.push(serde_json::Value::Object(spec));
            }
            let json = serde_json::Value::Array(specs).to_string();
            let set = PatternSet::from_json(&json)?;
            entries.push(CompiledKillFilter { filter: filter.clone(), set });
        }
        Ok(CompiledKillPatterns { entries })
    }
}

#[derive(Debug, Clone)]
struct CompiledKillFilter {
    filter: KillSoundFilter,
    set: PatternSet,
}

/// Filters compiled for one local player name, ready to match chat lines.
#[derive(Debug, Clone, Default)]
pub struct CompiledKillPatterns {
    entries: Vec<CompiledKillFilter>,
}

impl CompiledKillPatterns {
    /// First applicable filter that matches, with the target it captured.
    pub fn match_line(
        &self,
        line: &str,
        is_hypixel: bool,
        game_type: Option<&str>,
    ) -> Option<KillPatternHit> {
        for entry in &self.entries {
            if !entry.filter.applies(is_hypixel, game_type) {
                continue;
            }
            if let Some(hit) = entry.set.matches(line).into_iter().next() {
                return Some(KillPatternHit {
                    filter: entry.filter.name.clone(),
                    target: hit.label.unwrap_or_default(),
                });
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Substitute `<username>` with the quoted local name and `<target>` with the
/// named target group, exactly like Lunar before it compiles the template.
pub fn substitute_kill_pattern(template: &str, local_name: &str) -> String {
    template
        .replace("<username>", &regex_quote(local_name))
        .replace("<target>", TARGET_GROUP)
}

/// Escape regex metacharacters so a player name is matched literally. The
/// workspace regex engine has no `\Q...\E`.
pub fn regex_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '.' | '^' | '$' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// Music
// ---------------------------------------------------------------------------

/// One playable track: a resource id and its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackDef {
    pub id: &'static str,
    pub duration_secs: u32,
}

impl TrackDef {
    pub const fn new(id: &'static str, duration_secs: u32) -> Self {
        Self { id, duration_secs }
    }
}

/// The five Christmas menu tracks with Lunar's hard-coded durations.
pub const CHRISTMAS_TRACKS: [TrackDef; 5] = [
    TrackDef::new("lunar:sound/jingle_through_the_snow.ogg", 166),
    TrackDef::new("lunar:sound/twelve_days_of_christmas.ogg", 237),
    TrackDef::new("lunar:sound/we_wish_you.ogg", 119),
    TrackDef::new("lunar:sound/jingle_bells.ogg", 139),
    TrackDef::new("lunar:sound/silent_night.ogg", 114),
];

/// A rotating track list with a volume derived from Lunar's 0-10 setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    tracks: Vec<TrackDef>,
    index: usize,
    volume: f32,
}

impl Default for Playlist {
    fn default() -> Self {
        Self { tracks: Vec::new(), index: 0, volume: 0.5 }
    }
}

impl Playlist {
    /// Playlist over an arbitrary track list.
    pub fn new(tracks: Vec<TrackDef>) -> Self {
        Self { tracks, index: 0, volume: 0.5 }
    }

    /// The seasonal Christmas rotation.
    pub fn christmas() -> Self {
        Self::new(CHRISTMAS_TRACKS.to_vec())
    }

    pub fn tracks(&self) -> &[TrackDef] {
        &self.tracks
    }

    /// The track currently selected.
    pub fn current(&self) -> Option<TrackDef> {
        self.tracks.get(self.index).copied()
    }

    /// Advance to the next track, wrapping; returns the new track.
    pub fn next(&mut self) -> Option<TrackDef> {
        if self.tracks.is_empty() {
            return None;
        }
        self.index = (self.index + 1) % self.tracks.len();
        self.current()
    }

    /// Jump to a specific index, clamped into range.
    pub fn skip_to(&mut self, index: usize) -> Option<TrackDef> {
        if self.tracks.is_empty() {
            return None;
        }
        self.index = index.min(self.tracks.len() - 1);
        self.current()
    }

    /// Lunar's music volume: `configured / 10`, clamped to 0..=1, with 0.5
    /// when no setting exists.
    pub fn set_configured_volume(&mut self, configured: Option<f32>) {
        self.volume = Self::volume_from_config(configured);
    }

    /// The `configured / 10` rule on its own.
    pub fn volume_from_config(configured: Option<f32>) -> f32 {
        match configured {
            Some(value) if value.is_finite() => (value / 10.0).clamp(0.0, 1.0),
            _ => 0.5,
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Total length of every track, in seconds.
    pub fn total_duration_secs(&self) -> u32 {
        self.tracks.iter().map(|track| track.duration_secs).sum()
    }
}

/// One record of `~/.lunarclient/settings/game/jams.json` (Lunar `StyngrSong`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JamTrack {
    pub id: i32,
    /// UUID as text; kept as a string so a malformed value never kills the list.
    pub styngr_id: String,
    pub name: String,
    pub image: String,
    /// URL of the MP3 played through the sound bridge.
    pub song: String,
    pub artist: String,
    pub album: String,
    pub lyrics: String,
    pub duration_millis: i64,
    pub copyright_safe: bool,
    pub genres: Vec<String>,
}

impl JamTrack {
    /// The playable URL, or the empty string when none is set.
    pub fn url(&self) -> &str {
        &self.song
    }
}

/// Parse `jams.json`, bounded at [`MAX_JAM_TRACKS`]; records missing a URL are
/// dropped rather than played as silence.
pub fn parse_jams(text: &str) -> Result<Vec<JamTrack>, SoundError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut tracks: Vec<JamTrack> = serde_json::from_str(text)?;
    if tracks.len() > MAX_JAM_TRACKS {
        return Err(SoundError::CapExceeded {
            what: "jam tracks",
            count: tracks.len(),
            max: MAX_JAM_TRACKS,
        });
    }
    tracks.retain(|track| !track.song.trim().is_empty());
    Ok(tracks)
}

// ---------------------------------------------------------------------------
// Sound events
// ---------------------------------------------------------------------------

/// Named UI / notification / cosmetic sounds the helper can play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoundEvent {
    /// Button click (`ui.button.click`, alias of `gui.button.press` on 1.8).
    UiButton,
    /// Menu open/close (`lunar:sound/transition.ogg`).
    MenuTransition,
    /// Generic notification chime.
    Notification,
    /// Friend message (`lunar:sound/friend_message.ogg`).
    FriendMessage,
    /// Low-health heartbeat (`lunar:sound/heartbeat.ogg`).
    Heartbeat,
    /// Voice-chat volume up (`lunar:sound/voice_up.ogg`).
    VoiceUp,
    /// Voice-chat volume down (`lunar:sound/voice_down.ogg`).
    VoiceDown,
    /// Spray placement, 1..=4 (`lunar:sound/spray/spraySoundN.ogg`).
    Spray(u8),
}

impl SoundEvent {
    /// Every fixed event; [`SoundEvent::Spray`] is represented by its first sound.
    pub const ALL: [SoundEvent; 8] = [
        SoundEvent::UiButton,
        SoundEvent::MenuTransition,
        SoundEvent::Notification,
        SoundEvent::FriendMessage,
        SoundEvent::Heartbeat,
        SoundEvent::VoiceUp,
        SoundEvent::VoiceDown,
        SoundEvent::Spray(1),
    ];

    /// Resource id to hand to the sound bridge.
    pub fn resource(self) -> &'static str {
        match self {
            SoundEvent::UiButton => "minecraft:ui.button.click",
            SoundEvent::MenuTransition => "lunar:sound/transition.ogg",
            SoundEvent::Notification => "minecraft:random.orb",
            SoundEvent::FriendMessage => "lunar:sound/friend_message.ogg",
            SoundEvent::Heartbeat => "lunar:sound/heartbeat.ogg",
            SoundEvent::VoiceUp => "lunar:sound/voice_up.ogg",
            SoundEvent::VoiceDown => "lunar:sound/voice_down.ogg",
            SoundEvent::Spray(slot) => match slot.clamp(1, 4) {
                1 => "lunar:sound/spray/spraySound1.ogg",
                2 => "lunar:sound/spray/spraySound2.ogg",
                3 => "lunar:sound/spray/spraySound3.ogg",
                _ => "lunar:sound/spray/spraySound4.ogg",
            },
        }
    }

    /// Default playback volume for this event.
    pub fn default_volume(self) -> f32 {
        match self {
            SoundEvent::UiButton => 0.5,
            SoundEvent::MenuTransition => 1.0,
            SoundEvent::Notification => 0.8,
            SoundEvent::FriendMessage => 1.0,
            SoundEvent::Heartbeat => 0.6,
            SoundEvent::VoiceUp | SoundEvent::VoiceDown => 0.7,
            SoundEvent::Spray(_) => 1.0,
        }
    }

    /// Spray sound for a spray hash, Lunar's `hashCode() & 3`.
    pub fn spray_for_hash(hash: i32) -> SoundEvent {
        SoundEvent::Spray(((hash & 3) as u8) + 1)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn registered(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn id_map_builds_symmetric_alias_groups() {
        let map = SoundIdMap::from_json(
            r#"{
                "minecraft:ambient.cave": ["minecraft:ambient.cave.cave"],
                "minecraft:ambient.cave.cave": ["minecraft:ambient.cave"],
                "minecraft:block.growing_plant.crop": ["minecraft:mob.sheep.shear", "minecraft:entity.mooshroom.shear", "minecraft:entity.snow_golem.shear"]
            }"#,
        )
        .unwrap();
        assert_eq!(map.len(), 3);
        assert_eq!(map.alias_edges(), 5);
        assert!(map.alias_group("minecraft:ambient.cave").unwrap().contains("minecraft:ambient.cave.cave"));
        assert!(map.alias_group("minecraft:ambient.cave.cave").unwrap().contains("minecraft:ambient.cave"));

        // Three-alias key: every member sees the other three, never itself.
        let group = map.alias_group("minecraft:mob.sheep.shear").unwrap();
        assert_eq!(group.len(), 3);
        assert!(group.contains("minecraft:block.growing_plant.crop"));
        assert!(!group.contains("minecraft:mob.sheep.shear"));

        // Search hits through the group, like the sound picker.
        assert!(map.matches_query("minecraft:block.growing_plant.crop", "shear"));
        assert!(!map.matches_query("minecraft:block.growing_plant.crop", "nothing"));
    }

    #[test]
    fn id_map_resolves_registered_and_aliases() {
        let map = SoundIdMap::from_json(
            r#"{
                "minecraft:gui.button.press": ["minecraft:ui.button.click"],
                "minecraft:ui.button.click": ["minecraft:gui.button.press"],
                "minecraft:random.bow": ["minecraft:entity.arrow.shoot"]
            }"#,
        )
        .unwrap();
        let live = registered(&["minecraft:ui.button.click", "minecraft:entity.arrow.shoot"]);

        // Registered ids win over the alias walk.
        assert_eq!(map.resolve("minecraft:ui.button.click", &live).as_deref(), Some("minecraft:ui.button.click"));
        // Unregistered ids resolve to the first registered alias.
        assert_eq!(map.resolve("minecraft:gui.button.press", &live).as_deref(), Some("minecraft:ui.button.click"));
        assert_eq!(map.resolve("minecraft:random.bow", &live).as_deref(), Some("minecraft:entity.arrow.shoot"));
        // Nothing registered and no registered alias: fail closed.
        assert_eq!(map.resolve("minecraft:unknown", &live), None);
        assert_eq!(map.resolve("minecraft:gui.button.press", &registered(&[])), None);
    }

    #[test]
    fn id_map_is_bounded_and_fails_closed() {
        // Wrong root shape.
        assert!(matches!(SoundIdMap::from_json("[]"), Err(SoundError::InvalidId { .. })));
        // Alias list not an array.
        assert!(matches!(
            SoundIdMap::from_json(r#"{"minecraft:a": "minecraft:b"}"#),
            Err(SoundError::InvalidId { .. })
        ));
        // Over-long id.
        let long = "a".repeat(MAX_SOUND_ID_CHARS + 1);
        assert!(matches!(
            SoundIdMap::from_json(&format!(r#"{{"{long}": []}}"#)),
            Err(SoundError::InvalidId { .. })
        ));
        // Too many aliases for one key.
        let aliases = (0..=MAX_ALIASES_PER_KEY)
            .map(|i| format!("\"minecraft:a{i}\""))
            .collect::<Vec<_>>()
            .join(",");
        assert!(matches!(
            SoundIdMap::from_json(&format!(r#"{{"minecraft:root": [{aliases}]}}"#)),
            Err(SoundError::CapExceeded { .. })
        ));
        // Too many keys.
        let entries = (0..=MAX_ID_MAP_KEYS)
            .map(|i| format!("\"minecraft:k{i}\": []"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(matches!(
            SoundIdMap::from_json(&format!("{{{entries}}}")),
            Err(SoundError::CapExceeded { .. })
        ));
        // Non-string aliases are dropped, not fatal.
        let map = SoundIdMap::from_json(r#"{"minecraft:a": ["minecraft:b", 7, null]}"#).unwrap();
        assert_eq!(map.aliases("minecraft:a").to_vec(), vec!["minecraft:b".to_string()]);
    }

    #[test]
    fn sound_option_round_trips_and_parses_every_kind() {
        let default = SoundOption::default();
        assert_eq!(default.value, "none");
        assert_eq!(default.volume, 25);
        assert_eq!(default.kind(), SoundOptionKind::None);

        let file = SoundOption::new("file:ding.wav", 60);
        assert_eq!(file.kind(), SoundOptionKind::File("ding.wav".to_string()));
        assert!(file.is_file_like());
        assert_eq!(file.file_name(), Some("ding.wav"));
        assert_eq!(file.resource_id(), None);
        assert_eq!(file.directory(Path::new("shared"), Path::new("custom")), Some(PathBuf::from("shared")));
        assert!((file.volume_scale() - 0.6).abs() < 1e-6);

        let custom = SoundOption::new("custom:boop.ogg", 10);
        assert_eq!(custom.kind(), SoundOptionKind::Custom("boop.ogg".to_string()));
        assert_eq!(custom.directory(Path::new("shared"), Path::new("custom")), Some(PathBuf::from("custom")));

        let resource = SoundOption::new("lunar:sound/heartbeat.ogg", 100);
        assert_eq!(resource.kind(), SoundOptionKind::Resource("lunar:sound/heartbeat.ogg".to_string()));
        assert_eq!(resource.resource_id(), Some("lunar:sound/heartbeat.ogg"));
        assert_eq!(resource.directory(Path::new("shared"), Path::new("custom")), None);

        // Serde round trip keeps value and volume.
        let json = serde_json::to_string(&file).unwrap();
        let back: SoundOption = serde_json::from_str(&json).unwrap();
        assert_eq!(back, file);

        // Bare string shorthand gets the default volume.
        let shorthand: SoundOption = serde_json::from_str("\"none\"").unwrap();
        assert_eq!(shorthand.volume, DEFAULT_SOUND_OPTION_VOLUME);

        // Volume is clamped on input and on set.
        let high: SoundOption = serde_json::from_str(r#"{"value":"none","volume":300}"#).unwrap();
        assert_eq!(high.volume, 100);
        let low: SoundOption = serde_json::from_str(r#"{"value":"none","volume":-5}"#).unwrap();
        assert_eq!(low.volume, 0);
        let mut option = SoundOption::new("none", 10);
        option.set_volume(200);
        assert_eq!(option.volume, 100);
    }

    #[test]
    fn sound_file_rules_are_enforced() {
        assert!(SoundCatalog::is_sound_file_name("ding.ogg"));
        assert!(SoundCatalog::is_sound_file_name("ding.MP3"));
        assert!(SoundCatalog::is_sound_file_name("ding.wav"));
        assert!(!SoundCatalog::is_sound_file_name("ding.txt"));
        assert!(!SoundCatalog::is_sound_file_name("ding"));
        assert!(!SoundCatalog::is_sound_file_name("sub/ding.wav"));
        assert!(!SoundCatalog::is_sound_file_name("..\\ding.wav"));
        assert!(!SoundCatalog::is_sound_file_name("../ding.wav"));
        assert!(SoundCatalog::is_kill_sound_file_name("ding.wav"));
        assert!(SoundCatalog::is_kill_sound_file_name("ding.mp3"));
        assert!(!SoundCatalog::is_kill_sound_file_name("ding.ogg"));

        assert!(SoundCatalog::validate_sound_file("ding.ogg", 1024).is_ok());
        assert!(SoundCatalog::validate_sound_file("ding.ogg", 0).is_err());
        assert!(SoundCatalog::validate_sound_file("ding.ogg", MAX_SOUND_FILE_BYTES + 1).is_err());
        assert!(SoundCatalog::validate_kill_sound_file("ding.ogg", 1024).is_err());
        assert_eq!(SoundCatalog::lunar_assets().len(), 14);
        assert!(SoundCatalog::lunar_assets().iter().any(|asset| asset.path.ends_with("heartbeat.ogg")));
    }

    #[test]
    fn sound_file_names_reject_windows_path_prefixes() {
        // `Path::join("C:ding.wav")` replaces the base directory on Windows, so a
        // drive-relative name must never pass the "plain file name" rule.
        assert!(!SoundCatalog::is_sound_file_name("C:ding.wav"));
        assert!(!SoundCatalog::is_kill_sound_file_name("C:kill.wav"));
        assert!(SoundCatalog::validate_sound_file("C:ding.wav", 1024).is_err());
        assert!(!SoundCatalog::is_sound_file_name("ding.wav:stream"));
    }

    #[test]
    fn kill_cache_expires_after_fifteen_seconds() {
        let mut cache = KillCache::new();
        assert_eq!(cache.ttl_ms(), KILL_CACHE_TTL_MS);
        assert!(cache.insert("Steve", KillEvent::Bow, 1_000));
        assert_eq!(cache.get("Steve", 1_001), Some(KillEvent::Bow));
        assert_eq!(cache.take("Steve", 15_999), Some(KillEvent::Bow));
        // Taken once, gone.
        assert_eq!(cache.take("Steve", 15_999), None);

        assert!(cache.insert("Alex", KillEvent::Melee, 1_000));
        // At exactly the TTL the entry is expired.
        assert_eq!(cache.take("Alex", 16_000), None);
        assert!(cache.is_empty());
    }

    #[test]
    fn kill_cache_is_bounded_and_ignores_blank_names() {
        let mut cache = KillCache::with_limits(1_000, 2);
        assert!(!cache.insert("   ", KillEvent::Player, 0));
        assert!(cache.insert("Aaa", KillEvent::Player, 10));
        assert!(cache.insert("Bbb", KillEvent::Melee, 20));
        // Third insert evicts the oldest (Aaa).
        assert!(cache.insert("Ccc", KillEvent::Bow, 30));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get("Aaa", 30), None);
        assert_eq!(cache.get("Bbb", 30), Some(KillEvent::Melee));
        assert_eq!(cache.get("Ccc", 30), Some(KillEvent::Bow));
        cache.clear();
        assert!(cache.is_empty());
    }

    #[test]
    fn projectile_tracking_respects_the_three_block_radius_and_the_cap() {
        let mut tracker = ProjectileTracker::new();
        assert!(tracker.on_spawn(1, ProjectileKind::Arrow, true, 99.0));
        assert!(tracker.on_spawn(2, ProjectileKind::FishingRod, false, PROJECTILE_TRACK_RADIUS));
        assert!(!tracker.on_spawn(3, ProjectileKind::Throwable, false, PROJECTILE_TRACK_RADIUS + 0.01));
        assert!(!tracker.on_spawn(4, ProjectileKind::Arrow, false, f64::NAN));
        assert_eq!(tracker.len(), 2);

        assert_eq!(tracker.on_hit(1), Some(ProjectileKind::Arrow));
        assert_eq!(tracker.on_hit(1), None);
        assert_eq!(tracker.on_remove(2), Some(ProjectileKind::FishingRod));
        assert!(tracker.is_empty());

        // Bounded FIFO: the cap holds and the oldest id falls out.
        for id in 0..(MAX_TRACKED_PROJECTILES as i32 + 8) {
            tracker.on_spawn(id, ProjectileKind::Throwable, true, 0.0);
        }
        assert_eq!(tracker.len(), MAX_TRACKED_PROJECTILES);
        assert!(!tracker.contains(0));
        assert!(tracker.contains(MAX_TRACKED_PROJECTILES as i32 + 7));

        // Kind parsing and the event each family emits.
        assert_eq!(ProjectileKind::parse("EntityArrow"), Some(ProjectileKind::Arrow));
        assert_eq!(ProjectileKind::parse("EntityFishHook"), Some(ProjectileKind::FishingRod));
        assert_eq!(ProjectileKind::parse("EntitySnowball"), Some(ProjectileKind::Throwable));
        assert_eq!(ProjectileKind::parse("EntityCow"), None);
        assert_eq!(ProjectileKind::Arrow.kill_event(), KillEvent::Bow);
        assert_eq!(KillEvent::Rod.slot(), KillSoundType::RodKill);
    }

    #[test]
    fn kill_config_serializes_six_slots_and_round_trips() {
        let config = KillSoundConfig::default();
        assert_eq!(config.slots.len(), 6);
        assert!(!config.enabled);
        assert_eq!(config.slot(KillSoundType::PlayerKill).unwrap().volume, 100);
        assert_eq!(config.sound_for(KillSoundType::PlayerKill), None, "feature is off by default");

        let json = serde_json::to_string(&config).unwrap();
        let back: KillSoundConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, config);

        // Enabling the feature and a slot yields the fallback id and 0..1 volume.
        let mut config = KillSoundConfig::default();
        config.enabled = true;
        config.slot_mut(KillSoundType::MeleeKill).set_volume(40);
        let (id, volume) = config.sound_for(KillSoundType::MeleeKill).unwrap();
        assert_eq!(id, KillSoundType::MeleeKill.default_sound());
        assert!((volume - 0.4f32).abs() < 1e-6);
        config.slot_mut(KillSoundType::MeleeKill).enabled = false;
        assert_eq!(config.sound_for(KillSoundType::MeleeKill), None);

        // Unknown keys are dropped, known keys fold case and dashes.
        let tolerant: KillSoundConfig = serde_json::from_str(
            r#"{"enabled":true,"BOW-KILL":{"volume":55,"fileName":"shot.wav"},"who_knows":{"volume":1}}"#,
        )
        .unwrap();
        assert!(tolerant.enabled);
        assert_eq!(tolerant.slot(KillSoundType::BowKill).unwrap().volume, 55);
        assert_eq!(tolerant.slot(KillSoundType::BowKill).unwrap().file_name, "shot.wav");
        assert_eq!(tolerant.slots.len(), 6);
    }

    #[test]
    fn death_messages_parse_victim_and_killer() {
        let message = DeathMessage::parse("Steve was slain by Alex").unwrap();
        assert_eq!(message.victim, "Steve");
        assert_eq!(message.killer.as_deref(), Some("Alex"));
        assert!(message.killer_is("alex"));
        assert!(!message.killer_is("Steve"));

        let message = DeathMessage::parse("Steve was shot by a skull from Alex").unwrap();
        assert_eq!(message.victim, "Steve");
        assert_eq!(message.killer.as_deref(), Some("Alex"));

        let message =
            DeathMessage::parse("Steve went off with a bang due to a firework fired from 20 blocks by Alex")
                .unwrap();
        assert_eq!(message.killer.as_deref(), Some("Alex"));

        let message = DeathMessage::parse("Steve was slain by Alex using [Diamond Sword]").unwrap();
        assert_eq!(message.killer.as_deref(), Some("Alex"));

        let message = DeathMessage::parse("§cSteve§r was killed by Alex").unwrap();
        assert_eq!(message.victim, "Steve");

        // Environmental deaths have a victim but no killer.
        let message = DeathMessage::parse("Steve fell from a high place").unwrap();
        assert_eq!(message.victim, "Steve");
        assert_eq!(message.killer, None);

        // Unrelated chat is not a death message.
        assert_eq!(DeathMessage::parse("Alex: hello Steve"), None);
    }

    #[test]
    fn kill_chat_patterns_compile_match_and_gate() {
        let json = r#"[
            {"name":"MINECRAFT_DEFAULTS","patterns":["^<target> was (killed|slain|shot) by \\b<username>\\b"],"type":"ALL","gameTypes":[]},
            {"name":"HYPIXEL_GAMEMODES","patterns":["^<target>.* (was|by|of|to|on|for|with|from|while) .*\\b<username>\\b"],"type":"HYPIXEL","gameTypes":["BEDWARS","SKYWARS"]}
        ]"#;
        let patterns = KillSoundPatterns::from_json(json).unwrap();
        assert_eq!(patterns.filters().len(), 2);
        assert_eq!(patterns.filters()[0].kind, KillPatternType::All);

        // Substitution is literal for the local name and names the target group.
        assert_eq!(
            substitute_kill_pattern("<target> was slain by <username>", "Alex"),
            format!("{TARGET_GROUP} was slain by Alex")
        );
        assert_eq!(regex_quote("a.b*c"), "a\\.b\\*c");

        let compiled = patterns.compile("Alex").unwrap();
        assert_eq!(compiled.len(), 2);

        let hit = compiled.match_line("Steve was slain by Alex", false, None).unwrap();
        assert_eq!(hit.target, "Steve");
        assert_eq!(hit.filter, "MINECRAFT_DEFAULTS");

        // Hypixel filter needs the flag and the game type.
        let line = "Steve was knocked into the void by Alex";
        assert_eq!(compiled.match_line(line, false, Some("BEDWARS")), None);
        assert!(compiled.match_line(line, true, Some("BEDWARS")).is_some());
        assert!(compiled.match_line(line, true, Some("bedwars")).is_some());
        assert!(compiled.match_line(line, true, Some("DUELS")).is_none());
        assert!(compiled.match_line(line, true, None).is_none());

        // A non-matching line stays quiet.
        assert_eq!(compiled.match_line("Alex: gg Steve", true, Some("BEDWARS")), None);

        // Filter gating in isolation.
        let hypixel = &patterns.filters()[1];
        assert!(hypixel.applies(true, Some("SKYWARS")));
        assert!(!hypixel.applies(false, Some("SKYWARS")));
        assert!(!hypixel.applies(true, Some("SURVIVAL")));
        assert!(patterns.filters()[0].applies(false, None));
    }

    #[test]
    fn kill_patterns_are_bounded() {
        let filters = (0..=MAX_KILL_FILTERS)
            .map(|i| format!(r#"{{"name":"f{i}","patterns":[],"type":"ALL","gameTypes":[]}}"#))
            .collect::<Vec<_>>()
            .join(",");
        assert!(matches!(
            KillSoundPatterns::from_json(&format!("[{filters}]")),
            Err(SoundError::CapExceeded { .. })
        ));

        let many_patterns = (0..=MAX_KILL_PATTERNS_PER_FILTER)
            .map(|i| format!("\"p{i}\""))
            .collect::<Vec<_>>()
            .join(",");
        assert!(matches!(
            KillSoundPatterns::from_json(&format!(
                r#"[{{"name":"f","patterns":[{many_patterns}],"type":"ALL","gameTypes":[]}}]"#
            )),
            Err(SoundError::CapExceeded { .. })
        ));

        // Malformed JSON is an error, not a panic.
        assert!(matches!(KillSoundPatterns::from_json("{ nope"), Err(SoundError::Json(_))));
    }

    #[test]
    fn playlist_rotates_christmas_tracks() {
        let mut playlist = Playlist::christmas();
        assert_eq!(playlist.tracks().len(), 5);
        assert_eq!(playlist.total_duration_secs(), 166 + 237 + 119 + 139 + 114);
        assert_eq!(playlist.current().unwrap().id, "lunar:sound/jingle_through_the_snow.ogg");
        assert_eq!(playlist.next().unwrap().duration_secs, 237);
        assert_eq!(playlist.skip_to(4).unwrap().duration_secs, 114);
        assert_eq!(playlist.next().unwrap().id, CHRISTMAS_TRACKS[0].id);

        // Volume: configured / 10, default 0.5, clamped.
        playlist.set_configured_volume(None);
        assert_eq!(playlist.volume(), 0.5);
        playlist.set_configured_volume(Some(7.0));
        assert!((playlist.volume() - 0.7).abs() < 1e-6);
        playlist.set_configured_volume(Some(50.0));
        assert_eq!(playlist.volume(), 1.0);
        playlist.set_configured_volume(Some(-3.0));
        assert_eq!(playlist.volume(), 0.0);

        // Empty playlist never panics.
        let mut empty = Playlist::default();
        assert_eq!(empty.next(), None);
        assert_eq!(empty.current(), None);
        assert_eq!(empty.skip_to(3), None);
    }

    #[test]
    fn jams_parse_bounded_and_drop_url_less_records() {
        let json = r#"[
            {"id":1,"styngrId":"00000000-0000-0000-0000-000000000001","name":"One","image":"i.png","song":"https://cdn/one.mp3","artist":"A","album":"B","lyrics":"la","durationMillis":1234,"copyrightSafe":true,"genres":["pop"]},
            {"id":2,"name":"No URL"}
        ]"#;
        let jams = parse_jams(json).unwrap();
        assert_eq!(jams.len(), 1);
        assert_eq!(jams[0].name, "One");
        assert_eq!(jams[0].url(), "https://cdn/one.mp3");
        assert_eq!(jams[0].duration_millis, 1234);
        assert!(jams[0].copyright_safe);
        assert_eq!(jams[0].genres, vec!["pop".to_string()]);

        assert!(matches!(parse_jams("{ nope"), Err(SoundError::Json(_))));

        let too_many = format!(
            "[{}]",
            (0..=MAX_JAM_TRACKS)
                .map(|i| format!(r#"{{"id":{i},"song":"u{i}"}}"#))
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(matches!(parse_jams(&too_many), Err(SoundError::CapExceeded { .. })));

        // Missing fields default instead of failing the whole file.
        let sparse = parse_jams(r#"[{"song":"https://cdn/x.mp3"}]"#).unwrap();
        assert_eq!(sparse.len(), 1);
        assert_eq!(sparse[0].id, 0);
        assert!(sparse[0].genres.is_empty());
    }

    /// Walk up from the crate directory to the workspace root (the one holding `research/`).
    /// Works whether this module is compiled in place or from a scratch harness under `target/`.
    fn repo_root() -> Option<PathBuf> {
        let mut dir = Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
        for _ in 0..8 {
            if dir.join("research/17/lunar-harvest").is_dir() {
                return Some(dir);
            }
            dir = dir.parent()?.to_path_buf();
        }
        None
    }

    #[test]
    fn real_lunar_sound_files_load() {
        let Some(root) = repo_root() else {
            eprintln!("harvested Lunar files not present, skipping");
            return;
        };
        let map_path = root.join("research/17/lunar-harvest/jar/assets/lunar/sound/sound_id_map.json");
        if !map_path.exists() {
            eprintln!("sound_id_map.json not present, skipping");
            return;
        }
        let map = SoundIdMap::from_path(&map_path).unwrap();
        println!("id map keys={} edges={}", map.len(), map.alias_edges());
        assert_eq!(map.len(), 896);
        assert_eq!(map.alias_edges(), 1176);

        // Every group is symmetric: a member's own group points back.
        for id in map.known_ids() {
            let group = map.alias_group(id).unwrap();
            for member in group {
                let back = map.alias_group(member).unwrap();
                assert!(back.contains(id), "{id} -> {member} is not reciprocal");
            }
        }

        // A legacy button id resolves to the modern registered one.
        let live = registered(&["minecraft:ui.button.click"]);
        assert_eq!(
            map.resolve("minecraft:gui.button.press", &live).as_deref(),
            Some("minecraft:ui.button.click")
        );

        // The harvested kill-sound filters compile and match a real death line.
        let kill_path =
            root.join("research/17/lunar-harvest/install/offline/multiver/kill-sound-chat-patterns.json");
        if kill_path.exists() {
            let patterns = KillSoundPatterns::from_path(&kill_path).unwrap();
            let compiled = patterns.compile("Alex").unwrap();
            let hit = compiled.match_line("Steve was slain by Alex", false, None).unwrap();
            assert_eq!(hit.target, "Steve");
        }
    }

    #[test]
    fn sound_events_name_real_resources() {
        let mut seen = BTreeSet::new();
        for event in SoundEvent::ALL {
            let resource = event.resource();
            assert!(resource.contains(':'), "{resource}");
            assert!(seen.insert(resource), "duplicate resource {resource}");
            assert!((0.0..=1.0).contains(&event.default_volume()));
        }
        assert_eq!(SoundEvent::UiButton.resource(), "minecraft:ui.button.click");
        assert_eq!(SoundEvent::Spray(0).resource(), "lunar:sound/spray/spraySound1.ogg");
        assert_eq!(SoundEvent::Spray(9).resource(), "lunar:sound/spray/spraySound4.ogg");
        assert_eq!(SoundEvent::spray_for_hash(5), SoundEvent::Spray(2));
    }
}
