//! The account-manager backend: one typed view over the two account stores the
//! launcher works with.
//!
//! - the ojbs store ([`crate::store::AccountStore`], `%APPDATA%\ojbs\accounts.json`),
//! - Lunar Client's store ([`crate::lunar::LunarStore`], `settings/game/accounts.json`),
//! - per-account metadata (skin, cape, rank display name) kept beside the ojbs
//!   store in `accounts.meta.json`.
//!
//! [`AccountManager`] merges the three into [`AccountSummary`] rows, and offers
//! the operations a launcher needs: add, remove, switch, refresh scheduling
//! ([`AccountManager::refresh_due`], [`AccountManager::next_refresh_deadline`]),
//! Lunar account and alt-manager import, and a bounded JSON export/import for
//! backup and transfer.
//!
//! Every file this module writes goes through
//! [`AccountManager::save`], which keeps one `.bak` of the previous contents and
//! replaces the file atomically (temp file, fsync, rename). Every file it reads is
//! bounded by size, JSON depth and entry count before anything is allocated.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::auth::{AuthError, MinecraftProfile};
use crate::jwt::now_unix;
use crate::limits::{json_depth, CLOCK_SKEW_SECS, MAX_JSON_DEPTH, MAX_STORE_BYTES};
use crate::lunar::{
    self, normalize_uuid, ImportedAccount, LunarAccount, LunarError, LunarStore,
    LUNAR_IMPORT_SOURCE,
};
use crate::lunar_alt::{AltError, AltStore};
use crate::lunar_api::Rank;
use crate::redact::redact;
use crate::skins::{Cape, Skin, SkinState, SkinVariant, MAX_TEXTURE_URL_BYTES};
use crate::store::{AccountStore, StoreError, StoredAccount};
use crate::token::TokenSet;

// ---------------------------------------------------------------------------
// Limits
// ---------------------------------------------------------------------------

/// Version of the metadata sidecar written by this module.
pub const METADATA_VERSION: u32 = 1;

/// Version of the JSON export written by this module.
pub const EXPORT_VERSION: u32 = 1;

/// Margin before expiry at which an account is considered due for a refresh.
pub const DEFAULT_REFRESH_MARGIN_SECS: u64 = 5 * 60;

/// Largest number of metadata entries accepted from a sidecar or export.
pub const MAX_METADATA_ENTRIES: usize = 1024;

/// Largest number of accounts held by the ojbs store through this manager.
pub const MAX_STORE_ACCOUNTS: usize = 1024;

/// Largest number of accounts accepted in one JSON export.
pub const MAX_EXPORT_ACCOUNTS: usize = 1024;

/// Largest JSON export or metadata file accepted (same budget as a store).
pub const MAX_EXPORT_BYTES: usize = MAX_STORE_BYTES;

/// Longest custom display name kept per account.
pub const MAX_DISPLAY_NAME_CHARS: usize = 64;

/// Longest rank id/name kept per account.
pub const MAX_RANK_FIELD_CHARS: usize = 64;

/// Longest rank colour string kept per account.
pub const MAX_COLOR_CHARS: usize = 16;

/// Longest metadata key (a 32-hex UUID or a player name).
pub const MAX_KEY_CHARS: usize = 64;

/// Suffix of the single backup file kept next to a saved file.
pub const BACKUP_SUFFIX: &str = ".bak";

/// Suffix of the temporary file used for the atomic rename.
const TEMP_SUFFIX: &str = ".ojbs.tmp";

/// Source tag written for accounts imported from Lunar's alt manager.
pub const ALT_MANAGER_SOURCE: &str = "lunar-altmanager";

// ---------------------------------------------------------------------------
// Metadata
// ---------------------------------------------------------------------------

/// Per-account presentation metadata: the skin/cape currently shown and the
/// rank Lunar reports for the account.
///
/// Every field is optional on the wire, so a metadata file written by an older
/// build still loads. Tokens are never stored here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountMetadata {
    /// Currently equipped skin (texture URL, variant, state).
    pub skin: Option<Skin>,
    /// Currently equipped cape.
    pub cape: Option<Cape>,
    /// Lunar rank (`"NONE"` / empty when unranked).
    pub rank: Rank,
    /// Custom display name overriding the Minecraft name in launcher lists.
    pub display_name: String,
    /// Unix seconds of the last write.
    pub updated_at: u64,
}

impl AccountMetadata {
    /// Sets the skin to an active texture URL with the given model variant.
    pub fn with_skin(mut self, url: impl Into<String>, variant: SkinVariant) -> Self {
        self.skin = Some(Skin {
            id: String::new(),
            state: SkinState::Active,
            url: url.into(),
            variant,
        });
        self
    }

    /// Sets the cape to an active texture URL.
    pub fn with_cape(mut self, url: impl Into<String>) -> Self {
        self.cape = Some(Cape {
            id: String::new(),
            state: SkinState::Active,
            url: url.into(),
            alias: String::new(),
        });
        self
    }

    pub fn with_rank(mut self, rank: Rank) -> Self {
        self.rank = rank;
        self
    }

    pub fn with_display_name(mut self, name: impl Into<String>) -> Self {
        self.display_name = name.into();
        self
    }

    /// The rank text to show: its display name, falling back to its id.
    pub fn rank_display_name(&self) -> &str {
        if self.rank.name.trim().is_empty() {
            &self.rank.id
        } else {
            &self.rank.name
        }
    }

    /// The name to show in a launcher list: the custom display name when set.
    pub fn display_label<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.display_name.trim().is_empty() {
            fallback
        } else {
            &self.display_name
        }
    }

    /// True when nothing is set (used to avoid keeping empty entries).
    pub fn is_empty(&self) -> bool {
        self.skin.is_none()
            && self.cape.is_none()
            && self.rank == Rank::default()
            && self.display_name.trim().is_empty()
    }

    /// Bounds every free-text field before it is stored or exported.
    pub fn validate(&self) -> Result<(), ManagerError> {
        if let Some(skin) = &self.skin {
            check_str("skin url", &skin.url, MAX_TEXTURE_URL_BYTES)?;
            check_str("skin id", &skin.id, 64)?;
        }
        if let Some(cape) = &self.cape {
            check_str("cape url", &cape.url, MAX_TEXTURE_URL_BYTES)?;
            check_str("cape id", &cape.id, 64)?;
            check_str("cape alias", &cape.alias, 64)?;
        }
        check_str("rank id", &self.rank.id, MAX_RANK_FIELD_CHARS)?;
        check_str("rank name", &self.rank.name, MAX_RANK_FIELD_CHARS)?;
        check_str("rank color", &self.rank.color_hex, MAX_COLOR_CHARS)?;
        check_str("display name", &self.display_name, MAX_DISPLAY_NAME_CHARS)?;
        Ok(())
    }
}

fn check_str(what: &'static str, value: &str, max: usize) -> Result<(), ManagerError> {
    if value.chars().count() > max {
        return Err(ManagerError::TooLarge { what, max });
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(ManagerError::Invalid { what, reason: "contains control characters" });
    }
    Ok(())
}

/// The metadata sidecar: a versioned map from account key (normalised UUID, or
/// lowercase player name when no UUID is known) to [`AccountMetadata`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountMetadataStore {
    #[serde(default = "default_metadata_version")]
    pub version: u32,
    #[serde(default)]
    pub accounts: BTreeMap<String, AccountMetadata>,
}

fn default_metadata_version() -> u32 {
    METADATA_VERSION
}

impl Default for AccountMetadataStore {
    fn default() -> Self {
        Self { version: METADATA_VERSION, accounts: BTreeMap::new() }
    }
}

impl AccountMetadataStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(path: &Path) -> Result<Self, ManagerError> {
        let text = fs::read_to_string(path)
            .map_err(|source| ManagerError::Io { path: path.to_path_buf(), source })?;
        Self::from_json_str(&text)
    }

    /// Parses a sidecar, bounded by size, JSON depth and entry count.
    pub fn from_json_str(text: &str) -> Result<Self, ManagerError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.len() > MAX_EXPORT_BYTES {
            return Err(ManagerError::TooLarge { what: "metadata file", max: MAX_EXPORT_BYTES });
        }
        let parsed: Self = parse_bounded_json(text, "metadata file")?;
        let mut parsed = parsed;
        if parsed.version == 0 {
            parsed.version = METADATA_VERSION;
        }
        if parsed.version > METADATA_VERSION {
            return Err(ManagerError::UnsupportedVersion {
                what: "metadata file",
                version: parsed.version,
            });
        }
        if parsed.accounts.len() > MAX_METADATA_ENTRIES {
            return Err(ManagerError::TooMany {
                what: "metadata entries",
                max: MAX_METADATA_ENTRIES,
            });
        }
        for (key, metadata) in &parsed.accounts {
            validate_key(key)?;
            metadata.validate()?;
        }
        parsed.accounts.retain(|_, metadata| !metadata.is_empty());
        Ok(parsed)
    }

    pub fn get(&self, key: &str) -> Option<&AccountMetadata> {
        self.accounts.get(key)
    }

    pub fn len(&self) -> usize {
        self.accounts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    /// Inserts or replaces one entry, enforcing the entry cap.
    pub fn insert(&mut self, key: String, metadata: AccountMetadata) -> Result<(), ManagerError> {
        validate_key(&key)?;
        metadata.validate()?;
        if !self.accounts.contains_key(&key) && self.accounts.len() >= MAX_METADATA_ENTRIES {
            return Err(ManagerError::TooMany {
                what: "metadata entries",
                max: MAX_METADATA_ENTRIES,
            });
        }
        if metadata.is_empty() {
            self.accounts.remove(&key);
        } else {
            self.accounts.insert(key, metadata);
        }
        Ok(())
    }

    pub fn remove(&mut self, key: &str) -> Option<AccountMetadata> {
        self.accounts.remove(key)
    }

    /// Merges an imported entry, keeping the newer of the two by `updated_at`.
    pub fn merge(&mut self, key: String, metadata: AccountMetadata) -> Result<bool, ManagerError> {
        if let Some(existing) = self.accounts.get(&key) {
            if existing.updated_at > metadata.updated_at {
                return Ok(false);
            }
        }
        self.insert(key, metadata)?;
        Ok(true)
    }

    pub fn to_json_string(&self) -> Result<String, ManagerError> {
        let mut text = serde_json::to_string_pretty(self)
            .map_err(|e| ManagerError::Encode(e.to_string()))?;
        text.push('\n');
        if text.len() > MAX_EXPORT_BYTES {
            return Err(ManagerError::TooLarge { what: "metadata file", max: MAX_EXPORT_BYTES });
        }
        Ok(text)
    }
}

