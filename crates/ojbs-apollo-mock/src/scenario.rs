//! Scenario script format for the Apollo mock runner (research/46 G-09 follow-on).
//!
//! A scenario is a JSON object with `name`, optional `description`, and a
//! `steps` array of at most [`MAX_SCENARIO_STEPS`] steps. Two spellings are
//! accepted for every step, and they are equivalent:
//!
//! ```json
//! {"step": "send_fixture", "fixture": "team/update", "encoding": "auto"}
//! {"send_fixture": "team/update"}
//! ```
//!
//! Step set:
//!
//! | step | fields | meaning |
//! |---|---|---|
//! | `expect_client_register` | `channels` (array, default all three), `handshake` (bool, default true), `intersection` (array, optional exact check) | the scripted client answers the mock's `REGISTER` and (by default) sends a `PlayerHandshakeMessage`; the mock must record the intersection |
//! | `send_fixture` | `fixture` (`module/case`), `encoding` (`auto`/`binary`/`json`, default `auto`) | the mock pushes a checked-in fixture over the intersection |
//! | `send_raw` | exactly one of `hex` / `file`, optional `channel`, optional `decodable` (default true) | the mock pushes raw bytes; `decodable=false` asserts the client-side decoder rejects them |
//! | `expect_agent_state` | `module`, `assert` (`field=value`, `~value` = substring) | asserts the in-process agent model |
//! | `sleep_ms` | `ms` (0..=[`MAX_SCENARIO_SLEEP_MS`]) | bounded sleep between steps |
//! | `expect_reply` | `type` (type URL, bare type name, or channel) | asserts the mock produced a matching outbound message |
//! | `disconnect` | — | the scripted client drops; the mock session is torn down |
//! | `reconnect` | — | a new connection: the mock re-sends `REGISTER`, the session resets, the agent model persists |
//!
//! Loading is bounded and strict: unknown steps, unknown fields, oversized
//! files, bad hex and `..`-style fixture names are rejected before any step
//! runs.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::{
    ScenarioError, MAX_JSON_BYTES, MAX_PLUGIN_PAYLOAD, MAX_SCENARIO_STEPS, SUPPORTED_CHANNELS,
};

/// Longest accepted `sleep_ms` step. A scenario is a replay, not a soak test.
pub const MAX_SCENARIO_SLEEP_MS: u64 = 10_000;
/// Cap on the scenario JSON file itself, checked from metadata before reading.
pub const MAX_SCENARIO_FILE_BYTES: usize = 4 * 1024 * 1024;
/// Cap on the total fixture/raw bytes a scenario may carry (<= 256 * 32 KiB).
pub const MAX_SCENARIO_BYTES: usize = 8 * 1024 * 1024;
/// Longest accepted channel name / fixture component.
const MAX_NAME_LEN: usize = 64;

/// Every module name an `expect_agent_state` step may target. Derived from the
/// `ApolloAnyMessage` / `ApolloModuleMessage` families the agent decodes.
pub const KNOWN_MODULES: &[&str] = &[
    "waypoint",
    "beam",
    "border",
    "cooldown",
    "notification",
    "title",
    "configurable",
    "team",
    "staffmod",
    "cosmetic",
    "player",
    "hologram",
    "marker",
    "nametag",
    "glow",
    "limb",
    "entity",
    "modsetting",
    "chat",
    "stopwatch",
    "pingmarker",
    "serverlink",
    "inventory",
    "button",
    "nickhider",
    "richpresence",
    "transfer",
    "coloredfire",
    "heightlimit",
    "paynow",
    "tebex",
    "tntcountdown",
    "totemcounter",
    "vignette",
    "evnt",
    "packetenrichment",
];

/// How `send_fixture` picks a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureEncoding {
    /// Binary when `lunar:apollo` is in the intersection, JSON otherwise.
    Auto,
    /// Force the binary `lunar:apollo` path.
    Binary,
    /// Force the `apollo:json` path.
    Json,
}

impl FixtureEncoding {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "auto" => Some(Self::Auto),
            "binary" | "bin" => Some(Self::Binary),
            "json" => Some(Self::Json),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Binary => "binary",
            Self::Json => "json",
        }
    }
}

