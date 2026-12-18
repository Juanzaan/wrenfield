//! Typed `ojbs://` deep links: strict parsing, validation and launch-intent dispatch.
//!
//! Two links are understood:
//!
//! ```text
//! ojbs://play?server=host:port      join a server (port defaults to 25565)
//! ojbs://launch?profile=name        launch a saved profile
//! ```
//!
//! Parsing is deliberately strict: exact scheme and action, one known query parameter,
//! percent-decoding (UTF-8, `+` as space) without external crates, host labels checked
//! against the DNS charset with a 253-byte cap, ports 1-65535 with at most five digits, and
//! profile names that cannot escape a config directory. [`dispatch`] turns a parsed link
//! into the launcher argv; it never spawns anything.

use std::fmt;
use std::path::PathBuf;

use crate::packaging::LauncherPaths;

/// Longest accepted host name (DNS limit).
pub const MAX_HOST_LEN: usize = 253;
/// Longest accepted port text (`65535`).
pub const MAX_PORT_DIGITS: usize = 5;
/// Longest accepted profile name.
pub const MAX_PROFILE_LEN: usize = 64;
/// Port used when the link omits one.
pub const DEFAULT_PORT: u16 = 25565;

/// A validated `host:port` pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress {
    pub host: String,
    pub port: u16,
}

impl ServerAddress {
    pub fn label(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// A parsed deep link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLink {
    Play { server: ServerAddress },
    Launch { profile: String },
}

impl DeepLink {
    /// `play` or `launch`.
    pub fn action(&self) -> &'static str {
        match self {
            DeepLink::Play { .. } => "play",
            DeepLink::Launch { .. } => "launch",
        }
    }
}

/// Why a link was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLinkError {
    Empty,
    Malformed(String),
    UnsupportedScheme(String),
    UnknownAction(String),
    MissingAction,
    UnknownParameter(String),
    DuplicateParameter(String),
    MissingParameter(&'static str),
    BadEncoding(String),
    InvalidHost(String),
    InvalidPort(String),
    InvalidProfile(String),
}

impl fmt::Display for DeepLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeepLinkError::Empty => write!(f, "empty deep link"),
            DeepLinkError::Malformed(detail) => write!(f, "malformed deep link: {detail}"),
            DeepLinkError::UnsupportedScheme(scheme) => {
                write!(f, "unsupported scheme '{scheme}' (expected ojbs://)")
            }
            DeepLinkError::UnknownAction(action) => write!(f, "unknown deep-link action '{action}'"),
            DeepLinkError::MissingAction => write!(f, "deep link has no action"),
            DeepLinkError::UnknownParameter(key) => write!(f, "unknown parameter '{key}'"),
            DeepLinkError::DuplicateParameter(key) => write!(f, "duplicate parameter '{key}'"),
            DeepLinkError::MissingParameter(key) => write!(f, "missing parameter '{key}'"),
            DeepLinkError::BadEncoding(detail) => write!(f, "bad percent-encoding: {detail}"),
            DeepLinkError::InvalidHost(detail) => write!(f, "invalid host: {detail}"),
            DeepLinkError::InvalidPort(detail) => write!(f, "invalid port: {detail}"),
            DeepLinkError::InvalidProfile(detail) => write!(f, "invalid profile name: {detail}"),
        }
    }
}

impl std::error::Error for DeepLinkError {}

