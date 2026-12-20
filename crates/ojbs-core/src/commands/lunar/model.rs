//! Shared data model for the Lunar client-command port.
//!
//! Lunar's framework is a literal command name followed by either a linear list of
//! typed arguments or a tree of literal subcommands. [`ArgSpec`], [`Subcommand`] and
//! [`CommandDef`] describe that shape as plain `static` data ([`super::catalog`]);
//! [`Invocation`] is what the parser ([`super::parser`]) produces once a line matches.

use super::action::{LunarAction, SkyblockAction};

/// Prefix that marks a Lunar client command line.
pub const COMMAND_PREFIX: char = '/';
/// Default prefix of the SkyBlock chat-command pack.
pub const SKYBLOCK_COMMAND_PREFIX: char = '!';

/// One argument type in Lunar's command framework.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArgKind {
    /// A single whitespace-delimited token.
    String,
    /// The rest of the line; always the terminal argument.
    Greedy,
    /// A signed 32-bit integer.
    Int,
    /// A 64-bit floating point number.
    Double,
    /// A count with an optional `s`/`m`/`h`/`d` suffix, bound as milliseconds.
    Duration,
    /// A player name token; resolution against the tab list happens in the caller.
    Player,
    /// One of the values in [`ArgSpec::suggestions`], matched exactly.
    Enum,
}

impl ArgKind {
    /// Short name used in parse errors and debug output.
    pub const fn label(self) -> &'static str {
        match self {
            ArgKind::String => "string",
            ArgKind::Greedy => "greedy string",
            ArgKind::Int => "integer",
            ArgKind::Double => "double",
            ArgKind::Duration => "duration",
            ArgKind::Player => "player",
            ArgKind::Enum => "enum",
        }
    }
}

/// One argument in a command or subcommand definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArgSpec {
    /// Name shown in usage text and carried by the bound argument.
    pub name: &'static str,
    pub kind: ArgKind,
    /// Required arguments must be present; optional ones may be omitted from the tail.
    pub required: bool,
    /// Static tab-completion values. `Enum` matches exactly against these; other kinds
    /// may still suggest them (for example the `remove|whitelist` words of `lcitem`).
    pub suggestions: &'static [&'static str],
}

impl ArgSpec {
    pub const fn required(name: &'static str, kind: ArgKind) -> Self {
        Self {
            name,
            kind,
            required: true,
            suggestions: &[],
        }
    }

    pub const fn optional(name: &'static str, kind: ArgKind) -> Self {
        Self {
            name,
            kind,
            required: false,
            suggestions: &[],
        }
    }

    /// Required enum argument; `values` are both the accepted values and the suggestions.
    pub const fn choice(name: &'static str, values: &'static [&'static str]) -> Self {
        Self {
            name,
            kind: ArgKind::Enum,
            required: true,
            suggestions: values,
        }
    }

    /// Optional enum argument.
    pub const fn optional_choice(name: &'static str, values: &'static [&'static str]) -> Self {
        Self {
            name,
            kind: ArgKind::Enum,
            required: false,
            suggestions: values,
        }
    }

    /// Adds completion values to any argument kind.
    pub const fn suggesting(mut self, values: &'static [&'static str]) -> Self {
        self.suggestions = values;
        self
    }

    /// `<name>` when required, `[name]` when optional; enums render their value list.
    pub fn usage(&self) -> String {
        let inner = match self.kind {
            ArgKind::Enum => self.suggestions.join("|"),
            _ => self.name.to_string(),
        };
        if self.required {
            format!("<{inner}>")
        } else {
            format!("[{inner}]")
        }
    }
}

/// One literal subcommand, optionally with its own arguments and nested subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subcommand {
    pub name: &'static str,
    pub summary: &'static str,
    pub args: &'static [ArgSpec],
    pub subcommands: &'static [Subcommand],
}

impl Subcommand {
    pub const fn new(name: &'static str, summary: &'static str) -> Self {
        Self {
            name,
            summary,
            args: &[],
            subcommands: &[],
        }
    }

    pub const fn with_args(mut self, args: &'static [ArgSpec]) -> Self {
        self.args = args;
        self
    }

    pub const fn with_subcommands(mut self, subcommands: &'static [Subcommand]) -> Self {
        self.subcommands = subcommands;
        self
    }

    /// `name <arg> [arg]`; nested subcommands are not expanded.
    pub fn usage(&self) -> String {
        let mut out = self.name.to_string();
        for arg in self.args {
            out.push(' ');
            out.push_str(&arg.usage());
        }
        out
    }
}

/// Where a command definition came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandOrigin {
    /// Registered through the `ClientCommand` framework.
    Modern,
    /// Matched by a mod listening on `EventCommand`.
    Legacy,
}

/// Handler signature: a stub that turns a parsed invocation into a typed action.
pub type Handler = fn(&Invocation) -> LunarAction;

/// One client command: name, aliases, argument shape and the stub that runs it.
#[derive(Debug, Clone, Copy)]
pub struct CommandDef {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub origin: CommandOrigin,
    pub summary: &'static str,
    /// Full usage line as Lunar/lang writes it, including the leading prefix.
    pub usage: &'static str,
    pub args: &'static [ArgSpec],
    pub subcommands: &'static [Subcommand],
    /// Lang keys or literal feedback templates the command can print.
    pub feedback: &'static [&'static str],
    pub handler: Handler,
}