/// One step in a loaded scenario. Fixture/raw bytes are resolved at load time
/// so a run never reads a file that changed after validation.
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptStep {
    ExpectClientRegister {
        channels: Vec<String>,
        handshake: bool,
        expect_intersection: Option<Vec<String>>,
    },
    SendFixture {
        module: String,
        case: String,
        encoding: FixtureEncoding,
        binary: Vec<u8>,
        json: Option<Vec<u8>>,
    },
    SendRaw {
        channel: Option<String>,
        bytes: Vec<u8>,
        decodable: bool,
        source: String,
    },
    ExpectAgentState {
        module: String,
        field: String,
        value: String,
        substring: bool,
    },
    SleepMs(u64),
    ExpectReply {
        matcher: String,
    },
    Disconnect,
    Reconnect,
}

impl ScriptStep {
    /// Step name as written in the file.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ExpectClientRegister { .. } => "expect_client_register",
            Self::SendFixture { .. } => "send_fixture",
            Self::SendRaw { .. } => "send_raw",
            Self::ExpectAgentState { .. } => "expect_agent_state",
            Self::SleepMs(_) => "sleep_ms",
            Self::ExpectReply { .. } => "expect_reply",
            Self::Disconnect => "disconnect",
            Self::Reconnect => "reconnect",
        }
    }

    /// Name plus its argument, for PASS/FAIL lines.
    pub fn label(&self) -> String {
        match self {
            Self::ExpectClientRegister { channels, handshake, .. } => {
                format!("expect_client_register channels={} handshake={handshake}", channels.len())
            }
            Self::SendFixture {
                module,
                case,
                encoding,
                ..
            } => format!("send_fixture {module}/{case} ({})", encoding.as_str()),
            Self::SendRaw { source, bytes, .. } => {
                format!("send_raw {source} ({} bytes)", bytes.len())
            }
            Self::ExpectAgentState {
                module,
                field,
                value,
                substring,
            } => format!(
                "expect_agent_state {module} {field}={}{value}",
                if *substring { "~" } else { "" }
            ),
            Self::SleepMs(ms) => format!("sleep_ms {ms}"),
            Self::ExpectReply { matcher } => format!("expect_reply {matcher}"),
            Self::Disconnect => "disconnect".to_string(),
            Self::Reconnect => "reconnect".to_string(),
        }
    }
}

/// A loaded scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioScript {
    pub name: String,
    pub description: String,
    pub source: PathBuf,
    pub steps: Vec<ScriptStep>,
}

/// Load and validate a scenario file.
pub fn load_script(path: &Path) -> Result<ScenarioScript, ScenarioError> {
    let metadata = std::fs::metadata(path)
        .map_err(|e| ScenarioError::Io(format!("{}: {e}", path.display())))?;
    if !metadata.is_file() {
        return Err(ScenarioError::Io(format!(
            "{}: not a file",
            path.display()
        )));
    }
    if metadata.len() as usize > MAX_SCENARIO_FILE_BYTES {
        return Err(ScenarioError::ScriptTooLarge(metadata.len() as usize));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| ScenarioError::Io(format!("{}: {e}", path.display())))?;
    parse_script(path, &text)
}

