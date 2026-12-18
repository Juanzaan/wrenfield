//! Reader/writer for Lunar Client's account store.
//!
//! Lunar keeps its accounts in plain JSON at
//! `%USERPROFILE%\.lunarclient\settings\game\accounts.json`:
//!
//! ```json
//! {
//!   "activeAccountLocalId": "<localId>",
//!   "accounts": {
//!     "<localId>": {
//!       "accessToken": "eyJ...", "accessTokenExpiresAt": "2026-12-17T22:04:26.002Z",
//!       "minecraftProfile": { "id": "<32 hex>", "name": "<player>" },
//!       "refreshToken": "M.C...", "type": "Xbox", "username": "<player>", ...
//!     }
//!   }
//! }
//! ```
//!
//! Edits preserve unknown top-level keys and unknown per-account fields, so accounts
//! written by other launcher versions survive a round trip. Every save first copies the
//! existing file to `accounts.json.ojbs.bak` and then atomically replaces the original.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::auth::MinecraftProfile;
use crate::jwt::{format_iso8601, parse_iso8601, token_claims};
use crate::limits::{json_depth, MAX_JSON_DEPTH, MAX_STORE_BYTES};
use crate::redact::{redact, redacted_secret};
use crate::token::TokenSet;

const BACKUP_SUFFIX: &str = ".ojbs.bak";
const TEMP_SUFFIX: &str = ".ojbs.tmp";

pub fn default_lunar_dir() -> PathBuf {
    match std::env::var("USERPROFILE") {
        Ok(profile) if !profile.is_empty() => PathBuf::from(profile).join(".lunarclient"),
        _ => PathBuf::from(".lunarclient"),
    }
}

/// `<lunar_dir>/settings/game/accounts.json`.
pub fn accounts_path(lunar_dir: &Path) -> PathBuf {
    lunar_dir.join("settings").join("game").join("accounts.json")
}

/// PIDs listed in `<lunar_dir>/running-instances.json` (empty when none/stale/unreadable).
pub fn running_pids(lunar_dir: &Path) -> Vec<u32> {
    let path = lunar_dir.join("running-instances.json");
    // The file is a tiny PID list; anything huge is not one, and read_to_string
    // would allocate it whole.
    match fs::metadata(&path) {
        Ok(meta) if meta.len() <= MAX_STORE_BYTES as u64 => {}
        _ => return Vec::new(),
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let text = text.trim_start_matches('\u{feff}');
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.get("pid").and_then(Value::as_u64).map(|p| p as u32))
        .collect()
}

#[derive(Clone, PartialEq, Eq)]
pub struct LunarAccount {
    pub local_id: String,
    pub username: String,
    /// Lunar's account type, normally `"Xbox"`.
    pub account_type: String,
    /// Xbox user id (`xuid`) when known.
    pub remote_id: Option<String>,
    /// Minecraft profile UUID (32 hex, no dashes).
    pub profile_id: String,
    pub profile_name: String,
    pub access_token: String,
    /// ISO-8601 UTC timestamp, e.g. `2026-12-17T22:04:26.000Z`.
    pub access_token_expires_at: Option<String>,
    pub refresh_token: String,
}

/// Redacts both tokens so `{:?}` can never leak credentials into logs.
impl fmt::Debug for LunarAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LunarAccount")
            .field("local_id", &self.local_id)
            .field("username", &self.username)
            .field("account_type", &self.account_type)
            .field("remote_id", &self.remote_id)
            .field("profile_id", &self.profile_id)
            .field("profile_name", &self.profile_name)
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("access_token_expires_at", &self.access_token_expires_at)
            .field("refresh_token", &redacted_secret(self.refresh_token.len()))
            .finish()
    }
}

impl LunarAccount {
    /// Builds a fresh account entry from a resolved Minecraft profile.
    pub fn from_profile(profile: &MinecraftProfile) -> Self {
        let claims = token_claims(&profile.access_token);
        let access_token_expires_at = claims
            .as_ref()
            .and_then(|c| c.exp)
            .map(format_iso8601);
        let remote_id = claims.and_then(|c| c.xuid);
        Self {
            local_id: new_local_id(),
            username: profile.name.clone(),
            account_type: "Xbox".to_string(),
            remote_id,
            profile_id: normalize_uuid(&profile.uuid),
            profile_name: profile.name.clone(),
            access_token: profile.access_token.clone(),
            access_token_expires_at,
            refresh_token: profile.refresh_token.clone(),
        }
    }

    pub fn display_name(&self) -> &str {
        if self.profile_name.is_empty() {
            &self.username
        } else {
            &self.profile_name
        }
    }

    /// Expiry as Unix seconds, when `accessTokenExpiresAt` parses.
    pub fn expiry_unix(&self) -> Option<u64> {
        self.access_token_expires_at.as_deref().and_then(parse_iso8601)
    }

