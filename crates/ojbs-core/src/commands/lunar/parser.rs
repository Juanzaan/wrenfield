//! Lunar-style parsers: slash-prefixed client commands and the bang-prefixed SkyBlock
//! chat-command pack.
//!
//! Tokenising is whitespace only (no quoting), command literals match case-sensitively,
//! a greedy argument consumes the rest of the line and is terminal, and any token left
//! after the declared arguments is an error.
//!
//! The `EventCommand` first-space quirk (the command token is split only when the space
//! index is greater than 2) is not modelled: no shipped command has a one-character name.

use std::fmt;

use super::model::{
    ArgKind, ArgSpec, ArgValue, BoundArg, CommandDef, Invocation, SkyblockCommandDef,
    Subcommand, COMMAND_PREFIX,
};

/// Outcome of parsing one Lunar client-command line.
#[derive(Debug, Clone, PartialEq)]
pub enum LunarParse {
    /// Not addressed to the client-command registry (no prefix, or nothing after it).
    NotACommand,
    /// Slash command whose name is not registered; it belongs to the server.
    Unknown { name: String },
    /// Name matched but the arguments did not.
    Error {
        command: String,
        error: LunarParseError,
    },
    /// Fully parsed and ready to dispatch.
    Invocation(Invocation),
}

/// Why a matched command failed to parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LunarParseError {
    MissingArgument {
        name: &'static str,
        kind: ArgKind,
    },
    MissingSubcommand,
    UnknownSubcommand {
        token: String,
    },
    InvalidInteger {
        token: String,
    },
    InvalidDouble {
        token: String,
    },
    InvalidDuration {
        token: String,
    },
    UnknownEnumValue {
        token: String,
        allowed: &'static [&'static str],
    },
    TooManyArguments {
        extra: usize,
    },
}

impl fmt::Display for LunarParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LunarParseError::MissingArgument { name, kind } => {
                write!(f, "missing {} argument <{name}>", kind.label())
            }
            LunarParseError::MissingSubcommand => f.write_str("missing subcommand"),
            LunarParseError::UnknownSubcommand { token } => {
                write!(f, "unknown subcommand '{token}'")
            }
            LunarParseError::InvalidInteger { token } => {
                write!(f, "expected an integer, got '{token}'")
            }
            LunarParseError::InvalidDouble { token } => {
                write!(f, "expected a double, got '{token}'")
            }
            LunarParseError::InvalidDuration { token } => {
                write!(f, "expected a duration, got '{token}'")
            }
            LunarParseError::UnknownEnumValue { token, allowed } => {
                write!(f, "expected one of {}, got '{token}'", allowed.join("|"))
            }
            LunarParseError::TooManyArguments { extra } => {
                write!(f, "{extra} unexpected argument(s)")
            }
        }
    }
}

impl std::error::Error for LunarParseError {}

/// Parses `line` against `commands` with the fixed `/` prefix.
pub fn parse(commands: &[CommandDef], line: &str) -> LunarParse {
    let Some(body) = line.strip_prefix(COMMAND_PREFIX) else {
        return LunarParse::NotACommand;
    };
    let mut rest = body;
    let Some(name) = next_token(&mut rest) else {
        return LunarParse::NotACommand;
    };
    let Some(def) = commands.iter().find(|def| def.matches(name)) else {
        return LunarParse::Unknown {
            name: name.to_string(),
        };
    };
    let mut path = Vec::new();
    let mut args = Vec::new();
    match parse_level(
        def.args,
        def.subcommands,
        &mut rest,
        &mut path,
        &mut args,
    ) {
        Ok(()) => LunarParse::Invocation(Invocation {
            command: def.name,
            matched: name.to_string(),
            path,
            args,
            raw: body.trim().to_string(),
        }),
        Err(error) => LunarParse::Error {
            command: def.name.to_string(),
            error,
        },
    }
}

/// Consumes the next whitespace-delimited token, leaving the rest (starting at the
/// following whitespace) in `rest`.
pub(crate) fn next_token<'a>(rest: &mut &'a str) -> Option<&'a str> {
    let trimmed = rest.trim_start();
    if trimmed.is_empty() {
        *rest = "";
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(index) => {
            let token = &trimmed[..index];
            *rest = &trimmed[index..];
            Some(token)
        }
        None => {
            *rest = "";
            Some(trimmed)
        }
    }
}

/// Walks a subcommand tree until a level with plain arguments, then parses those.
fn parse_level(
    args: &[ArgSpec],
    subcommands: &[Subcommand],
    rest: &mut &str,
    path: &mut Vec<&'static str>,
    out: &mut Vec<BoundArg>,
) -> Result<(), LunarParseError> {
    if !subcommands.is_empty() {
        let token = next_token(rest).ok_or(LunarParseError::MissingSubcommand)?;
        let sub = subcommands
            .iter()
            .find(|sub| sub.name == token)
            .ok_or_else(|| LunarParseError::UnknownSubcommand {
                token: token.to_string(),
            })?;
        path.push(sub.name);
        return parse_level(sub.args, sub.subcommands, rest, path, out);
    }
    parse_args(args, rest, out)
}