fn validate_key(key: &str) -> Result<(), ManagerError> {
    if key.trim().is_empty() || key.chars().count() > MAX_KEY_CHARS {
        return Err(ManagerError::Invalid {
            what: "metadata key",
            reason: "must be 1-64 characters",
        });
    }
    if key.chars().any(|c| c.is_control()) {
        return Err(ManagerError::Invalid {
            what: "metadata key",
            reason: "contains control characters",
        });
    }
    Ok(())
}

fn parse_bounded_json<T: for<'de> Deserialize<'de>>(
    text: &str,
    what: &'static str,
) -> Result<T, ManagerError> {
    let root: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ManagerError::Parse { what, message: e.to_string() })?;
    if json_depth(&root) > MAX_JSON_DEPTH {
        return Err(ManagerError::Parse {
            what,
            message: format!("JSON nested deeper than {MAX_JSON_DEPTH} levels"),
        });
    }
    serde_json::from_value(root).map_err(|e| ManagerError::Parse { what, message: e.to_string() })
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

/// The files one manager owns. `lunar` is optional: a launcher that only uses
/// the ojbs store passes `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountManagerPaths {
    pub store: PathBuf,
    pub metadata: PathBuf,
    pub lunar: Option<PathBuf>,
}

impl AccountManagerPaths {
    /// Builds the path set, deriving the metadata sidecar from the store path
    /// (`accounts.json` -> `accounts.meta.json`).
    pub fn new(store: impl Into<PathBuf>, lunar: Option<PathBuf>) -> Self {
        let store = store.into();
        let metadata = metadata_path_for(&store);
        Self { store, metadata, lunar }
    }

    /// The default launcher layout: ojbs store in `%APPDATA%\ojbs`, Lunar store
    /// under the Lunar client directory.
    pub fn default_layout() -> Self {
        let lunar_dir = lunar::default_lunar_dir();
        Self::new(
            crate::store::default_store_path(),
            Some(lunar::accounts_path(&lunar_dir)),
        )
    }
}

/// `accounts.json` -> `accounts.meta.json` (same directory, same stem).
pub fn metadata_path_for(store_path: &Path) -> PathBuf {
    store_path.with_extension("meta.json")
}

// ---------------------------------------------------------------------------
// Summaries and scheduling
// ---------------------------------------------------------------------------

/// One account as the launcher sees it, merged across both stores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    /// Metadata key: normalised UUID, or lowercase name when no UUID is known.
    pub key: String,
    /// Id in the ojbs store, when the account is there.
    pub store_id: Option<String>,
    /// Local id in Lunar's store, when the account is there.
    pub lunar_local_id: Option<String>,
    pub name: String,
    /// 32 hex characters, no dashes (empty when unknown).
    pub uuid: String,
    pub label: String,
    pub in_store: bool,
    pub in_lunar: bool,
    /// Active in the ojbs store.
    pub active: bool,
    /// Active in Lunar's store.
    pub lunar_active: bool,
    pub expires_at: Option<u64>,
    pub expired: bool,
    /// Expires inside the refresh margin and has a refresh token.
    pub needs_refresh: bool,
    /// Carries a refresh token in either store.
    pub refreshable: bool,
    pub metadata: Option<AccountMetadata>,
}

impl AccountSummary {
    /// The name a launcher should show: metadata display name, then label.
    pub fn display_name(&self) -> &str {
        match &self.metadata {
            Some(metadata) => metadata.display_label(&self.label),
            None => &self.label,
        }
    }
}

/// Why an account is on the refresh list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RefreshReason {
    /// Expired (beyond the clock-skew tolerance).
    Expired,
    /// Expires inside the margin.
    ExpiringSoon,
}

/// One account due for a refresh attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshCandidate {
    pub key: String,
    pub store_id: Option<String>,
    pub lunar_local_id: Option<String>,
    pub name: String,
    pub uuid: String,
    pub expires_at: u64,
    /// `expires_at - margin`: when a refresh first becomes useful.
    pub due_at: u64,
    pub reason: RefreshReason,
}

/// The next moment a refresh attempt is warranted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshDeadline {
    /// Unix seconds to wake at (never in the past; clamped to `now`).
    pub at: u64,
    pub expires_at: u64,
    pub key: String,
    pub name: String,
}

// ---------------------------------------------------------------------------
// Operation reports
// ---------------------------------------------------------------------------

/// What [`AccountManager::merge_stored`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeOutcome {
    pub key: String,
    pub id: String,
    /// True when the account was new.
    pub created: bool,
}

/// What [`AccountManager::switch`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchOutcome {
    pub key: String,
    pub store_id: String,
    pub lunar_local_id: Option<String>,
}

/// What [`AccountManager::remove`] removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedAccount {
    pub key: String,
    pub store: Option<StoredAccount>,
    pub lunar: Option<LunarAccount>,
    pub metadata_removed: bool,
}

/// What [`AccountManager::save`] wrote and backed up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveReport {
    /// A `.bak` of the previous store file was written.
    pub store_backup: bool,
    /// The metadata sidecar was written.
    pub metadata_saved: bool,
    /// A `.bak` of the previous metadata file was written.
    pub metadata_backup: bool,
    /// Lunar's file was written (with its own backup).
    pub lunar_saved: bool,
}

/// Result of importing Lunar's account store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LunarImportReport {
    pub imported: usize,
    pub updated: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

/// Result of importing Lunar's alt manager.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AltImportReport {
    pub imported: usize,
    pub updated: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

/// Result of importing a JSON export.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JsonImportReport {
    pub imported: usize,
    pub updated: usize,
    pub skipped: usize,
    pub metadata_merged: usize,
    pub active_selected: bool,
}

// ---------------------------------------------------------------------------
// JSON export
// ---------------------------------------------------------------------------

/// One account in a JSON export. Tokens live in the nested `tokens` object,
/// whose `Debug` redacts them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportAccount {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub added_at: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lunar_local_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<AccountMetadata>,
    #[serde(default)]
    pub tokens: TokenSet,
}

/// A complete, versioned JSON export of the manager's accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerExport {
    #[serde(default = "default_export_version")]
    pub version: u32,
    #[serde(default)]
    pub exported_at: u64,
    /// Metadata key of the ojbs-active account.
    #[serde(default)]
    pub active_key: Option<String>,
    #[serde(default)]
    pub accounts: Vec<ExportAccount>,
}

fn default_export_version() -> u32 {
    EXPORT_VERSION
}

impl Default for ManagerExport {
    fn default() -> Self {
        Self { version: EXPORT_VERSION, exported_at: 0, active_key: None, accounts: Vec::new() }
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

pub enum ManagerError {
    Store(StoreError),
    Lunar(LunarError),
    Alt(AltError),
    Auth(AuthError),
    Io { path: PathBuf, source: io::Error },
    Encode(String),
    Parse { what: &'static str, message: String },
    TooLarge { what: &'static str, max: usize },
    TooMany { what: &'static str, max: usize },
    UnsupportedVersion { what: &'static str, version: u32 },
    Invalid { what: &'static str, reason: &'static str },
    NotFound(String),
}

/// Redacts free text (a query may be a token pasted by mistake) so `{:?}` can
/// never leak credentials into logs or panics.
impl fmt::Debug for ManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManagerError::Store(e) => f.debug_tuple("Store").field(e).finish(),
            ManagerError::Lunar(e) => f.debug_tuple("Lunar").field(e).finish(),
            ManagerError::Alt(e) => f.debug_tuple("Alt").field(e).finish(),
            ManagerError::Auth(e) => f.debug_tuple("Auth").field(e).finish(),
            ManagerError::Io { path, source } => f
                .debug_struct("Io")
                .field("path", path)
                .field("source", source)
                .finish(),
            ManagerError::Encode(message) => {
                f.debug_tuple("Encode").field(&redact(message)).finish()
            }
            ManagerError::Parse { what, message } => f
                .debug_struct("Parse")
                .field("what", what)
                .field("message", &redact(message))
                .finish(),
            ManagerError::TooLarge { what, max } => f
                .debug_struct("TooLarge")
                .field("what", what)
                .field("max", max)
                .finish(),
            ManagerError::TooMany { what, max } => f
                .debug_struct("TooMany")
                .field("what", what)
                .field("max", max)
                .finish(),
            ManagerError::UnsupportedVersion { what, version } => f
                .debug_struct("UnsupportedVersion")
                .field("what", what)
                .field("version", version)
                .finish(),
            ManagerError::Invalid { what, reason } => f
                .debug_struct("Invalid")
                .field("what", what)
                .field("reason", reason)
                .finish(),
            ManagerError::NotFound(query) => {
                f.debug_tuple("NotFound").field(&redact(query)).finish()
            }
        }
    }
}

impl fmt::Display for ManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManagerError::Store(e) => write!(f, "{e}"),
            ManagerError::Lunar(e) => write!(f, "{e}"),
            ManagerError::Alt(e) => write!(f, "{e}"),
            ManagerError::Auth(e) => write!(f, "{e}"),
            ManagerError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            ManagerError::Encode(message) => write!(f, "cannot encode account data: {message}"),
            ManagerError::Parse { what, message } => {
                write!(f, "not a usable {what}: {}", redact(message))
            }
            ManagerError::TooLarge { what, max } => {
                write!(f, "{what} is larger than {max} bytes/characters")
            }
            ManagerError::TooMany { what, max } => write!(f, "too many {what} (max {max})"),
            ManagerError::UnsupportedVersion { what, version } => {
                write!(f, "{what} version {version} is not supported")
            }
            ManagerError::Invalid { what, reason } => write!(f, "invalid {what}: {reason}"),
            ManagerError::NotFound(query) => {
                write!(f, "no account matches \"{}\"", redact(query))
            }
        }
    }
}

