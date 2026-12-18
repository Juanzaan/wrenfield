//! Minecraft profile textures: skin/cape metadata and texture caching.
//!
//! `GET https://api.minecraftservices.com/minecraft/profile` returns, for the
//! authenticated account, `skins` and `capes` arrays next to the profile id and
//! name. Each entry carries an id, a state, a texture URL and a variant/alias.
//!
//! Parsing is tolerant and bounded: unknown or missing fields fall back to
//! defaults, entries that are not objects are skipped, at most 8 skins and 8
//! capes are accepted, URLs are capped at 512 bytes and must be `https://`.
//!
//! Textures themselves are cached on disk under their SHA-256, so the same
//! skin downloaded from two URLs (or for two accounts) is stored once. The
//! cache key is the content, never the URL, and a caller-supplied expected hash
//! turns a cached file into an early return without touching the network.

use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::limits::{json_depth, MAX_JSON_DEPTH};
use crate::redact::redact;

/// Most skin entries accepted from one profile response.
pub const MAX_SKINS: usize = 8;
/// Most cape entries accepted from one profile response.
pub const MAX_CAPES: usize = 8;
/// Longest texture URL accepted (bytes).
pub const MAX_TEXTURE_URL_BYTES: usize = 512;
/// Largest texture body accepted (2 MiB).
pub const MAX_TEXTURE_BYTES: usize = 2 * 1024 * 1024;
/// Largest profile JSON accepted (64 KiB).
pub const MAX_PROFILE_JSON_BYTES: usize = 64 * 1024;

/// The two skin layouts Minecraft ships: modern 64x64 and legacy 64x32.
pub const SKIN_DIMENSIONS: [(u32, u32); 2] = [(64, 64), (64, 32)];

// ---------------------------------------------------------------------------
// Metadata types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkinState {
    Active,
    #[default]
    Inactive,
}

impl SkinState {
    /// Tolerant read: case-insensitive `active`; anything else is inactive.
    pub fn from_label(label: &str) -> Self {
        if label.trim().eq_ignore_ascii_case("active") {
            SkinState::Active
        } else {
            SkinState::Inactive
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SkinState::Active => "ACTIVE",
            SkinState::Inactive => "INACTIVE",
        }
    }
}

impl Serialize for SkinState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

impl<'de> Deserialize<'de> for SkinState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Option::<String>::deserialize(deserializer)?.unwrap_or_default();
        Ok(SkinState::from_label(&raw))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkinVariant {
    #[default]
    Classic,
    Slim,
}

impl SkinVariant {
    /// Tolerant read: case-insensitive `slim`; anything else is classic.
    pub fn from_label(label: &str) -> Self {
        if label.trim().eq_ignore_ascii_case("slim") {
            SkinVariant::Slim
        } else {
            SkinVariant::Classic
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SkinVariant::Classic => "CLASSIC",
            SkinVariant::Slim => "SLIM",
        }
    }
}

impl Serialize for SkinVariant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

impl<'de> Deserialize<'de> for SkinVariant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Option::<String>::deserialize(deserializer)?.unwrap_or_default();
        Ok(SkinVariant::from_label(&raw))
    }
}

/// One `skins[]` entry. Every field is optional on the wire.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skin {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub state: SkinState,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub variant: SkinVariant,
}

/// One `capes[]` entry. Every field is optional on the wire.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cape {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub state: SkinState,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub alias: String,
}

/// The `skins`/`capes` pair from a profile response (other keys are ignored).
///
/// Deserialisation is entry-tolerant: a `skins` element that is not an object
/// with readable fields is skipped instead of failing the whole profile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProfileTextures {
    pub skins: Vec<Skin>,
    pub capes: Vec<Cape>,
}

#[derive(Deserialize, Default)]
struct RawProfileTextures {
    #[serde(default)]
    skins: Vec<Value>,
    #[serde(default)]
    capes: Vec<Value>,
}

