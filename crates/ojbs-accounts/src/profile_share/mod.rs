//! Lunar Client profile sharing: LCPS codes, the share hash, the five REST
//! routes, the `GAME_PROFILE_SHARE` authenticator request, and the guarded zip
//! build/import pipeline (`research/147` §1).
//!
//! The pieces map one-to-one onto the client:
//!
//! - [`code`] - `ShareCode`: `LCPS-` plus twelve ASCII letters, with the
//!   alphanumeric boundary rule used to pull a code out of arbitrary text.
//! - [`hash`] - the SHA-256 `shareHash` over the display name and the sorted
//!   file list, stored locally and never sent.
//! - [`filter`] - sensitive-setting removal on share and local-value merge on
//!   import (`general.json`, `mods.json`).
//! - [`archive`] - the path rules, the 200 x 1 MiB / 8 MiB caps, and the zip
//!   build/import with duplicate, symlink, zip-slip and CRC guards.
//! - [`files`] - walking a profile folder for sharing and writing an imported
//!   profile without traversing symlinks.
//! - [`token`] - the `GAME_PROFILE_SHARE` authenticator request shape and the
//!   injectable [`ShareTokenProvider`].
//! - [`client`] - [`ProfileShareClient`] over the crate's existing
//!   [`HttpTransport`](crate::lunar_api::HttpTransport) pattern, with the 401
//!   refresh-and-retry and the documented response caps.
//!
//! Nothing here opens a socket by itself: the transport is injected and the
//! tests drive [`MockHttpTransport`](crate::lunar_api::MockHttpTransport).

pub mod archive;
pub mod client;
pub mod code;
pub mod error;
pub mod files;
pub mod filter;
pub mod hash;
pub mod token;

use serde::{Deserialize, Serialize};

pub use archive::{
    build_share_zip, import_share_zip, is_valid_share_path, validate_share_files,
    validate_share_path, SharePathError, ALLOWED_SHARE_EXTENSIONS,
};
pub use client::{
    ProfileShareClient, ShareList, ShareSummary, ShareUploader, SharedFileInfo, SharedProfileView,
    PROFILE_SHARE_DELETE_PATH, PROFILE_SHARE_DOWNLOAD_PATH, PROFILE_SHARE_LIST_PATH,
    PROFILE_SHARE_UPLOAD_PATH, PROFILE_SHARE_VIEW_PATH,
};
pub use code::{
    ShareCode, SHARE_CODE_LEN, SHARE_CODE_LETTERS, SHARE_CODE_PLACEHOLDER, SHARE_CODE_PREFIX,
};
pub use error::ProfileShareError;
pub use files::{collect_profile_files, write_imported_profile, MAX_PROFILE_WALK_ENTRIES};
pub use filter::{
    escape_non_ascii, filter_for_export, filter_for_import, sensitive_keys_for,
    FilterError, GENERAL_SENSITIVE_KEYS, MODS_SENSITIVE_KEYS, MODS_STAFF_ADDITIVE_KEYS,
};
pub use hash::{share_hash, to_hex};
pub use token::{
    authorization_header, MockShareTokenProvider, ProfileShareTokenRequest, ShareTokenProvider,
    StaticShareToken, TokenSource, AUTHENTICATOR_GAME_PATH, GAME_PROFILE_SHARE,
};

/// Longest profile display name accepted (`kwvigldkrggrmj`).
pub const MAX_PROFILE_NAME_CHARS: usize = 20;
/// Most files in one share (`ttomipcxrioids`).
pub const MAX_SHARE_FILES: usize = 200;
/// Largest single file in a share, uncompressed (`lfathzvurmmgtv`).
pub const MAX_SHARE_FILE_BYTES: usize = 1_048_576;
/// Largest total of all files in a share (`inhyclvedopggx`).
pub const MAX_SHARE_TOTAL_BYTES: usize = 8_388_608;
/// Longest relative path (`qsriimdprwtkdi`).
pub const MAX_SHARE_PATH_BYTES: usize = 256;
/// Most `/`-separated path segments (`mnfvmewkswfpvp`).
pub const MAX_SHARE_PATH_SEGMENTS: usize = 8;
/// Download cap: 9 MiB, the 8 MiB upload cap plus zip overhead.
pub const MAX_DOWNLOAD_BYTES: usize = crate::limits::MAX_HTTP_BODY_BYTES;
/// Cap on an error body read from the API.
pub const MAX_ERROR_BODY_BYTES: usize = 65_536;

/// One file of a shared profile: relative `/`-separated path and text content.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ShareFile {
    pub path: String,
    pub content: String,
}

impl ShareFile {
    pub fn new(path: impl Into<String>, content: impl Into<String>) -> Self {
        Self { path: path.into(), content: content.into() }
    }
}