/// Parses a linear argument list out of `rest`.
pub(crate) fn parse_args(
    args: &[ArgSpec],
    rest: &mut &str,
    out: &mut Vec<BoundArg>,
) -> Result<(), LunarParseError> {
    for spec in args {
        if spec.kind == ArgKind::Greedy {
            let tail = rest.trim();
            if tail.is_empty() {
                if spec.required {
                    return Err(LunarParseError::MissingArgument {
                        name: spec.name,
                        kind: spec.kind,
                    });
                }
                break;
            }
            out.push(BoundArg {
                name: spec.name,
                kind: spec.kind,
                value: ArgValue::Greedy(tail.to_string()),
            });
            *rest = "";
            continue;
        }
        let Some(token) = next_token(rest) else {
            if spec.required {
                return Err(LunarParseError::MissingArgument {
                    name: spec.name,
                    kind: spec.kind,
                });
            }
            continue;
        };
        out.push(BoundArg {
            name: spec.name,
            kind: spec.kind,
            value: parse_value(spec, token)?,
        });
    }
    let leftover = rest.trim();
    if !leftover.is_empty() {
        return Err(LunarParseError::TooManyArguments {
            extra: leftover.split_whitespace().count(),
        });
    }
    Ok(())
}

fn parse_value(spec: &ArgSpec, token: &str) -> Result<ArgValue, LunarParseError> {
    match spec.kind {
        ArgKind::String => Ok(ArgValue::Str(token.to_string())),
        // Greedy is consumed before this point.
        ArgKind::Greedy => Ok(ArgValue::Greedy(token.to_string())),
        ArgKind::Int => token
            .parse::<i32>()
            .map(ArgValue::Int)
            .map_err(|_| LunarParseError::InvalidInteger {
                token: token.to_string(),
            }),
        ArgKind::Double => token
            .parse::<f64>()
            .map(ArgValue::Double)
            .map_err(|_| LunarParseError::InvalidDouble {
                token: token.to_string(),
            }),
        ArgKind::Duration => parse_duration(token).map(ArgValue::Duration),
        ArgKind::Player => Ok(ArgValue::Player(token.to_string())),
        ArgKind::Enum => spec
            .suggestions
            .iter()
            .copied()
            .find(|value| *value == token)
            .map(ArgValue::Enum)
            .ok_or_else(|| LunarParseError::UnknownEnumValue {
                token: token.to_string(),
                allowed: spec.suggestions,
            }),
    }
}

/// Parses a duration token into milliseconds.
///
/// A bare number is seconds **[INFERRED]** from the `s/m/h/d` suffix set; suffixes are
/// case-sensitive. Overflow and empty numbers are rejected.
pub fn parse_duration(token: &str) -> Result<u64, LunarParseError> {
    let (number, unit) = match token.char_indices().last() {
        Some((index, 's')) => (&token[..index], 1_000u64),
        Some((index, 'm')) => (&token[..index], 60_000u64),
        Some((index, 'h')) => (&token[..index], 3_600_000u64),
        Some((index, 'd')) => (&token[..index], 86_400_000u64),
        _ => (token, 1_000u64),
    };
    let invalid = || LunarParseError::InvalidDuration {
        token: token.to_string(),
    };
    if number.is_empty() {
        return Err(invalid());
    }
    let value: u64 = number.parse().map_err(|_| invalid())?;
    value.checked_mul(unit).ok_or_else(invalid)
}

/// Outcome of parsing one SkyBlock chat-command line.
#[derive(Debug, Clone, PartialEq)]
pub enum SkyblockParse {
    NotACommand,
    Unknown { name: String },
    Error {
        command: String,
        error: LunarParseError,
    },
    Invocation(SkyblockInvocation),
}

/// A parsed SkyBlock chat command.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyblockInvocation {
    pub command: &'static str,
    /// Name or alias as typed.
    pub matched: String,
    /// The alias's override or the command's own action.
    pub action: super::action::SkyblockAction,
    pub args: Vec<BoundArg>,
    /// The line after the prefix, trimmed.
    pub raw: String,
}

impl SkyblockInvocation {
    pub fn arg(&self, name: &str) -> Option<&BoundArg> {
        self.args.iter().find(|arg| arg.name == name)
    }

    pub fn string(&self, name: &str) -> Option<&str> {
        match &self.arg(name)?.value {
            ArgValue::Str(value)
            | ArgValue::Greedy(value)
            | ArgValue::Player(value) => Some(value.as_str()),
            ArgValue::Enum(value) => Some(value),
            _ => None,
        }
    }

    pub fn int(&self, name: &str) -> Option<i32> {
        match self.arg(name)?.value {
            ArgValue::Int(value) => Some(value),
            _ => None,
        }
    }
}

/// Parses `line` against the SkyBlock pack. The first token is lowercased before
/// matching, so names and aliases are case-insensitive.
pub fn parse_skyblock(
    commands: &[SkyblockCommandDef],
    prefix: char,
    line: &str,
) -> SkyblockParse {
    let Some(body) = line.strip_prefix(prefix) else {
        return SkyblockParse::NotACommand;
    };
    let mut rest = body;
    let Some(name) = next_token(&mut rest) else {
        return SkyblockParse::NotACommand;
    };
    let lower = name.to_ascii_lowercase();
    let Some(def) = commands.iter().find(|def| def.matches(&lower)) else {
        return SkyblockParse::Unknown {
            name: name.to_string(),
        };
    };
    let action = def
        .alias_action(&lower)
        .unwrap_or(def.action);
    let mut args = Vec::new();
    match parse_args(def.args, &mut rest, &mut args) {
        Ok(()) => SkyblockParse::Invocation(SkyblockInvocation {
            command: def.name,
            matched: name.to_string(),
            action,
            args,
            raw: body.trim().to_string(),
        }),
        Err(error) => SkyblockParse::Error {
            command: def.name.to_string(),
            error,
        },
    }
}