impl CommandDef {
    pub const fn new(
        name: &'static str,
        origin: CommandOrigin,
        summary: &'static str,
        usage: &'static str,
        handler: Handler,
    ) -> Self {
        Self {
            name,
            aliases: &[],
            origin,
            summary,
            usage,
            args: &[],
            subcommands: &[],
            feedback: &[],
            handler,
        }
    }

    pub const fn with_aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    pub const fn with_args(mut self, args: &'static [ArgSpec]) -> Self {
        self.args = args;
        self
    }

    pub const fn with_subcommands(mut self, subcommands: &'static [Subcommand]) -> Self {
        self.subcommands = subcommands;
        self
    }

    pub const fn with_feedback(mut self, feedback: &'static [&'static str]) -> Self {
        self.feedback = feedback;
        self
    }

    /// Exact, case-sensitive match against the name or one alias.
    pub fn matches(&self, name: &str) -> bool {
        self.name == name || self.aliases.iter().any(|alias| *alias == name)
    }
}

/// A parsed argument value.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgValue {
    Str(String),
    Greedy(String),
    Int(i32),
    Double(f64),
    /// Milliseconds.
    Duration(u64),
    Player(String),
    /// The exact enum value that matched.
    Enum(&'static str),
}

impl ArgValue {
    /// The value as plain text, for handlers that forward it.
    pub fn as_text(&self) -> String {
        match self {
            ArgValue::Str(value)
            | ArgValue::Greedy(value)
            | ArgValue::Player(value) => value.clone(),
            ArgValue::Enum(value) => (*value).to_string(),
            ArgValue::Int(value) => value.to_string(),
            ArgValue::Double(value) => value.to_string(),
            ArgValue::Duration(millis) => format!("{millis}ms"),
        }
    }
}

/// One argument bound to its spec.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundArg {
    pub name: &'static str,
    pub kind: ArgKind,
    pub value: ArgValue,
}

/// A fully parsed client command.
#[derive(Debug, Clone, PartialEq)]
pub struct Invocation {
    /// Canonical command name.
    pub command: &'static str,
    /// Name as typed (canonical name or alias).
    pub matched: String,
    /// Subcommand path, outermost first (`["metalDetector", "generate"]`).
    pub path: Vec<&'static str>,
    pub args: Vec<BoundArg>,
    /// The line after the prefix, trimmed.
    pub raw: String,
}

impl Invocation {
    pub fn arg(&self, name: &str) -> Option<&BoundArg> {
        self.args.iter().find(|arg| arg.name == name)
    }

    /// Text value of `name` for string, greedy, player and enum arguments.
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

    pub fn double(&self, name: &str) -> Option<f64> {
        match self.arg(name)?.value {
            ArgValue::Double(value) => Some(value),
            _ => None,
        }
    }

    pub fn duration(&self, name: &str) -> Option<u64> {
        match self.arg(name)?.value {
            ArgValue::Duration(millis) => Some(millis),
            _ => None,
        }
    }

    /// True when an argument was supplied at all (an enum flag such as `local`).
    pub fn flag(&self, name: &str) -> bool {
        self.arg(name).is_some()
    }

    /// All bound values as text, in order.
    pub fn args_text(&self) -> Vec<String> {
        self.args.iter().map(|arg| arg.value.as_text()).collect()
    }
}

/// One SkyBlock chat-command alias. Most aliases reuse the command's action; the
/// dungeon/Kuudra instance shortcuts (`f1`, `m7`, `t5`, ...) override it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkyblockAlias {
    pub name: &'static str,
    pub action: Option<SkyblockAction>,
}

impl SkyblockAlias {
    pub const fn plain(name: &'static str) -> Self {
        Self { name, action: None }
    }

    pub const fn with(name: &'static str, action: SkyblockAction) -> Self {
        Self {
            name,
            action: Some(action),
        }
    }
}

/// One command of the SkyBlock chat-command pack (`!` prefix by default).
#[derive(Debug, Clone, Copy)]
pub struct SkyblockCommandDef {
    pub name: &'static str,
    pub aliases: &'static [SkyblockAlias],
    pub summary: &'static str,
    pub args: &'static [ArgSpec],
    pub action: SkyblockAction,
}

impl SkyblockCommandDef {
    pub const fn new(
        name: &'static str,
        action: SkyblockAction,
        summary: &'static str,
    ) -> Self {
        Self {
            name,
            aliases: &[],
            summary,
            args: &[],
            action,
        }
    }

    pub const fn with_aliases(mut self, aliases: &'static [SkyblockAlias]) -> Self {
        self.aliases = aliases;
        self
    }

    pub const fn with_args(mut self, args: &'static [ArgSpec]) -> Self {
        self.args = args;
        self
    }

    /// Case-insensitive match against the name or one alias (callers pass lowercase).
    pub fn matches(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
            || self
                .aliases
                .iter()
                .any(|alias| alias.name.eq_ignore_ascii_case(name))
    }

    /// Action override carried by alias `name`, if it is one.
    pub fn alias_action(&self, name: &str) -> Option<SkyblockAction> {
        self.aliases
            .iter()
            .find(|alias| alias.name.eq_ignore_ascii_case(name))
            .and_then(|alias| alias.action)
    }
}