/// Parse and validate `ojbs://play?server=...` / `ojbs://launch?profile=...`.
pub fn parse(input: &str) -> Result<DeepLink, DeepLinkError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DeepLinkError::Empty);
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(DeepLinkError::Malformed("control character".to_string()));
    }
    let (scheme, rest) = trimmed
        .split_once(':')
        .ok_or_else(|| DeepLinkError::Malformed("expected ojbs://<action>?<query>".to_string()))?;
    if !scheme.eq_ignore_ascii_case("ojbs") {
        return Err(DeepLinkError::UnsupportedScheme(scheme.to_string()));
    }
    let rest = rest
        .strip_prefix("//")
        .ok_or_else(|| DeepLinkError::Malformed("expected ojbs://".to_string()))?;
    if rest.contains('#') {
        return Err(DeepLinkError::Malformed("fragment is not allowed".to_string()));
    }
    let (action, query) = match rest.split_once('?') {
        Some((action, query)) => (action, query),
        None => (rest, ""),
    };
    if action.is_empty() {
        return Err(DeepLinkError::MissingAction);
    }
    if action.contains('/') {
        return Err(DeepLinkError::UnknownAction(action.to_string()));
    }
    let params = parse_query(query)?;

    match action.to_ascii_lowercase().as_str() {
        "play" => {
            let server = single_param(params, "server")?;
            Ok(DeepLink::Play {
                server: parse_server(&server)?,
            })
        }
        "launch" => {
            let profile = single_param(params, "profile")?;
            validate_profile(&profile)?;
            Ok(DeepLink::Launch { profile })
        }
        other => Err(DeepLinkError::UnknownAction(other.to_string())),
    }
}

/// Decode one query component: `%XX` escapes, `+` as space, strict UTF-8.
pub fn percent_decode(input: &str) -> Result<String, DeepLinkError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err(DeepLinkError::BadEncoding(format!(
                        "truncated escape in '{input}'"
                    )));
                }
                let high = hex_value(bytes[index + 1]).ok_or_else(|| {
                    DeepLinkError::BadEncoding(format!("invalid escape in '{input}'"))
                })?;
                let low = hex_value(bytes[index + 2]).ok_or_else(|| {
                    DeepLinkError::BadEncoding(format!("invalid escape in '{input}'"))
                })?;
                out.push(high * 16 + low);
                index += 3;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out)
        .map_err(|_| DeepLinkError::BadEncoding(format!("'{input}' is not valid UTF-8")))
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn parse_query(query: &str) -> Result<Vec<(String, String)>, DeepLinkError> {
    let mut params: Vec<(String, String)> = Vec::new();
    if query.is_empty() {
        return Ok(params);
    }
    for part in query.split('&') {
        if part.is_empty() {
            return Err(DeepLinkError::Malformed("empty query parameter".to_string()));
        }
        let (key, value) = part.split_once('=').ok_or_else(|| {
            DeepLinkError::Malformed(format!("expected key=value, got '{part}'"))
        })?;
        let key = percent_decode(key)?;
        let value = percent_decode(value)?;
        if key.is_empty() {
            return Err(DeepLinkError::Malformed("empty parameter name".to_string()));
        }
        if params.iter().any(|(existing, _)| existing.eq_ignore_ascii_case(&key)) {
            return Err(DeepLinkError::DuplicateParameter(key));
        }
        params.push((key, value));
    }
    Ok(params)
}

/// Consume the parameter list for one expected key, rejecting anything else.
fn single_param(mut params: Vec<(String, String)>, wanted: &'static str) -> Result<String, DeepLinkError> {
    let mut value = None;
    for (key, raw) in params.drain(..) {
        if !key.eq_ignore_ascii_case(wanted) {
            return Err(DeepLinkError::UnknownParameter(key));
        }
        value = Some(raw);
    }
    value.ok_or(DeepLinkError::MissingParameter(wanted))
}

fn parse_server(raw: &str) -> Result<ServerAddress, DeepLinkError> {
    let (host, port) = match raw.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (raw, None),
    };
    validate_host(host)?;
    let port = match port {
        Some(text) => parse_port(text)?,
        None => DEFAULT_PORT,
    };
    Ok(ServerAddress {
        host: host.to_string(),
        port,
    })
}

