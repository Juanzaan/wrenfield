//! Lunar's in-game alt manager store: `<mcDataDir>/lunar/altmanager.json`.
//!
//! A plain JSON array of accounts, pretty-printed, no encryption:
//!
//! ```json
//! [
//!   {
//!     "username": "Steve",
//!     "uuid": "0123456789abcdef0123456789abcdef",
//!     "accessToken": "eyJ...",
//!     "refreshToken": "M.C...",
//!     "cracked": false,
//!     "lastUsed": 1766000000000
//!   }
//! ]
//! ```
//!
//! Offline ("cracked") accounts use the vanilla offline UUID:
//! `UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(UTF_8))`, which is
//! an MD5 name hash with the version-3 and IETF-variant bits set. Usernames are
//! `^[A-Za-z0-9_]{3,16}$`. The list is kept sorted by `lastUsed` descending.
//!
//! Parsing is bounded: the file is size-capped before it is read, and malformed
//! or invalid entries are skipped with secret-free warnings instead of being
//! trusted. Tokens never appear in `Debug` output.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::auth::AuthError;
use crate::limits::{json_depth, MAX_ACCESS_TOKEN_BYTES, MAX_JSON_DEPTH, MAX_REFRESH_TOKEN_BYTES};
use crate::redact::{redact, redacted_secret};

/// Path of the alt manager list under the Minecraft data directory.
pub const ALT_MANAGER_RELATIVE_PATH: &str = "lunar/altmanager.json";
/// File name alone (the product writes it under `lunar/`).
pub const ALT_MANAGER_FILE_NAME: &str = "altmanager.json";
/// Largest alt list file read into memory.
pub const MAX_ALT_FILE_BYTES: usize = 4 * 1024 * 1024;
/// Most entries kept from one file.
pub const MAX_ALT_ACCOUNTS: usize = 512;
/// Longest username accepted (Minecraft's limit).
pub const MAX_USERNAME_CHARS: usize = 16;
/// Shortest username accepted.
pub const MIN_USERNAME_CHARS: usize = 3;
/// Warning cap so a hostile file cannot produce an unbounded warning list.
const MAX_WARNINGS: usize = 100;

/// `<mc_data_dir>/lunar/altmanager.json`.
pub fn altmanager_path(mc_data_dir: &Path) -> PathBuf {
    mc_data_dir.join("lunar").join(ALT_MANAGER_FILE_NAME)
}

/// True for `^[A-Za-z0-9_]{3,16}$`.
pub fn valid_username(name: &str) -> bool {
    let len = name.chars().count();
    (MIN_USERNAME_CHARS..=MAX_USERNAME_CHARS).contains(&len)
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Vanilla offline UUID for a username: 32 lowercase hex, no dashes.
pub fn offline_uuid(name: &str) -> String {
    let mut digest = md5(format!("OfflinePlayer:{name}").as_bytes());
    digest[6] = (digest[6] & 0x0f) | 0x30; // version 3 (name-based MD5)
    digest[8] = (digest[8] & 0x3f) | 0x80; // IETF variant
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// One alt manager entry.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltAccount {
    pub username: String,
    /// Profile UUID (32 hex, with or without dashes; stored as given).
    pub uuid: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub cracked: bool,
    /// Epoch milliseconds; the list is ordered by this, descending.
    #[serde(default)]
    pub last_used: i64,
}

impl fmt::Debug for AltAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AltAccount")
            .field("username", &self.username)
            .field("uuid", &self.uuid)
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("refresh_token", &redacted_secret(self.refresh_token.len()))
            .field("cracked", &self.cracked)
            .field("last_used", &self.last_used)
            .finish()
    }
}

impl AltAccount {
    /// An offline ("cracked") account: `accessToken` is `"0"`, no refresh token.
    pub fn offline(username: &str, last_used: i64) -> Result<Self, AltError> {
        if !valid_username(username) {
            return Err(AltError::Invalid(format!(
                "username {username:?} is not 3-16 letters, digits or underscore"
            )));
        }
        Ok(Self {
            username: username.to_string(),
            uuid: offline_uuid(username),
            access_token: "0".to_string(),
            refresh_token: String::new(),
            cracked: true,
            last_used,
        })
    }