impl<'de> Deserialize<'de> for ProfileTextures {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawProfileTextures::deserialize(deserializer)?;
        Ok(ProfileTextures {
            skins: raw
                .skins
                .into_iter()
                .filter_map(|value| serde_json::from_value(value).ok())
                .collect(),
            capes: raw
                .capes
                .into_iter()
                .filter_map(|value| serde_json::from_value(value).ok())
                .collect(),
        })
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Typed failures from texture parsing and caching.
///
/// Free-form details (transport text, JSON messages, URLs) are redacted on the
/// way in and on the way out, so a token that leaked into an error string can
/// never reach a log through `Display` or `Debug`.
pub enum SkinsError {
    JsonTooLarge { limit: usize },
    InvalidJson { detail: String },
    TooManyTextures { kind: &'static str, max: usize },
    InvalidUrl { field: &'static str, reason: &'static str },
    Transport { detail: String },
    TextureTooLarge { limit: usize },
    EmptyTexture,
    UnsupportedTexture,
    HashMismatch { expected: String, actual: String },
    InvalidHash { reason: &'static str },
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for SkinsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkinsError::JsonTooLarge { limit } => {
                write!(f, "profile JSON is larger than {limit} bytes")
            }
            SkinsError::InvalidJson { detail } => {
                write!(f, "profile JSON is not usable: {}", redact(detail))
            }
            SkinsError::TooManyTextures { kind, max } => {
                write!(f, "profile has more than {max} {kind}")
            }
            SkinsError::InvalidUrl { field, reason } => {
                write!(f, "{field} URL is not usable: {reason}")
            }
            SkinsError::Transport { detail } => {
                write!(f, "texture download failed: {}", redact(detail))
            }
            SkinsError::TextureTooLarge { limit } => {
                write!(f, "texture is larger than {limit} bytes")
            }
            SkinsError::EmptyTexture => write!(f, "texture body is empty"),
            SkinsError::UnsupportedTexture => {
                write!(f, "texture is neither PNG nor WebP")
            }
            SkinsError::HashMismatch { expected, actual } => {
                write!(f, "texture hash mismatch: expected {expected}, got {actual}")
            }
            SkinsError::InvalidHash { reason } => {
                write!(f, "expected texture hash is not usable: {reason}")
            }
            SkinsError::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl fmt::Debug for SkinsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkinsError::JsonTooLarge { limit } => {
                f.debug_struct("JsonTooLarge").field("limit", limit).finish()
            }
            SkinsError::InvalidJson { detail } => f
                .debug_struct("InvalidJson")
                .field("detail", &redact(detail))
                .finish(),
            SkinsError::TooManyTextures { kind, max } => f
                .debug_struct("TooManyTextures")
                .field("kind", kind)
                .field("max", max)
                .finish(),
            SkinsError::InvalidUrl { field, reason } => f
                .debug_struct("InvalidUrl")
                .field("field", field)
                .field("reason", reason)
                .finish(),
            SkinsError::Transport { detail } => f
                .debug_struct("Transport")
                .field("detail", &redact(detail))
                .finish(),
            SkinsError::TextureTooLarge { limit } => f
                .debug_struct("TextureTooLarge")
                .field("limit", limit)
                .finish(),
            SkinsError::EmptyTexture => f.write_str("EmptyTexture"),
            SkinsError::UnsupportedTexture => f.write_str("UnsupportedTexture"),
            SkinsError::HashMismatch { expected, actual } => f
                .debug_struct("HashMismatch")
                .field("expected", expected)
                .field("actual", actual)
                .finish(),
            SkinsError::InvalidHash { reason } => {
                f.debug_struct("InvalidHash").field("reason", reason).finish()
            }
            SkinsError::Io { path, source } => f
                .debug_struct("Io")
                .field("path", path)
                .field("source", source)
                .finish(),
        }
    }
}

impl std::error::Error for SkinsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SkinsError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Profile parsing
// ---------------------------------------------------------------------------

/// Parses the `skins`/`capes` part of a Minecraft profile response.
///
/// Bounded before parsing ([`MAX_PROFILE_JSON_BYTES`]) and after (at most
/// [`MAX_SKINS`] skins, [`MAX_CAPES`] capes, every URL at most
/// [`MAX_TEXTURE_URL_BYTES`] and `https://`-only). Missing or unknown fields
/// fall back to defaults; unknown top-level keys are ignored.
pub fn parse_profile_textures(json: &str) -> Result<ProfileTextures, SkinsError> {
    if json.len() > MAX_PROFILE_JSON_BYTES {
        return Err(SkinsError::JsonTooLarge { limit: MAX_PROFILE_JSON_BYTES });
    }
    let json = json.trim_start_matches('\u{feff}').trim();
    let value: Value = serde_json::from_str(json).map_err(|error| SkinsError::InvalidJson {
        detail: error.to_string(),
    })?;
    if json_depth(&value) > MAX_JSON_DEPTH {
        return Err(SkinsError::InvalidJson {
            detail: format!("JSON nested deeper than {MAX_JSON_DEPTH} levels"),
        });
    }
    if !value.is_object() {
        return Err(SkinsError::InvalidJson {
            detail: "top-level JSON value is not an object".to_string(),
        });
    }
    let textures: ProfileTextures =
        serde_json::from_value(value).map_err(|error| SkinsError::InvalidJson {
            detail: error.to_string(),
        })?;

    if textures.skins.len() > MAX_SKINS {
        return Err(SkinsError::TooManyTextures { kind: "skins", max: MAX_SKINS });
    }
    if textures.capes.len() > MAX_CAPES {
        return Err(SkinsError::TooManyTextures { kind: "capes", max: MAX_CAPES });
    }
    for skin in &textures.skins {
        validate_texture_url(&skin.url, "skin")?;
    }
    for cape in &textures.capes {
        validate_texture_url(&cape.url, "cape")?;
    }
    Ok(textures)
}

/// HTTPS, bounded, no whitespace, with a non-empty host.
fn validate_texture_url(url: &str, field: &'static str) -> Result<(), SkinsError> {
    let url = url.trim();
    if url.is_empty() {
        return Err(SkinsError::InvalidUrl { field, reason: "empty" });
    }
    if url.len() > MAX_TEXTURE_URL_BYTES {
        return Err(SkinsError::InvalidUrl {
            field,
            reason: "longer than the URL limit",
        });
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(SkinsError::InvalidUrl {
            field,
            reason: "contains whitespace or control characters",
        });
    }
    let rest = match url.get(..8) {
        Some(scheme) if scheme.eq_ignore_ascii_case("https://") => &url[8..],
        _ => {
            return Err(SkinsError::InvalidUrl {
                field,
                reason: "only https:// URLs are accepted",
            })
        }
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.starts_with(':') {
        return Err(SkinsError::InvalidUrl { field, reason: "missing host" });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Texture bytes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureKind {
    Png,
    Webp,
}

impl TextureKind {
    pub fn extension(self) -> &'static str {
        match self {
            TextureKind::Png => "png",
            TextureKind::Webp => "webp",
        }
    }
}

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Width/height from a PNG's IHDR chunk, when the header is well formed.
///
/// Minecraft skins are one of [`SKIN_DIMENSIONS`]; this reads whatever the
/// header says (within sanity bounds) so the caller can decide.
pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || bytes[..8] != PNG_SIGNATURE {
        return None;
    }
    if &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    // Zero is a broken header; the upper bound keeps a corrupt header from
    // driving absurd allocations in a caller.
    if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
        return None;
    }
    Some((width, height))
}

/// True when the dimensions are a standard Minecraft skin layout.
pub fn is_skin_size(dimensions: (u32, u32)) -> bool {
    SKIN_DIMENSIONS.contains(&dimensions)
}

fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

/// Classifies texture bytes by magic: a PNG with a readable IHDR, or WebP.
pub fn texture_kind(bytes: &[u8]) -> Option<TextureKind> {
    if png_dimensions(bytes).is_some() {
        Some(TextureKind::Png)
    } else if is_webp(bytes) {
        Some(TextureKind::Webp)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Texture cache
// ---------------------------------------------------------------------------

/// Downloads a texture through [`ureq`] (the crate's HTTP transport) and caches
/// it under `<cache_dir>/<sha256>.<ext>`.
pub fn download_texture(
    url: &str,
    cache_dir: &Path,
    sha_expected: Option<&str>,
) -> Result<PathBuf, SkinsError> {
    download_texture_with(http_get, url, cache_dir, sha_expected)
}

/// [`download_texture`] over an injected transport (`Fn(&str) -> Result<Vec<u8>, String>`),
/// so tests never touch the network.
///
/// A cache hit (a file named after `sha_expected`, when given) returns without
/// calling the transport. The body is capped at [`MAX_TEXTURE_BYTES`], must be
/// PNG or WebP, and is stored under its own SHA-256 so identical bytes from
/// different URLs share one file.
pub fn download_texture_with(
    transport: impl Fn(&str) -> Result<Vec<u8>, String>,
    url: &str,
    cache_dir: &Path,
    sha_expected: Option<&str>,
) -> Result<PathBuf, SkinsError> {
    validate_texture_url(url, "texture")?;
    let expected = match sha_expected {
        Some(raw) => Some(normalize_hash(raw)?),
        None => None,
    };

    if let Some(hash) = &expected {
        if let Some(path) = cached_by_hash(cache_dir, hash) {
            return Ok(path);
        }
    }

    let bytes = transport(url).map_err(|detail| SkinsError::Transport { detail })?;
    if bytes.len() > MAX_TEXTURE_BYTES {
        return Err(SkinsError::TextureTooLarge { limit: MAX_TEXTURE_BYTES });
    }
    if bytes.is_empty() {
        return Err(SkinsError::EmptyTexture);
    }
    let kind = texture_kind(&bytes).ok_or(SkinsError::UnsupportedTexture)?;
    let hash = sha256_hex(&bytes);
    if let Some(expected) = &expected {
        if expected != &hash {
            return Err(SkinsError::HashMismatch { expected: expected.clone(), actual: hash });
        }
    }

    if let Some(path) = cached_by_hash(cache_dir, &hash) {
        return Ok(path);
    }

    let path = cache_dir.join(format!("{hash}.{}", texture_extension(url, kind)));
    fs::create_dir_all(cache_dir).map_err(|source| SkinsError::Io {
        path: cache_dir.to_path_buf(),
        source,
    })?;
    let temp = cache_dir.join(format!(".{hash}.tmp"));
    fs::write(&temp, &bytes).map_err(|source| SkinsError::Io { path: temp.clone(), source })?;
    if let Err(source) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        // Another writer won the race; the content-addressed file is the same.
        if path.exists() {
            return Ok(path);
        }
        return Err(SkinsError::Io { path, source });
    }
    Ok(path)
}

fn normalize_hash(raw: &str) -> Result<String, SkinsError> {
    let hash = raw.trim().to_ascii_lowercase();
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(SkinsError::InvalidHash {
            reason: "must be 64 hexadecimal characters",
        });
    }
    Ok(hash)
}

/// Finds a cached file whose stem is `hash`, whatever extension it was stored
/// with. Bounded so a hostile directory cannot stall the lookup.
fn cached_by_hash(cache_dir: &Path, hash: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(cache_dir).ok()?;
    for (index, entry) in entries.flatten().enumerate() {
        if index >= 4096 {
            return None;
        }
        let path = entry.path();
        if path.is_file() && path.file_stem().and_then(|stem| stem.to_str()) == Some(hash) {
            return Some(path);
        }
    }
    None
}

fn texture_extension(url: &str, kind: TextureKind) -> &'static str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "png",
        "webp" => "webp",
        "jpg" | "jpeg" => "jpg",
        "gif" => "gif",
        _ => kind.extension(),
    }
}