/// DNS-hostname charset: ASCII letters, digits, dots and hyphens; 1-63 byte labels that do
/// not start or end with a hyphen; 253 bytes total. IPv4 literals pass as four numeric labels.
pub fn validate_host(host: &str) -> Result<(), DeepLinkError> {
    if host.is_empty() {
        return Err(DeepLinkError::InvalidHost("empty host".to_string()));
    }
    if host.len() > MAX_HOST_LEN {
        return Err(DeepLinkError::InvalidHost(format!(
            "{} bytes exceeds {MAX_HOST_LEN}",
            host.len()
        )));
    }
    if host.starts_with('.') || host.ends_with('.') {
        return Err(DeepLinkError::InvalidHost(
            "leading or trailing dot".to_string(),
        ));
    }
    for label in host.split('.') {
        if label.is_empty() {
            return Err(DeepLinkError::InvalidHost("empty label".to_string()));
        }
        if label.len() > 63 {
            return Err(DeepLinkError::InvalidHost(format!(
                "label '{}' exceeds 63 bytes",
                label
            )));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(DeepLinkError::InvalidHost(format!(
                "label '{label}' starts or ends with a hyphen"
            )));
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(DeepLinkError::InvalidHost(format!(
                "label '{label}' has characters outside [A-Za-z0-9-]"
            )));
        }
    }
    Ok(())
}

/// Port text: 1-5 digits, value 1-65535.
pub fn parse_port(text: &str) -> Result<u16, DeepLinkError> {
    if text.is_empty() {
        return Err(DeepLinkError::InvalidPort("empty port".to_string()));
    }
    if text.len() > MAX_PORT_DIGITS {
        return Err(DeepLinkError::InvalidPort(format!(
            "'{text}' exceeds {MAX_PORT_DIGITS} digits"
        )));
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DeepLinkError::InvalidPort(format!("'{text}' is not numeric")));
    }
    let value: u32 = text
        .parse()
        .map_err(|_| DeepLinkError::InvalidPort(format!("'{text}' is not a number")))?;
    if value == 0 || value > u16::MAX as u32 {
        return Err(DeepLinkError::InvalidPort(format!(
            "{value} is outside 1-65535"
        )));
    }
    Ok(value as u16)
}