    /// The UUID normalised to 32 lowercase hex.
    pub fn normalized_uuid(&self) -> String {
        self.uuid
            .chars()
            .filter(|c| *c != '-')
            .flat_map(char::to_lowercase)
            .collect()
    }

    /// Structural checks; tokens are bounded and free of control characters.
    pub fn validate(&self) -> Result<(), AltError> {
        if !valid_username(&self.username) {
            return Err(AltError::Invalid(format!(
                "username {:?} is not 3-16 letters, digits or underscore",
                self.username
            )));
        }
        let uuid = self.normalized_uuid();
        if uuid.len() != 32 || !uuid.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AltError::Invalid(format!(
                "account {} has no Minecraft UUID",
                self.username
            )));
        }
        let access = self.access_token.trim();
        if access.len() > MAX_ACCESS_TOKEN_BYTES {
            return Err(AltError::Invalid(format!(
                "account {} access token is too long",
                self.username
            )));
        }
        if !access.is_empty() && access.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(AltError::Invalid(format!(
                "account {} access token has whitespace or control characters",
                self.username
            )));
        }
        let refresh = self.refresh_token.trim();
        if refresh.len() > MAX_REFRESH_TOKEN_BYTES {
            return Err(AltError::Invalid(format!(
                "account {} refresh token is too long",
                self.username
            )));
        }
        if !refresh.is_empty() && refresh.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(AltError::Invalid(format!(
                "account {} refresh token has whitespace or control characters",
                self.username
            )));
        }
        if !self.cracked && access.is_empty() {
            return Err(AltError::Invalid(format!(
                "account {} is not cracked but has no access token",
                self.username
            )));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum AltError {
    Io { path: PathBuf, source: io::Error },
    Parse { path: PathBuf, message: String },
    Invalid(String),
    NotFound(String),
    TooMany { max: usize },
}

impl fmt::Display for AltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AltError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            AltError::Parse { path, message } => {
                write!(f, "{}: not a usable alt manager file: {message}", path.display())
            }
            AltError::Invalid(message) => write!(f, "{}", redact(message)),
            AltError::NotFound(query) => write!(f, "no alt account matches \"{}\"", redact(query)),
            AltError::TooMany { max } => write!(f, "alt manager holds more than {max} accounts"),
        }
    }
}

impl std::error::Error for AltError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AltError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<AltError> for AuthError {
    fn from(error: AltError) -> Self {
        AuthError::LunarStore { detail: error.to_string() }
    }
}

/// The parsed list plus anything skipped while reading it.
pub struct AltStore {
    path: PathBuf,
    accounts: Vec<AltAccount>,
    warnings: Vec<String>,
}

impl fmt::Debug for AltStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AltStore")
            .field("path", &self.path)
            .field("accounts", &self.accounts)
            .field("warnings", &self.warnings)
            .finish()
    }
}

impl AltStore {
    pub fn load(path: impl Into<PathBuf>) -> Result<Self, AltError> {
        let path = path.into();
        let metadata = fs::metadata(&path).map_err(|source| AltError::Io {
            path: path.clone(),
            source,
        })?;
        if metadata.len() > MAX_ALT_FILE_BYTES as u64 {
            return Err(AltError::Parse {
                path,
                message: format!("file is larger than {MAX_ALT_FILE_BYTES} bytes"),
            });
        }
        let text = fs::read_to_string(&path).map_err(|source| AltError::Io {
            path: path.clone(),
            source,
        })?;
        Self::from_json(path, &text)
    }