/// Parse a scenario from text. `path` only anchors fixture/raw file lookups and
/// the default scenario name.
pub fn parse_script(path: &Path, text: &str) -> Result<ScenarioScript, ScenarioError> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| ScenarioError::InvalidJson(e.to_string()))?;
    let object = value
        .as_object()
        .ok_or_else(|| ScenarioError::InvalidJson("top level is not an object".into()))?;
    for key in object.keys() {
        if !matches!(key.as_str(), "name" | "description" | "steps") {
            return Err(ScenarioError::UnknownField {
                step: 0,
                step_name: "scenario".into(),
                field: key.clone(),
            });
        }
    }
    let name = match object.get("name") {
        Some(Value::String(name)) if !name.trim().is_empty() => name.trim().to_string(),
        Some(Value::String(_)) => return Err(ScenarioError::BadValue {
            step: 0,
            step_name: "scenario".into(),
            field: "name",
            reason: "is empty".into(),
        }),
        Some(_) => {
            return Err(ScenarioError::BadValue {
                step: 0,
                step_name: "scenario".into(),
                field: "name",
                reason: "is not a string".into(),
            })
        }
        None => path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "scenario".to_string()),
    };
    let description = match object.get("description") {
        Some(Value::String(text)) => text.clone(),
        Some(_) => {
            return Err(ScenarioError::BadValue {
                step: 0,
                step_name: "scenario".into(),
                field: "description",
                reason: "is not a string".into(),
            })
        }
        None => String::new(),
    };
    let raw_steps = object
        .get("steps")
        .ok_or_else(|| ScenarioError::MissingField {
            step: 0,
            step_name: "scenario".into(),
            field: "steps",
        })?;
    let raw_steps = raw_steps
        .as_array()
        .ok_or_else(|| ScenarioError::BadValue {
            step: 0,
            step_name: "scenario".into(),
            field: "steps",
            reason: "is not an array".into(),
        })?;
    if raw_steps.is_empty() {
        return Err(ScenarioError::BadValue {
            step: 0,
            step_name: "scenario".into(),
            field: "steps",
            reason: "is empty (a scenario needs at least one step)".into(),
        });
    }
    if raw_steps.len() > MAX_SCENARIO_STEPS {
        return Err(ScenarioError::TooManySteps(raw_steps.len()));
    }

    let fixture_root = fixture_root(path)?;
    let scenario_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut budget = 0usize;
    let mut steps = Vec::with_capacity(raw_steps.len());
    for (index, raw) in raw_steps.iter().enumerate() {
        steps.push(parse_step(
            index + 1,
            raw,
            scenario_dir,
            &fixture_root,
            &mut budget,
        )?);
    }
    Ok(ScenarioScript {
        name,
        description,
        source: path.to_path_buf(),
        steps,
    })
}