/// Production transport: `ureq` with the crate's timeouts and a bounded read.
fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(25))
        .timeout_write(Duration::from_secs(25))
        .build();
    let result = agent
        .get(url)
        .set("Accept", "image/png,image/webp,image/*;q=0.8")
        .call();
    let response = match result {
        Ok(response) => response,
        Err(ureq::Error::Status(status, _)) => return Err(format!("HTTP {status}")),
        Err(ureq::Error::Transport(error)) => return Err(error.to_string()),
    };
    // One byte past the cap so the caller can tell "at the limit" from "over it".
    let mut body = Vec::new();
    response
        .into_reader()
        .take((MAX_TEXTURE_BYTES + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|error| error.to_string())?;
    Ok(body)
}

// ---------------------------------------------------------------------------
// SHA-256 (no external crate; the workspace is offline)
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Lowercase hex SHA-256 of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    // Padding: 0x80, zeros, then the bit length as a 64-bit big-endian integer.
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-skins-{tag}-{}-{id}",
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

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = PNG_SIGNATURE.to_vec();
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes.extend_from_slice(&[0, 0, 0, 0]); // CRC is not checked
        bytes.extend_from_slice(&[0, 0, 0, 0]); // one IDAT chunk length placeholder
        bytes
    }

    fn webp_bytes() -> Vec<u8> {
        let mut bytes = b"RIFF".to_vec();
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(b"WEBP");
        bytes.extend_from_slice(b"VP8 ");
        bytes
    }

    const SKIN_URL: &str = "https://textures.minecraft.net/texture/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const CAPE_URL: &str = "https://textures.minecraft.net/texture/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn profile_json(skins: &[&str], capes: &[&str]) -> String {
        let skins: Vec<Value> = skins
            .iter()
            .map(|url| serde_json::json!({ "id": "s", "state": "ACTIVE", "url": url, "variant": "SLIM" }))
            .collect();
        let capes: Vec<Value> = capes
            .iter()
            .map(|url| serde_json::json!({ "id": "c", "state": "ACTIVE", "url": url, "alias": "Migrator" }))
            .collect();
        serde_json::json!({ "id": "0123456789abcdef0123456789abcdef", "name": "Steve", "skins": skins, "capes": capes })
            .to_string()
    }

    // -- profile parsing ---------------------------------------------------

    #[test]
    fn parses_a_normal_profile() {
        let json = profile_json(&[SKIN_URL, CAPE_URL], &[CAPE_URL]);
        let textures = parse_profile_textures(&json).unwrap();
        assert_eq!(textures.skins.len(), 2);
        assert_eq!(textures.capes.len(), 1);
        let skin = &textures.skins[0];
        assert_eq!(skin.id, "s");
        assert_eq!(skin.state, SkinState::Active);
        assert_eq!(skin.variant, SkinVariant::Slim);
        assert_eq!(skin.url, SKIN_URL);
        let cape = &textures.capes[0];
        assert_eq!(cape.alias, "Migrator");
        assert_eq!(cape.state, SkinState::Active);
    }

    #[test]
    fn partial_and_unknown_fields_fall_back_to_defaults() {
        let json = r#"{
            "skins": [
                { "url": "https://textures.minecraft.net/texture/aaaa" },
                { "url": "https://textures.minecraft.net/texture/bbbb", "state": "weird", "variant": "SLIM" },
                null,
                42
            ],
            "other": { "ignored": true }
        }"#;
        let textures = parse_profile_textures(json).unwrap();
        assert_eq!(textures.skins.len(), 2);
        assert!(textures.capes.is_empty());
        assert_eq!(textures.skins[0].state, SkinState::Inactive);
        assert_eq!(textures.skins[0].variant, SkinVariant::Classic);
        assert_eq!(textures.skins[0].id, "");
        assert_eq!(textures.skins[1].state, SkinState::Inactive);
        assert_eq!(textures.skins[1].variant, SkinVariant::Slim);
    }

    #[test]
    fn serde_round_trips_the_canonical_labels() {
        let textures = parse_profile_textures(&profile_json(&[SKIN_URL], &[CAPE_URL])).unwrap();
        let text = serde_json::to_string(&textures).unwrap();
        assert!(text.contains("\"ACTIVE\""));
        assert!(text.contains("\"SLIM\""));
        let back: ProfileTextures = serde_json::from_str(&text).unwrap();
        assert_eq!(back, textures);
    }

    #[test]
    fn oversized_inputs_are_rejected() {
        let nine: Vec<&str> = vec![SKIN_URL; MAX_SKINS + 1];
        assert!(matches!(
            parse_profile_textures(&profile_json(&nine, &[])),
            Err(SkinsError::TooManyTextures { kind: "skins", max: MAX_SKINS })
        ));
        let nine_capes: Vec<&str> = vec![CAPE_URL; MAX_CAPES + 1];
        assert!(matches!(
            parse_profile_textures(&profile_json(&[], &nine_capes)),
            Err(SkinsError::TooManyTextures { kind: "capes", max: MAX_CAPES })
        ));

        let long_url = format!("https://textures.minecraft.net/{}", "a".repeat(MAX_TEXTURE_URL_BYTES));
        assert!(matches!(
            parse_profile_textures(&profile_json(&[&long_url], &[])),
            Err(SkinsError::InvalidUrl { field: "skin", reason: _ })
        ));

        let huge = format!(r#"{{"skins":[],"capes":[],"pad":"{}"}}"#, "x".repeat(MAX_PROFILE_JSON_BYTES));
        assert!(matches!(
            parse_profile_textures(&huge),
            Err(SkinsError::JsonTooLarge { .. })
        ));

        let too_many_entries = format!(r#"{{"skins":[{}]}}"#, vec!["{}"; 50_000].join(","));
        assert!(matches!(
            parse_profile_textures(&too_many_entries),
            Err(SkinsError::JsonTooLarge { .. })
        ));
    }

    #[test]
    fn only_https_texture_urls_are_accepted() {
        for bad in [
            "http://textures.minecraft.net/texture/aaaa",
            "ftp://textures.minecraft.net/texture/aaaa",
            "javascript:alert(1)",
            "textures.minecraft.net/texture/aaaa",
            "",
            "   ",
            "https://",
            "https:///texture",
            "https://textures.minecraft.net/a b.png",
        ] {
            let result = parse_profile_textures(&profile_json(&[bad], &[]));
            assert!(
                matches!(result, Err(SkinsError::InvalidUrl { field: "skin", .. })),
                "{bad:?} -> {result:?}"
            );
        }
        let result = parse_profile_textures(&profile_json(&[], &["http://x/cape.png"]));
        assert!(matches!(result, Err(SkinsError::InvalidUrl { field: "cape", .. })));
    }

    #[test]
    fn invalid_json_is_typed() {
        assert!(matches!(parse_profile_textures("[]"), Err(SkinsError::InvalidJson { .. })));
        assert!(matches!(parse_profile_textures("{"), Err(SkinsError::InvalidJson { .. })));
        assert!(matches!(
            parse_profile_textures(r#"{"skins":5}"#),
            Err(SkinsError::InvalidJson { .. })
        ));
    }

    // -- texture bytes -----------------------------------------------------

    #[test]
    fn magic_bytes_classify_png_and_webp() {
        assert_eq!(texture_kind(&png_bytes(64, 64)), Some(TextureKind::Png));
        assert_eq!(texture_kind(&png_bytes(64, 32)), Some(TextureKind::Png));
        assert_eq!(texture_kind(&webp_bytes()), Some(TextureKind::Webp));
        assert_eq!(texture_kind(b""), None);
        assert_eq!(texture_kind(b"GIF89a...."), None);
        assert_eq!(texture_kind(&[0x89, b'P', b'N', b'G']), None);
    }

    #[test]
    fn png_dimensions_read_64x64_and_64x32() {
        assert_eq!(png_dimensions(&png_bytes(64, 64)), Some((64, 64)));
        assert_eq!(png_dimensions(&png_bytes(64, 32)), Some((64, 32)));
        assert!(is_skin_size((64, 64)));
        assert!(is_skin_size((64, 32)));
        assert!(!is_skin_size((128, 128)));
        assert_eq!(SKIN_DIMENSIONS, [(64, 64), (64, 32)]);
    }

    #[test]
    fn malformed_png_headers_are_rejected() {
        let mut truncated = png_bytes(64, 64);
        truncated.truncate(20);
        assert_eq!(png_dimensions(&truncated), None);
        assert_eq!(texture_kind(&truncated), None);

        let mut bad_signature = png_bytes(64, 64);
        bad_signature[1] = b'X';
        assert_eq!(png_dimensions(&bad_signature), None);

        let mut bad_chunk = png_bytes(64, 64);
        bad_chunk[12..16].copy_from_slice(b"IDAT");
        assert_eq!(png_dimensions(&bad_chunk), None);

        let zero = png_bytes(0, 64);
        assert_eq!(png_dimensions(&zero), None);

        let huge = png_bytes(100_000, 64);
        assert_eq!(png_dimensions(&huge), None);
    }

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // The padding boundary: 55/56/64 bytes must hash without panicking.
        for len in [55usize, 56, 63, 64, 65, 119, 120] {
            let digest = sha256_hex(&vec![b'a'; len]);
            assert_eq!(digest.len(), 64);
            assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
        }
    }

    // -- cache -------------------------------------------------------------

    fn png_body() -> Vec<u8> {
        png_bytes(64, 64)
    }

    #[test]
    fn cache_miss_downloads_then_hit_skips_the_transport() {
        let dir = TempDir::new("cache");
        let calls = Cell::new(0);
        let transport = |_url: &str| {
            calls.set(calls.get() + 1);
            Ok(png_body())
        };
        let expected = sha256_hex(&png_body());

        let first =
            download_texture_with(transport, SKIN_URL, dir.path(), Some(&expected)).unwrap();
        assert_eq!(calls.get(), 1);
        assert!(first.exists());
        assert_eq!(first.file_name().unwrap().to_str().unwrap(), format!("{expected}.png"));

        let second =
            download_texture_with(transport, SKIN_URL, dir.path(), Some(&expected)).unwrap();
        assert_eq!(calls.get(), 1, "cache hit must not call the transport");
        assert_eq!(first, second);
    }

    #[test]
    fn content_addressing_shares_one_file_for_identical_bytes() {
        let dir = TempDir::new("content");
        let expected = sha256_hex(&png_body());
        let other_url = "https://textures.minecraft.net/texture/cccccccccccccccccccccccccccccccc";
        let a = download_texture_with(|_| Ok(png_body()), SKIN_URL, dir.path(), None).unwrap();
        let b = download_texture_with(|_| Ok(png_body()), other_url, dir.path(), Some(&expected))
            .unwrap();
        assert_eq!(a, b);
        assert_eq!(a.file_stem().unwrap().to_str().unwrap(), expected);
        let files: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert_eq!(files.len(), 1, "{files:?}");
    }

    #[test]
    fn extension_comes_from_the_url_then_from_the_content() {
        let dir = TempDir::new("ext");
        let with_ext = download_texture_with(
            |_| Ok(webp_bytes()),
            "https://textures.minecraft.net/texture/dddd.webp?sig=1",
            dir.path(),
            None,
        )
        .unwrap();
        assert!(with_ext.to_string_lossy().ends_with(".webp"), "{with_ext:?}");
        let without_ext = download_texture_with(
            |_| Ok(png_body()),
            "https://textures.minecraft.net/texture/eeee",
            dir.path(),
            None,
        )
        .unwrap();
        assert!(without_ext.to_string_lossy().ends_with(".png"), "{without_ext:?}");
    }

    #[test]
    fn download_rejects_bad_bodies_and_hashes() {
        let dir = TempDir::new("bad");
        assert!(matches!(
            download_texture_with(|_| Ok(Vec::new()), SKIN_URL, dir.path(), None),
            Err(SkinsError::EmptyTexture)
        ));
        assert!(matches!(
            download_texture_with(
                |_| Ok(vec![0u8; MAX_TEXTURE_BYTES + 1]),
                SKIN_URL,
                dir.path(),
                None
            ),
            Err(SkinsError::TextureTooLarge { limit: MAX_TEXTURE_BYTES })
        ));
        assert!(matches!(
            download_texture_with(|_| Ok(b"not an image".to_vec()), SKIN_URL, dir.path(), None),
            Err(SkinsError::UnsupportedTexture)
        ));
        let wrong = "0".repeat(64);
        assert!(matches!(
            download_texture_with(|_| Ok(png_body()), SKIN_URL, dir.path(), Some(&wrong)),
            Err(SkinsError::HashMismatch { .. })
        ));
        for bad in ["", "xyz", &"a".repeat(63), &"g".repeat(64)] {
            assert!(matches!(
                download_texture_with(|_| Ok(png_body()), SKIN_URL, dir.path(), Some(bad)),
                Err(SkinsError::InvalidHash { .. })
            ));
        }
    }

    #[test]
    fn download_validates_the_url_before_calling_the_transport() {
        let dir = TempDir::new("url");
        let calls = Cell::new(0);
        let transport = |_url: &str| {
            calls.set(calls.get() + 1);
            Ok(png_body())
        };
        for bad in ["http://textures.minecraft.net/a.png", "not a url", "https://"] {
            assert!(matches!(
                download_texture_with(transport, bad, dir.path(), None),
                Err(SkinsError::InvalidUrl { .. })
            ));
        }
        assert_eq!(calls.get(), 0);
    }

    // -- secret hygiene ----------------------------------------------------

    #[test]
    fn errors_never_leak_tokens() {
        let dir = TempDir::new("secret");
        let jwt = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.c2lnbmF0dXJl";
        let msa = "M.C000_EXAMPLE.0.U.MsaArtifacts.THIS-IS-A-FAKE-PLACEHOLDER-pTyGJMuH";
        let url = format!("https://textures.minecraft.net/texture/aaaa.png?access_token={jwt}");

        let errors = [
            download_texture_with(
                |_| Err(format!("connection reset while fetching {url} Bearer {msa}")),
                &url,
                dir.path(),
                None,
            )
            .unwrap_err(),
            download_texture_with(|_| Ok(b"junk".to_vec()), &url, dir.path(), None).unwrap_err(),
            parse_profile_textures(&format!(r#"{{"skins":[{{"url":"http://x/{jwt}"}}]}}"#))
                .unwrap_err(),
            parse_profile_textures(&format!(r#"{{"skins":5,"pad":"{jwt}"}}"#)).unwrap_err(),
        ];
        for error in &errors {
            for token in [jwt, msa, "MsaArtifacts"] {
                assert!(!format!("{error}").contains(token), "Display leaked {token}: {error}");
                assert!(!format!("{error:?}").contains(token), "Debug leaked {token}: {error:?}");
            }
        }
        // URLs are public and stay readable in the metadata Debug output.
        let textures = parse_profile_textures(&profile_json(&[SKIN_URL], &[])).unwrap();
        assert!(format!("{textures:?}").contains(SKIN_URL));
    }
}