/// Profile names must stay a single safe path component: 1-64 bytes of ASCII letters,
/// digits, space, `_`, `-`, `.`, `(` or `)`, no leading/trailing space, no `.`/`..`, no
/// `..` sequence, no separators or drive colons.
pub fn validate_profile(name: &str) -> Result<(), DeepLinkError> {
    if name.is_empty() {
        return Err(DeepLinkError::InvalidProfile("empty name".to_string()));
    }
    if name.len() > MAX_PROFILE_LEN {
        return Err(DeepLinkError::InvalidProfile(format!(
            "{} bytes exceeds {MAX_PROFILE_LEN}",
            name.len()
        )));
    }
    if name != name.trim() {
        return Err(DeepLinkError::InvalidProfile(
            "leading or trailing space".to_string(),
        ));
    }
    if name == "." || name == ".." || name.contains("..") {
        return Err(DeepLinkError::InvalidProfile(
            "path traversal is not allowed".to_string(),
        ));
    }
    if name
        .chars()
        .any(|c| c == '/' || c == '\\' || c == ':' || c == '\0' || c.is_control())
    {
        return Err(DeepLinkError::InvalidProfile(
            "separator or control character".to_string(),
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.' | '(' | ')'))
    {
        return Err(DeepLinkError::InvalidProfile(
            "characters outside [A-Za-z0-9 ._()-]".to_string(),
        ));
    }
    Ok(())
}

/// The launcher command a link resolves to. Pure data; nothing is spawned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchIntent {
    /// Launcher executable (`<root>\bin\ojbs-launch.exe`).
    pub program: PathBuf,
    /// Arguments after the program name.
    pub args: Vec<String>,
}

impl LaunchIntent {
    /// Program followed by its arguments.
    pub fn argv(&self) -> Vec<String> {
        let mut argv = vec![self.program.to_string_lossy().into_owned()];
        argv.extend(self.args.iter().cloned());
        argv
    }

    /// Quoted one-line form for logs.
    pub fn command_line(&self) -> String {
        self.argv()
            .iter()
            .map(|arg| {
                if arg.contains(' ') {
                    format!("\"{arg}\"")
                } else {
                    arg.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Turn a parsed link into the launcher argv.
///
/// - `play` → `launch --server <host> --port <port>`
/// - `launch` → `launch --account lunar:<profile>`
pub fn dispatch(link: &DeepLink, paths: &LauncherPaths) -> Result<LaunchIntent, DeepLinkError> {
    let program = paths.bin.join(if cfg!(windows) {
        "ojbs-launch.exe"
    } else {
        "ojbs-launch"
    });
    let args = match link {
        DeepLink::Play { server } => vec![
            "launch".to_string(),
            "--server".to_string(),
            server.host.clone(),
            "--port".to_string(),
            server.port.to_string(),
        ],
        DeepLink::Launch { profile } => vec![
            "launch".to_string(),
            "--account".to_string(),
            format!("lunar:{profile}"),
        ],
    };
    Ok(LaunchIntent { program, args })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn parses_play_with_and_without_port() {
        let link = parse("ojbs://play?server=mc.example.net:25566").unwrap();
        assert_eq!(
            link,
            DeepLink::Play {
                server: ServerAddress {
                    host: "mc.example.net".to_string(),
                    port: 25566
                }
            }
        );
        assert_eq!(link.action(), "play");
        let default = parse("ojbs://play?server=localhost").unwrap();
        assert_eq!(
            default,
            DeepLink::Play {
                server: ServerAddress {
                    host: "localhost".to_string(),
                    port: DEFAULT_PORT
                }
            }
        );
        let ipv4 = parse("ojbs://play?server=192.168.1.10:25565").unwrap();
        assert_eq!(ipv4.action(), "play");
    }

    #[test]
    fn parses_launch_and_percent_decodes() {
        let link = parse("ojbs://launch?profile=My%20Profile").unwrap();
        assert_eq!(
            link,
            DeepLink::Launch {
                profile: "My Profile".to_string()
            }
        );
        let plus = parse("ojbs://launch?profile=My+Profile").unwrap();
        assert_eq!(plus, link);
        // Case-insensitive scheme/action/key, value case preserved.
        let mixed = parse("OJBS://Launch?PROFILE=Main").unwrap();
        assert_eq!(
            mixed,
            DeepLink::Launch {
                profile: "Main".to_string()
            }
        );
    }

    #[test]
    fn percent_decode_is_strict() {
        assert_eq!(percent_decode("a%20b").unwrap(), "a b");
        assert_eq!(percent_decode("%E2%9C%93").unwrap(), "✓");
        assert_eq!(percent_decode("a+b").unwrap(), "a b");
        assert_eq!(percent_decode("plain").unwrap(), "plain");
        for bad in ["%", "%2", "%zz", "%2G", "%ff"] {
            assert!(percent_decode(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn rejects_unknown_schemes_actions_and_parameters() {
        assert_eq!(parse("").unwrap_err(), DeepLinkError::Empty);
        assert!(matches!(
            parse("https://play?server=x").unwrap_err(),
            DeepLinkError::UnsupportedScheme(_)
        ));
        assert!(matches!(
            parse("ojbs://join?server=x").unwrap_err(),
            DeepLinkError::UnknownAction(_)
        ));
        assert_eq!(
            parse("ojbs://?server=x").unwrap_err(),
            DeepLinkError::MissingAction
        );
        assert!(matches!(
            parse("ojbs://play?server=x&extra=1").unwrap_err(),
            DeepLinkError::UnknownParameter(_)
        ));
        assert!(matches!(
            parse("ojbs://play").unwrap_err(),
            DeepLinkError::MissingParameter("server")
        ));
        assert!(matches!(
            parse("ojbs://play?server=x&server=y").unwrap_err(),
            DeepLinkError::DuplicateParameter(_)
        ));
        assert!(matches!(
            parse("ojbs://play?server=x#frag").unwrap_err(),
            DeepLinkError::Malformed(_)
        ));
        assert!(matches!(
            parse("ojbs://play/extra?server=x").unwrap_err(),
            DeepLinkError::UnknownAction(_)
        ));
        assert!(matches!(
            parse("ojbs:play?server=x").unwrap_err(),
            DeepLinkError::Malformed(_)
        ));
    }

    #[test]
    fn rejects_bad_hosts_and_ports() {
        for bad in [
            "ojbs://play?server=",
            "ojbs://play?server=:25565",
            "ojbs://play?server=host:",
            "ojbs://play?server=host:0",
            "ojbs://play?server=host:65536",
            "ojbs://play?server=host:123456",
            "ojbs://play?server=host:abc",
            "ojbs://play?server=-bad.example.net",
            "ojbs://play?server=bad-.example.net",
            "ojbs://play?server=a..b",
            "ojbs://play?server=.leading",
            "ojbs://play?server=trailing.",
            "ojbs://play?server=under_score.example.net",
            "ojbs://play?server=has%20space:25565",
            "ojbs://play?server=../evil:25565",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should be rejected");
        }

        let long_label = "a".repeat(64);
        assert!(validate_host(&long_label).is_err());
        let long_host = vec!["abcdefgh"; 40].join(".");
        assert!(long_host.len() > MAX_HOST_LEN);
        assert!(validate_host(&long_host).is_err());
        let max_host = format!("{}.{}.{}.{}", "a".repeat(63), "b".repeat(63), "c".repeat(63), "d".repeat(61));
        assert_eq!(max_host.len(), MAX_HOST_LEN);
        assert!(validate_host(&max_host).is_ok());
    }

    #[test]
    fn rejects_path_traversal_in_profiles() {
        for bad in [
            "ojbs://launch?profile=",
            "ojbs://launch?profile=..",
            "ojbs://launch?profile=.",
            "ojbs://launch?profile=../evil",
            "ojbs://launch?profile=a/../b",
            "ojbs://launch?profile=a%2Fb",
            "ojbs://launch?profile=a%5Cb",
            "ojbs://launch?profile=C%3A%5Cevil",
            "ojbs://launch?profile=%2e%2e",
            "ojbs://launch?profile=has%00nul",
            "ojbs://launch?profile= padded",
            "ojbs://launch?profile=bad%0Anewline",
            "ojbs://launch?profile=bad%F0%9F%98%80emoji",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should be rejected");
        }
        let max = "a".repeat(MAX_PROFILE_LEN);
        assert!(parse(&format!("ojbs://launch?profile={max}")).is_ok());
        assert!(parse(&format!("ojbs://launch?profile={max}a")).is_err());
    }

    #[test]
    fn dispatch_builds_launcher_argv_without_spawning() {
        let paths = LauncherPaths::at("C:/ojbs");

        let play = parse("ojbs://play?server=mc.example.net:25566").unwrap();
        let intent = dispatch(&play, &paths).unwrap();
        assert_eq!(intent.program, Path::new("C:/ojbs/bin/ojbs-launch.exe"));
        assert_eq!(
            intent.args,
            vec!["launch", "--server", "mc.example.net", "--port", "25566"]
        );
        assert_eq!(
            intent.argv()[0],
            paths.bin.join("ojbs-launch.exe").to_string_lossy()
        );

        let launch = parse("ojbs://launch?profile=My%20Profile").unwrap();
        let intent = dispatch(&launch, &paths).unwrap();
        assert_eq!(
            intent.args,
            vec!["launch", "--account", "lunar:My Profile"]
        );
        assert!(intent.command_line().contains("\"lunar:My Profile\""));
    }
}
