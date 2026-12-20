//! Lunar service endpoints and the headers the sockets send.
//!
//! Production and development share one shape, differing only by domain
//! (`lunarclientprod.com` vs `lunarclientdev.com`). Selection mirrors the client:
//!
//! - `devServices=yes` (environment or property) switches the whole set to dev,
//!   **but in release builds it is locked off** unless `OJBS_ALLOW_DEV_SERVICES=1`
//!   is explicitly set. Tests and local rigs therefore cannot be pointed at a live
//!   service by accident.
//! - `serviceOverride<Name>` (environment first, then property) overrides one
//!   service, e.g. `serviceOverrideAssetServer=ws://127.0.0.1:8080`.
//!
//! The endpoint set is read from an injected [`EndpointSource`] so tests never
//! touch the process environment.

use std::collections::BTreeMap;

/// Suffix of the production domain.
pub const PRODUCTION_DOMAIN: &str = "lunarclientprod.com";
/// Suffix of the development domain.
pub const DEVELOPMENT_DOMAIN: &str = "lunarclientdev.com";

pub const TEXTURES_URL: &str = "https://textures.lunarclientcdn.com/file/";
pub const STORE_URL: &str = "https://store.lunarclient.com/";

/// Explicit opt-in that keeps `devServices=yes` working in release builds.
pub const ALLOW_DEV_SERVICES_ENV: &str = "OJBS_ALLOW_DEV_SERVICES";

/// `devServices` switches to the development domain when it is exactly `yes`.
pub const DEV_SERVICES_KEY: &str = "devServices";

/// Header carrying the socket's initiator role.
pub const X_INITIATOR_HEADER: &str = "X-Initiator";
/// Initiator value the connection manager passes for the game socket.
pub const GAME_WEBSOCKET_INITIATOR: &str = "GAME_WEBSOCKET";

/// Largest accepted endpoint override URL.
pub const MAX_ENDPOINT_BYTES: usize = 2048;
/// Largest accepted user-agent semver.
pub const MAX_SEMVER_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildMode {
    Debug,
    Release,
}

impl BuildMode {
    /// The build this crate was compiled as.
    pub fn current() -> Self {
        if cfg!(debug_assertions) {
            BuildMode::Debug
        } else {
            BuildMode::Release
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointEnvironment {
    Production,
    Development,
}

impl EndpointEnvironment {
    pub fn domain(self) -> &'static str {
        match self {
            EndpointEnvironment::Production => PRODUCTION_DOMAIN,
            EndpointEnvironment::Development => DEVELOPMENT_DOMAIN,
        }
    }
}

/// One service whose URL can be overridden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServiceKind {
    Api,
    AssetServer,
    Authenticator,
    ThirdPartyCache,
    Skins,
    Styngr,
}

impl ServiceKind {
    pub const ALL: [ServiceKind; 6] = [
        ServiceKind::Api,
        ServiceKind::AssetServer,
        ServiceKind::Authenticator,
        ServiceKind::ThirdPartyCache,
        ServiceKind::Skins,
        ServiceKind::Styngr,
    ];

    /// `serviceOverride<Name>`, the key the client reads.
    pub fn override_key(self) -> &'static str {
        match self {
            ServiceKind::Api => "serviceOverrideApi",
            ServiceKind::AssetServer => "serviceOverrideAssetServer",
            ServiceKind::Authenticator => "serviceOverrideAuthenticator",
            ServiceKind::ThirdPartyCache => "serviceOverrideThirdPartyCache",
            ServiceKind::Skins => "serviceOverrideSkins",
            ServiceKind::Styngr => "serviceOverrideStyngr",
        }
    }

    fn is_websocket(self) -> bool {
        matches!(self, ServiceKind::AssetServer | ServiceKind::Authenticator)
    }
}

/// Resolved URLs for every Lunar service this crate knows about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceEndpoints {
    pub environment: EndpointEnvironment,
    pub api: String,
    pub asset_server: String,
    pub authenticator: String,
    pub third_party_cache: String,
    pub skins: String,
    pub styngr: String,
    pub textures: String,
    pub store: String,
}

impl ServiceEndpoints {
    /// The production constants with no overrides.
    pub fn production() -> Self {
        Self::for_environment(EndpointEnvironment::Production)
    }

    /// The development constants with no overrides.
    pub fn development() -> Self {
        Self::for_environment(EndpointEnvironment::Development)
    }

