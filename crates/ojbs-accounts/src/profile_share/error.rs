//! The error surface of the profile-share client, archive importer and filters.

use std::fmt;

use super::archive::SharePathError;
use super::filter::FilterError;

/// Every way profile sharing can fail locally or on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileShareError {
    /// The text is not an `LCPS-` code.
    InvalidCode,
    /// The authenticator JWT is empty, oversized or carries whitespace.
    InvalidToken(&'static str),
    /// The profile display name is empty, too long or has control characters.
    InvalidName(&'static str),
    /// A shared path breaks the client's path rules.
    InvalidPath { path: String, reason: SharePathError },
    /// Two files differ only by case (Windows would collapse them).
    DuplicatePath { path: String },
    /// More than 200 files in one share.
    TooManyFiles { count: usize, max: usize },
    /// One file above 1 MiB.
    FileTooLarge { path: String, size: usize, max: usize },
    /// All files together above 8 MiB.
    TotalTooLarge { size: usize, max: usize },
    /// Directory entries, encrypted members or unsupported methods.
    UnsupportedArchive(String),
    /// A corrupt or truncated zip.
    Zip(String),
    /// A member is not UTF-8 text.
    InvalidUtf8 { path: String },
    /// A selected file is not in the archive.
    MissingSelectedFile { path: String },
    /// No file was selected for import.
    NoFilesSelected,
    /// The download body is above the 9 MiB cap.
    ArchiveTooLarge { size: usize, max: usize },
    /// A non-200 reply without a usable error envelope.
    Http { status: u16, code: Option<String>, message: Option<String> },
    /// Both the cached and the refreshed token were rejected with 401.
    Unauthorized,
    /// A request body could not be encoded.
    Request(String),
    /// A JSON reply does not have the documented shape.
    MalformedResponse(String),
    /// A metadata reply is above the 1 MiB cap.
    ResponseTooLarge { limit: usize },
    /// The injected transport failed.
    Transport(String),
    /// Settings filtering failed.
    Filter(FilterError),
    /// A filesystem operation failed.
    Io(String),
    /// A destination component is a symlink; the import refuses to traverse it.
    SymlinkInDestination { path: String },
}

impl ProfileShareError {
    /// The server error code when one was parsed (`PROFILE_NOT_FOUND`, ...).
    pub fn error_code(&self) -> Option<&str> {
        match self {
            ProfileShareError::Http { code, .. } => code.as_deref(),
            _ => None,
        }
    }

    /// The HTTP status for a server-side failure.
    pub fn status(&self) -> Option<u16> {
        match self {
            ProfileShareError::Http { status, .. } => Some(*status),
            ProfileShareError::Unauthorized => Some(401),
            _ => None,
        }
    }

    /// True when the server says the share no longer exists. Deleting treats
    /// both as success: the local profile keeps its settings and only the
    /// share fields are cleared (`research/147` §1.6).
    pub fn is_share_gone(&self) -> bool {
        matches!(
            self.error_code(),
            Some("PROFILE_NOT_FOUND") | Some("PROFILE_DELETED")
        )
    }

    /// The client's language key for the documented error codes
    /// (`xfnreccgbuixsy.java:291-301`).
    pub fn lang_key(&self) -> Option<&'static str> {
        let ProfileShareError::Http { status, code, .. } = self else {
            if matches!(self, ProfileShareError::Unauthorized) {
                return Some("profileShareOffline");
            }
            return None;
        };
        let fallback = format!("HTTP_{status}");
        let code = code.as_deref().unwrap_or(&fallback);
        match code {
            "PROFILE_NOT_FOUND" => Some("profileImportNotFound"),
            "PROFILE_DELETED" => Some("profileImportRemoved"),
            "NAME_CONTAINS_PROFANITY" => Some("profileShareProfanity"),
            "PROFILE_SHARE_LIMIT_REACHED" => Some("profileShareLimitReached"),
            "PROFILE_EMPTY" => Some("profileShareEmpty"),
            "PROFILE_TOO_LARGE" => Some("profileShareTooLarge"),
            "PLAYER_NOT_FOUND" => Some("profileSharePlayerNotFound"),
            "HTTP_401" => Some("profileShareOffline"),
            "HTTP_404" => Some("profileShareUnavailable"),
            _ => None,
        }
    }
}

impl fmt::Display for ProfileShareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileShareError::InvalidCode => {
                write!(f, "share code must be LCPS- followed by 12 letters")
            }
            ProfileShareError::InvalidToken(reason) => {
                write!(f, "profile-share token is invalid: {reason}")
            }
            ProfileShareError::InvalidName(reason) => {
                write!(f, "profile name is invalid: {reason}")
            }
            ProfileShareError::InvalidPath { path, reason } => {
                write!(f, "profile path {path:?} is invalid: {reason}")
            }
            ProfileShareError::DuplicatePath { path } => {
                write!(f, "profile path {path:?} appears more than once (case-insensitive)")
            }
            ProfileShareError::TooManyFiles { count, max } => {
                write!(f, "profile has {count} files; at most {max} fit in one share")
            }
            ProfileShareError::FileTooLarge { path, size, max } => {
                write!(f, "profile file {path:?} is {size} bytes; at most {max} are allowed")
            }
            ProfileShareError::TotalTooLarge { size, max } => {
                write!(f, "profile is {size} bytes; at most {max} fit in one share")
            }
            ProfileShareError::UnsupportedArchive(detail) => {
                write!(f, "profile archive is not supported: {detail}")
            }
            ProfileShareError::Zip(detail) => write!(f, "profile archive is corrupt: {detail}"),
            ProfileShareError::InvalidUtf8 { path } => {
                write!(f, "profile file {path:?} is not UTF-8 text")
            }
            ProfileShareError::MissingSelectedFile { path } => {
                write!(f, "the archive is missing selected profile file {path:?}")
            }
            ProfileShareError::NoFilesSelected => {
                write!(f, "no profile files were selected for import")
            }
            ProfileShareError::ArchiveTooLarge { size, max } => {
                write!(f, "profile archive is {size} bytes; at most {max} are accepted")
            }
            ProfileShareError::Http { status, code, message } => {
                write!(f, "Lunar API returned HTTP {status}")?;
                if let Some(code) = code {
                    write!(f, " ({code})")?;
                }
                if let Some(message) = message {
                    write!(f, ": {message}")?;
                }
                Ok(())
            }
            ProfileShareError::Unauthorized => {
                write!(f, "Lunar authenticator rejected the profile-share token (HTTP 401)")
            }
            ProfileShareError::Request(detail) => write!(f, "profile-share request is invalid: {detail}"),
            ProfileShareError::MalformedResponse(detail) => {
                write!(f, "Lunar API response is malformed: {detail}")
            }
            ProfileShareError::ResponseTooLarge { limit } => {
                write!(f, "Lunar API response is larger than {limit} bytes")
            }
            ProfileShareError::Transport(detail) => write!(f, "HTTP transport error: {detail}"),
            ProfileShareError::Filter(error) => write!(f, "{error}"),
            ProfileShareError::Io(detail) => write!(f, "profile filesystem error: {detail}"),
            ProfileShareError::SymlinkInDestination { path } => {
                write!(f, "refusing to import through a symlink at {path:?}")
            }
        }
    }
}

impl std::error::Error for ProfileShareError {}

impl From<FilterError> for ProfileShareError {
    fn from(error: FilterError) -> Self {
        ProfileShareError::Filter(error)
    }
}