impl std::error::Error for ManagerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ManagerError::Store(e) => Some(e),
            ManagerError::Lunar(e) => Some(e),
            ManagerError::Alt(e) => Some(e),
            ManagerError::Auth(e) => Some(e),
            ManagerError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<StoreError> for ManagerError {
    fn from(e: StoreError) -> Self {
        ManagerError::Store(e)
    }
}

impl From<LunarError> for ManagerError {
    fn from(e: LunarError) -> Self {
        ManagerError::Lunar(e)
    }
}

impl From<AltError> for ManagerError {
    fn from(e: AltError) -> Self {
        ManagerError::Alt(e)
    }
}

impl From<AuthError> for ManagerError {
    fn from(e: AuthError) -> Self {
        ManagerError::Auth(e)
    }
}

// ---------------------------------------------------------------------------
// The manager
// ---------------------------------------------------------------------------

/// The typed account-manager backend.
///
/// Holds both stores plus the metadata map in memory; nothing is written until
/// [`AccountManager::save`]. Read-only accessors expose the underlying stores
/// for code that needs the raw shapes.
pub struct AccountManager {
    store: AccountStore,
    lunar: Option<LunarStore>,
    metadata: AccountMetadataStore,
    paths: AccountManagerPaths,
}

impl fmt::Debug for AccountManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountManager")
            .field("store", &self.store)
            .field("lunar", &self.lunar.as_ref().map(|l| l.path()))
            .field("metadata", &self.metadata)
            .field("paths", &self.paths)
            .finish()
    }
}

impl AccountManager {
    /// Builds a manager from already-loaded parts (tests, launcher embedding).
    pub fn from_parts(
        store: AccountStore,
        lunar: Option<LunarStore>,
        metadata: AccountMetadataStore,
        paths: AccountManagerPaths,
    ) -> Self {
        Self { store, lunar, metadata, paths }
    }

    /// A manager with an empty store and no file behind it.
    pub fn in_memory() -> Self {
        Self::from_parts(
            AccountStore::default(),
            None,
            AccountMetadataStore::new(),
            AccountManagerPaths::new("accounts.json", None),
        )
    }

    /// Opens the stores at `paths`, treating a missing file as an empty store.
    ///
    /// A file that exists but cannot be parsed is an error: silently starting
    /// from empty and then saving would destroy the user's accounts.
    pub fn open(paths: AccountManagerPaths) -> Result<Self, ManagerError> {
        let store = if paths.store.exists() {
            AccountStore::load(&paths.store)?
        } else {
            AccountStore::default()
        };
        let metadata = if paths.metadata.exists() {
            AccountMetadataStore::load(&paths.metadata)?
        } else {
            AccountMetadataStore::new()
        };
        let lunar = match &paths.lunar {
            Some(path) if path.exists() => Some(LunarStore::load(path)?),
            _ => None,
        };
        Ok(Self::from_parts(store, lunar, metadata, paths))
    }

    /// Opens the default launcher layout.
    pub fn open_default() -> Result<Self, ManagerError> {
        Self::open(AccountManagerPaths::default_layout())
    }

    /// Re-reads every store from disk, discarding unsaved in-memory changes.
    pub fn reload(&mut self) -> Result<(), ManagerError> {
        let reopened = Self::open(self.paths.clone())?;
        self.store = reopened.store;
        self.lunar = reopened.lunar;
        self.metadata = reopened.metadata;
        Ok(())
    }

    // -- accessors ---------------------------------------------------------

    pub fn paths(&self) -> &AccountManagerPaths {
        &self.paths
    }