    /// This account's credentials as a validated bundle (expiry from the stored
    /// timestamp or, failing that, the access token's JWT claim).
    pub fn token_set(&self) -> TokenSet {
        TokenSet {
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            expires_at: self.expiry_unix(),
            username: self.display_name().to_string(),
            uuid: self.profile_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpsertOutcome {
    pub local_id: String,
    /// False when an existing entry (same Minecraft profile or local id) was updated.
    pub created: bool,
}

pub enum LunarError {
    Io { path: PathBuf, source: io::Error },
    Parse { path: PathBuf, message: String },
    NotFound(String),
    Ambiguous(String, Vec<String>),
    Invalid(String),
}

/// Redacts query/message text, which may contain a token pasted by mistake.
impl fmt::Debug for LunarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LunarError::Io { path, source } => f
                .debug_struct("Io")
                .field("path", path)
                .field("source", source)
                .finish(),
            LunarError::Parse { path, message } => f
                .debug_struct("Parse")
                .field("path", path)
                .field("message", &redact(message))
                .finish(),
            LunarError::NotFound(query) => {
                f.debug_tuple("NotFound").field(&redact(query)).finish()
            }
            LunarError::Ambiguous(query, candidates) => f
                .debug_tuple("Ambiguous")
                .field(&redact(query))
                .field(candidates)
                .finish(),
            LunarError::Invalid(message) => {
                f.debug_tuple("Invalid").field(&redact(message)).finish()
            }
        }
    }
}

impl fmt::Display for LunarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LunarError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            LunarError::Parse { path, message } => {
                write!(f, "{}: not a usable Lunar accounts file: {message}", path.display())
            }
            LunarError::NotFound(query) => {
                write!(f, "no Lunar account matches \"{}\"", redact(query))
            }
            LunarError::Ambiguous(query, candidates) => write!(
                f,
                "\"{}\" matches several Lunar accounts: {}",
                redact(query),
                candidates.join(", ")
            ),
            LunarError::Invalid(message) => write!(f, "{}", redact(message)),
        }
    }
}

impl std::error::Error for LunarError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LunarError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Shape and depth guards for a loaded Lunar file.
fn check_root(path: &Path, root: &Value) -> Result<(), LunarError> {
    if !root.is_object() {
        return Err(LunarError::Parse {
            path: path.to_path_buf(),
            message: "top-level JSON value is not an object".to_string(),
        });
    }
    if json_depth(root) > MAX_JSON_DEPTH {
        return Err(LunarError::Parse {
            path: path.to_path_buf(),
            message: format!("JSON nested deeper than {MAX_JSON_DEPTH} levels"),
        });
    }
    if let Some(accounts) = root.get("accounts") {
        if !accounts.is_object() {
            return Err(LunarError::Parse {
                path: path.to_path_buf(),
                message: "\"accounts\" is not an object".to_string(),
            });
        }
    }
    Ok(())
}

pub struct LunarStore {
    path: PathBuf,
    root: Value,
}

impl LunarStore {
    pub fn load(path: impl Into<PathBuf>) -> Result<Self, LunarError> {
        let path = path.into();
        let metadata = fs::metadata(&path).map_err(|source| LunarError::Io {
            path: path.clone(),
            source,
        })?;
        if metadata.len() > MAX_STORE_BYTES as u64 {
            return Err(LunarError::Parse {
                path,
                message: format!("file is larger than {MAX_STORE_BYTES} bytes"),
            });
        }
        let text = fs::read_to_string(&path).map_err(|source| LunarError::Io {
            path: path.clone(),
            source,
        })?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let root: Value = serde_json::from_str(text).map_err(|e| LunarError::Parse {
            path: path.clone(),
            message: e.to_string(),
        })?;
        check_root(&path, &root)?;
        Ok(Self { path, root })
    }

