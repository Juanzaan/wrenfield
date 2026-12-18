//! The ojbs account store: a plain JSON registry of resolved Minecraft accounts with one
//! active account. Independent from Lunar Client's own file; the two can be synced by
//! importing or exporting accounts.
//!
//! Location: `%APPDATA%\ojbs\accounts.json`. Like Lunar's store, token fields are stored
//! unencrypted — treat the file as a credential.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::auth::MinecraftProfile;
use crate::jwt::{now_unix, token_claims};
use crate::limits::MAX_STORE_BYTES;
use crate::lunar::normalize_uuid;
use crate::redact::{redact, redacted_secret};
use crate::token::TokenSet;

pub fn default_store_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("ojbs").join("accounts.json");
        }
    }
    PathBuf::from("ojbs-accounts.json")
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub id: String,
    pub name: String,
    /// Minecraft profile UUID (32 hex, no dashes).
    pub uuid: String,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    /// JWT `exp` claim in Unix seconds, when the access token exposed one.
    #[serde(default)]
    pub expires_at: Option<u64>,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub added_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

impl StoredAccount {
    pub fn display_label(&self) -> &str {
        if self.label.is_empty() {
            &self.name
        } else {
            &self.label
        }
    }

    pub fn can_refresh(&self) -> bool {
        !self.refresh_token.trim().is_empty()
    }

    /// This account's credentials as a validated bundle.
    pub fn token_set(&self) -> TokenSet {
        TokenSet {
            access_token: self.access_token.clone(),
            refresh_token: self.refresh_token.clone(),
            expires_at: self.expires_at,
            username: self.name.clone(),
            uuid: self.uuid.clone(),
        }
    }
}

/// Redacts tokens so `{:?}` can never leak credentials into logs or panics.
impl fmt::Debug for StoredAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredAccount")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("uuid", &self.uuid)
            .field("label", &self.label)
            .field("source", &self.source)
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("refresh_token", &redacted_secret(self.refresh_token.len()))
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStore {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub active_id: Option<String>,
    #[serde(default)]
    pub accounts: Vec<StoredAccount>,
}

fn default_version() -> u32 {
    1
}

impl Default for AccountStore {
    fn default() -> Self {
        Self { version: default_version(), active_id: None, accounts: Vec::new() }
    }
}

impl fmt::Debug for AccountStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountStore")
            .field("version", &self.version)
            .field("active_id", &self.active_id)
            .field("accounts", &self.accounts)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upserted {
    pub id: String,
    pub created: bool,
}

pub enum StoreError {
    Io { path: PathBuf, source: io::Error },
    Parse { path: PathBuf, message: String },
    NotFound(String),
    Ambiguous(String, Vec<String>),
}