    pub fn store(&self) -> &AccountStore {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut AccountStore {
        &mut self.store
    }

    pub fn lunar(&self) -> Option<&LunarStore> {
        self.lunar.as_ref()
    }

    pub fn lunar_mut(&mut self) -> Option<&mut LunarStore> {
        self.lunar.as_mut()
    }

    pub fn metadata(&self) -> &AccountMetadataStore {
        &self.metadata
    }

    /// True when any account came from Lunar's store.
    pub fn has_lunar(&self) -> bool {
        self.lunar.is_some()
    }

    // -- listing -----------------------------------------------------------

    /// Merged account rows with the default refresh margin.
    pub fn list(&self, now: u64) -> Vec<AccountSummary> {
        self.list_with_margin(now, DEFAULT_REFRESH_MARGIN_SECS)
    }

    /// Merged account rows: ojbs accounts in store order, then Lunar-only
    /// accounts sorted by name. One row per account identity (UUID first, name
    /// when no UUID exists).
    pub fn list_with_margin(&self, now: u64, margin: u64) -> Vec<AccountSummary> {
        let margin = margin.max(CLOCK_SKEW_SECS);
        let lunar_active = self.lunar.as_ref().and_then(|l| l.active_local_id());
        let lunar_accounts = self.lunar.as_ref().map(|l| l.accounts()).unwrap_or_default();
        let mut out = Vec::with_capacity(self.store.accounts.len() + lunar_accounts.len());
        let mut seen: HashSet<String> = HashSet::new();

        for account in &self.store.accounts {
            let key = account_key(&account.uuid, &account.name);
            let lunar_match = lunar_accounts.iter().find(|l| {
                same_account(&account.uuid, &account.name, &l.profile_id, l.display_name())
            });
            let local_id = lunar_match.map(|l| l.local_id.clone());
            let expires_at = account.expires_at.or_else(|| lunar_match.and_then(|l| l.expiry_unix()));
            let refreshable = account.can_refresh()
                || lunar_match
                    .map(|l| !l.refresh_token.trim().is_empty())
                    .unwrap_or(false);
            out.push(AccountSummary {
                key: key.clone(),
                store_id: Some(account.id.clone()),
                lunar_local_id: local_id.clone(),
                name: account.name.clone(),
                uuid: normalize_uuid(&account.uuid),
                label: account.display_label().to_string(),
                in_store: true,
                in_lunar: lunar_match.is_some(),
                active: self.store.active_id.as_deref() == Some(account.id.as_str()),
                lunar_active: local_id.is_some() && local_id == lunar_active,
                expires_at,
                expired: is_expired(expires_at, now),
                needs_refresh: refreshable && needs_refresh(expires_at, now, margin),
                refreshable,
                metadata: self.metadata.get(&key).cloned(),
            });
            seen.insert(key);
        }

        let mut extras: Vec<AccountSummary> = Vec::new();
        for lunar in &lunar_accounts {
            let key = account_key(&lunar.profile_id, lunar.display_name());
            if !seen.insert(key.clone()) {
                continue;
            }
            let expires_at = lunar.expiry_unix();
            let refreshable = !lunar.refresh_token.trim().is_empty();
            extras.push(AccountSummary {
                key: key.clone(),
                store_id: None,
                lunar_local_id: Some(lunar.local_id.clone()),
                name: lunar.display_name().to_string(),
                uuid: normalize_uuid(&lunar.profile_id),
                label: lunar.username.clone(),
                in_store: false,
                in_lunar: true,
                active: false,
                lunar_active: lunar_active.as_deref() == Some(lunar.local_id.as_str()),
                expires_at,
                expired: is_expired(expires_at, now),
                needs_refresh: refreshable && needs_refresh(expires_at, now, margin),
                refreshable,
                metadata: self.metadata.get(&key).cloned(),
            });
        }
        extras.sort_by(|a, b| {
            a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(a.key.cmp(&b.key))
        });
        out.extend(extras);
        out
    }

    /// One merged row for a query (id, UUID, name, label or unique prefix).
    pub fn summary(&self, query: &str, now: u64) -> Result<AccountSummary, ManagerError> {
        let key = self.resolve_key(query)?;
        self.list(now)
            .into_iter()
            .find(|summary| summary.key == key)
            .ok_or_else(|| ManagerError::NotFound(query.to_string()))
    }

    /// Resolves a query to a metadata key: ojbs store first, then Lunar.
    /// Ambiguous queries are errors, not guesses.
    pub fn resolve_key(&self, query: &str) -> Result<String, ManagerError> {
        let q = query.trim();
        if q.is_empty() {
            return Err(ManagerError::NotFound("(empty)".to_string()));
        }
        match self.store.find(q) {
            Ok(account) => return Ok(account_key(&account.uuid, &account.name)),
            Err(StoreError::NotFound(_)) => {}
            Err(e) => return Err(e.into()),
        }
        if let Some(lunar) = &self.lunar {
            match lunar.resolve(q) {
                Ok(account) => return Ok(account_key(&account.profile_id, account.display_name())),
                Err(LunarError::NotFound(_)) => {}
                Err(e) => return Err(e.into()),
            }
        }
        // A metadata key is also a valid handle ("Alpha" with no stored account).
        let key = normalize_key(q);
        if self.metadata.get(&key).is_some() {
            return Ok(key);
        }
        Err(ManagerError::NotFound(q.to_string()))
    }

    // -- adding ------------------------------------------------------------

    /// Adds or updates a freshly resolved Microsoft profile in the ojbs store.
    pub fn add_profile(&mut self, profile: &MinecraftProfile, label: &str) -> MergeOutcome {
        let upserted = self.store.upsert_profile(profile, label, "");
        let account = self
            .store
            .accounts
            .iter()
            .find(|a| a.id == upserted.id)
            .expect("just upserted");
        MergeOutcome {
            key: account_key(&account.uuid, &account.name),
            id: upserted.id,
            created: upserted.created,
        }
    }

    /// Merges a raw stored account: same UUID updates in place, otherwise a new
    /// entry (bounded by [`MAX_STORE_ACCOUNTS`]). Non-empty incoming values win;
    /// empty ones never wipe a working token or label.
    pub fn merge_stored(&mut self, incoming: StoredAccount) -> Result<MergeOutcome, ManagerError> {
        let now = now_unix();
        let uuid = normalize_uuid(&incoming.uuid);
        let key = account_key(&uuid, &incoming.name);

        let position = self.store.accounts.iter().position(|a| {
            let existing = normalize_uuid(&a.uuid);
            if !uuid.is_empty() {
                existing == uuid
            } else {
                a.name.eq_ignore_ascii_case(incoming.name.trim())
            }
        });
        if let Some(index) = position {
            let existing = &mut self.store.accounts[index];
            if !uuid.is_empty() {
                existing.uuid = uuid;
            }
            if !incoming.name.is_empty() {
                existing.name = incoming.name;
            }
            if !incoming.access_token.is_empty() {
                existing.access_token = incoming.access_token;
            }
            if !incoming.refresh_token.is_empty() {
                existing.refresh_token = incoming.refresh_token;
            }
            if incoming.expires_at.is_some() {
                existing.expires_at = incoming.expires_at;
            }
            if !incoming.label.is_empty() {
                existing.label = incoming.label;
            }
            if !incoming.source.is_empty() {
                existing.source = incoming.source;
            }
            existing.updated_at = now;
            return Ok(MergeOutcome { key, id: existing.id.clone(), created: false });
        }

        if self.store.accounts.len() >= MAX_STORE_ACCOUNTS {
            return Err(ManagerError::TooMany { what: "stored accounts", max: MAX_STORE_ACCOUNTS });
        }
        let mut account = incoming;
        if account.id.trim().is_empty() {
            account.id = uuid::Uuid::new_v4().simple().to_string();
        }
        if account.uuid.trim().is_empty() {
            account.uuid = uuid;
        }
        if account.added_at == 0 {
            account.added_at = now;
        }
        account.updated_at = now;
        let id = account.id.clone();
        if self.store.active_id.is_none() {
            self.store.active_id = Some(id.clone());
        }
        self.store.accounts.push(account);
        Ok(MergeOutcome { key, id, created: true })
    }

    /// Merges one account from Lunar's `accounts.json`.
    pub fn add_lunar_account(&mut self, account: &LunarAccount) -> Result<MergeOutcome, ManagerError> {
        let now = now_unix();
        let uuid = normalize_uuid(&account.profile_id);
        self.merge_stored(StoredAccount {
            id: if uuid.is_empty() {
                uuid::Uuid::new_v4().simple().to_string()
            } else {
                uuid.clone()
            },
            name: account.display_name().to_string(),
            uuid,
            access_token: account.access_token.clone(),
            refresh_token: account.refresh_token.clone(),
            expires_at: account.expiry_unix(),
            label: account.username.clone(),
            source: "lunar-client".to_string(),
            added_at: now,
            updated_at: now,
        })
    }

    /// Merges one account from [`crate::lunar::import_from_lunar`].
    pub fn add_imported(&mut self, imported: &ImportedAccount) -> Result<MergeOutcome, ManagerError> {
        let tokens = imported.token_set();
        let now = now_unix();
        let uuid = normalize_uuid(&tokens.uuid);
        self.merge_stored(StoredAccount {
            id: if uuid.is_empty() {
                uuid::Uuid::new_v4().simple().to_string()
            } else {
                uuid.clone()
            },
            name: imported.username.clone(),
            uuid,
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
            expires_at: tokens.effective_expiry(),
            label: imported.label.clone(),
            source: LUNAR_IMPORT_SOURCE.to_string(),
            added_at: now,
            updated_at: now,
        })
    }

    /// Imports every usable account from a Lunar client directory
    /// (`<root>/settings/game/accounts.json`), read-only on Lunar's side.
    pub fn import_lunar(&mut self, lunar_root: &Path) -> Result<LunarImportReport, ManagerError> {
        let import = lunar::import_from_lunar(lunar_root)?;
        let mut report = LunarImportReport {
            skipped: import.skipped,
            warnings: import.warnings.clone(),
            ..LunarImportReport::default()
        };
        for account in &import.accounts {
            match self.add_imported(account) {
                Ok(outcome) if outcome.created => report.imported += 1,
                Ok(_) => report.updated += 1,
                Err(e) => {
                    report.skipped += 1;
                    report.warnings.push(format!("skipped {}: {e}", account.username));
                }
            }
        }
        Ok(report)
    }

    /// Imports every entry of Lunar's alt manager into the ojbs store.
    ///
    /// Entries that fail validation are skipped with a warning; a full store
    /// stops the import instead of dropping accounts silently.
    pub fn import_altmanager(&mut self, alts: &AltStore) -> Result<AltImportReport, ManagerError> {
        let mut report = AltImportReport {
            warnings: alts.warnings().to_vec(),
            ..AltImportReport::default()
        };
        let now = now_unix();
        for alt in alts.accounts() {
            if let Err(e) = alt.validate() {
                report.skipped += 1;
                report.warnings.push(format!("skipped {}: {e}", alt.username));
                continue;
            }
            let uuid = alt.normalized_uuid();
            let merged = self.merge_stored(StoredAccount {
                id: if uuid.is_empty() {
                    uuid::Uuid::new_v4().simple().to_string()
                } else {
                    uuid.clone()
                },
                name: alt.username.clone(),
                uuid,
                access_token: alt.access_token.clone(),
                refresh_token: alt.refresh_token.clone(),
                expires_at: None,
                label: String::new(),
                source: ALT_MANAGER_SOURCE.to_string(),
                added_at: now,
                updated_at: now,
            });
            match merged {
                Ok(outcome) if outcome.created => report.imported += 1,
                Ok(_) => report.updated += 1,
                Err(e @ ManagerError::TooMany { .. }) => {
                    report.skipped += 1;
                    report.warnings.push(format!("stopped at {}: {e}", alt.username));
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(report)
    }

    // -- removing / switching ---------------------------------------------

    /// Removes an account from both stores and drops its metadata.
    ///
    /// Errors with [`ManagerError::NotFound`] when neither store knows it.
    pub fn remove(&mut self, query: &str) -> Result<RemovedAccount, ManagerError> {
        let key = self.resolve_key(query)?;
        let in_store = self
            .store
            .accounts
            .iter()
            .any(|a| account_key(&a.uuid, &a.name) == key);
        let store_removed = if in_store { Some(self.store.remove(query)?) } else { None };

        let lunar_removed = match &mut self.lunar {
            Some(lunar) => {
                let local_id = lunar
                    .accounts()
                    .iter()
                    .find(|a| account_key(&a.profile_id, a.display_name()) == key)
                    .map(|a| a.local_id.clone());
                match local_id {
                    Some(id) => Some(lunar.remove(&id)?),
                    None => None,
                }
            }
            None => None,
        };

        if store_removed.is_none() && lunar_removed.is_none() {
            return Err(ManagerError::NotFound(query.to_string()));
        }
        let metadata_removed = self.metadata.remove(&key).is_some();
        Ok(RemovedAccount {
            key,
            store: store_removed,
            lunar: lunar_removed,
            metadata_removed,
        })
    }

    /// Makes an account active in both stores.
    ///
    /// A Lunar-only account is first merged into the ojbs store, so the store
    /// always reflects the switched account.
    pub fn switch(&mut self, query: &str) -> Result<SwitchOutcome, ManagerError> {
        let key = self.resolve_key(query)?;

        let store_id = match self
            .store
            .accounts
            .iter()
            .find(|a| account_key(&a.uuid, &a.name) == key)
        {
            Some(account) => account.id.clone(),
            None => {
                let lunar_account = self
                    .lunar
                    .as_ref()
                    .and_then(|l| {
                        l.accounts()
                            .into_iter()
                            .find(|a| account_key(&a.profile_id, a.display_name()) == key)
                    })
                    .ok_or_else(|| ManagerError::NotFound(query.to_string()))?;
                self.add_lunar_account(&lunar_account)?.id
            }
        };
        self.store.set_active_id(&store_id)?;

        let lunar_local_id = match &mut self.lunar {
            Some(lunar) => {
                let local_id = lunar
                    .accounts()
                    .iter()
                    .find(|a| account_key(&a.profile_id, a.display_name()) == key)
                    .map(|a| a.local_id.clone());
                if let Some(id) = &local_id {
                    lunar.set_active_local_id(id)?;
                }
                local_id
            }
            None => None,
        };
        Ok(SwitchOutcome { key, store_id, lunar_local_id })
    }

    // -- metadata ----------------------------------------------------------

    /// Sets metadata for an account (resolved through either store), stamped
    /// with the current time and bounded per field.
    pub fn set_metadata(
        &mut self,
        query: &str,
        mut metadata: AccountMetadata,
    ) -> Result<String, ManagerError> {
        let key = self.resolve_key(query)?;
        metadata.updated_at = now_unix();
        self.metadata.insert(key.clone(), metadata)?;
        Ok(key)
    }

    /// Removes an account's metadata; true when something was there.
    pub fn clear_metadata(&mut self, query: &str) -> Result<bool, ManagerError> {
        let key = self.resolve_key(query)?;
        Ok(self.metadata.remove(&key).is_some())
    }

    pub fn metadata_for(&self, query: &str) -> Result<Option<&AccountMetadata>, ManagerError> {
        let key = self.resolve_key(query)?;
        Ok(self.metadata.get(&key))
    }

    /// Drops metadata entries whose account is in neither store; returns how
    /// many were removed.
    pub fn prune_metadata(&mut self) -> usize {
        let mut keys: HashSet<String> = HashSet::new();
        for account in &self.store.accounts {
            keys.insert(account_key(&account.uuid, &account.name));
        }
        if let Some(lunar) = &self.lunar {
            for account in lunar.accounts() {
                keys.insert(account_key(&account.profile_id, account.display_name()));
            }
        }
        let before = self.metadata.len();
        self.metadata.accounts.retain(|key, _| keys.contains(key));
        before - self.metadata.len()
    }

    // -- refresh scheduling ------------------------------------------------

    /// Accounts due for a refresh attempt at `now`, soonest first.
    ///
    /// Only accounts with an expiry and a refresh token are listed: an account
    /// with no known expiry cannot be scheduled, and one without a refresh
    /// token cannot be refreshed.
    pub fn refresh_due(&self, now: u64, margin: u64) -> Vec<RefreshCandidate> {
        let margin = margin.max(CLOCK_SKEW_SECS);
        let mut due: Vec<RefreshCandidate> = self
            .list_with_margin(now, margin)
            .into_iter()
            .filter(|summary| summary.refreshable)
            .filter_map(|summary| {
                let expires_at = summary.expires_at?;
                let due_at = expires_at.saturating_sub(margin);
                if due_at > now {
                    return None;
                }
                let reason = if expires_at.saturating_add(CLOCK_SKEW_SECS) <= now {
                    RefreshReason::Expired
                } else {
                    RefreshReason::ExpiringSoon
                };
                Some(RefreshCandidate {
                    key: summary.key,
                    store_id: summary.store_id,
                    lunar_local_id: summary.lunar_local_id,
                    name: summary.name,
                    uuid: summary.uuid,
                    expires_at,
                    due_at,
                    reason,
                })
            })
            .collect();
        due.sort_by(|a, b| a.due_at.cmp(&b.due_at).then_with(|| a.name.cmp(&b.name)));
        due
    }

    /// The next moment a refresh attempt is warranted, or `None` when nothing
    /// can be scheduled. When something is already due, `at` is `now`.
    pub fn next_refresh_deadline(&self, now: u64, margin: u64) -> Option<RefreshDeadline> {
        let margin = margin.max(CLOCK_SKEW_SECS);
        let mut best: Option<RefreshDeadline> = None;
        for summary in self.list_with_margin(now, margin) {
            if !summary.refreshable {
                continue;
            }
            let Some(expires_at) = summary.expires_at else {
                continue;
            };
            let at = expires_at.saturating_sub(margin).max(now);
            if best.as_ref().map(|b| at < b.at).unwrap_or(true) {
                best = Some(RefreshDeadline {
                    at,
                    expires_at,
                    key: summary.key,
                    name: summary.name,
                });
            }
        }
        best
    }

    /// Records a successful refresh: updates the ojbs account and mirrors it
    /// into Lunar's entry when the same profile is there.
    pub fn apply_refresh(
        &mut self,
        id: &str,
        profile: &MinecraftProfile,
    ) -> Result<StoredAccount, ManagerError> {
        let updated = self.store.update_tokens(id, profile)?.clone();
        if let Some(lunar) = &mut self.lunar {
            let uuid = normalize_uuid(&profile.uuid);
            let local_id = lunar
                .accounts()
                .iter()
                .find(|a| {
                    !uuid.is_empty()
                        && normalize_uuid(&a.profile_id) == uuid
                })
                .map(|a| a.local_id.clone());
            if let Some(local_id) = local_id {
                lunar.update_from_profile(&local_id, profile)?;
            }
        }
        Ok(updated)
    }

    // -- export / import ---------------------------------------------------

    /// Serialises every account (both stores) plus metadata into one bounded
    /// JSON document. Tokens are included: the export is a credential.
    pub fn export_json(&self) -> Result<String, ManagerError> {
        let lunar_accounts = self.lunar.as_ref().map(|l| l.accounts()).unwrap_or_default();
        let mut accounts: Vec<ExportAccount> = Vec::new();

        for account in &self.store.accounts {
            let key = account_key(&account.uuid, &account.name);
            let lunar_match = lunar_accounts.iter().find(|l| {
                same_account(&account.uuid, &account.name, &l.profile_id, l.display_name())
            });
            accounts.push(ExportAccount {
                name: account.name.clone(),
                uuid: normalize_uuid(&account.uuid),
                label: account.label.clone(),
                source: account.source.clone(),
                added_at: account.added_at,
                updated_at: account.updated_at,
                lunar_local_id: lunar_match.map(|l| l.local_id.clone()),
                metadata: self.metadata.get(&key).cloned(),
                tokens: TokenSet {
                    access_token: account.access_token.clone(),
                    refresh_token: account.refresh_token.clone(),
                    expires_at: account.expires_at,
                    username: account.name.clone(),
                    uuid: account.uuid.clone(),
                },
            });
        }
        for lunar in &lunar_accounts {
            let key = account_key(&lunar.profile_id, lunar.display_name());
            if accounts
                .iter()
                .any(|a| account_key(&a.uuid, &a.name) == key)
            {
                continue;
            }
            accounts.push(ExportAccount {
                name: lunar.display_name().to_string(),
                uuid: normalize_uuid(&lunar.profile_id),
                label: lunar.username.clone(),
                source: "lunar-client".to_string(),
                added_at: 0,
                updated_at: 0,
                lunar_local_id: Some(lunar.local_id.clone()),
                metadata: self.metadata.get(&key).cloned(),
                tokens: lunar.token_set(),
            });
        }

        if accounts.len() > MAX_EXPORT_ACCOUNTS {
            return Err(ManagerError::TooMany {
                what: "exported accounts",
                max: MAX_EXPORT_ACCOUNTS,
            });
        }
        let export = ManagerExport {
            version: EXPORT_VERSION,
            exported_at: now_unix(),
            active_key: self.store.active().map(|a| account_key(&a.uuid, &a.name)),
            accounts,
        };
        let mut text = serde_json::to_string_pretty(&export)
            .map_err(|e| ManagerError::Encode(e.to_string()))?;
        text.push('\n');
        if text.len() > MAX_EXPORT_BYTES {
            return Err(ManagerError::TooLarge { what: "JSON export", max: MAX_EXPORT_BYTES });
        }
        Ok(text)
    }

    /// Merges a JSON export into this manager. Bounded before parsing; every
    /// entry is validated individually and bad ones are skipped with a count.
    pub fn import_json(&mut self, text: &str) -> Result<JsonImportReport, ManagerError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.len() > MAX_EXPORT_BYTES {
            return Err(ManagerError::TooLarge { what: "JSON export", max: MAX_EXPORT_BYTES });
        }
        let export: ManagerExport = parse_bounded_json(text, "account export")?;
        if export.version > EXPORT_VERSION {
            return Err(ManagerError::UnsupportedVersion {
                what: "account export",
                version: export.version,
            });
        }
        if export.accounts.len() > MAX_EXPORT_ACCOUNTS {
            return Err(ManagerError::TooMany {
                what: "exported accounts",
                max: MAX_EXPORT_ACCOUNTS,
            });
        }

        let existing: HashSet<String> = self
            .store
            .accounts
            .iter()
            .map(|a| account_key(&a.uuid, &a.name))
            .collect();
        let new_count = export
            .accounts
            .iter()
            .map(|a| {
                let uuid = if a.uuid.is_empty() { &a.tokens.uuid } else { &a.uuid };
                account_key(uuid, &a.name)
            })
            .filter(|key| !existing.contains(key))
            .count();
        if self.store.accounts.len() + new_count > MAX_STORE_ACCOUNTS {
            return Err(ManagerError::TooMany {
                what: "stored accounts after import",
                max: MAX_STORE_ACCOUNTS,
            });
        }

        let mut report = JsonImportReport::default();
        for account in export.accounts {
            // Expiry is deliberately checked at epoch 0: importing a backup of
            // expired credentials is fine, the refresh flow decides later.
            if !account.tokens.access_token.trim().is_empty()
                && account.tokens.validate_at(0).is_err()
            {
                report.skipped += 1;
                continue;
            }
            let uuid = normalize_uuid(if account.uuid.is_empty() {
                &account.tokens.uuid
            } else {
                &account.uuid
            });
            let name = if account.name.trim().is_empty() {
                account.tokens.username.clone()
            } else {
                account.name.clone()
            };
            let key = account_key(&uuid, &name);
            if let Some(metadata) = account.metadata {
                if metadata.validate().is_ok() {
                    if let Ok(merged) = self.metadata.merge(key.clone(), metadata) {
                        if merged {
                            report.metadata_merged += 1;
                        }
                    }
                }
            }
            let stored = StoredAccount {
                id: if uuid.is_empty() {
                    uuid::Uuid::new_v4().simple().to_string()
                } else {
                    uuid.clone()
                },
                name,
                uuid,
                access_token: account.tokens.access_token,
                refresh_token: account.tokens.refresh_token,
                expires_at: account.tokens.expires_at,
                label: account.label,
                source: if account.source.is_empty() {
                    "import".to_string()
                } else {
                    account.source
                },
                added_at: account.added_at,
                updated_at: account.updated_at,
            };
            match self.merge_stored(stored) {
                Ok(outcome) if outcome.created => report.imported += 1,
                Ok(_) => report.updated += 1,
                Err(_) => {
                    report.skipped += 1;
                }
            }
        }

        if let Some(active_key) = export.active_key {
            let id = self
                .store
                .accounts
                .iter()
                .find(|a| account_key(&a.uuid, &a.name) == active_key)
                .map(|a| a.id.clone());
            if let Some(id) = id {
                self.store.set_active_id(&id)?;
                report.active_selected = true;
            }
        }
        Ok(report)
    }

    // -- persistence -------------------------------------------------------

    /// Writes the store, the metadata sidecar and (when loaded) Lunar's file.
    ///
    /// Each write keeps one `.bak` of the previous contents and replaces the
    /// file atomically. Oversized output is refused before touching the disk.
    pub fn save(&self) -> Result<SaveReport, ManagerError> {
        let mut report = SaveReport::default();

        let mut store_bytes = serde_json::to_vec_pretty(&self.store)
            .map_err(|e| ManagerError::Encode(e.to_string()))?;
        store_bytes.push(b'\n');
        if store_bytes.len() > MAX_STORE_BYTES {
            return Err(ManagerError::TooLarge { what: "account store", max: MAX_STORE_BYTES });
        }
        report.store_backup = write_atomic_with_backup(&self.paths.store, &store_bytes)?;

        if !self.metadata.is_empty() || self.paths.metadata.exists() {
            let metadata_bytes = self.metadata.to_json_string()?.into_bytes();
            report.metadata_backup =
                write_atomic_with_backup(&self.paths.metadata, &metadata_bytes)?;
            report.metadata_saved = true;
        }

        if let Some(lunar) = &self.lunar {
            lunar.save()?;
            report.lunar_saved = true;
        }
        Ok(report)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The metadata key for an account: normalised UUID when it has one, else the
/// lowercase player name.
pub fn account_key(uuid: &str, name: &str) -> String {
    let hex = normalize_uuid(uuid);
    if hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        hex
    } else {
        name.trim().to_ascii_lowercase()
    }
}

fn normalize_key(query: &str) -> String {
    account_key(query, query)
}

fn same_account(uuid_a: &str, name_a: &str, uuid_b: &str, name_b: &str) -> bool {
    let a = normalize_uuid(uuid_a);
    let b = normalize_uuid(uuid_b);
    if !a.is_empty() && !b.is_empty() {
        return a == b;
    }
    name_a.trim().eq_ignore_ascii_case(name_b.trim())
}

fn is_expired(expires_at: Option<u64>, now: u64) -> bool {
    expires_at
        .map(|expires_at| expires_at.saturating_add(CLOCK_SKEW_SECS) <= now)
        .unwrap_or(false)
}

fn needs_refresh(expires_at: Option<u64>, now: u64, margin: u64) -> bool {
    expires_at
        .map(|expires_at| expires_at <= now.saturating_add(margin))
        .unwrap_or(false)
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "accounts.json".into());
    name.push(suffix);
    path.with_file_name(name)
}

/// Backs up the existing file (one `.bak`, bounded to [`MAX_STORE_BYTES`]),
/// writes a temp file, fsyncs it, then renames it over the target.
///
/// Returns true when a backup was written.
fn write_atomic_with_backup(path: &Path, bytes: &[u8]) -> Result<bool, ManagerError> {
    let io_err = |source: io::Error| ManagerError::Io { path: path.to_path_buf(), source };
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(io_err)?;
    }

    let mut backed_up = false;
    if path.exists() {
        let len = fs::metadata(path).map_err(io_err)?.len();
        if len <= MAX_STORE_BYTES as u64 {
            let backup = sibling_with_suffix(path, BACKUP_SUFFIX);
            fs::copy(path, &backup).map_err(|source| ManagerError::Io {
                path: backup,
                source,
            })?;
            backed_up = true;
        }
    }

    let temp = sibling_with_suffix(path, TEMP_SUFFIX);
    let result = (|| -> io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if let Err(source) = result {
        let _ = fs::remove_file(&temp);
        return Err(ManagerError::Io { path: path.to_path_buf(), source });
    }
    Ok(backed_up)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    const UUID_A: &str = "a125a7904a344c52be4ef104e3ea6d6e";
    const UUID_A_DASHED: &str = "a125a790-4a34-4c52-be4e-f104e3ea6d6e";
    const UUID_B: &str = "b584179cf3b24f30803b853d4332bc77";
    const UUID_C: &str = "c784179cf3b24f30803b853d4332bc78";

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ojbs-manager-{tag}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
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

    fn profile(name: &str, uuid: &str, token: &str, refresh: &str) -> MinecraftProfile {
        MinecraftProfile {
            name: name.to_string(),
            uuid: uuid.to_string(),
            access_token: token.to_string(),
            refresh_token: refresh.to_string(),
        }
    }

    fn fake_jwt(exp: u64) -> String {
        use base64::Engine as _;
        let header = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256"}"#);
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"exp":{exp}}}"#).as_bytes());
        format!("{header}.{payload}.sig")
    }

    fn lunar_store(path: &Path) -> LunarStore {
        LunarStore::from_value(
            path,
            json!({
                "activeAccountLocalId": "lunar-a",
                "accounts": {
                    "lunar-a": {
                        "localId": "lunar-a",
                        "username": "Alpha",
                        "type": "Xbox",
                        "accessToken": "lunar-token-a",
                        "refreshToken": "lunar-refresh-a",
                        "accessTokenExpiresAt": "2030-01-01T00:00:00.000Z",
                        "minecraftProfile": { "id": UUID_A_DASHED, "name": "Alpha" }
                    },
                    "lunar-c": {
                        "localId": "lunar-c",
                        "username": "Gamma",
                        "type": "Xbox",
                        "accessToken": "lunar-token-c",
                        "accessTokenExpiresAt": "2030-01-01T00:00:00.000Z",
                        "minecraftProfile": { "id": UUID_C, "name": "Gamma" }
                    }
                }
            }),
        )
        .unwrap()
    }

    fn manager_with_two_store_accounts() -> (AccountManager, String, String) {
        let mut mgr = AccountManager::in_memory();
        let a = mgr.add_profile(&profile("Alpha", UUID_A, &fake_jwt(2_000), "r-a"), "main");
        let b = mgr.add_profile(&profile("Beta", UUID_B, "tok-b", ""), "alt");
        mgr.store.set_active_id(&a.id).unwrap();
        (mgr, a.id, b.id)
    }

    #[test]
    fn list_merges_store_and_lunar_by_uuid() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(
            &profile("Alpha", UUID_A, &fake_jwt(2_000), "r-a"),
            "main",
            "src",
        );
        store.upsert_profile(&profile("Beta", UUID_B, "tok-b", ""), "alt", "src");
        store.set_active_id(&a.id).unwrap();

        let lunar = lunar_store(Path::new("lunar-accounts.json"));
        let mut metadata = AccountMetadataStore::new();
        metadata
            .insert(
                UUID_A.to_string(),
                AccountMetadata::default()
                    .with_rank(Rank {
                        id: "PLUS".into(),
                        name: "Plus".into(),
                        color_hex: "#55FFFF".into(),
                    })
                    .with_display_name("Main"),
            )
            .unwrap();

        let mgr = AccountManager::from_parts(
            store,
            Some(lunar),
            metadata,
            AccountManagerPaths::new("accounts.json", None),
        );
        let list = mgr.list(1_000);
        assert_eq!(list.len(), 3);

        let alpha = &list[0];
        assert_eq!(alpha.key, UUID_A);
        assert!(alpha.in_store && alpha.in_lunar);
        assert!(alpha.active && alpha.lunar_active);
        assert_eq!(alpha.lunar_local_id.as_deref(), Some("lunar-a"));
        assert_eq!(alpha.metadata.as_ref().unwrap().rank_display_name(), "Plus");
        assert_eq!(alpha.display_name(), "Main");

        let beta = &list[1];
        assert!(beta.in_store && !beta.in_lunar);
        assert!(!beta.active && !beta.lunar_active);

        let gamma = &list[2];
        assert!(!gamma.in_store && gamma.in_lunar);
        assert_eq!(gamma.uuid, UUID_C);
        assert!(!gamma.active && !gamma.lunar_active);
        // Lunar-only account: expiry comes from Lunar's ISO timestamp.
        assert_eq!(gamma.expires_at, Some(1_893_456_000));
    }