fn parse_step(
    index: usize,
    raw: &Value,
    scenario_dir: &Path,
    fixture_root: &Path,
    budget: &mut usize,
) -> Result<ScriptStep, ScenarioError> {
    let object = raw.as_object().ok_or_else(|| ScenarioError::BadValue {
        step: index,
        step_name: "step".into(),
        field: "step",
        reason: "is not an object".into(),
    })?;
    let (step_name, fields, terse) = match object.get("step").and_then(Value::as_str) {
        Some(name) => {
            if !is_known_step(name) {
                return Err(ScenarioError::UnknownStep {
                    step: index,
                    name: name.to_string(),
                });
            }
            let mut fields = object.clone();
            fields.remove("step");
            (name.to_string(), fields, None)
        }
        None if object.len() == 1 => {
            let (key, arg) = object.iter().next().expect("len == 1");
            if !is_known_step(key) {
                return Err(ScenarioError::UnknownStep {
                    step: index,
                    name: key.clone(),
                });
            }
            (key.clone(), Map::new(), Some(arg.clone()))
        }
        None => {
            return Err(ScenarioError::BadValue {
                step: index,
                step_name: "step".into(),
                field: "step",
                reason: "missing step name (terse form must have exactly one key)".into(),
            })
        }
    };

    match step_name.as_str() {
        "expect_client_register" => {
            check_fields(index, &step_name, &fields, &["channels", "handshake", "intersection"])?;
            let channels = match fields.get("channels") {
                Some(value) => parse_channel_list(index, &step_name, "channels", value)?,
                None => SUPPORTED_CHANNELS.iter().map(|c| c.to_string()).collect(),
            };
            let handshake = match fields.get("handshake") {
                Some(value) => value.as_bool().ok_or_else(|| {
                    bad(index, &step_name, "handshake", "is not a bool")
                })?,
                None => true,
            };
            let expect_intersection = match fields.get("intersection") {
                Some(value) => Some(parse_channel_list(index, &step_name, "intersection", value)?),
                None => None,
            };
            match terse {
                None | Some(Value::Bool(true)) => {}
                Some(other) => {
                    return Err(bad(
                        index,
                        &step_name,
                        "step",
                        format!("terse form takes `true`, got {other}"),
                    ))
                }
            }
            let payload_len: usize = channels.iter().map(|c| c.len() + 1).sum::<usize>() - 1;
            if payload_len > crate::MAX_REGISTER_BYTES {
                return Err(bad(
                    index,
                    &step_name,
                    "channels",
                    format!("REGISTER payload would be {payload_len} bytes"),
                ));
            }
            Ok(ScriptStep::ExpectClientRegister {
                channels,
                handshake,
                expect_intersection,
            })
        }
        "send_fixture" => {
            check_fields(index, &step_name, &fields, &["fixture", "encoding"])?;
            let fixture = match terse {
                Some(Value::String(text)) => text.clone(),
                Some(other) => {
                    return Err(bad(
                        index,
                        &step_name,
                        "fixture",
                        format!("terse form takes a string, got {other}"),
                    ))
                }
                None => string_field(index, &step_name, &fields, "fixture")?,
            };
            let encoding = match fields.get("encoding") {
                Some(value) => {
                    let text = value.as_str().ok_or_else(|| {
                        bad(index, &step_name, "encoding", "is not a string")
                    })?;
                    FixtureEncoding::parse(text).ok_or_else(|| {
                        bad(
                            index,
                            &step_name,
                            "encoding",
                            format!("unknown encoding '{text}' (auto|binary|json)"),
                        )
                    })?
                }
                None => FixtureEncoding::Auto,
            };
            let (module, case) = split_fixture(index, &step_name, &fixture)?;
            let binary_path = fixture_root.join(&module).join(format!("{case}.bin"));
            let binary = read_bounded(
                index,
                &step_name,
                "fixture",
                &binary_path,
                MAX_PLUGIN_PAYLOAD,
                budget,
            )?;
            let json_path = fixture_root.join(&module).join(format!("{case}.json"));
            let json = if json_path.is_file() {
                Some(read_bounded(
                    index,
                    &step_name,
                    "fixture",
                    &json_path,
                    MAX_JSON_BYTES,
                    budget,
                )?)
            } else {
                None
            };
            Ok(ScriptStep::SendFixture {
                module,
                case,
                encoding,
                binary,
                json,
            })
        }
        "send_raw" => {
            check_fields(index, &step_name, &fields, &["hex", "file", "channel", "decodable"])?;
            let channel = match fields.get("channel") {
                Some(value) => Some(validate_name(
                    index,
                    &step_name,
                    "channel",
                    value.as_str().ok_or_else(|| {
                        bad(index, &step_name, "channel", "is not a string")
                    })?,
                )?),
                None => None,
            };
            let decodable = match fields.get("decodable") {
                Some(value) => value.as_bool().ok_or_else(|| {
                    bad(index, &step_name, "decodable", "is not a bool")
                })?,
                None => true,
            };
            let hex = fields.get("hex").and_then(Value::as_str);
            let file = fields.get("file").and_then(Value::as_str);
            if hex.is_some() && file.is_some() {
                return Err(bad(
                    index,
                    &step_name,
                    "hex",
                    "give exactly one of `hex` or `file`",
                ));
            }
            let (bytes, source) = match (hex, file, terse) {
                (Some(text), _, None) => (parse_hex(index, &step_name, text)?, "hex".to_string()),
                (_, Some(text), None) => {
                    let path = resolve_file(scenario_dir, fixture_root, text);
                    let bytes = read_bounded(
                        index,
                        &step_name,
                        "file",
                        &path,
                        MAX_PLUGIN_PAYLOAD,
                        budget,
                    )?;
                    (bytes, path.display().to_string())
                }
                (None, None, Some(Value::String(text))) => {
                    let text = text.trim();
                    if let Some(rest) = text.strip_prefix("hex:") {
                        (parse_hex(index, &step_name, rest)?, "hex".to_string())
                    } else if let Some(rest) = text.strip_prefix("file:") {
                        let path = resolve_file(scenario_dir, fixture_root, rest);
                        let bytes = read_bounded(
                            index,
                            &step_name,
                            "file",
                            &path,
                            MAX_PLUGIN_PAYLOAD,
                            budget,
                        )?;
                        (bytes, path.display().to_string())
                    } else if looks_like_hex(text) {
                        (parse_hex(index, &step_name, text)?, "hex".to_string())
                    } else {
                        let path = resolve_file(scenario_dir, fixture_root, text);
                        let bytes = read_bounded(
                            index,
                            &step_name,
                            "file",
                            &path,
                            MAX_PLUGIN_PAYLOAD,
                            budget,
                        )?;
                        (bytes, path.display().to_string())
                    }
                }
                (None, None, Some(other)) => {
                    return Err(bad(
                        index,
                        &step_name,
                        "step",
                        format!("terse form takes a hex string or path, got {other}"),
                    ))
                }
                (None, None, None) => {
                    return Err(ScenarioError::MissingField {
                        step: index,
                        step_name: step_name.clone(),
                        field: "hex",
                    })
                }
                _ => {
                    return Err(bad(
                        index,
                        &step_name,
                        "hex",
                        "give exactly one of `hex` or `file`",
                    ))
                }
            };
            Ok(ScriptStep::SendRaw {
                channel,
                bytes,
                decodable,
                source,
            })
        }
        "expect_agent_state" => {
            check_fields(index, &step_name, &fields, &["module", "assert"])?;
            let (module, assertion) = match terse {
                Some(Value::String(text)) => {
                    let (module, assertion) = text.split_once(' ').ok_or_else(|| {
                        bad(
                            index,
                            &step_name,
                            "assert",
                            "expected `<module> <field>=<value>`",
                        )
                    })?;
                    (module.trim().to_string(), assertion.trim().to_string())
                }
                Some(other) => {
                    return Err(bad(
                        index,
                        &step_name,
                        "assert",
                        format!("terse form takes `<module> <field>=<value>`, got {other}"),
                    ))
                }
                None => (
                    string_field(index, &step_name, &fields, "module")?,
                    string_field(index, &step_name, &fields, "assert")?,
                ),
            };
            let module = module.to_ascii_lowercase();
            if !KNOWN_MODULES.contains(&module.as_str()) {
                return Err(bad(
                    index,
                    &step_name,
                    "module",
                    format!("unknown module '{module}'"),
                ));
            }
            let (field, value) = assertion.split_once('=').ok_or_else(|| {
                bad(
                    index,
                    &step_name,
                    "assert",
                    "expected `<field>=<value>`",
                )
            })?;
            let field = field.trim();
            if field.is_empty() || !field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(bad(
                    index,
                    &step_name,
                    "assert",
                    format!("bad field name '{field}'"),
                ));
            }
            let value = value.trim().to_string();
            let substring = value.starts_with('~');
            let value = if substring { value[1..].to_string() } else { value };
            Ok(ScriptStep::ExpectAgentState {
                module,
                field: field.to_string(),
                value,
                substring,
            })
        }
        "sleep_ms" => {
            check_fields(index, &step_name, &fields, &["ms"])?;
            let ms = match terse {
                Some(Value::Number(number)) => number.as_u64(),
                Some(Value::String(text)) => text.parse::<u64>().ok(),
                Some(other) => {
                    return Err(bad(
                        index,
                        &step_name,
                        "ms",
                        format!("terse form takes a number, got {other}"),
                    ))
                }
                None => match fields.get("ms") {
                    Some(Value::Number(number)) => number.as_u64(),
                    Some(Value::String(text)) => text.parse::<u64>().ok(),
                    Some(_) => None,
                    None => {
                        return Err(ScenarioError::MissingField {
                            step: index,
                            step_name: step_name.clone(),
                            field: "ms",
                        })
                    }
                },
            }
            .ok_or_else(|| bad(index, &step_name, "ms", "is not a non-negative integer"))?;
            if ms > MAX_SCENARIO_SLEEP_MS {
                return Err(bad(
                    index,
                    &step_name,
                    "ms",
                    format!("{ms} exceeds cap {MAX_SCENARIO_SLEEP_MS}"),
                ));
            }
            Ok(ScriptStep::SleepMs(ms))
        }
        "expect_reply" => {
            check_fields(index, &step_name, &fields, &["type"])?;
            let matcher = match terse {
                Some(Value::String(text)) => text.trim().to_string(),
                Some(other) => {
                    return Err(bad(
                        index,
                        &step_name,
                        "type",
                        format!("terse form takes a string, got {other}"),
                    ))
                }
                None => string_field(index, &step_name, &fields, "type")?,
            };
            if matcher.is_empty() || matcher.len() > 160 {
                return Err(bad(
                    index,
                    &step_name,
                    "type",
                    "must be 1..=160 characters",
                ));
            }
            Ok(ScriptStep::ExpectReply { matcher })
        }
        "disconnect" => {
            check_fields(index, &step_name, &fields, &[])?;
            match terse {
                None | Some(Value::Bool(true)) => Ok(ScriptStep::Disconnect),
                Some(other) => Err(bad(
                    index,
                    &step_name,
                    "step",
                    format!("terse form takes `true`, got {other}"),
                )),
            }
        }
        "reconnect" => {
            check_fields(index, &step_name, &fields, &[])?;
            match terse {
                None | Some(Value::Bool(true)) => Ok(ScriptStep::Reconnect),
                Some(other) => Err(bad(
                    index,
                    &step_name,
                    "step",
                    format!("terse form takes `true`, got {other}"),
                )),
            }
        }
        other => Err(ScenarioError::UnknownStep {
            step: index,
            name: other.to_string(),
        }),
    }
}