    /// Builds a store from an in-memory JSON value (tests / previews).
    pub fn from_value(path: impl Into<PathBuf>, root: Value) -> Result<Self, LunarError> {
        let path = path.into();
        check_root(&path, &root)?;
        Ok(Self { path, root })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn accounts_map(&self) -> Option<&Map<String, Value>> {
        self.root.get("accounts").and_then(Value::as_object)
    }

    fn accounts_map_mut(&mut self) -> &mut Map<String, Value> {
        let root = self.root.as_object_mut().expect("root checked on load");
        let accounts = root
            .entry("accounts".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !accounts.is_object() {
            *accounts = Value::Object(Map::new());
        }
        accounts.as_object_mut().expect("accounts is an object")
    }

    pub fn active_local_id(&self) -> Option<String> {
        self.root
            .get("activeAccountLocalId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }

    pub fn accounts(&self) -> Vec<LunarAccount> {
        let Some(map) = self.accounts_map() else {
            return Vec::new();
        };
        map.iter()
            .filter_map(|(key, value)| parse_account(key, value))
            .collect()
    }

    /// Resolves a query by local id, profile UUID, player name or unique prefix.
    pub fn resolve(&self, query: &str) -> Result<LunarAccount, LunarError> {
        let q = query.trim();
        if q.is_empty() {
            return Err(LunarError::NotFound("(empty)".to_string()));
        }
        let accounts = self.accounts();
        let q_lower = q.to_ascii_lowercase();
        let q_uuid = normalize_uuid(q);

        // Exact matches in priority order: local id, profile UUID, profile/username.
        for matched in [
            pick(&accounts, |a| a.local_id.eq_ignore_ascii_case(q)),
            pick(&accounts, |a| {
                !q_uuid.is_empty() && normalize_uuid(&a.profile_id) == q_uuid
            }),
            pick(&accounts, |a| {
                a.profile_name.eq_ignore_ascii_case(q) || a.username.eq_ignore_ascii_case(q)
            }),
        ] {
            match matched {
                Match::One(account) => return Ok(account.clone()),
                Match::Many(list) => return Err(ambiguous(q, &list)),
                Match::None => {}
            }
        }
        // Unique prefixes of local id, UUID, name.
        match pick(&accounts, |a| {
            a.local_id.to_ascii_lowercase().starts_with(&q_lower)
                || (!q_uuid.is_empty()
                    && normalize_uuid(&a.profile_id).starts_with(&q_uuid))
                || a.profile_name.to_ascii_lowercase().starts_with(&q_lower)
                || a.username.to_ascii_lowercase().starts_with(&q_lower)
        }) {
            Match::One(account) => Ok(account.clone()),
            Match::Many(list) => Err(ambiguous(q, &list)),
            Match::None => Err(LunarError::NotFound(q.to_string())),
        }
    }

    /// Inserts a new account or updates the entry for the same Minecraft profile / local id.
    pub fn upsert(&mut self, account: &LunarAccount) -> Result<UpsertOutcome, LunarError> {
        if account.profile_id.is_empty() && account.profile_name.is_empty() {
            return Err(LunarError::Invalid(
                "refusing to store a Lunar account without a Minecraft profile".to_string(),
            ));
        }
        let profile_uuid = normalize_uuid(&account.profile_id);
        let existing: Option<String> = {
            let map = self.accounts_map();
            map.and_then(|map| {
                if !profile_uuid.is_empty() {
                    map.iter()
                        .find(|(_, value)| {
                            value
                                .get("minecraftProfile")
                                .and_then(|p| p.get("id"))
                                .and_then(Value::as_str)
                                .map(normalize_uuid)
                                .as_deref()
                                == Some(profile_uuid.as_str())
                        })
                        .map(|(k, _)| k.clone())
                } else {
                    None
                }
            })
            .or_else(|| {
                if !account.local_id.is_empty() {
                    map.filter(|m| m.contains_key(&account.local_id))
                        .map(|_| account.local_id.clone())
                } else {
                    None
                }
            })
        };

        let created = existing.is_none();
        let local_id = match existing {
            Some(id) => id,
            None => {
                let mut candidate = if account.local_id.is_empty() {
                    new_local_id()
                } else {
                    account.local_id.clone()
                };
                let map = self.accounts_map();
                let taken = |id: &str| map.map(|m| m.contains_key(id)).unwrap_or(false);
                while taken(&candidate) {
                    candidate = new_local_id();
                }
                candidate
            }
        };

        let map = self.accounts_map_mut();
        let entry = map
            .entry(local_id.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        let object = entry.as_object_mut().expect("entry is an object");

        // Defaults for fields Lunar normally writes on new accounts; existing values win.
        object
            .entry("eligibleForMigration".to_string())
            .or_insert(Value::Bool(false));
        object
            .entry("hasMultipleProfiles".to_string())
            .or_insert(Value::Bool(false));
        object.entry("legacy".to_string()).or_insert(Value::Bool(false));
        object
            .entry("persistent".to_string())
            .or_insert(Value::Bool(true));
        object.insert("localId".to_string(), Value::String(local_id.clone()));
        object.insert("accessToken".to_string(), Value::String(account.access_token.clone()));
        if let Some(expires) = &account.access_token_expires_at {
            object.insert("accessTokenExpiresAt".to_string(), Value::String(expires.clone()));
        } else {
            // The token was replaced; an expiry from the previous token would be stale.
            object.remove("accessTokenExpiresAt");
        }
        // A refresh-less flow (SISU cookie fallback) must not wipe a working refresh token.
        if !account.refresh_token.is_empty() || !object.contains_key("refreshToken") {
            object.insert("refreshToken".to_string(), Value::String(account.refresh_token.clone()));
        }
        if !profile_uuid.is_empty() {
            let profile = object
                .entry("minecraftProfile".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !profile.is_object() {
                *profile = Value::Object(Map::new());
            }
            let profile = profile.as_object_mut().expect("profile is an object");
            profile.insert("id".to_string(), Value::String(profile_uuid));
            if !account.profile_name.is_empty() {
                profile.insert("name".to_string(), Value::String(account.profile_name.clone()));
            }
        }
        let username = if account.username.is_empty() {
            if account.profile_name.is_empty() {
                None
            } else {
                Some(account.profile_name.clone())
            }
        } else {
            Some(account.username.clone())
        };
        if let Some(username) = username {
            object.insert("username".to_string(), Value::String(username));
        }
        let account_type = if account.account_type.is_empty() {
            "Xbox".to_string()
        } else {
            account.account_type.clone()
        };
        object.insert("type".to_string(), Value::String(account_type));
        if let Some(remote_id) = &account.remote_id {
            object.insert("remoteId".to_string(), Value::String(remote_id.clone()));
        }
        Ok(UpsertOutcome { local_id, created })
    }

    /// Switches Lunar's active account and returns the newly active account.
    pub fn set_active(&mut self, query: &str) -> Result<LunarAccount, LunarError> {
        let account = self.resolve(query)?;
        let root = self.root.as_object_mut().expect("root checked on load");
        root.insert(
            "activeAccountLocalId".to_string(),
            Value::String(account.local_id.clone()),
        );
        Ok(account)
    }

    /// Sets the active account by local id (after `upsert`, when `--activate` is given).
    pub fn set_active_local_id(&mut self, local_id: &str) -> Result<(), LunarError> {
        let exists = self
            .accounts_map()
            .map(|m| m.contains_key(local_id))
            .unwrap_or(false);
        if !exists {
            return Err(LunarError::NotFound(local_id.to_string()));
        }
        let root = self.root.as_object_mut().expect("root checked on load");
        root.insert(
            "activeAccountLocalId".to_string(),
            Value::String(local_id.to_string()),
        );
        Ok(())
    }

    /// Writes refreshed tokens/profile data into an existing entry, keeping everything else.
    pub fn update_from_profile(
        &mut self,
        local_id: &str,
        profile: &MinecraftProfile,
    ) -> Result<LunarAccount, LunarError> {
        let claims = token_claims(&profile.access_token);
        let map = self.accounts_map_mut();
        let entry = map
            .get_mut(local_id)
            .ok_or_else(|| LunarError::NotFound(local_id.to_string()))?;
        let object = entry
            .as_object_mut()
            .ok_or_else(|| LunarError::Invalid(format!("Lunar account {local_id} is not an object")))?;
        object.insert("accessToken".to_string(), Value::String(profile.access_token.clone()));
        if let Some(exp) = claims.as_ref().and_then(|c| c.exp) {
            object.insert(
                "accessTokenExpiresAt".to_string(),
                Value::String(format_iso8601(exp)),
            );
        } else {
            object.remove("accessTokenExpiresAt");
        }
        if !profile.refresh_token.is_empty() {
            object.insert(
                "refreshToken".to_string(),
                Value::String(profile.refresh_token.clone()),
            );
        }
        if let Some(xuid) = claims.and_then(|c| c.xuid) {
            object.insert("remoteId".to_string(), Value::String(xuid));
        }
        if !profile.name.is_empty() {
            object.insert("username".to_string(), Value::String(profile.name.clone()));
        }
        let profile_uuid = normalize_uuid(&profile.uuid);
        if !profile_uuid.is_empty() || !profile.name.is_empty() {
            let profile_entry = object
                .entry("minecraftProfile".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !profile_entry.is_object() {
                *profile_entry = Value::Object(Map::new());
            }
            let profile_entry = profile_entry.as_object_mut().expect("profile is an object");
            if !profile_uuid.is_empty() {
                profile_entry.insert("id".to_string(), Value::String(profile_uuid));
            }
            if !profile.name.is_empty() {
                profile_entry.insert("name".to_string(), Value::String(profile.name.clone()));
            }
        }
        parse_account(local_id, map.get(local_id).expect("entry exists"))
            .ok_or_else(|| LunarError::Invalid(format!("Lunar account {local_id} is not readable")))
    }

    /// Removes an account. If it was active, the first remaining account becomes active.
    pub fn remove(&mut self, query: &str) -> Result<LunarAccount, LunarError> {
        let account = self.resolve(query)?;
        let was_active = self.active_local_id().as_deref() == Some(account.local_id.as_str());
        let map = self.accounts_map_mut();
        let removed = map.remove(&account.local_id);
        if removed.is_none() {
            return Err(LunarError::NotFound(query.to_string()));
        }
        let next_active = map.keys().next().cloned();
        let root = self.root.as_object_mut().expect("root checked on load");
        if was_active {
            match next_active {
                Some(id) => {
                    root.insert("activeAccountLocalId".to_string(), Value::String(id));
                }
                None => {
                    root.remove("activeAccountLocalId");
                }
            }
        }
        Ok(account)
    }

    /// Bumps `lastUsed`? No: Lunar tracks recency itself. Just persist atomically with a backup.
    pub fn save(&self) -> Result<(), LunarError> {
        write_json_with_backup(&self.path, &self.root)
    }
}

enum Match<'a> {
    None,
    One(&'a LunarAccount),
    Many(Vec<String>),
}

fn pick<'a>(accounts: &'a [LunarAccount], pred: impl Fn(&LunarAccount) -> bool) -> Match<'a> {
    let mut hits = accounts.iter().filter(|a| pred(a));
    match hits.next() {
        None => Match::None,
        Some(first) => {
            let rest: Vec<&LunarAccount> = hits.collect();
            if rest.is_empty() {
                Match::One(first)
            } else {
                let mut names: Vec<String> = std::iter::once(first)
                    .chain(rest)
                    .map(|a| format!("{} ({})", a.display_name(), a.local_id))
                    .collect();
                names.sort();
                Match::Many(names)
            }
        }
    }
}

fn ambiguous(query: &str, candidates: &[String]) -> LunarError {
    LunarError::Ambiguous(query.to_string(), candidates.to_vec())
}

fn parse_account(key: &str, value: &Value) -> Option<LunarAccount> {
    let object = value.as_object()?;
    let text = |name: &str| -> String {
        object
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let local_id = {
        let id = text("localId");
        if id.is_empty() {
            key.to_string()
        } else {
            id
        }
    };
    let profile = object.get("minecraftProfile").and_then(Value::as_object);
    let profile_text = |name: &str| -> String {
        profile
            .and_then(|p| p.get(name))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let remote_id = match object.get("remoteId") {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    };
    let expires = text("accessTokenExpiresAt");
    Some(LunarAccount {
        local_id,
        username: text("username"),
        account_type: text("type"),
        remote_id,
        profile_id: normalize_uuid(&profile_text("id")),
        profile_name: profile_text("name"),
        access_token: text("accessToken"),
        access_token_expires_at: if expires.is_empty() { None } else { Some(expires) },
        refresh_token: text("refreshToken"),
    })
}

pub fn normalize_uuid(value: &str) -> String {
    value
        .chars()
        .filter(|c| *c != '-')
        .flat_map(char::to_lowercase)
        .collect()
}

fn new_local_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Writes `value` as pretty JSON: backup existing file -> temp file -> atomic rename.
pub fn write_json_with_backup(path: &Path, value: &Value) -> Result<(), LunarError> {
    let io_err = |source: io::Error| LunarError::Io { path: path.to_path_buf(), source };
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(io_err)?;

    if path.exists() {
        let backup = sibling_with_suffix(path, BACKUP_SUFFIX);
        fs::copy(path, &backup).map_err(|source| LunarError::Io {
            path: backup,
            source,
        })?;
    }

    let mut encoded = serde_json::to_vec_pretty(value).map_err(|e| LunarError::Parse {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    encoded.push(b'\n');

    let temp = sibling_with_suffix(path, TEMP_SUFFIX);
    let write_result = (|| -> io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(&encoded)?;
        file.sync_all()
    })();
    if let Err(source) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(io_err(source));
    }
    if let Err(source) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(io_err(source));
    }
    Ok(())
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "accounts.json".into());
    name.push(suffix);
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::MinecraftProfile;
    use base64::Engine as _;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-accounts-{tag}-{}-{id}",
                std::process::id()
            ));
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

    fn fake_jwt(exp: u64, xuid: &str) -> String {
        let header = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(br#"{"alg":"RS256"}"#);
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
            format!(r#"{{"xuid":"{xuid}","exp":{exp},"iat":{}}}"#, exp.saturating_sub(86_400)).as_bytes(),
        );
        format!("{header}.{payload}.signature")
    }

    fn sample_root() -> Value {
        json!({
            "activeAccountLocalId": "aaaa0000000000000000000000000001",
            "unknownTopLevel": { "keep": true },
            "accounts": {
                "aaaa0000000000000000000000000001": {
                    "accessToken": "old-token-a",
                    "accessTokenExpiresAt": "2026-12-12T17:17:40.128Z",
                    "eligibleForMigration": false,
                    "hasMultipleProfiles": false,
                    "legacy": true,
                    "persistent": true,
                    "localId": "aaaa0000000000000000000000000001",
                    "refreshToken": "M.C_old_refresh_a",
                    "minecraftProfile": { "id": "a125a7904a344c52be4ef104e3ea6d6e", "name": "Alpha" },
                    "remoteId": "1111111111111111",
                    "type": "Xbox",
                    "username": "Alpha",
                    "vendorField": "keep me"
                },
                "bbbb0000000000000000000000000002": {
                    "accessToken": "old-token-b",
                    "accessTokenExpiresAt": "2026-12-17T22:04:26.002Z",
                    "localId": "bbbb0000000000000000000000000002",
                    "refreshToken": "M.C_old_refresh_b",
                    "minecraftProfile": { "id": "b584179cf3b24f30803b853d4332bc77", "name": "Beta" },
                    "type": "Xbox",
                    "username": "Beta"
                }
            }
        })
    }

    #[test]
    fn loads_accounts_and_active_id() {
        let dir = TempDir::new("load");
        let path = dir.path().join("accounts.json");
        fs::write(&path, serde_json::to_string_pretty(&sample_root()).unwrap()).unwrap();
        let store = LunarStore::load(&path).unwrap();
        assert_eq!(
            store.active_local_id().as_deref(),
            Some("aaaa0000000000000000000000000001")
        );
        let accounts = store.accounts();
        assert_eq!(accounts.len(), 2);
        let alpha = accounts.iter().find(|a| a.profile_name == "Alpha").unwrap();
        assert_eq!(alpha.refresh_token, "M.C_old_refresh_a");
        assert_eq!(alpha.profile_id, "a125a7904a344c52be4ef104e3ea6d6e");
        assert_eq!(alpha.remote_id.as_deref(), Some("1111111111111111"));
        assert_eq!(alpha.expiry_unix(), parse_iso8601("2026-12-12T17:17:40.128Z"));
    }

    #[test]
    fn rejects_non_lunar_json() {
        let dir = TempDir::new("bad");
        let path = dir.path().join("accounts.json");
        fs::write(&path, "[]").unwrap();
        assert!(matches!(LunarStore::load(&path), Err(LunarError::Parse { .. })));
        fs::write(&path, r#"{"accounts": 5}"#).unwrap();
        assert!(matches!(LunarStore::load(&path), Err(LunarError::Parse { .. })));
        fs::write(&path, "{not json").unwrap();
        assert!(matches!(LunarStore::load(&path), Err(LunarError::Parse { .. })));
        fs::write(&path, "\u{feff}{\"accounts\":{}}").unwrap();
        assert!(LunarStore::load(&path).unwrap().accounts().is_empty());
        assert!(matches!(
            LunarStore::load(dir.path().join("missing.json")),
            Err(LunarError::Io { .. })
        ));
    }

    #[test]
    fn resolves_by_name_uuid_local_id_and_prefix() {
        let store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        assert_eq!(store.resolve("Alpha").unwrap().local_id, "aaaa0000000000000000000000000001");
        assert_eq!(store.resolve("beta").unwrap().local_id, "bbbb0000000000000000000000000002");
        assert_eq!(
            store.resolve("B584179C-F3B2-4F30-803B-853D4332BC77").unwrap().profile_name,
            "Beta"
        );
        assert_eq!(store.resolve("aaaa0000").unwrap().profile_name, "Alpha");
        assert_eq!(store.resolve("Alp").unwrap().profile_name, "Alpha");
        assert!(matches!(store.resolve("missing"), Err(LunarError::NotFound(_))));
        assert!(matches!(store.resolve("   "), Err(LunarError::NotFound(_))));

        // Exact names win over prefixes; a shared prefix is ambiguous, never a guess.
        let mut both = sample_root();
        both["accounts"]["bbbb0000000000000000000000000002"]["minecraftProfile"]["name"] = json!("AlphaTwo");
        both["accounts"]["bbbb0000000000000000000000000002"]["username"] = json!("AlphaTwo");
        let store = LunarStore::from_value("memory.json", both).unwrap();
        assert_eq!(store.resolve("alpha").unwrap().profile_name, "Alpha");
        assert_eq!(store.resolve("alphat").unwrap().profile_name, "AlphaTwo");
        assert!(matches!(store.resolve("a").unwrap_err(), LunarError::Ambiguous(..)));
    }

    #[test]
    fn ambiguous_prefix_reports_candidates() {
        let mut root = sample_root();
        root["accounts"]["cccc0000000000000000000000000003"] = json!({
            "localId": "cccc0000000000000000000000000003",
            "minecraftProfile": { "id": "cccccccccccccccccccccccccccccccc", "name": "Alpine" },
            "accessToken": "t", "refreshToken": "r", "username": "Alpine", "type": "Xbox"
        });
        let store = LunarStore::from_value("memory.json", root).unwrap();
        match store.resolve("Alp").unwrap_err() {
            LunarError::Ambiguous(q, candidates) => {
                assert_eq!(q, "Alp");
                assert_eq!(candidates.len(), 2);
                assert!(candidates.iter().any(|c| c.contains("Alpha")));
                assert!(candidates.iter().any(|c| c.contains("Alpine")));
            }
            other => panic!("expected ambiguous, got {other:?}"),
        }
    }

    #[test]
    fn set_active_switches_and_preserves_everything_else() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let acc = store.set_active("Beta").unwrap();
        assert_eq!(acc.local_id, "bbbb0000000000000000000000000002");
        assert_eq!(store.active_local_id().as_deref(), Some("bbbb0000000000000000000000000002"));
        assert_eq!(store.accounts().len(), 2);
        assert_eq!(store.root["unknownTopLevel"]["keep"], json!(true));
        assert_eq!(store.root["accounts"]["aaaa0000000000000000000000000001"]["vendorField"], json!("keep me"));
        assert!(store.set_active("nobody").is_err());
    }

    #[test]
    fn upsert_updates_existing_profile_and_rotates_tokens() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let new_token = fake_jwt(1_797_600_000, "9999999999999999");
        let profile = MinecraftProfile {
            name: "AlphaRenamed".to_string(),
            uuid: "A125A790-4A34-4C52-BE4E-F104E3EA6D6E".to_string(),
            access_token: new_token.clone(),
            refresh_token: "M.C_new_refresh_a".to_string(),
        };
        let incoming = LunarAccount::from_profile(&profile);
        let outcome = store.upsert(&incoming).unwrap();
        // Matched by Minecraft profile UUID, not the newly generated local id.
        assert!(!outcome.created);
        assert_eq!(outcome.local_id, "aaaa0000000000000000000000000001");
        assert_eq!(store.accounts().len(), 2);

        let alpha = store.resolve("aaaa0000").unwrap();
        assert_eq!(alpha.profile_name, "AlphaRenamed");
        assert_eq!(alpha.username, "AlphaRenamed");
        assert_eq!(alpha.access_token, new_token);
        assert_eq!(alpha.refresh_token, "M.C_new_refresh_a");
        assert_eq!(alpha.remote_id.as_deref(), Some("9999999999999999"));
        assert_eq!(alpha.access_token_expires_at.as_deref(), Some(format_iso8601(1_797_600_000).as_str()));
        // Fields we do not own survive.
        let raw = &store.root["accounts"]["aaaa0000000000000000000000000001"];
        assert_eq!(raw["legacy"], json!(true));
        assert_eq!(raw["vendorField"], json!("keep me"));
        assert_eq!(raw["type"], json!("Xbox"));
        // Active account was not changed by an upsert.
        assert_eq!(store.active_local_id().as_deref(), Some("aaaa0000000000000000000000000001"));
    }

    #[test]
    fn upsert_without_refresh_token_keeps_existing_refresh_token() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let profile = MinecraftProfile {
            name: "Alpha".to_string(),
            uuid: "a125a7904a344c52be4ef104e3ea6d6e".to_string(),
            access_token: "sisu-token-no-refresh".to_string(),
            refresh_token: String::new(),
        };
        let outcome = store.upsert(&LunarAccount::from_profile(&profile)).unwrap();
        assert!(!outcome.created);
        let alpha = store.resolve("Alpha").unwrap();
        assert_eq!(alpha.access_token, "sisu-token-no-refresh");
        assert_eq!(alpha.refresh_token, "M.C_old_refresh_a");
        // Unknown JWT shape -> the stale expiry of the replaced token is removed.
        assert_eq!(alpha.access_token_expires_at, None);
    }

    #[test]
    fn upsert_creates_new_account_with_lunar_fields() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let exp = 1_797_600_000u64;
        let profile = MinecraftProfile {
            name: "Gamma".to_string(),
            uuid: "0123456789abcdef0123456789abcdef".to_string(),
            access_token: fake_jwt(exp, "2535412473834935"),
            refresh_token: "M.C_gamma_refresh".to_string(),
        };
        let outcome = store.upsert(&LunarAccount::from_profile(&profile)).unwrap();
        assert!(outcome.created);
        assert_eq!(outcome.local_id.len(), 32);
        let created = store.resolve("Gamma").unwrap();
        assert_eq!(created.refresh_token, "M.C_gamma_refresh");
        assert_eq!(created.remote_id.as_deref(), Some("2535412473834935"));
        assert_eq!(created.expiry_unix(), Some(exp));
        assert_eq!(created.account_type, "Xbox");
        let raw = &store.root["accounts"][&outcome.local_id];
        assert_eq!(raw["legacy"], json!(false));
        assert_eq!(raw["persistent"], json!(true));
        assert_eq!(raw["minecraftProfile"]["id"], json!("0123456789abcdef0123456789abcdef"));
        assert_eq!(raw["minecraftProfile"]["name"], json!("Gamma"));
        // Existing active account untouched; caller can activate explicitly if asked.
        assert_eq!(store.active_local_id().as_deref(), Some("aaaa0000000000000000000000000001"));
        store.set_active_local_id(&outcome.local_id).unwrap();
        assert_eq!(store.active_local_id().as_deref(), Some(outcome.local_id.as_str()));
    }

    #[test]
    fn duplicate_profile_with_different_casing_or_dashes_is_not_duplicated() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let profile = MinecraftProfile {
            name: "Beta".to_string(),
            uuid: "B584179C-F3B2-4F30-803B-853D4332BC77".to_string(),
            access_token: "fresh-b".to_string(),
            refresh_token: String::new(),
        };
        let mut incoming = LunarAccount::from_profile(&profile);
        incoming.local_id = "cccc0000000000000000000000000003".to_string();
        let outcome = store.upsert(&incoming).unwrap();
        assert!(!outcome.created);
        assert_eq!(outcome.local_id, "bbbb0000000000000000000000000002");
        assert_eq!(store.accounts().len(), 2);
    }

