//! The five profile-share REST routes over the injected [`HttpTransport`]
//! (`research/147` §1.5-1.6).
//!
//! | Method | Path | Auth | Request | Response |
//! |---|---|---|---|---|
//! | `POST` | `/game/profile/share` | yes | `{"name","files":[{"path","content"}]}` | `{"id":"LCPS-..."}` |
//! | `GET` | `/profile-share/list` | yes | - | `{"shares":[{"id","name","uploadedAt"}],"limit":int}` |
//! | `DELETE` | `/profile-share/delete` | yes | `{"id":"LCPS-..."}` | `{"success":true}` |
//! | `GET` | `/profile-share/view?id=<code>` | no | - | `{"id","name","uploader":{"username"},"uploadedAt","files":[...]}` |
//! | `GET` | `/profile-share/download?id=<code>` | no | - | raw zip bytes |
//!
//! Behaviour mirrored from `mwcxczkftgsfrw`:
//!
//! - `Authorization` carries the authenticator JWT **raw**; on `401` the token
//!   is refreshed once through [`ShareTokenProvider`] and the request retried.
//! - Metadata bodies are capped at 1 MiB; the download at 9 MiB (zip overhead
//!   above the 8 MiB upload cap). Oversized bodies are rejected unread.
//! - Non-200 replies use the `{"errorCode","error"}` envelope; a body that is
//!   not that shape leaves the code empty and callers fall back to `HTTP_<n>`.
//! - `limit` must be a positive integer and `uploadedAt` a parseable
//!   ISO-8601 instant, exactly like the client's `IOException`s.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::jwt::parse_iso8601;
use crate::limits::{json_depth, MAX_JSON_DEPTH, MAX_JWT_BYTES, MAX_RESPONSE_BYTES};
use crate::lunar_api::{
    normalize_base_url, HttpMethod, HttpRequest, HttpResponse, HttpTransport, API_BASE, USER_AGENT,
};
use crate::redact::redact;

use super::archive::{validate_share_files, validate_share_path};
use super::code::ShareCode;
use super::token::{authorization_header, ShareTokenProvider};
use super::{
    ProfileShareError, ShareFile, MAX_DOWNLOAD_BYTES, MAX_PROFILE_NAME_CHARS, MAX_SHARE_FILES,
    MAX_SHARE_FILE_BYTES, MAX_SHARE_TOTAL_BYTES,
};

/// Upload a profile and receive its share code.
pub const PROFILE_SHARE_UPLOAD_PATH: &str = "/game/profile/share";
/// List this account's shares and the slot limit.
pub const PROFILE_SHARE_LIST_PATH: &str = "/profile-share/list";
/// Delete one share.
pub const PROFILE_SHARE_DELETE_PATH: &str = "/profile-share/delete";
/// Preview a share (no auth).
pub const PROFILE_SHARE_VIEW_PATH: &str = "/profile-share/view";
/// Download a share's zip (no auth).
pub const PROFILE_SHARE_DOWNLOAD_PATH: &str = "/profile-share/download";

/// Longest error code kept from the error envelope.
const MAX_ERROR_CODE_CHARS: usize = 128;
/// Longest error message kept from the error envelope.
const MAX_ERROR_MESSAGE_CHARS: usize = 512;

// ---------------------------------------------------------------------------
// Response models
// ---------------------------------------------------------------------------

/// One entry of `GET /profile-share/list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareSummary {
    pub id: ShareCode,
    pub name: String,
    /// ISO-8601 instant exactly as the API sent it (validated).
    pub uploaded_at: String,
}

/// `GET /profile-share/list` body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareList {
    pub shares: Vec<ShareSummary>,
    /// Positive share-slot limit for this account.
    pub limit: usize,
}

/// Uploader shown by the preview.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShareUploader {
    pub username: String,
}

/// One file listed by the preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFileInfo {
    pub path: String,
    /// Inline content when the server includes it.
    pub content: Option<String>,
}

/// `GET /profile-share/view` body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedProfileView {
    pub id: ShareCode,
    pub name: String,
    pub uploader: ShareUploader,
    pub uploaded_at: String,
    pub files: Vec<SharedFileInfo>,
}

// ---------------------------------------------------------------------------
// Wire types
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct UploadRequest<'a> {
    name: &'a str,
    files: Vec<UploadFile<'a>>,
}