    fn for_environment(environment: EndpointEnvironment) -> Self {
        let domain = environment.domain();
        let (skins, styngr) = match environment {
            EndpointEnvironment::Production => (
                "https://skins.mcstats.com".to_string(),
                "https://api.styngr.com/api".to_string(),
            ),
            EndpointEnvironment::Development => (
                "https://skins.mcstats.cloud".to_string(),
                "https://stg.api.styngr.com/api".to_string(),
            ),
        };
        Self {
            environment,
            api: format!("https://api.{domain}"),
            // Cross-checked against the third-party Lunar backend's upstream config
            // (lunar-api `application.yaml:42-45`): authenticator host without a path,
            // RPC at websocket.<domain>/game; `/game` is appended by the URL helpers.
            asset_server: format!("wss://websocket.{domain}"),
            authenticator: format!("wss://authenticator.{domain}"),
            third_party_cache: format!("https://thirdpartycache.{domain}"),
            skins,
            styngr,
            textures: TEXTURES_URL.to_string(),
            store: STORE_URL.to_string(),
        }
    }

    pub fn service(&self, kind: ServiceKind) -> &str {
        match kind {
            ServiceKind::Api => &self.api,
            ServiceKind::AssetServer => &self.asset_server,
            ServiceKind::Authenticator => &self.authenticator,
            ServiceKind::ThirdPartyCache => &self.third_party_cache,
            ServiceKind::Skins => &self.skins,
            ServiceKind::Styngr => &self.styngr,
        }
    }

    /// `<asset server>/game`, the URL both WebSocket clients connect to.
    pub fn asset_websocket_url(&self) -> String {
        format!("{}/game", self.asset_server.trim_end_matches('/'))
    }

    /// `<authenticator>/game`.
    pub fn authenticator_websocket_url(&self) -> String {
        format!("{}/game", self.authenticator.trim_end_matches('/'))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointError {
    InvalidOverride { key: String, reason: &'static str },
}

impl std::fmt::Display for EndpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EndpointError::InvalidOverride { key, reason } => {
                write!(f, "{key} is not a usable endpoint: {reason}")
            }
        }
    }
}

impl std::error::Error for EndpointError {}

/// Where endpoint configuration is read from (environment and properties).
pub trait EndpointSource {
    fn env(&self, name: &str) -> Option<String>;
    fn property(&self, name: &str) -> Option<String>;
}

/// The real process environment. Rust has no system-property store, so
/// `property` is always `None` here; callers that mirror Java properties inject
/// their own [`EndpointSource`] (see [`MapSource`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessEnvironment;

impl EndpointSource for ProcessEnvironment {
    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn property(&self, _name: &str) -> Option<String> {
        None
    }
}

/// An in-memory source for tests and embedders.
#[derive(Debug, Clone, Default)]
pub struct MapSource {
    pub env: BTreeMap<String, String>,
    pub properties: BTreeMap<String, String>,
}

impl MapSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn env(mut self, key: &str, value: &str) -> Self {
        self.env.insert(key.to_string(), value.to_string());
        self
    }

    pub fn property(mut self, key: &str, value: &str) -> Self {
        self.properties.insert(key.to_string(), value.to_string());
        self
    }
}

impl EndpointSource for MapSource {
    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }

    fn property(&self, name: &str) -> Option<String> {
        self.properties.get(name).cloned()
    }
}

/// Resolves the endpoint set from `source`, applying the release-build lock.
pub fn resolve_endpoints(
    source: &dyn EndpointSource,
    build: BuildMode,
) -> Result<ServiceEndpoints, EndpointError> {
    let dev_requested = source.env(DEV_SERVICES_KEY).as_deref() == Some("yes")
        || source.property(DEV_SERVICES_KEY).as_deref() == Some("yes");
    let dev_allowed = build == BuildMode::Debug
        || source.env(ALLOW_DEV_SERVICES_ENV).as_deref() == Some("1");
    let environment = if dev_requested && dev_allowed {
        EndpointEnvironment::Development
    } else {
        EndpointEnvironment::Production
    };
    let mut endpoints = ServiceEndpoints::for_environment(environment);
    for kind in ServiceKind::ALL {
        let key = kind.override_key();
        let Some(value) = source.env(key).or_else(|| source.property(key)) else {
            continue;
        };
        let value = validate_override(kind, &value)?;
        match kind {
            ServiceKind::Api => endpoints.api = value,
            ServiceKind::AssetServer => endpoints.asset_server = value,
            ServiceKind::Authenticator => endpoints.authenticator = value,
            ServiceKind::ThirdPartyCache => endpoints.third_party_cache = value,
            ServiceKind::Skins => endpoints.skins = value,
            ServiceKind::Styngr => endpoints.styngr = value,
        }
    }
    Ok(endpoints)
}