fn is_known_step(name: &str) -> bool {
    matches!(
        name,
        "expect_client_register"
            | "send_fixture"
            | "send_raw"
            | "expect_agent_state"
            | "sleep_ms"
            | "expect_reply"
            | "disconnect"
            | "reconnect"
    )
}

fn check_fields(
    index: usize,
    step_name: &str,
    fields: &Map<String, Value>,
    allowed: &[&str],
) -> Result<(), ScenarioError> {
    for key in fields.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ScenarioError::UnknownField {
                step: index,
                step_name: step_name.to_string(),
                field: key.clone(),
            });
        }
    }
    Ok(())
}

fn string_field(
    index: usize,
    step_name: &str,
    fields: &Map<String, Value>,
    field: &'static str,
) -> Result<String, ScenarioError> {
    match fields.get(field) {
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        Some(Value::String(_)) => Err(bad(index, step_name, field, "is empty")),
        Some(_) => Err(bad(index, step_name, field, "is not a string")),
        None => Err(ScenarioError::MissingField {
            step: index,
            step_name: step_name.to_string(),
            field,
        }),
    }
}

fn parse_channel_list(
    index: usize,
    step_name: &str,
    field: &'static str,
    value: &Value,
) -> Result<Vec<String>, ScenarioError> {
    let items = value
        .as_array()
        .ok_or_else(|| bad(index, step_name, field, "is not an array"))?;
    if items.len() > 32 {
        return Err(bad(
            index,
            step_name,
            field,
            format!("{} entries exceeds cap 32", items.len()),
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| bad(index, step_name, field, "entry is not a string"))?;
        out.push(validate_name(index, step_name, field, text)?);
    }
    if out.is_empty() {
        return Err(bad(index, step_name, field, "is empty"));
    }
    Ok(out)
}

fn validate_name(
    index: usize,
    step_name: &str,
    field: &'static str,
    text: &str,
) -> Result<String, ScenarioError> {
    if text.is_empty() || text.len() > MAX_NAME_LEN {
        return Err(bad(
            index,
            step_name,
            field,
            format!("must be 1..={MAX_NAME_LEN} characters"),
        ));
    }
    if text.contains('\0') || text.chars().any(|c| c.is_control()) {
        return Err(bad(index, step_name, field, "contains a control character"));
    }
    Ok(text.to_string())
}

fn split_fixture(
    index: usize,
    step_name: &str,
    fixture: &str,
) -> Result<(String, String), ScenarioError> {
    let (module, case) = fixture.split_once('/').ok_or_else(|| {
        bad(
            index,
            step_name,
            "fixture",
            format!("'{fixture}' is not `<module>/<case>`"),
        )
    })?;
    for part in [module, case] {
        if part.is_empty()
            || part.len() > MAX_NAME_LEN
            || !part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(bad(
                index,
                step_name,
                "fixture",
                format!("'{part}' is not a plain module/case name"),
            ));
        }
    }
    if case.contains('/') {
        return Err(bad(index, step_name, "fixture", "has more than one '/'"));
    }
    Ok((module.to_string(), case.to_string()))
}