    #[test]
    fn metadata_is_bounded_and_round_trips() {
        let (mut mgr, _, _) = manager_with_two_store_accounts();
        let key = mgr
            .set_metadata(
                "alpha",
                AccountMetadata::default()
                    .with_skin("https://textures.minecraft.net/texture/abc", SkinVariant::Slim)
                    .with_rank(Rank {
                        id: "MVP".into(),
                        name: "MVP+".into(),
                        color_hex: "#FFAA00".into(),
                    }),
            )
            .unwrap();
        assert_eq!(key, UUID_A);
        let meta = mgr.metadata_for(UUID_A_DASHED).unwrap().unwrap();
        assert_eq!(meta.skin.as_ref().unwrap().variant, SkinVariant::Slim);
        assert_eq!(meta.rank_display_name(), "MVP+");
        assert!(meta.updated_at > 0);

        // Oversized free-text fields are refused, in the setter and on load.
        let too_long = "x".repeat(MAX_TEXTURE_URL_BYTES + 1);
        assert!(matches!(
            mgr.set_metadata("alpha", AccountMetadata::default().with_skin(too_long, SkinVariant::Classic)),
            Err(ManagerError::TooLarge { .. })
        ));
        let bad_json = json!({
            "version": 1,
            "accounts": {
                UUID_B: { "displayName": "x".repeat(MAX_DISPLAY_NAME_CHARS + 1) }
            }
        })
        .to_string();
        assert!(matches!(
            AccountMetadataStore::from_json_str(&bad_json),
            Err(ManagerError::TooLarge { .. })
        ));

        // Entry cap.
        let mut full = AccountMetadataStore::new();
        for i in 0..MAX_METADATA_ENTRIES {
            full.insert(
                format!("{i:032x}"),
                AccountMetadata::default().with_display_name(format!("n{i}")),
            )
            .unwrap();
        }
        assert!(matches!(
            full.insert(
                "f".repeat(32),
                AccountMetadata::default().with_display_name("overflow")
            ),
            Err(ManagerError::TooMany { .. })
        ));

        // Round trip through JSON and clear.
        let text = mgr.metadata.to_json_string().unwrap();
        let reloaded = AccountMetadataStore::from_json_str(&text).unwrap();
        assert_eq!(reloaded, mgr.metadata);
        assert!(mgr.clear_metadata("Alpha").unwrap());
        assert!(mgr.metadata_for("Alpha").unwrap().is_none());
        assert!(!mgr.clear_metadata("Alpha").unwrap());
    }