    #[test]
    fn update_from_profile_refreshes_entry_in_place() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let profile = MinecraftProfile {
            name: "BetaNew".to_string(),
            uuid: "b584179cf3b24f30803b853d4332bc77".to_string(),
            access_token: fake_jwt(1_797_700_000, "42").to_string(),
            refresh_token: "M.C_rotated".to_string(),
        };
        let updated = store.update_from_profile("bbbb0000000000000000000000000002", &profile).unwrap();
        assert_eq!(updated.profile_name, "BetaNew");
        assert_eq!(updated.refresh_token, "M.C_rotated");
        assert_eq!(updated.remote_id.as_deref(), Some("42"));
        assert_eq!(updated.expiry_unix(), Some(1_797_700_000));
        assert!(store.update_from_profile("missing-id", &profile).is_err());
    }

    #[test]
    fn removing_active_account_moves_active_marker() {
        let mut store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let removed = store.remove("Alpha").unwrap();
        assert_eq!(removed.local_id, "aaaa0000000000000000000000000001");
        assert_eq!(store.accounts().len(), 1);
        assert_eq!(store.active_local_id().as_deref(), Some("bbbb0000000000000000000000000002"));

        let removed = store.remove("Beta").unwrap();
        assert_eq!(removed.profile_name, "Beta");
        assert!(store.accounts().is_empty());
        assert_eq!(store.active_local_id(), None);
        assert!(store.root.get("activeAccountLocalId").is_none());
        assert!(store.remove("Beta").is_err());
    }

    #[test]
    fn save_round_trip_backup_and_no_temp_leftovers() {
        let dir = TempDir::new("save");
        let path = dir.path().join("settings").join("game").join("accounts.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = serde_json::to_string_pretty(&sample_root()).unwrap();
        fs::write(&path, &original).unwrap();

        let mut store = LunarStore::load(&path).unwrap();
        store.set_active("Beta").unwrap();
        store.save().unwrap();

        let backup = sibling_with_suffix(&path, BACKUP_SUFFIX);
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
        assert!(!sibling_with_suffix(&path, TEMP_SUFFIX).exists());

        let reloaded = LunarStore::load(&path).unwrap();
        assert_eq!(reloaded.active_local_id().as_deref(), Some("bbbb0000000000000000000000000002"));
        assert_eq!(reloaded.accounts().len(), 2);
        assert_eq!(reloaded.root["unknownTopLevel"]["keep"], json!(true));
        assert!(fs::read_to_string(&path).unwrap().ends_with('\n'));
    }

    #[test]
    fn save_creates_new_file_without_backup() {
        let dir = TempDir::new("newfile");
        let path = dir.path().join("accounts.json");
        let store = LunarStore::from_value(&path, json!({ "accounts": {} })).unwrap();
        store.save().unwrap();
        assert!(path.exists());
        assert!(!sibling_with_suffix(&path, BACKUP_SUFFIX).exists());
        let reloaded = LunarStore::load(&path).unwrap();
        assert!(reloaded.accounts().is_empty());
    }

    #[test]
    fn running_pids_reads_lunar_running_instances() {
        let dir = TempDir::new("running");
        assert!(running_pids(dir.path()).is_empty());
        fs::write(
            dir.path().join("running-instances.json"),
            r#"[{"pid":17104,"detached":true},{"pid":4242},{"nope":1}]"#,
        )
        .unwrap();
        assert_eq!(running_pids(dir.path()), vec![17104, 4242]);
        fs::write(dir.path().join("running-instances.json"), "[]").unwrap();
        assert!(running_pids(dir.path()).is_empty());
        fs::write(dir.path().join("running-instances.json"), "garbage").unwrap();
        assert!(running_pids(dir.path()).is_empty());
    }

    #[test]
    fn accounts_path_matches_lunar_layout() {
        assert_eq!(
            accounts_path(Path::new("C:/Users/x/.lunarclient")),
            Path::new("C:/Users/x/.lunarclient/settings/game/accounts.json")
        );
    }

    #[test]
    fn rejects_oversized_and_deeply_nested_files() {
        let dir = TempDir::new("limits");
        let path = dir.path().join("accounts.json");
        // Sparse file: instant on NTFS, rejected from metadata before it is read.
        let file = fs::File::create(&path).unwrap();
        file.set_len(MAX_STORE_BYTES as u64 + 1).unwrap();
        drop(file);
        assert!(matches!(LunarStore::load(&path), Err(LunarError::Parse { .. })));

        let mut nested = json!(1);
        for _ in 0..(MAX_JSON_DEPTH + 1) {
            nested = json!({ "x": nested });
        }
        let root = json!({ "accounts": {}, "extra": nested });
        assert!(matches!(
            LunarStore::from_value("memory.json", root),
            Err(LunarError::Parse { .. })
        ));
    }

    #[test]
    fn debug_output_redacts_tokens() {
        let store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let alpha = store.resolve("Alpha").unwrap();
        let debug = format!("{alpha:?}");
        assert!(!debug.contains("old-token-a"), "{debug}");
        assert!(!debug.contains("M.C_old_refresh_a"), "{debug}");
        assert!(debug.contains("Alpha"));

        let err = LunarError::NotFound("M.C_some_token_pasted_by_mistake".to_string());
        let debug = format!("{err:?}");
        let display = err.to_string();
        assert!(!debug.contains("M.C_some_token_pasted_by_mistake"), "{debug}");
        assert!(!display.contains("M.C_some_token_pasted_by_mistake"), "{display}");
    }

    #[test]
    fn token_set_validates_a_lunar_account() {
        let store = LunarStore::from_value("memory.json", sample_root()).unwrap();
        let alpha = store.resolve("Alpha").unwrap();
        let set = alpha.token_set();
        assert_eq!(set.access_token, "old-token-a");
        assert_eq!(set.refresh_token, "M.C_old_refresh_a");
        assert_eq!(set.username, "Alpha");
        // The sample expiry is in the past only relative to a future clock; validate structurally.
        assert!(matches!(set.canonical_uuid(), Ok(uuid) if uuid == "a125a790-4a34-4c52-be4e-f104e3ea6d6e"));
    }
}