#[derive(Serialize)]
struct UploadFile<'a> {
    path: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct DeleteRequest<'a> {
    id: &'a str,
}

#[derive(Deserialize)]
struct UploadResponse {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListResponse {
    shares: Vec<ShareSummaryWire>,
    limit: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShareSummaryWire {
    id: String,
    name: String,
    uploaded_at: String,
}

#[derive(Deserialize)]
struct DeleteResponse {
    success: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewResponse {
    id: String,
    name: String,
    uploader: UploaderWire,
    uploaded_at: String,
    files: Vec<ViewFileWire>,
}

#[derive(Deserialize)]
struct UploaderWire {
    username: String,
}

#[derive(Deserialize)]
struct ViewFileWire {
    path: String,
    #[serde(default)]
    content: Option<String>,
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

/// Profile-share REST client over an injected [`HttpTransport`].
pub struct ProfileShareClient<T: HttpTransport> {
    transport: T,
    base_url: String,
}

impl<T: HttpTransport> ProfileShareClient<T> {
    /// Client against the production API ([`API_BASE`]).
    pub fn new(transport: T) -> Self {
        Self { transport, base_url: API_BASE.to_string() }
    }

    /// Client against a custom base URL (development API or a local rig).
    pub fn with_base_url(transport: T, base_url: &str) -> Result<Self, ProfileShareError> {
        let base_url = normalize_base_url(base_url)
            .map_err(|_| ProfileShareError::Transport("invalid API base URL".to_string()))?;
        Ok(Self { transport, base_url })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// `POST /game/profile/share` - uploads the profile and returns its code.
    pub fn upload(
        &self,
        tokens: &dyn ShareTokenProvider,
        display_name: &str,
        files: &[ShareFile],
    ) -> Result<ShareCode, ProfileShareError> {
        validate_display_name(display_name)?;
        validate_share_files(files)?;
        let mut sorted: Vec<&ShareFile> = files.iter().collect();
        sorted.sort_by(|a, b| a.path.cmp(&b.path));
        let body = serde_json::to_string(&UploadRequest {
            name: display_name,
            files: sorted
                .iter()
                .map(|file| UploadFile { path: &file.path, content: &file.content })
                .collect(),
        })
        .map_err(|error| ProfileShareError::Request(format!("upload body: {error}")))?;

        let response = self.authenticated(tokens, |token| {
            self.execute(HttpRequest {
                method: HttpMethod::Post,
                url: self.url(PROFILE_SHARE_UPLOAD_PATH),
                headers: json_auth_headers(token),
                body: Some(body.clone()),
            })
        })?;
        let object = success_object(&response)?;
        let raw: UploadResponse = from_object(object)?;
        ShareCode::parse(&raw.id)
            .ok_or_else(|| ProfileShareError::MalformedResponse("id is not an LCPS code".to_string()))
    }

    /// `GET /profile-share/list` - this account's shares and slot limit.
    pub fn list(&self, tokens: &dyn ShareTokenProvider) -> Result<ShareList, ProfileShareError> {
        let response = self.authenticated(tokens, |token| {
            self.execute(HttpRequest {
                method: HttpMethod::Get,
                url: self.url(PROFILE_SHARE_LIST_PATH),
                headers: auth_headers(token),
                body: None,
            })
        })?;
        let object = success_object(&response)?;
        let raw: ListResponse = from_object(object)?;
        if raw.limit == 0 {
            return Err(ProfileShareError::MalformedResponse(
                "limit must be a positive integer".to_string(),
            ));
        }
        let limit = usize::try_from(raw.limit)
            .map_err(|_| ProfileShareError::MalformedResponse("limit is too large".to_string()))?;
        let mut shares = Vec::with_capacity(raw.shares.len());
        for share in raw.shares {
            let id = ShareCode::parse(&share.id).ok_or_else(|| {
                ProfileShareError::MalformedResponse("share id is not an LCPS code".to_string())
            })?;
            validate_timestamp(&share.uploaded_at)?;
            shares.push(ShareSummary { id, name: share.name, uploaded_at: share.uploaded_at });
        }
        Ok(ShareList { shares, limit })
    }

    /// `DELETE /profile-share/delete` - stops sharing one code.
    ///
    /// `PROFILE_NOT_FOUND` / `PROFILE_DELETED` are treated as success (the
    /// share is already gone); the caller clears its local share fields.
    pub fn delete(
        &self,
        tokens: &dyn ShareTokenProvider,
        code: &ShareCode,
    ) -> Result<bool, ProfileShareError> {
        let body = serde_json::to_string(&DeleteRequest { id: code.as_str() })
            .map_err(|error| ProfileShareError::Request(format!("delete body: {error}")))?;
        let response = self.authenticated(tokens, |token| {
            self.execute(HttpRequest {
                method: HttpMethod::Delete,
                url: self.url(PROFILE_SHARE_DELETE_PATH),
                headers: json_auth_headers(token),
                body: Some(body.clone()),
            })
        })?;
        if response.status != 200 {
            let error = http_error(&response);
            if error.is_share_gone() {
                return Ok(true);
            }
            return Err(error);
        }
        let object = parse_object(&response)?;
        let raw: DeleteResponse = from_object(object)?;
        Ok(raw.success)
    }

    /// `GET /profile-share/view?id=<code>` - preview (no auth).
    pub fn view(&self, code: &ShareCode) -> Result<SharedProfileView, ProfileShareError> {
        let response = self.execute(HttpRequest {
            method: HttpMethod::Get,
            url: format!("{}?id={}", self.url(PROFILE_SHARE_VIEW_PATH), code.as_str()),
            headers: base_headers(),
            body: None,
        })?;
        let object = success_object(&response)?;
        let raw: ViewResponse = from_object(object)?;
        let id = ShareCode::parse(&raw.id)
            .ok_or_else(|| ProfileShareError::MalformedResponse("id is not an LCPS code".to_string()))?;
        validate_timestamp(&raw.uploaded_at)?;
        if raw.files.len() > MAX_SHARE_FILES {
            return Err(ProfileShareError::MalformedResponse(format!(
                "{} files listed; at most {MAX_SHARE_FILES} fit in a share",
                raw.files.len()
            )));
        }
        let mut total = 0usize;
        let mut files = Vec::with_capacity(raw.files.len());
        for file in raw.files {
            validate_share_path(&file.path)
                .map_err(|reason| ProfileShareError::InvalidPath { path: file.path.clone(), reason })?;
            if let Some(content) = &file.content {
                if content.len() > MAX_SHARE_FILE_BYTES {
                    return Err(ProfileShareError::FileTooLarge {
                        path: file.path.clone(),
                        size: content.len(),
                        max: MAX_SHARE_FILE_BYTES,
                    });
                }
                total = total.saturating_add(content.len());
                if total > MAX_SHARE_TOTAL_BYTES {
                    return Err(ProfileShareError::TotalTooLarge {
                        size: total,
                        max: MAX_SHARE_TOTAL_BYTES,
                    });
                }
            }
            files.push(SharedFileInfo { path: file.path, content: file.content });
        }
        Ok(SharedProfileView {
            id,
            name: raw.name,
            uploader: ShareUploader { username: raw.uploader.username },
            uploaded_at: raw.uploaded_at,
            files,
        })
    }

    /// `GET /profile-share/download?id=<code>` - the share zip (no auth).
    pub fn download(&self, code: &ShareCode) -> Result<Vec<u8>, ProfileShareError> {
        let response = self.execute(HttpRequest {
            method: HttpMethod::Get,
            url: format!("{}?id={}", self.url(PROFILE_SHARE_DOWNLOAD_PATH), code.as_str()),
            headers: base_headers(),
            body: None,
        })?;
        if response.status != 200 {
            return Err(http_error(&response));
        }
        if response.body.len() > MAX_DOWNLOAD_BYTES {
            return Err(ProfileShareError::ArchiveTooLarge {
                size: response.body.len(),
                max: MAX_DOWNLOAD_BYTES,
            });
        }
        Ok(response.body)
    }

    // -- Internal plumbing ---------------------------------------------------

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, ProfileShareError> {
        self.transport
            .execute(&request)
            .map_err(|error| ProfileShareError::Transport(redact(&error.detail)))
    }

    fn authenticated(
        &self,
        tokens: &dyn ShareTokenProvider,
        send: impl Fn(&str) -> Result<HttpResponse, ProfileShareError>,
    ) -> Result<HttpResponse, ProfileShareError> {
        let token = tokens.cached_token()?;
        check_token(&token)?;
        let response = send(&token)?;
        if response.status != 401 {
            return Ok(response);
        }
        let token = tokens.fresh_token()?;
        check_token(&token)?;
        let response = send(&token)?;
        if response.status == 401 {
            return Err(ProfileShareError::Unauthorized);
        }
        Ok(response)
    }
}

// ---------------------------------------------------------------------------
// Headers and validation
// ---------------------------------------------------------------------------

fn base_headers() -> Vec<(String, String)> {
    vec![
        ("Accept".to_string(), "application/json".to_string()),
        ("User-Agent".to_string(), USER_AGENT.to_string()),
    ]
}

fn auth_headers(token: &str) -> Vec<(String, String)> {
    let mut headers = base_headers();
    headers.push(authorization_header(token));
    headers
}

fn json_auth_headers(token: &str) -> Vec<(String, String)> {
    let mut headers = base_headers();
    headers.push(("Content-Type".to_string(), "application/json".to_string()));
    headers.push(authorization_header(token));
    headers
}

fn check_token(token: &str) -> Result<(), ProfileShareError> {
    if token.is_empty() {
        return Err(ProfileShareError::InvalidToken("empty token"));
    }
    if token.len() > MAX_JWT_BYTES {
        return Err(ProfileShareError::InvalidToken("token is too long"));
    }
    if token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ProfileShareError::InvalidToken(
            "token contains whitespace or control characters",
        ));
    }
    Ok(())
}

fn validate_display_name(name: &str) -> Result<(), ProfileShareError> {
    let chars = name.chars().count();
    if chars == 0 || chars > MAX_PROFILE_NAME_CHARS {
        return Err(ProfileShareError::InvalidName("must be 1-20 characters"));
    }
    if name.chars().any(char::is_control) {
        return Err(ProfileShareError::InvalidName("must not contain control characters"));
    }
    Ok(())
}

fn validate_timestamp(text: &str) -> Result<(), ProfileShareError> {
    if parse_iso8601(text).is_none() {
        return Err(ProfileShareError::MalformedResponse(format!(
            "uploadedAt is not an ISO-8601 instant: {text:?}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Response parsing
// ---------------------------------------------------------------------------

fn success_object(response: &HttpResponse) -> Result<Map<String, Value>, ProfileShareError> {
    if response.status != 200 {
        return Err(http_error(response));
    }
    parse_object(response)
}

fn parse_object(response: &HttpResponse) -> Result<Map<String, Value>, ProfileShareError> {
    if response.body.len() > MAX_RESPONSE_BYTES {
        return Err(ProfileShareError::ResponseTooLarge { limit: MAX_RESPONSE_BYTES });
    }
    let text = std::str::from_utf8(&response.body)
        .map_err(|_| ProfileShareError::MalformedResponse("response body is not UTF-8".to_string()))?;
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Err(ProfileShareError::MalformedResponse("empty response body".to_string()));
    }
    let value: Value = serde_json::from_str(text)
        .map_err(|error| ProfileShareError::MalformedResponse(format!("invalid JSON: {error}")))?;
    if json_depth(&value) > MAX_JSON_DEPTH {
        return Err(ProfileShareError::MalformedResponse("JSON nesting is too deep".to_string()));
    }
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(ProfileShareError::MalformedResponse("expected a JSON object".to_string())),
    }
}

fn from_object<T: for<'de> Deserialize<'de>>(object: Map<String, Value>) -> Result<T, ProfileShareError> {
    serde_json::from_value(Value::Object(object))
        .map_err(|error| ProfileShareError::MalformedResponse(error.to_string()))
}

fn http_error(response: &HttpResponse) -> ProfileShareError {
    let (code, message) = error_envelope(&response.body);
    ProfileShareError::Http { status: response.status, code, message }
}

fn error_envelope(body: &[u8]) -> (Option<String>, Option<String>) {
    let Ok(text) = std::str::from_utf8(body) else {
        return (None, None);
    };
    if text.len() > super::MAX_ERROR_BODY_BYTES {
        return (None, None);
    }
    let Ok(value) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
        return (None, None);
    };
    let code = value
        .get("errorCode")
        .and_then(Value::as_str)
        .filter(|code| !code.is_empty())
        .map(|code| code.chars().take(MAX_ERROR_CODE_CHARS).collect());
    let message = value
        .get("error")
        .and_then(Value::as_str)
        .filter(|message| !message.is_empty())
        .map(|message| message.chars().take(MAX_ERROR_MESSAGE_CHARS).collect());
    (code, message)
}