    #[test]
    fn switch_updates_both_stores_and_imports_lunar_only_accounts() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(&profile("Alpha", UUID_A, "tok-a", "r-a"), "", "src");
        let b = store.upsert_profile(&profile("Beta", UUID_B, "tok-b", "r-b"), "", "src");
        store.set_active_id(&a.id).unwrap();
        let lunar = lunar_store(Path::new("lunar.json"));
        let mut mgr = AccountManager::from_parts(
            store,
            Some(lunar),
            AccountMetadataStore::new(),
            AccountManagerPaths::new("accounts.json", None),
        );

        // Beta is only in the ojbs store: Lunar keeps its active account.
        let outcome = mgr.switch("Beta").unwrap();
        assert_eq!(outcome.store_id, b.id);
        assert_eq!(outcome.lunar_local_id, None);
        assert_eq!(mgr.store().active().unwrap().name, "Beta");
        assert_eq!(mgr.lunar().unwrap().active_local_id().as_deref(), Some("lunar-a"));

        // Alpha is in both: both switch.
        let outcome = mgr.switch("Alpha").unwrap();
        assert_eq!(outcome.lunar_local_id.as_deref(), Some("lunar-a"));
        assert_eq!(mgr.store().active().unwrap().name, "Alpha");
        assert_eq!(mgr.lunar().unwrap().active_local_id().as_deref(), Some("lunar-a"));