    pub fn from_json(path: impl Into<PathBuf>, text: &str) -> Result<Self, AltError> {
        let path = path.into();
        if text.len() > MAX_ALT_FILE_BYTES {
            return Err(AltError::Parse {
                path,
                message: format!("text is larger than {MAX_ALT_FILE_BYTES} bytes"),
            });
        }
        let text = text.strip_prefix('\u{feff}').unwrap_or(text).trim();
        if text.is_empty() {
            return Ok(Self { path, accounts: Vec::new(), warnings: Vec::new() });
        }
        let root: Value = serde_json::from_str(text).map_err(|error| AltError::Parse {
            path: path.clone(),
            message: error.to_string(),
        })?;
        if json_depth(&root) > MAX_JSON_DEPTH {
            return Err(AltError::Parse {
                path,
                message: format!("JSON nested deeper than {MAX_JSON_DEPTH} levels"),
            });
        }
        let Value::Array(items) = root else {
            return Err(AltError::Parse {
                path,
                message: "top-level JSON value is not an array".to_string(),
            });
        };

        let mut accounts: Vec<AltAccount> = Vec::new();
        let mut warnings = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut suppressed = 0usize;
        for (index, item) in items.into_iter().enumerate() {
            if index >= MAX_ALT_ACCOUNTS {
                suppressed += 1;
                continue;
            }
            let parsed: Result<AltAccount, String> = serde_json::from_value(item)
                .map_err(|error| format!("entry {index}: {error}"));
            match parsed.and_then(|account| {
                account
                    .validate()
                    .map_err(|error| error.to_string())
                    .map(|_| account)
            }) {
                Ok(account) => {
                    if seen.insert(account.normalized_uuid()) {
                        accounts.push(account);
                    } else {
                        push_warning(
                            &mut warnings,
                            &mut suppressed,
                            format!(
                                "entry {index}: duplicate UUID for {}; keeping the first",
                                account.username
                            ),
                        );
                    }
                }
                Err(reason) => push_warning(
                    &mut warnings,
                    &mut suppressed,
                    format!("skipped {reason}"),
                ),
            }
        }
        if suppressed > 0 {
            warnings.push(format!("{suppressed} more entr(y/ies) suppressed"));
        }
        accounts.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        Ok(Self { path, accounts, warnings })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn accounts(&self) -> &[AltAccount] {
        &self.accounts
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Inserts or updates (same normalised UUID) and keeps the list sorted.
    pub fn add(&mut self, account: AltAccount) -> Result<(), AltError> {
        account.validate()?;
        if let Some(existing) = self
            .accounts
            .iter_mut()
            .find(|existing| existing.normalized_uuid() == account.normalized_uuid())
        {
            let last_used = existing.last_used.max(account.last_used);
            *existing = account;
            existing.last_used = last_used;
        } else {
            if self.accounts.len() >= MAX_ALT_ACCOUNTS {
                return Err(AltError::TooMany { max: MAX_ALT_ACCOUNTS });
            }
            self.accounts.push(account);
        }
        self.accounts.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        Ok(())
    }

    /// Removes by username (case-insensitive), UUID prefix or exact UUID.
    pub fn remove(&mut self, query: &str) -> Result<AltAccount, AltError> {
        let query = query.trim();
        if query.is_empty() {
            return Err(AltError::NotFound("(empty)".to_string()));
        }
        let normalized = query
            .chars()
            .filter(|c| *c != '-')
            .flat_map(char::to_lowercase)
            .collect::<String>();
        let index = self
            .accounts
            .iter()
            .position(|account| {
                account.username.eq_ignore_ascii_case(query)
                    || account.normalized_uuid() == normalized
                    || (!normalized.is_empty() && account.normalized_uuid().starts_with(&normalized))
            })
            .ok_or_else(|| AltError::NotFound(query.to_string()))?;
        Ok(self.accounts.remove(index))
    }

    /// Bumps recency (the list is re-sorted on save).
    pub fn touch(&mut self, query: &str, last_used: i64) -> Result<(), AltError> {
        let normalized = query
            .chars()
            .filter(|c| *c != '-')
            .flat_map(char::to_lowercase)
            .collect::<String>();
        let account = self
            .accounts
            .iter_mut()
            .find(|account| {
                account.username.eq_ignore_ascii_case(query.trim())
                    || account.normalized_uuid() == normalized
            })
            .ok_or_else(|| AltError::NotFound(query.to_string()))?;
        account.last_used = last_used;
        self.accounts.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        Ok(())
    }

    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(&self.accounts).unwrap_or_else(|_| "[]".to_string());
        text.push('\n');
        text
    }

    /// Writes atomically: temp file beside the target, then rename.
    pub fn save(&self) -> Result<(), AltError> {
        let path = &self.path;
        let io_err = |source: io::Error| AltError::Io { path: path.clone(), source };
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(io_err)?;
        let temp = path.with_extension("ojbs.tmp");
        let result = (|| -> io::Result<()> {
            let mut file = fs::File::create(&temp)?;
            file.write_all(self.to_json().as_bytes())?;
            file.sync_all()
        })();
        if let Err(source) = result {
            let _ = fs::remove_file(&temp);
            return Err(io_err(source));
        }
        if let Err(source) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(io_err(source));
        }
        Ok(())
    }
}