fn validate_override(kind: ServiceKind, value: &str) -> Result<String, EndpointError> {
    let value = value.trim();
    let error = |reason: &'static str| EndpointError::InvalidOverride {
        key: kind.override_key().to_string(),
        reason,
    };
    if value.is_empty() {
        return Err(error("empty URL"));
    }
    if value.len() > MAX_ENDPOINT_BYTES {
        return Err(error("longer than 2048 bytes"));
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(error("contains whitespace or control characters"));
    }
    let scheme = value.split_once("://").map(|(scheme, _)| scheme);
    let scheme = scheme.ok_or_else(|| error("missing scheme"))?;
    let allowed: &[&str] = if kind.is_websocket() {
        &["ws", "wss"]
    } else {
        &["http", "https"]
    };
    if !allowed.contains(&scheme.to_ascii_lowercase().as_str()) {
        return Err(error(if kind.is_websocket() {
            "WebSocket services need a ws:// or wss:// URL"
        } else {
            "HTTP services need an http:// or https:// URL"
        }));
    }
    Ok(value.to_string())
}

/// `Lunar Client <semver>`, with the version constrained to a header-safe token.
pub fn user_agent(semver: &str) -> String {
    format!("Lunar Client {}", sanitize_semver(semver))
}

fn sanitize_semver(semver: &str) -> String {
    let cleaned: String = semver
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
        .take(MAX_SEMVER_BYTES)
        .collect();
    if cleaned.is_empty() {
        "0.0.0".to_string()
    } else {
        cleaned
    }
}

/// A header value with control characters removed; `None` if nothing usable remains.
pub fn sanitize_header_value(value: &str) -> Option<String> {
    let cleaned: String = value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Headers for the asset socket: `sentry-trace` (when present) and `User-Agent`.
pub fn asset_headers(user_agent: &str, sentry_trace: Option<&str>) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    if let Some(trace) = sentry_trace.and_then(sanitize_header_value) {
        headers.push(("sentry-trace".to_string(), trace));
    }
    headers.push(("User-Agent".to_string(), user_agent.to_string()));
    headers
}