        // Gamma is Lunar-only: switching merges it into the ojbs store.
        let outcome = mgr.switch("Gamma").unwrap();
        assert_eq!(outcome.lunar_local_id.as_deref(), Some("lunar-c"));
        assert_eq!(mgr.store().active().unwrap().name, "Gamma");
        assert_eq!(mgr.lunar().unwrap().active_local_id().as_deref(), Some("lunar-c"));
        assert_eq!(mgr.store().accounts.len(), 3);
        assert!(mgr.switch("nobody").is_err());
    }

    #[test]
    fn remove_takes_it_out_of_both_stores_and_drops_metadata() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(&profile("Alpha", UUID_A, "tok-a", "r-a"), "", "src");
        store.upsert_profile(&profile("Beta", UUID_B, "tok-b", "r-b"), "", "src");
        store.set_active_id(&a.id).unwrap();
        let lunar = lunar_store(Path::new("lunar.json"));
        let mut metadata = AccountMetadataStore::new();
        metadata
            .insert(UUID_A.to_string(), AccountMetadata::default().with_display_name("Main"))
            .unwrap();
        let mut mgr = AccountManager::from_parts(
            store,
            Some(lunar),
            metadata,
            AccountManagerPaths::new("accounts.json", None),
        );

        let removed = mgr.remove("Alpha").unwrap();
        assert_eq!(removed.key, UUID_A);
        assert!(removed.store.is_some());
        assert!(removed.lunar.is_some());
        assert!(removed.metadata_removed);
        assert_eq!(mgr.store().active().unwrap().name, "Beta");
        assert!(mgr.lunar().unwrap().accounts().iter().all(|a| a.display_name() != "Alpha"));
        assert!(mgr.list(0).iter().all(|s| s.name != "Alpha"));

        // Lunar-only account.
        let removed = mgr.remove("Gamma").unwrap();
        assert!(removed.store.is_none());
        assert!(removed.lunar.is_some());

        assert!(matches!(mgr.remove("nobody"), Err(ManagerError::NotFound(_))));
    }

    #[test]
    fn refresh_scheduling_orders_by_due_time_and_respects_margin() {
        let now = 1_000_000;
        let mut mgr = AccountManager::in_memory();
        // Past expiry plus the clock-skew tolerance, so it really counts as expired.
        mgr.add_profile(&profile("Expired", "11111111111111111111111111111111", &fake_jwt(now - 200), "r"), "");
        mgr.add_profile(&profile("Soon", "22222222222222222222222222222222", &fake_jwt(now + 100), "r"), "");
        mgr.add_profile(&profile("Later", "33333333333333333333333333333333", &fake_jwt(now + 10_000), "r"), "");
        mgr.add_profile(&profile("NoRefresh", "44444444444444444444444444444444", &fake_jwt(now - 100), ""), "");
        mgr.add_profile(&profile("NoExpiry", "55555555555555555555555555555555", "opaque-token", "r"), "");

        let due = mgr.refresh_due(now, 300);
        let names: Vec<&str> = due.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Expired", "Soon"]);
        assert_eq!(due[0].reason, RefreshReason::Expired);
        assert_eq!(due[1].reason, RefreshReason::ExpiringSoon);
        assert_eq!(due[0].due_at, (now - 200) - 300);

        // Nothing due: the deadline is the soonest due time.
        let later_only = AccountManager::from_parts(
            {
                let mut store = AccountStore::default();
                store.upsert_profile(&profile("Later", "33333333333333333333333333333333", &fake_jwt(now + 10_000), "r"), "", "");
                store
            },
            None,
            AccountMetadataStore::new(),
            AccountManagerPaths::new("accounts.json", None),
        );
        let deadline = later_only.next_refresh_deadline(now, 300).unwrap();
        assert_eq!(deadline.at, now + 10_000 - 300);
        assert_eq!(deadline.expires_at, now + 10_000);

        // Something due: wake now.
        assert_eq!(mgr.next_refresh_deadline(now, 300).unwrap().at, now);
        // No refreshable account with an expiry: nothing to schedule.
        let empty = AccountManager::in_memory();
        assert!(empty.next_refresh_deadline(now, 300).is_none());
        assert!(empty.refresh_due(now, 300).is_empty());
    }

    #[test]
    fn apply_refresh_updates_store_and_mirrors_into_lunar() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(&profile("Alpha", UUID_A, &fake_jwt(100), "r-old"), "", "src");
        let lunar = lunar_store(Path::new("lunar.json"));
        let mut mgr = AccountManager::from_parts(
            store,
            Some(lunar),
            AccountMetadataStore::new(),
            AccountManagerPaths::new("accounts.json", None),
        );
        let refreshed = mgr
            .apply_refresh(
                &a.id,
                &profile("Alpha", UUID_A, &fake_jwt(9_000), "r-new"),
            )
            .unwrap();
        assert_eq!(refreshed.expires_at, Some(9_000));
        assert_eq!(refreshed.refresh_token, "r-new");
        let lunar_alpha = mgr
            .lunar()
            .unwrap()
            .accounts()
            .into_iter()
            .find(|l| l.display_name() == "Alpha")
            .unwrap();
        assert_eq!(lunar_alpha.refresh_token, "r-new");
        assert_eq!(lunar_alpha.expiry_unix(), Some(9_000));
        assert!(mgr.apply_refresh("missing", &profile("X", "x", "t", "r")).is_err());
    }

    #[test]
    fn import_altmanager_merges_entries() {
        let dir = TempDir::new("alt");
        let alt_path = dir.path().join("altmanager.json");
        let json = json!([
            {
                "username": "Alpha",
                "uuid": UUID_A_DASHED,
                "accessToken": "alt-token-a",
                "refreshToken": "alt-refresh-a",
                "cracked": false,
                "lastUsed": 10
            },
            {
                "username": "Beta",
                "uuid": UUID_B,
                "accessToken": "0",
                "cracked": true,
                "lastUsed": 5
            },
            {
                "username": "Alpha",
                "uuid": UUID_A,
                "accessToken": "duplicate-token",
                "cracked": false,
                "lastUsed": 1
            }
        ])
        .to_string();
        let alts = AltStore::from_json(alt_path.clone(), &json).unwrap();
        assert_eq!(alts.accounts().len(), 2, "duplicate UUIDs are dropped by the alt store");

        let mut mgr = AccountManager::in_memory();
        let report = mgr.import_altmanager(&alts).unwrap();
        assert_eq!(report.imported, 2);
        assert_eq!(report.updated, 0);
        assert_eq!(mgr.store().accounts.len(), 2);
        assert_eq!(mgr.store().find("Alpha").unwrap().source, ALT_MANAGER_SOURCE);
        assert_eq!(mgr.store().find("Alpha").unwrap().access_token, "alt-token-a");
        assert!(mgr.store().find("Beta").unwrap().access_token == "0");

        // Idempotent: the second run updates, never duplicates.
        let report = mgr.import_altmanager(&alts).unwrap();
        assert_eq!(report.imported, 0);
        assert_eq!(report.updated, 2);
        assert_eq!(mgr.store().accounts.len(), 2);
    }

    #[test]
    fn import_lunar_directory_is_idempotent() {
        let dir = TempDir::new("lunar-import");
        let lunar_root = dir.path().join("lunar");
        let path = lunar::accounts_path(&lunar_root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            json!({
                "activeAccountLocalId": "xbox-1",
                "accounts": {
                    "xbox-1": {
                        "localId": "xbox-1",
                        "username": "Alpha",
                        "type": "Xbox",
                        "accessToken": fake_jwt(4_102_444_800),
                        "refreshToken": "M.C_refresh",
                        "minecraftProfile": { "id": UUID_A, "name": "Alpha" }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut mgr = AccountManager::in_memory();
        let report = mgr.import_lunar(&lunar_root).unwrap();
        assert_eq!(report.imported, 1);
        assert_eq!(report.updated, 0);
        assert_eq!(mgr.store().accounts.len(), 1);
        assert_eq!(mgr.store().active().unwrap().name, "Alpha");

        let report = mgr.import_lunar(&lunar_root).unwrap();
        assert_eq!(report.imported, 0);
        assert_eq!(report.updated, 1);
        assert_eq!(mgr.store().accounts.len(), 1);

        // A missing Lunar directory is an empty import with a warning.
        let report = mgr.import_lunar(&dir.path().join("missing")).unwrap();
        assert_eq!(report.imported, 0);
        assert!(!report.warnings.is_empty());
    }

    #[test]
    fn export_import_round_trip() {
        let mut mgr = AccountManager::in_memory();
        let a = mgr.add_profile(&profile("Alpha", UUID_A, &fake_jwt(4_102_444_800), "r-a"), "main");
        mgr.add_profile(&profile("Beta", UUID_B, "tok-b", ""), "");
        mgr.store.set_active_id(&a.id).unwrap();
        mgr.set_metadata("Alpha", AccountMetadata::default().with_display_name("Main"))
            .unwrap();
        mgr.lunar = Some(lunar_store(Path::new("lunar.json")));

        let text = mgr.export_json().unwrap();
        assert!(text.contains(&fake_jwt(4_102_444_800)), "the export is a credential");
        assert!(text.contains("Main"));

        let mut target = AccountManager::in_memory();
        let report = target.import_json(&text).unwrap();
        assert_eq!(report.imported, 3, "two store accounts plus the Lunar-only one");
        assert_eq!(report.skipped, 0);
        assert_eq!(report.metadata_merged, 1);
        assert!(report.active_selected);
        assert_eq!(target.store().active().unwrap().name, "Alpha");
        assert_eq!(target.store().accounts.len(), 3);
        assert_eq!(target.store().find("Alpha").unwrap().access_token, fake_jwt(4_102_444_800));
        assert_eq!(
            target.metadata_for("Alpha").unwrap().unwrap().display_name,
            "Main"
        );

        // Importing the same export again updates, never duplicates.
        let report = target.import_json(&text).unwrap();
        assert_eq!(report.imported, 0);
        assert_eq!(report.updated, 3);
        assert_eq!(target.store().accounts.len(), 3);

        // Bounded and versioned.
        assert!(matches!(
            target.import_json(&"a".repeat(MAX_EXPORT_BYTES + 1)),
            Err(ManagerError::TooLarge { .. })
        ));
        assert!(matches!(
            target.import_json("{broken"),
            Err(ManagerError::Parse { .. })
        ));
        assert!(matches!(
            target.import_json(r#"{"version": 7, "accounts": []}"#),
            Err(ManagerError::UnsupportedVersion { .. })
        ));
        let mut too_many: serde_json::Value = serde_json::from_str(&text).unwrap();
        let first = too_many["accounts"][0].clone();
        let entries = too_many["accounts"].as_array_mut().unwrap();
        entries.clear();
        for _ in 0..MAX_EXPORT_ACCOUNTS + 1 {
            entries.push(first.clone());
        }
        assert!(matches!(
            target.import_json(&too_many.to_string()),
            Err(ManagerError::TooMany { .. })
        ));
    }

    #[test]
    fn save_keeps_one_backup_and_reloads_equal() {
        let dir = TempDir::new("save");
        let paths = AccountManagerPaths::new(dir.path().join("data").join("accounts.json"), None);
        let mut mgr = AccountManager::open(paths.clone()).unwrap();

        mgr.add_profile(&profile("Alpha", UUID_A, "tok-a", "r-a"), "main");
        let report = mgr.save().unwrap();
        assert!(!report.store_backup, "first save has nothing to back up");
        assert!(!report.metadata_saved, "empty metadata writes nothing");
        assert!(paths.store.exists());

        mgr.add_profile(&profile("Beta", UUID_B, "tok-b", ""), "");
        mgr.set_metadata("Alpha", AccountMetadata::default().with_display_name("Main"))
            .unwrap();
        let report = mgr.save().unwrap();
        assert!(report.store_backup);
        assert!(report.metadata_saved);
        assert!(!report.metadata_backup);

        let backup = sibling_with_suffix(&paths.store, BACKUP_SUFFIX);
        assert!(backup.exists());
        let old = AccountStore::load(&backup).unwrap();
        assert_eq!(old.accounts.len(), 1, "the backup holds the previous contents");

        // Second metadata save backs the sidecar up too.
        mgr.set_metadata("Alpha", AccountMetadata::default().with_display_name("Renamed"))
            .unwrap();
        let report = mgr.save().unwrap();
        assert!(report.metadata_backup);
        let meta_backup = sibling_with_suffix(&paths.metadata, BACKUP_SUFFIX);
        assert!(meta_backup.exists());

        let reloaded = AccountManager::open(paths.clone()).unwrap();
        assert_eq!(reloaded.store(), mgr.store());
        assert_eq!(reloaded.metadata(), mgr.metadata());
        assert!(!sibling_with_suffix(&paths.store, TEMP_SUFFIX).exists());
        assert!(!sibling_with_suffix(&paths.metadata, TEMP_SUFFIX).exists());
    }

    #[test]
    fn open_refuses_a_corrupt_store_instead_of_starting_empty() {
        let dir = TempDir::new("corrupt");
        let paths = AccountManagerPaths::new(dir.path().join("accounts.json"), None);
        fs::write(&paths.store, "{broken").unwrap();
        assert!(matches!(AccountManager::open(paths), Err(ManagerError::Store(_))));
    }

    #[test]
    fn debug_output_redacts_tokens() {
        let mut mgr = AccountManager::in_memory();
        mgr.add_profile(
            &profile("Alpha", UUID_A, "super-secret-access", "super-secret-refresh"),
            "",
        );
        for output in [format!("{mgr:?}"), format!("{:?}", mgr.metadata)] {
            assert!(!output.contains("super-secret-access"), "{output}");
            assert!(!output.contains("super-secret-refresh"), "{output}");
        }
        let export: ManagerExport = serde_json::from_str(&mgr.export_json().unwrap()).unwrap();
        let output = format!("{export:?}");
        assert!(!output.contains("super-secret-access"), "{output}");
        assert!(!output.contains("super-secret-refresh"), "{output}");
        assert!(output.contains("Alpha"));
    }

    #[test]
    fn error_debug_redacts_queries() {
        let secret = "M.C_very_secret_refresh_token_value";
        let error = ManagerError::NotFound(secret.to_string());
        let output = format!("{error:?}");
        assert!(!output.contains(secret), "{output}");
        assert!(output.contains("redacted"), "{output}");
        assert!(error.to_string().contains("redacted"));
    }

    #[test]
    fn account_key_prefers_uuid_and_normalises() {
        assert_eq!(account_key(UUID_A_DASHED, "Alpha"), UUID_A);
        assert_eq!(account_key(&UUID_A.to_ascii_uppercase(), ""), UUID_A);
        assert_eq!(account_key("", " Alpha "), "alpha");
        assert_eq!(account_key("not-a-uuid", "Beta"), "beta");
        assert!(same_account(UUID_A_DASHED, "x", UUID_A, "y"));
        assert!(same_account("", "Alpha", "", "alpha"));
        assert!(!same_account(UUID_A, "Alpha", UUID_B, "Beta"));
    }
}