fn push_warning(warnings: &mut Vec<String>, suppressed: &mut usize, message: String) {
    if warnings.len() < MAX_WARNINGS {
        warnings.push(message);
    } else {
        *suppressed += 1;
    }
}

// ---------------------------------------------------------------------------
// MD5 (only for the vanilla offline UUID)
// ---------------------------------------------------------------------------

const MD5_SHIFTS: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_CONSTANTS: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

/// MD5, used only for the offline UUID (not for anything security-bearing).
fn md5(input: &[u8]) -> [u8; 16] {
    let mut message = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in message.chunks_exact(64) {
        let mut words = [0u32; 16];
        for (index, word) in words.iter_mut().enumerate() {
            *word = u32::from_le_bytes([
                chunk[index * 4],
                chunk[index * 4 + 1],
                chunk[index * 4 + 2],
                chunk[index * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(MD5_CONSTANTS[i])
                    .wrapping_add(words[g])
                    .rotate_left(MD5_SHIFTS[i]),
            );
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn md5_matches_known_vectors() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&md5(b"The quick brown fox jumps over the lazy dog")),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[test]
    fn offline_uuid_is_the_vanilla_name_uuid() {
        // UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(UTF_8))
        for name in ["Steve", "Notch", "a_b1"] {
            let uuid = offline_uuid(name);
            assert_eq!(uuid.len(), 32);
            assert!(uuid.chars().all(|c| c.is_ascii_hexdigit()));
            // Version 3 and IETF variant, exactly as UUID.nameUUIDFromBytes sets them.
            let bytes: Vec<u8> = (0..16)
                .map(|i| u8::from_str_radix(&uuid[i * 2..i * 2 + 2], 16).unwrap())
                .collect();
            assert_eq!(bytes[6] >> 4, 3, "{name}");
            assert_eq!(bytes[8] & 0xc0, 0x80, "{name}");
        }
        // Deterministic and name-dependent.
        assert_eq!(offline_uuid("Steve"), offline_uuid("Steve"));
        assert_ne!(offline_uuid("Steve"), offline_uuid("Alex"));
    }

    #[test]
    fn username_rule_matches_the_product() {
        assert!(valid_username("abc"));
        assert!(valid_username("Steve_123456789"));
        assert!(!valid_username("ab"));
        assert!(!valid_username("a".repeat(17).as_str()));
        assert!(!valid_username("ste ve"));
        assert!(!valid_username("steve!"));
        assert!(!valid_username("é"));
    }

    #[test]
    fn store_round_trips_through_json() {
        let store = AltStore::from_json(
            "altmanager.json",
            r#"[
                {"username":"Steve","uuid":"0123456789abcdef0123456789abcdef","accessToken":"tok","refreshToken":"ref","cracked":false,"lastUsed":10},
                {"username":"Alex","uuid":"fedcba9876543210fedcba9876543210","accessToken":"0","refreshToken":"","cracked":true,"lastUsed":20}
            ]"#,
        )
        .unwrap();
        assert_eq!(store.accounts().len(), 2);
        // Sorted by lastUsed descending.
        assert_eq!(store.accounts()[0].username, "Alex");
        assert_eq!(store.accounts()[1].username, "Steve");
        assert!(store.warnings().is_empty());

        let text = store.to_json();
        let again = AltStore::from_json("altmanager.json", &text).unwrap();
        assert_eq!(again.accounts(), store.accounts());
    }

    #[test]
    fn malformed_and_duplicate_entries_are_skipped() {
        let store = AltStore::from_json(
            "altmanager.json",
            r#"[
                {"username":"Steve","uuid":"0123456789abcdef0123456789abcdef","accessToken":"tok","lastUsed":3},
                {"username":"Steve","uuid":"0123456789abcdef0123456789abcdef","lastUsed":2},
                {"username":"bad name","uuid":"0123456789abcdef0123456789abcdef","lastUsed":1},
                {"username":"Alex","uuid":"not-a-uuid","lastUsed":1},
                {"username":"Alex","uuid":"fedcba9876543210fedcba9876543210","accessToken":"a b"},
                {"username":"Valid","uuid":"fedcba9876543210fedcba9876543210","accessToken":"tok","lastUsed":5},
                42
            ]"#,
        )
        .unwrap();
        assert_eq!(store.accounts().len(), 2);
        assert_eq!(store.accounts()[0].username, "Valid");
        assert_eq!(store.accounts()[1].username, "Steve");
        assert!(store.warnings().len() >= 4, "{:?}", store.warnings());
    }

    #[test]
    fn hostile_files_fail_closed() {
        for bad in [
            "",
            "not json",
            "{}",
            r#""a string""#,
            r#"[{"username":"Steve","uuid":"0123"}]"#,
        ] {
            let result = AltStore::from_json("altmanager.json", bad);
            match result {
                Ok(store) => assert!(store.accounts().is_empty(), "{bad:?}"),
                Err(_) => {}
            }
        }
        // Deeply nested JSON is rejected before anything is interpreted.
        let deep = format!("{}{}", "[".repeat(MAX_JSON_DEPTH + 2), "]".repeat(MAX_JSON_DEPTH + 2));
        assert!(AltStore::from_json("altmanager.json", &deep).is_err());
        // Oversized text is rejected.
        let huge = format!("[{}]", " ".repeat(MAX_ALT_FILE_BYTES));
        assert!(AltStore::from_json("altmanager.json", &huge).is_err());
        // Non-array roots are rejected.
        assert!(AltStore::from_json("altmanager.json", "{}").is_err());
    }

    #[test]
    fn add_remove_and_touch() {
        let mut store = AltStore::from_json("altmanager.json", "[]").unwrap();
        store.add(AltAccount::offline("Steve", 1).unwrap()).unwrap();
        store.add(AltAccount::offline("Alex", 5).unwrap()).unwrap();
        assert_eq!(store.accounts()[0].username, "Alex");
        store.touch("Steve", 9).unwrap();
        assert_eq!(store.accounts()[0].username, "Steve");
        let removed = store.remove("Alex").unwrap();
        assert_eq!(removed.username, "Alex");
        assert_eq!(store.accounts().len(), 1);
        assert!(matches!(store.remove("Alex"), Err(AltError::NotFound(_))));
        // Same UUID updates instead of duplicating.
        let mut updated = AltAccount::offline("Steve", 2).unwrap();
        updated.access_token = "new".to_string();
        updated.cracked = false;
        store.add(updated).unwrap();
        assert_eq!(store.accounts().len(), 1);
        assert_eq!(store.accounts()[0].access_token, "new");
        assert_eq!(store.accounts()[0].last_used, 9);
    }

    #[test]
    fn debug_never_prints_tokens() {
        let account = AltAccount {
            username: "Steve".to_string(),
            uuid: "0123456789abcdef0123456789abcdef".to_string(),
            access_token: "super-secret-access".to_string(),
            refresh_token: "super-secret-refresh".to_string(),
            cracked: false,
            last_used: 0,
        };
        let debug = format!("{account:?}");
        assert!(!debug.contains("super-secret"), "{debug}");
        assert!(debug.contains("redacted"), "{debug}");
    }

    #[test]
    fn json_field_names_match_the_product() {
        let account = AltAccount::offline("Steve", 42).unwrap();
        let value = serde_json::to_value(&account).unwrap();
        assert_eq!(value, json!({
            "username": "Steve",
            "uuid": offline_uuid("Steve"),
            "accessToken": "0",
            "refreshToken": "",
            "cracked": true,
            "lastUsed": 42,
        }));
    }
}