/// Redacts query/message text, which may contain a token pasted by mistake.
impl fmt::Debug for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io { path, source } => f
                .debug_struct("Io")
                .field("path", path)
                .field("source", source)
                .finish(),
            StoreError::Parse { path, message } => f
                .debug_struct("Parse")
                .field("path", path)
                .field("message", &redact(message))
                .finish(),
            StoreError::NotFound(query) => {
                f.debug_tuple("NotFound").field(&redact(query)).finish()
            }
            StoreError::Ambiguous(query, candidates) => f
                .debug_tuple("Ambiguous")
                .field(&redact(query))
                .field(candidates)
                .finish(),
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            StoreError::Parse { path, message } => {
                write!(f, "{}: not a usable ojbs account store: {message}", path.display())
            }
            StoreError::NotFound(query) => {
                write!(f, "no stored account matches \"{}\"", redact(query))
            }
            StoreError::Ambiguous(query, candidates) => write!(
                f,
                "\"{}\" matches several stored accounts: {}",
                redact(query),
                candidates.join(", ")
            ),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StoreError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl AccountStore {
    pub fn load(path: &Path) -> Result<Self, StoreError> {
        let metadata = fs::metadata(path).map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        if metadata.len() > MAX_STORE_BYTES as u64 {
            return Err(StoreError::Parse {
                path: path.to_path_buf(),
                message: format!("file is larger than {MAX_STORE_BYTES} bytes"),
            });
        }
        let text = fs::read_to_string(path).map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_json_str(&text).map_err(|mut e| {
            if let StoreError::Parse { path: ref mut p, .. } = e {
                *p = path.to_path_buf();
            }
            e
        })
    }

    pub fn from_json_str(text: &str) -> Result<Self, StoreError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.len() > MAX_STORE_BYTES {
            return Err(StoreError::Parse {
                path: PathBuf::new(),
                message: format!("file is larger than {MAX_STORE_BYTES} bytes"),
            });
        }
        let mut store: AccountStore = serde_json::from_str(text).map_err(|e| StoreError::Parse {
            path: PathBuf::new(),
            message: e.to_string(),
        })?;
        if store.version == 0 {
            store.version = default_version();
        }
        if store.version > 1 {
            return Err(StoreError::Parse {
                path: PathBuf::new(),
                message: format!("unsupported store version {}", store.version),
            });
        }
        Ok(store)
    }

    pub fn save(&self, path: &Path) -> Result<(), StoreError> {
        let mut encoded = serde_json::to_vec_pretty(self).map_err(|e| StoreError::Parse {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
        encoded.push(b'\n');
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(parent) = parent {
            fs::create_dir_all(parent).map_err(|source| StoreError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        }
        let mut temp_name = path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| "accounts.json".into());
        temp_name.push(".ojbs.tmp");
        let temp = path.with_file_name(temp_name);
        let result = (|| -> io::Result<()> {
            let mut file = fs::File::create(&temp)?;
            file.write_all(&encoded)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)
        })();
        if let Err(source) = result {
            let _ = fs::remove_file(&temp);
            return Err(StoreError::Io { path: path.to_path_buf(), source });
        }
        Ok(())
    }

    pub fn active(&self) -> Option<&StoredAccount> {
        let id = self.active_id.as_deref()?;
        self.accounts.iter().find(|a| a.id == id)
    }

    /// Inserts a freshly resolved profile or updates the existing record for the same
    /// Minecraft UUID. The first account inserted becomes active.
    pub fn upsert_profile(
        &mut self,
        profile: &MinecraftProfile,
        label: &str,
        source: &str,
    ) -> Upserted {
        let now = now_unix();
        let uuid = normalize_uuid(&profile.uuid);
        let expires_at = token_claims(&profile.access_token).and_then(|c| c.exp);
        if let Some(existing) = self
            .accounts
            .iter_mut()
            .find(|a| !uuid.is_empty() && normalize_uuid(&a.uuid) == uuid)
        {
            if !profile.name.is_empty() {
                existing.name = profile.name.clone();
            }
            existing.access_token = profile.access_token.clone();
            if !profile.refresh_token.is_empty() {
                existing.refresh_token = profile.refresh_token.clone();
            }
            existing.expires_at = expires_at;
            if !label.is_empty() {
                existing.label = label.to_string();
            }
            if !source.is_empty() {
                existing.source = source.to_string();
            }
            existing.updated_at = now;
            return Upserted { id: existing.id.clone(), created: false };
        }

        let id = uuid::Uuid::new_v4().simple().to_string();
        self.accounts.push(StoredAccount {
            id: id.clone(),
            name: profile.name.clone(),
            uuid,
            access_token: profile.access_token.clone(),
            refresh_token: profile.refresh_token.clone(),
            expires_at,
            label: label.to_string(),
            source: source.to_string(),
            added_at: now,
            updated_at: now,
        });
        if self.active_id.is_none() {
            self.active_id = Some(id.clone());
        }
        Upserted { id, created: true }
    }

    pub fn find(&self, query: &str) -> Result<&StoredAccount, StoreError> {
        let idx = self.find_index(query)?;
        Ok(&self.accounts[idx])
    }

    fn find_index(&self, query: &str) -> Result<usize, StoreError> {
        let q = query.trim();
        if q.is_empty() {
            return Err(StoreError::NotFound("(empty)".to_string()));
        }
        let q_lower = q.to_ascii_lowercase();
        let q_uuid = normalize_uuid(q);
        let exact_checks: [&dyn Fn(&StoredAccount) -> bool; 4] = [
            &|a: &StoredAccount| a.id.eq_ignore_ascii_case(q),
            &|a: &StoredAccount| !q_uuid.is_empty() && normalize_uuid(&a.uuid) == q_uuid,
            &|a: &StoredAccount| a.name.eq_ignore_ascii_case(q),
            &|a: &StoredAccount| !a.label.is_empty() && a.label.eq_ignore_ascii_case(q),
        ];
        for pred in exact_checks {
            let hits: Vec<usize> = self
                .accounts
                .iter()
                .enumerate()
                .filter(|(_, a)| pred(a))
                .map(|(i, _)| i)
                .collect();
            match hits.len() {
                0 => {}
                1 => return Ok(hits[0]),
                _ => return Err(self.ambiguous(q, &hits)),
            }
        }
        let hits: Vec<usize> = self
            .accounts
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.id.to_ascii_lowercase().starts_with(&q_lower)
                    || (!q_uuid.is_empty() && normalize_uuid(&a.uuid).starts_with(&q_uuid))
                    || a.name.to_ascii_lowercase().starts_with(&q_lower)
                    || (!a.label.is_empty() && a.label.to_ascii_lowercase().starts_with(&q_lower))
            })
            .map(|(i, _)| i)
            .collect();
        match hits.len() {
            0 => Err(StoreError::NotFound(q.to_string())),
            1 => Ok(hits[0]),
            _ => Err(self.ambiguous(q, &hits)),
        }
    }

    fn ambiguous(&self, query: &str, hits: &[usize]) -> StoreError {
        let mut names: Vec<String> = hits
            .iter()
            .map(|&i| {
                let a = &self.accounts[i];
                format!("{} ({})", a.display_label(), a.id)
            })
            .collect();
        names.sort();
        StoreError::Ambiguous(query.to_string(), names)
    }

    pub fn set_active(&mut self, query: &str) -> Result<&StoredAccount, StoreError> {
        let idx = self.find_index(query)?;
        self.active_id = Some(self.accounts[idx].id.clone());
        Ok(&self.accounts[idx])
    }

    pub fn set_active_id(&mut self, id: &str) -> Result<(), StoreError> {
        if !self.accounts.iter().any(|a| a.id == id) {
            return Err(StoreError::NotFound(id.to_string()));
        }
        self.active_id = Some(id.to_string());
        Ok(())
    }

    /// Removes an account. If it was active, the first remaining account becomes active.
    pub fn remove(&mut self, query: &str) -> Result<StoredAccount, StoreError> {
        let idx = self.find_index(query)?;
        let removed = self.accounts.remove(idx);
        if self.active_id.as_deref() == Some(removed.id.as_str()) {
            self.active_id = self.accounts.first().map(|a| a.id.clone());
        }
        Ok(removed)
    }

    /// Applies refreshed tokens/profile data to a stored account, preserving its label,
    /// source and creation time. An empty refresh token keeps the stored one.
    pub fn update_tokens(
        &mut self,
        id: &str,
        profile: &MinecraftProfile,
    ) -> Result<&StoredAccount, StoreError> {
        let idx = self
            .accounts
            .iter()
            .position(|a| a.id == id)
            .ok_or_else(|| StoreError::NotFound(id.to_string()))?;
        let expires_at = token_claims(&profile.access_token).and_then(|c| c.exp);
        let uuid = normalize_uuid(&profile.uuid);
        let now = now_unix();
        let account = &mut self.accounts[idx];
        if !profile.name.is_empty() {
            account.name = profile.name.clone();
        }
        if !uuid.is_empty() {
            account.uuid = uuid;
        }
        account.access_token = profile.access_token.clone();
        if !profile.refresh_token.is_empty() {
            account.refresh_token = profile.refresh_token.clone();
        }
        account.expires_at = expires_at;
        account.updated_at = now;
        Ok(&self.accounts[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-store-{tag}-{}-{id}",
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

    #[test]
    fn first_upsert_becomes_active_and_deduplicates_by_uuid() {
        let mut store = AccountStore::default();
        let p1 = profile("Alpha", "a125a790-4a34-4c52-be4e-f104e3ea6d6e", &fake_jwt(200), "M.C_ref_1");
        let first = store.upsert_profile(&p1, "main", "netscape-cookie-jar");
        assert!(first.created);
        assert_eq!(store.active_id.as_deref(), Some(first.id.as_str()));
        let alpha = store.active().unwrap();
        assert_eq!(alpha.uuid, "a125a7904a344c52be4ef104e3ea6d6e");
        assert_eq!(alpha.expires_at, Some(200));
        assert_eq!(alpha.source, "netscape-cookie-jar");

        let p2 = profile("Beta", "b584179cf3b24f30803b853d4332bc77", "token-b", "");
        let second = store.upsert_profile(&p2, "", "localts-token");
        assert!(second.created);
        // The first account stays active until `use` is called.
        assert_eq!(store.active_id.as_deref(), Some(first.id.as_str()));
        assert_eq!(store.accounts.len(), 2);
        assert_eq!(store.accounts[1].label, "");

        // Same UUID (different casing/dashes) updates in place and keeps created_at.
        let added = store.accounts[0].added_at;
        let p1b = profile("AlphaNew", "A125A7904A344C52BE4EF104E3EA6D6E", &fake_jwt(300), "");
        let again = store.upsert_profile(&p1b, "", "access-token");
        assert!(!again.created);
        assert_eq!(again.id, first.id);
        let alpha = &store.accounts[0];
        assert_eq!(alpha.name, "AlphaNew");
        assert_eq!(alpha.access_token, p1b.access_token);
        assert_eq!(alpha.refresh_token, "M.C_ref_1", "empty refresh token must not wipe a working one");
        assert_eq!(alpha.expires_at, Some(300));
        assert_eq!(alpha.label, "main", "empty label keeps the old label");
        assert_eq!(alpha.source, "access-token");
        assert_eq!(alpha.added_at, added);
        assert_eq!(store.accounts.len(), 2);
    }

    #[test]
    fn find_resolves_id_uuid_name_label_and_prefix() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(&profile("Alpha", "a125a7904a344c52be4ef104e3ea6d6e", "t1", "r1"), "main", "s");
        let b = store.upsert_profile(&profile("Beta", "b584179cf3b24f30803b853d4332bc77", "t2", ""), "alt", "s");
        assert_eq!(store.find("Alpha").unwrap().id, a.id);
        assert_eq!(store.find("beta").unwrap().id, b.id);
        assert_eq!(store.find("main").unwrap().id, a.id);
        assert_eq!(store.find("alt").unwrap().id, b.id);
        assert_eq!(store.find("B584179C-F3B2-4F30-803B-853D4332BC77").unwrap().id, b.id);
        assert_eq!(store.find(&a.id[..8]).unwrap().id, a.id);

        store.upsert_profile(&profile("Alpine", "cccccccccccccccccccccccccccccccc", "t3", ""), "", "s");
        match store.find("Alp").unwrap_err() {
            StoreError::Ambiguous(q, candidates) => {
                assert_eq!(q, "Alp");
                assert_eq!(candidates.len(), 2);
            }
            other => panic!("expected ambiguous, got {other:?}"),
        }
        assert!(matches!(store.find("nobody"), Err(StoreError::NotFound(_))));
        assert!(matches!(store.find("  "), Err(StoreError::NotFound(_))));
    }

    #[test]
    fn switching_and_removing_accounts() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(&profile("Alpha", "aaaa0000000000000000000000000001", "t1", "r1"), "", "s");
        let b = store.upsert_profile(&profile("Beta", "bbbb0000000000000000000000000002", "t2", "r2"), "", "s");

        assert_eq!(store.set_active("Beta").unwrap().id, b.id);
        assert_eq!(store.active_id.as_deref(), Some(b.id.as_str()));
        assert_eq!(store.active().unwrap().name, "Beta");
        assert!(store.set_active("nobody").is_err());
        assert_eq!(store.active_id.as_deref(), Some(b.id.as_str()));

        let removed = store.remove("Beta").unwrap();
        assert_eq!(removed.id, b.id);
        assert_eq!(store.active_id.as_deref(), Some(a.id.as_str()));
        assert_eq!(store.remove("Alpha").unwrap().id, a.id);
        assert!(store.accounts.is_empty());
        assert_eq!(store.active_id, None);
        assert!(store.remove("Alpha").is_err());
    }

    #[test]
    fn update_tokens_rotates_refresh_token_and_expiry() {
        let mut store = AccountStore::default();
        let a = store.upsert_profile(&profile("Alpha", "aaaa0000000000000000000000000001", &fake_jwt(100), "r-old"), "main", "src");
        let updated = store
            .update_tokens(&a.id, &profile("AlphaRenamed", "aaaa0000000000000000000000000001", &fake_jwt(500), "r-new"))
            .unwrap();
        assert_eq!(updated.name, "AlphaRenamed");
        assert_eq!(updated.refresh_token, "r-new");
        assert_eq!(updated.expires_at, Some(500));
        assert_eq!(updated.label, "main");
        assert_eq!(updated.source, "src");
        // Empty refresh token keeps the stored one.
        let updated = store
            .update_tokens(&a.id, &profile("AlphaRenamed", "aaaa0000000000000000000000000001", "no-jwt", ""))
            .unwrap();
        assert_eq!(updated.refresh_token, "r-new");
        assert_eq!(updated.expires_at, None);
        assert!(store.update_tokens("missing", &profile("X", "x", "t", "r")).is_err());
    }

    #[test]
    fn save_load_round_trip_and_bom_tolerant() {
        let dir = TempDir::new("save");
        let path = dir.path().join("nested").join("accounts.json");
        let mut store = AccountStore::default();
        store.upsert_profile(&profile("Alpha", "aaaa0000000000000000000000000001", "tok-a", "ref-a"), "main", "src");
        store.upsert_profile(&profile("Beta", "bbbb0000000000000000000000000002", "tok-b", ""), "", "src");
        store.set_active("Beta").unwrap();
        store.save(&path).unwrap();

        let reloaded = AccountStore::load(&path).unwrap();
        assert_eq!(reloaded, store);
        assert_eq!(reloaded.active().unwrap().name, "Beta");
        assert!(!dir.path().join("nested").join("accounts.json.ojbs.tmp").exists());

        // Notepad/PowerShell-written files may start with a UTF-8 BOM.
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("\u{feff}{text}")).unwrap();
        assert_eq!(AccountStore::load(&path).unwrap(), store);
    }

    #[test]
    fn load_errors_are_clear() {
        let dir = TempDir::new("err");
        let path = dir.path().join("accounts.json");
        assert!(matches!(AccountStore::load(&path), Err(StoreError::Io { .. })));
        fs::write(&path, "{broken").unwrap();
        assert!(matches!(AccountStore::load(&path), Err(StoreError::Parse { .. })));
        assert!(matches!(
            AccountStore::from_json_str(r#"{"version": 7, "accounts": []}"#),
            Err(StoreError::Parse { .. })
        ));
        // Older files without optional fields still load.
        let minimal = AccountStore::from_json_str(
            r#"{"accounts":[{"id":"x","name":"Alpha","uuid":"aaaa","accessToken":"t"}]}"#,
        )
        .unwrap();
        assert_eq!(minimal.version, 1);
        assert_eq!(minimal.accounts[0].refresh_token, "");
        assert_eq!(minimal.active_id, None);
    }

    #[test]
    fn debug_output_redacts_tokens() {
        let mut store = AccountStore::default();
        store.upsert_profile(&profile("Alpha", "aaaa0000000000000000000000000001", "super-secret-access", "super-secret-refresh"), "", "s");
        let output = format!("{store:?}");
        assert!(!output.contains("super-secret-access"));
        assert!(!output.contains("super-secret-refresh"));
        assert!(output.contains("Alpha"));
    }

    #[test]
    fn oversized_store_file_is_rejected_before_reading() {
        let dir = TempDir::new("oversized");
        let path = dir.path().join("accounts.json");
        let file = fs::File::create(&path).unwrap();
        file.set_len(MAX_STORE_BYTES as u64 + 1).unwrap();
        drop(file);
        assert!(matches!(AccountStore::load(&path), Err(StoreError::Parse { .. })));
        assert!(matches!(
            AccountStore::from_json_str(&"a".repeat(MAX_STORE_BYTES + 1)),
            Err(StoreError::Parse { .. })
        ));
    }

    #[test]
    fn token_set_reflects_a_stored_account() {
        let mut store = AccountStore::default();
        let exp = 4_102_444_800;
        let tokens = fake_jwt(exp);
        store.upsert_profile(&profile("Alpha", "a125a7904a344c52be4ef104e3ea6d6e", &tokens, "r-1"), "main", "s");
        let set = store.active().unwrap().token_set();
        assert_eq!(set.access_token, tokens);
        assert_eq!(set.refresh_token, "r-1");
        assert_eq!(set.username, "Alpha");
        assert_eq!(set.expires_at, Some(exp));
        assert_eq!(set.validate_at(2_000_000_000), Ok(()));
        assert_eq!(
            set.canonical_uuid().unwrap(),
            "a125a790-4a34-4c52-be4e-f104e3ea6d6e"
        );
    }
}