fn bad(
    step: usize,
    step_name: &str,
    field: &'static str,
    reason: impl Into<String>,
) -> ScenarioError {
    ScenarioError::BadValue {
        step,
        step_name: step_name.to_string(),
        field,
        reason: reason.into(),
    }
}

fn fixture_root(scenario_path: &Path) -> Result<PathBuf, ScenarioError> {
    let dir = scenario_path.parent().unwrap_or_else(|| Path::new("."));
    let mut candidates = vec![dir.join("fixtures"), dir.join("../fixtures")];
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures"));
    candidates.push(PathBuf::from("fixtures"));
    for candidate in candidates {
        if candidate.join("index.json").is_file() {
            return Ok(candidate);
        }
    }
    Err(ScenarioError::Io(format!(
        "fixtures directory not found next to {} (looked for index.json)",
        scenario_path.display()
    )))
}

fn resolve_file(scenario_dir: &Path, fixture_root: &Path, text: &str) -> PathBuf {
    let candidate = PathBuf::from(text);
    if candidate.is_absolute() {
        return candidate;
    }
    for base in [scenario_dir, fixture_root, Path::new(".")] {
        let path = base.join(text);
        if path.is_file() {
            return path;
        }
    }
    scenario_dir.join(text)
}

fn read_bounded(
    index: usize,
    step_name: &str,
    field: &'static str,
    path: &Path,
    cap: usize,
    budget: &mut usize,
) -> Result<Vec<u8>, ScenarioError> {
    let metadata = std::fs::metadata(path)
        .map_err(|e| bad(index, step_name, field, format!("{}: {e}", path.display())))?;
    if !metadata.is_file() {
        return Err(bad(
            index,
            step_name,
            field,
            format!("{}: not a file", path.display()),
        ));
    }
    if metadata.len() as usize > cap {
        return Err(bad(
            index,
            step_name,
            field,
            format!("{} is {} bytes, cap {cap}", path.display(), metadata.len()),
        ));
    }
    *budget += metadata.len() as usize;
    if *budget > MAX_SCENARIO_BYTES {
        return Err(ScenarioError::ScriptTooLarge(*budget));
    }
    std::fs::read(path).map_err(|e| bad(index, step_name, field, format!("{}: {e}", path.display())))
}