/// Headers for the authenticator socket: `Accept: application/x-protobuf`,
/// `sentry-trace` (when present), `User-Agent` and `X-Initiator`.
pub fn authenticator_headers(
    user_agent: &str,
    sentry_trace: Option<&str>,
    initiator: &str,
) -> Vec<(String, String)> {
    let mut headers = vec![("Accept".to_string(), "application/x-protobuf".to_string())];
    if let Some(trace) = sentry_trace.and_then(sanitize_header_value) {
        headers.push(("sentry-trace".to_string(), trace));
    }
    headers.push(("User-Agent".to_string(), user_agent.to_string()));
    headers.push((
        X_INITIATOR_HEADER.to_string(),
        sanitize_header_value(initiator).unwrap_or_else(|| GAME_WEBSOCKET_INITIATOR.to_string()),
    ));
    headers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_production_urls() {
        let endpoints = resolve_endpoints(&MapSource::new(), BuildMode::Debug).unwrap();
        assert_eq!(endpoints.environment, EndpointEnvironment::Production);
        assert_eq!(endpoints.api, "https://api.lunarclientprod.com");
        assert_eq!(endpoints.asset_server, "wss://websocket.lunarclientprod.com");
        assert_eq!(endpoints.authenticator, "wss://authenticator.lunarclientprod.com");
        assert_eq!(endpoints.third_party_cache, "https://thirdpartycache.lunarclientprod.com");
        assert_eq!(endpoints.skins, "https://skins.mcstats.com");
        assert_eq!(endpoints.styngr, "https://api.styngr.com/api");
        assert_eq!(endpoints.textures, TEXTURES_URL);
        assert_eq!(endpoints.store, STORE_URL);
        assert_eq!(
            endpoints.asset_websocket_url(),
            "wss://websocket.lunarclientprod.com/game"
        );
        assert_eq!(
            endpoints.authenticator_websocket_url(),
            "wss://authenticator.lunarclientprod.com/game"
        );
    }

    #[test]
    fn dev_services_switch_every_url_in_debug() {
        let source = MapSource::new().env(DEV_SERVICES_KEY, "yes");
        let endpoints = resolve_endpoints(&source, BuildMode::Debug).unwrap();
        assert_eq!(endpoints.environment, EndpointEnvironment::Development);
        assert_eq!(endpoints.api, "https://api.lunarclientdev.com");
        assert_eq!(endpoints.asset_server, "wss://websocket.lunarclientdev.com");
        assert_eq!(endpoints.skins, "https://skins.mcstats.cloud");
        assert_eq!(endpoints.styngr, "https://stg.api.styngr.com/api");
        // A property works exactly like the environment variable.
        let source = MapSource::new().property(DEV_SERVICES_KEY, "yes");
        assert_eq!(
            resolve_endpoints(&source, BuildMode::Debug).unwrap().environment,
            EndpointEnvironment::Development
        );
        // Anything but exactly "yes" leaves production in place.
        let source = MapSource::new().env(DEV_SERVICES_KEY, "true");
        assert_eq!(
            resolve_endpoints(&source, BuildMode::Debug).unwrap().environment,
            EndpointEnvironment::Production
        );
    }

    #[test]
    fn release_build_locks_dev_services_off_unless_explicitly_allowed() {
        let source = MapSource::new().env(DEV_SERVICES_KEY, "yes");
        let endpoints = resolve_endpoints(&source, BuildMode::Release).unwrap();
        assert_eq!(endpoints.environment, EndpointEnvironment::Production);
        assert_eq!(endpoints.asset_server, "wss://websocket.lunarclientprod.com");

        let source = source.env(ALLOW_DEV_SERVICES_ENV, "1");
        let endpoints = resolve_endpoints(&source, BuildMode::Release).unwrap();
        assert_eq!(endpoints.environment, EndpointEnvironment::Development);

        // Any value other than "1" is not consent.
        let source = MapSource::new()
            .env(DEV_SERVICES_KEY, "yes")
            .env(ALLOW_DEV_SERVICES_ENV, "yes");
        assert_eq!(
            resolve_endpoints(&source, BuildMode::Release).unwrap().environment,
            EndpointEnvironment::Production
        );
    }

    #[test]
    fn overrides_prefer_environment_then_property() {
        let source = MapSource::new()
            .env("serviceOverrideAssetServer", "ws://127.0.0.1:9001")
            .property("serviceOverrideAssetServer", "ws://127.0.0.1:9002")
            .property("serviceOverrideApi", "https://api.example.test");
        let endpoints = resolve_endpoints(&source, BuildMode::Debug).unwrap();
        assert_eq!(endpoints.asset_server, "ws://127.0.0.1:9001");
        assert_eq!(endpoints.api, "https://api.example.test");
        // Untouched services keep their defaults.
        assert_eq!(endpoints.authenticator, "wss://authenticator.lunarclientprod.com");

        let source = MapSource::new().property("serviceOverrideAssetServer", "ws://127.0.0.1:9002");
        assert_eq!(
            resolve_endpoints(&source, BuildMode::Debug).unwrap().asset_server,
            "ws://127.0.0.1:9002"
        );
    }

    #[test]
    fn hostile_overrides_are_rejected() {
        for bad in [
            "",
            "   ",
            "not a url",
            "https://evil.example",
            "ws://x\r\nInjected: 1",
        ] {
            let source = MapSource::new().env("serviceOverrideAssetServer", bad);
            assert!(
                matches!(
                    resolve_endpoints(&source, BuildMode::Debug),
                    Err(EndpointError::InvalidOverride { .. })
                ),
                "{bad:?}"
            );
        }
        // HTTP services reject ws:// in the same way.
        let source = MapSource::new().env("serviceOverrideApi", "ws://127.0.0.1:1");
        assert!(resolve_endpoints(&source, BuildMode::Debug).is_err());
        // Oversized override.
        let source = MapSource::new()
            .env("serviceOverrideApi", &format!("https://x/{}", "a".repeat(MAX_ENDPOINT_BYTES)));
        assert!(resolve_endpoints(&source, BuildMode::Debug).is_err());
    }

    #[test]
    fn user_agent_is_header_safe() {
        assert_eq!(user_agent("3.6.3"), "Lunar Client 3.6.3");
        assert_eq!(user_agent(" 3.6.3-beta.1+build "), "Lunar Client 3.6.3-beta.1+build");
        assert_eq!(user_agent(""), "Lunar Client 0.0.0");
        assert_eq!(user_agent("1.0\r\nX: y"), "Lunar Client 1.0Xy");
        assert!(user_agent(&"9".repeat(200)).len() <= "Lunar Client ".len() + MAX_SEMVER_BYTES);
    }

    #[test]
    fn headers_carry_the_initiator_and_accept() {
        let headers = authenticator_headers("Lunar Client 3.6.3", Some("trace=1"), GAME_WEBSOCKET_INITIATOR);
        assert!(headers.contains(&("Accept".to_string(), "application/x-protobuf".to_string())));
        assert!(headers.contains(&("X-Initiator".to_string(), "GAME_WEBSOCKET".to_string())));
        assert!(headers.contains(&("User-Agent".to_string(), "Lunar Client 3.6.3".to_string())));
        assert!(headers.contains(&("sentry-trace".to_string(), "trace=1".to_string())));

        let asset = asset_headers("Lunar Client 3.6.3", None);
        assert_eq!(asset, vec![("User-Agent".to_string(), "Lunar Client 3.6.3".to_string())]);

        // A hostile initiator cannot inject a header line.
        let headers = authenticator_headers("Lunar Client 3.6.3", None, "GAME\r\nX: 1");
        assert!(headers
            .iter()
            .all(|(name, value)| name != "X:" && !value.contains('\n') && !value.contains('\r')));
        assert!(headers.contains(&("X-Initiator".to_string(), "GAMEX: 1".to_string())));
    }
}