fn looks_like_hex(text: &str) -> bool {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .collect();
    let cleaned = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
        .unwrap_or(&cleaned);
    !cleaned.is_empty()
        && cleaned.len() % 2 == 0
        && cleaned.chars().all(|c| c.is_ascii_hexdigit())
}

fn parse_hex(index: usize, step_name: &str, text: &str) -> Result<Vec<u8>, ScenarioError> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .collect();
    let cleaned = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
        .unwrap_or(&cleaned);
    if cleaned.is_empty() {
        return Err(bad(index, step_name, "hex", "is empty"));
    }
    if cleaned.len() % 2 != 0 {
        return Err(bad(index, step_name, "hex", "has an odd number of digits"));
    }
    if cleaned.len() / 2 > MAX_PLUGIN_PAYLOAD {
        return Err(bad(
            index,
            step_name,
            "hex",
            format!(
                "{} bytes exceeds transport cap {MAX_PLUGIN_PAYLOAD}",
                cleaned.len() / 2
            ),
        ));
    }
    let bytes = cleaned.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks(2) {
        let hi = hex_digit(chunk[0]).ok_or_else(|| bad(index, step_name, "hex", "non-hex digit"))?;
        let lo = hex_digit(chunk[1]).ok_or_else(|| bad(index, step_name, "hex", "non-hex digit"))?;
        out.push(hi << 4 | lo);
    }
    Ok(out)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
