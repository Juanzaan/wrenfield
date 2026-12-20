//! Client-side chat commands, intercepted before a chat line reaches the server.
//!
//! Pipeline: [`parse_command`] turns a chat line into a [`Command`], [`execute`] dispatches it
//! through [`CommandRegistry`] and returns a [`CommandOutcome`] for the caller to render.
//!
//! Parsing rules:
//! - The line must start with the [`CommandPrefix`] (default `.`), after leading whitespace.
//! - `..` (prefix twice) escapes: the line is literal chat, [`parse_command`] returns `None`
//!   and the caller should send it with one prefix character stripped. [`CommandPrefix::is_escaped`]
//!   is the check.
//! - Arguments split on whitespace; `"two words"` is one argument, `""` is one empty argument.
//!   An unterminated quote is not a command.
//! - At most [`MAX_ARGS`] arguments of [`MAX_ARG_CHARS`] characters each, and a raw line of at
//!   most [`MAX_RAW_CHARS`] characters (counted after trimming). Anything over is rejected.
//!
//! [`CommandContext`] is a pure in-memory model of the client state the commands touch. The
//! real `Config`, `WaypointStore` and HUD wiring lands later; `.config` is registered but
//! answers [`CommandOutcome::Invalid`] with "not wired yet" until then.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::modules;

/// Port of Lunar's own client-command framework (slash commands, legacy roots and the
/// SkyBlock bang pack). Kept beside the `ojbs` registry above; the two use different
/// prefixes and parsing rules.
pub mod lunar;

/// Most arguments a single command may carry (the command name is not counted).
pub const MAX_ARGS: usize = 8;
/// Longest accepted argument, in characters.
pub const MAX_ARG_CHARS: usize = 64;
/// Longest accepted raw line, in characters.
pub const MAX_RAW_CHARS: usize = 256;
/// How many ambiguous module candidates are named in an error reason.
pub const MAX_CANDIDATES_SHOWN: usize = 6;

/// Chat prefix that marks a line as a client command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandPrefix(pub char);

impl CommandPrefix {
    /// The stock prefix, `.`.
    pub const DOT: CommandPrefix = CommandPrefix('.');

    pub const fn new(prefix: char) -> Self {
        Self(prefix)
    }

    pub const fn as_char(self) -> char {
        self.0
    }

    /// True when `line` starts with the prefix twice, meaning it is escaped literal chat.
    pub fn is_escaped(self, line: &str) -> bool {
        let mut chars = line.trim_start().chars();
        chars.next() == Some(self.0) && chars.next() == Some(self.0)
    }
}

impl Default for CommandPrefix {
    fn default() -> Self {
        Self::DOT
    }
}

/// One parsed command: name without the prefix, arguments, and the trimmed raw line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub raw: String,
}

/// Parses `line` with the default `.` prefix.
pub fn parse_command(line: &str) -> Option<Command> {
    parse_command_with(CommandPrefix::default(), line)
}

/// Parses `line` with an explicit prefix. Returns `None` for non-commands, escaped lines and
/// lines that break a cap; see the module docs.
pub fn parse_command_with(prefix: CommandPrefix, line: &str) -> Option<Command> {
    let raw = line.trim();
    if raw.chars().count() > MAX_RAW_CHARS {
        return None;
    }
    if prefix.is_escaped(raw) {
        return None;
    }
    let rest = raw.strip_prefix(prefix.as_char())?;
    let mut tokens = tokenize(rest)?;
    if tokens.is_empty() {
        return None;
    }
    let name = tokens.remove(0);
    if name.chars().count() > MAX_ARG_CHARS
        || tokens.len() > MAX_ARGS
        || tokens.iter().any(|arg| arg.chars().count() > MAX_ARG_CHARS)
    {
        return None;
    }
    Some(Command {
        name,
        args: tokens,
        raw: raw.to_string(),
    })
}

/// Splits on whitespace, keeping quoted runs together. `None` on an unterminated quote.
fn tokenize(text: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    for ch in text.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            ch if ch.is_whitespace() && !in_quotes => {
                if has_token {
                    tokens.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            ch => {
                current.push(ch);
                has_token = true;
            }
        }
    }
    if in_quotes {
        return None;
    }
    if has_token {
        tokens.push(current);
    }
    Some(tokens)
}

/// What a command did, or why it did nothing. The agent renders this into chat/HUD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandOutcome {
    ToggleModule { id: String, enabled: Option<bool> },
    ListModules,
    Waypoint(WaypointCommand),
    Hud(Option<String>),
    Help,
    Unknown(String),
    Invalid { command: String, reason: String },
}

/// The waypoint sub-action that was performed; exactly one field is set per call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaypointCommand {
    pub add: Option<(String, i32, i32, i32)>,
    pub remove: Option<String>,
    pub list: bool,
}

/// In-memory stand-in for the client state commands mutate. The agent mirrors this from the
/// real `Config` / `WaypointStore` / HUD model later.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandContext {
    pub enabled: BTreeMap<String, bool>,
    pub waypoints: Vec<(String, i32, i32, i32)>,
    pub hud: BTreeMap<String, String>,
}

/// Handler signature every command in the dispatcher table implements.
type Handler = fn(&Command, &mut CommandContext) -> CommandOutcome;

struct Entry {
    usage: &'static str,
    summary: &'static str,
    handler: Handler,
}

/// Dispatcher table: command name (without the prefix) to handler. Help is generated from it,
/// so a command cannot be registered without appearing in `.help`, and vice versa.
pub struct CommandRegistry {
    entries: BTreeMap<&'static str, Entry>,
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandRegistry {
    /// Builds the table of every client command.
    pub fn new() -> Self {
        let mut entries = BTreeMap::new();
        let mut add =
            |name: &'static str, usage: &'static str, summary: &'static str, handler: Handler| {
                entries.insert(
                    name,
                    Entry {
                        usage,
                        summary,
                        handler,
                    },
                );
            };
        add(
            "toggle",
            "<module> [on|off]",
            "turn a module on or off, or list modules when no module is given",
            handle_toggle,
        );
        add(
            "waypoint",
            "add <name> <x> <y> <z> | remove <name> | list",
            "manage client waypoints",
            handle_waypoint,
        );
        add(
            "hud",
            "[element]",
            "list hud elements or focus one",
            handle_hud,
        );
        add("help", "", "show this command list", handle_help);
        add(
            "config",
            "",
            "edit module options (not wired yet)",
            handle_config,
        );
        Self { entries }
    }

    /// Runs `command` through the table. An unregistered name yields [`CommandOutcome::Unknown`].
    pub fn dispatch(&self, command: &Command, ctx: &mut CommandContext) -> CommandOutcome {
        let name = command.name.to_ascii_lowercase();
        match self.entries.get(name.as_str()) {
            Some(entry) => (entry.handler)(command, ctx),
            None => CommandOutcome::Unknown(command.name.clone()),
        }
    }

    /// Registered command names, sorted (the table is a `BTreeMap`).
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.entries.keys().copied()
    }

    /// Argument usage for `name`, or `None` when it is not registered.
    pub fn usage(&self, name: &str) -> Option<&'static str> {
        self.entries.get(name).map(|entry| entry.usage)
    }

    /// One line per registered command: `.<name> <usage> - <summary>`.
    pub fn help_text(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|(name, entry)| {
                let usage = if entry.usage.is_empty() {
                    String::new()
                } else {
                    format!(" {}", entry.usage)
                };
                format!(".{name}{usage} - {}", entry.summary)
            })
            .collect()
    }
}

/// Shared registry instance used by [`execute`].
pub fn default_registry() -> &'static CommandRegistry {
    static REGISTRY: OnceLock<CommandRegistry> = OnceLock::new();
    REGISTRY.get_or_init(CommandRegistry::default)
}

/// Runs one parsed command against `ctx` through the shared [`default_registry`].
pub fn execute(command: &Command, ctx: &mut CommandContext) -> CommandOutcome {
    default_registry().dispatch(command, ctx)
}

fn invalid(command: &str, reason: impl Into<String>) -> CommandOutcome {
    CommandOutcome::Invalid {
        command: command.to_string(),
        reason: reason.into(),
    }
}

/// Cuts `text` to `max` characters, marking the cut.
fn capped(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push_str("...");
    }
    out
}

/// Resolves a module query against the registry: exact id (case-insensitive) wins, otherwise a
/// unique prefix. `Err` carries the competing candidates, empty when nothing matched.
fn match_module(query: &str) -> Result<&'static str, Vec<&'static str>> {
    let query = query.trim();
    if query.is_empty() {
        return Err(Vec::new());
    }
    if let Some(def) = modules::REGISTRY
        .iter()
        .find(|def| def.id.eq_ignore_ascii_case(query))
    {
        return Ok(def.id);
    }
    let prefix = query.to_ascii_lowercase();
    let mut hits: Vec<&'static str> = modules::REGISTRY
        .iter()
        .map(|def| def.id)
        .filter(|id| id.starts_with(&prefix))
        .collect();
    match hits.len() {
        0 => Err(Vec::new()),
        1 => Ok(hits.remove(0)),
        _ => {
            hits.sort_unstable();
            Err(hits)
        }
    }
}

fn candidates_reason(query: &str, candidates: &[&str]) -> String {
    let query = capped(query, MAX_ARG_CHARS);
    let shown: Vec<&str> = candidates
        .iter()
        .take(MAX_CANDIDATES_SHOWN)
        .copied()
        .collect();
    let mut reason = format!("ambiguous module '{query}': {}", shown.join(", "));
    if candidates.len() > shown.len() {
        reason.push_str(&format!(" (+{} more)", candidates.len() - shown.len()));
    }
    reason
}

fn handle_toggle(command: &Command, ctx: &mut CommandContext) -> CommandOutcome {
    if command.args.is_empty() {
        return CommandOutcome::ListModules;
    }
    if command.args.len() > 2 {
        return invalid("toggle", "usage: .toggle <module> [on|off]");
    }
    let id = match match_module(&command.args[0]) {
        Ok(id) => id,
        Err(candidates) if candidates.is_empty() => {
            return invalid(
                "toggle",
                format!("unknown module '{}'", capped(&command.args[0], MAX_ARG_CHARS)),
            )
        }
        Err(candidates) => return invalid("toggle", candidates_reason(&command.args[0], &candidates)),
    };
    let explicit = match command.args.get(1).map(|value| value.to_ascii_lowercase()) {
        None => None,
        Some(value) if value == "on" => Some(true),
        Some(value) if value == "off" => Some(false),
        Some(value) => {
            return invalid(
                "toggle",
                format!("expected on or off, got '{}'", capped(&value, MAX_ARG_CHARS)),
            )
        }
    };
    let current = ctx.enabled.get(id).copied().unwrap_or_else(|| {
        modules::find(id)
            .map(|def| def.default_enabled)
            .unwrap_or(false)
    });
    let enabled = explicit.unwrap_or(!current);
    ctx.enabled.insert(id.to_string(), enabled);
    CommandOutcome::ToggleModule {
        id: id.to_string(),
        enabled: Some(enabled),
    }
}

fn handle_waypoint(command: &Command, ctx: &mut CommandContext) -> CommandOutcome {
    let Some(sub) = command.args.first() else {
        return invalid("waypoint", "usage: .waypoint add|remove|list");
    };
    let rest = &command.args[1..];
    let mut outcome = WaypointCommand::default();
    match sub.to_ascii_lowercase().as_str() {
        "add" => {
            if rest.len() != 4 {
                return invalid("waypoint", "usage: .waypoint add <name> <x> <y> <z>");
            }
            let mut coords = [0i32; 3];
            for (slot, text) in coords.iter_mut().zip(&rest[1..]) {
                match text.parse::<i32>() {
                    Ok(value) => *slot = value,
                    Err(_) => {
                        return invalid(
                            "waypoint",
                            format!("bad coordinate '{}'", capped(text, MAX_ARG_CHARS)),
                        )
                    }
                }
            }
            let name = rest[0].clone();
            if name.is_empty() {
                return invalid("waypoint", "waypoint name is empty");
            }
            if ctx.waypoints.iter().any(|(existing, ..)| *existing == name) {
                return invalid(
                    "waypoint",
                    format!("waypoint '{}' already exists", capped(&name, MAX_ARG_CHARS)),
                );
            }
            ctx.waypoints
                .push((name.clone(), coords[0], coords[1], coords[2]));
            outcome.add = Some((name, coords[0], coords[1], coords[2]));
        }
        "remove" => {
            if rest.len() != 1 {
                return invalid("waypoint", "usage: .waypoint remove <name>");
            }
            let name = rest[0].clone();
            let Some(position) = ctx.waypoints.iter().position(|(existing, ..)| *existing == name)
            else {
                return invalid(
                    "waypoint",
                    format!("no waypoint named '{}'", capped(&name, MAX_ARG_CHARS)),
                );
            };
            ctx.waypoints.remove(position);
            outcome.remove = Some(name);
        }
        "list" => {
            if !rest.is_empty() {
                return invalid("waypoint", "usage: .waypoint list");
            }
            outcome.list = true;
        }
        other => {
            return invalid(
                "waypoint",
                format!("unknown subcommand '{}'", capped(other, MAX_ARG_CHARS)),
            )
        }
    }
    CommandOutcome::Waypoint(outcome)
}

fn handle_hud(command: &Command, ctx: &mut CommandContext) -> CommandOutcome {
    match command.args.len() {
        0 => CommandOutcome::Hud(None),
        1 => {
            let wanted = &command.args[0];
            match ctx
                .hud
                .keys()
                .find(|key| key.eq_ignore_ascii_case(wanted))
            {
                Some(key) => CommandOutcome::Hud(Some(key.clone())),
                None => invalid(
                    "hud",
                    format!("unknown hud element '{}'", capped(wanted, MAX_ARG_CHARS)),
                ),
            }
        }
        _ => invalid("hud", "usage: .hud [element]"),
    }
}

fn handle_help(command: &Command, _ctx: &mut CommandContext) -> CommandOutcome {
    if command.args.is_empty() {
        CommandOutcome::Help
    } else {
        invalid("help", "usage: .help")
    }
}

fn handle_config(_command: &Command, _ctx: &mut CommandContext) -> CommandOutcome {
    invalid("config", "not wired yet")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> CommandContext {
        let mut ctx = CommandContext::default();
        ctx.hud.insert("keystrokes".to_string(), "bottom-right".to_string());
        ctx.hud.insert("fps".to_string(), "top-right".to_string());
        ctx
    }

    fn run(line: &str, ctx: &mut CommandContext) -> CommandOutcome {
        let command = parse_command(line).unwrap_or_else(|| panic!("expected a command: {line}"));
        execute(&command, ctx)
    }

    fn invalid_reason(outcome: CommandOutcome) -> String {
        match outcome {
            CommandOutcome::Invalid { command, reason } => {
                assert!(!command.is_empty());
                reason
            }
            other => panic!("expected Invalid, got {other:?}"),
        }
    }

    #[test]
    fn parse_default_prefix_keeps_name_args_and_raw() {
        let command = parse_command(".toggle  fps   on").unwrap();
        assert_eq!(command.name, "toggle");
        assert_eq!(command.args, vec!["fps".to_string(), "on".to_string()]);
        assert_eq!(command.raw, ".toggle  fps   on");
        // Case is preserved at parse time; matching lowercases later.
        assert_eq!(parse_command(".Toggle FPS").unwrap().name, "Toggle");
    }

    #[test]
    fn parse_custom_prefix() {
        let bang = CommandPrefix::new('!');
        let command = parse_command_with(bang, "!toggle fps").unwrap();
        assert_eq!(command.name, "toggle");
        assert_eq!(command.args, vec!["fps".to_string()]);
        // The default prefix is ordinary chat text under a custom prefix.
        assert!(parse_command_with(bang, ".toggle fps").is_none());
        assert_eq!(CommandPrefix::default().as_char(), '.');
    }

    #[test]
    fn parse_quoted_arguments() {
        let command = parse_command(".waypoint add \"my base\" 10 64 -20").unwrap();
        assert_eq!(command.name, "waypoint");
        assert_eq!(
            command.args,
            vec!["add", "my base", "10", "64", "-20"]
        );
        // Quoted empty string is one empty argument, not a dropped token.
        let command = parse_command(".hud \"\"").unwrap();
        assert_eq!(command.args, vec![String::new()]);
        // Quotes may open mid-token.
        let command = parse_command(".toggle f\"ps\"").unwrap();
        assert_eq!(command.args, vec!["fps".to_string()]);
    }

    #[test]
    fn parse_unterminated_quote_is_not_a_command() {
        assert!(parse_command(".toggle \"fps").is_none());
    }

    #[test]
    fn parse_caps_args_and_raw() {
        // Eight args is fine, nine is not.
        let eight = format!(".toggle {} on", vec!["fps"; 7].join(" "));
        assert!(parse_command(&eight).is_some());
        let nine = format!(".toggle {} on", vec!["fps"; 8].join(" "));
        assert!(parse_command(&nine).is_none());
        // 64-char arg is fine, 65 is not.
        let long_ok = format!(".toggle fps {}", "a".repeat(MAX_ARG_CHARS));
        assert!(parse_command(&long_ok).is_some());
        let long_bad = format!(".toggle fps {}", "a".repeat(MAX_ARG_CHARS + 1));
        assert!(parse_command(&long_bad).is_none());
        // Raw line cap, counted after trimming: four args of 64/64/64/53 fill it exactly.
        let raw_ok = format!(".toggle {} {} {} {}", "a".repeat(64), "b".repeat(64), "c".repeat(64), "d".repeat(53));
        assert_eq!(parse_command(&raw_ok).unwrap().raw.chars().count(), MAX_RAW_CHARS);
        let raw_bad = format!(".toggle {} {} {} {}", "a".repeat(64), "b".repeat(64), "c".repeat(64), "d".repeat(54));
        assert!(parse_command(&raw_bad).is_none());
        // A 64-char command name is capped like an argument.
        let name_bad = format!(".{}", "n".repeat(MAX_ARG_CHARS + 1));
        assert!(parse_command(&name_bad).is_none());
    }

    #[test]
    fn parse_escapes_and_empty_lines() {
        let dot = CommandPrefix::default();
        assert!(dot.is_escaped("..hello"));
        assert!(parse_command("..hello").is_none());
        assert!(parse_command("  ..hello").is_none(), "leading space still escapes");
        assert!(!dot.is_escaped(".hello"));
        assert!(parse_command(".hello").is_some());
        // Escaping is prefix-relative: `!!` escapes under `!`.
        let bang = CommandPrefix::new('!');
        assert!(bang.is_escaped("!!hello"));
        assert!(!bang.is_escaped("..hello"));
        for empty in ["", "   ", ".", ".   ", "no prefix here"] {
            assert!(parse_command(empty).is_none(), "{empty:?} should not parse");
        }
    }

    #[test]
    fn toggle_flips_then_sets_explicitly() {
        let mut ctx = context();
        // fps defaults to disabled in the registry, so a bare toggle flips it on.
        assert_eq!(
            run(".toggle fps", &mut ctx),
            CommandOutcome::ToggleModule {
                id: "fps".to_string(),
                enabled: Some(true)
            }
        );
        assert_eq!(ctx.enabled.get("fps"), Some(&true));
        // Second toggle flips back.
        assert_eq!(
            run(".toggle fps", &mut ctx),
            CommandOutcome::ToggleModule {
                id: "fps".to_string(),
                enabled: Some(false)
            }
        );
        // Explicit values win and are idempotent.
        assert_eq!(
            run(".toggle fps off", &mut ctx),
            CommandOutcome::ToggleModule {
                id: "fps".to_string(),
                enabled: Some(false)
            }
        );
        assert_eq!(
            run(".toggle FPS OFF", &mut ctx),
            CommandOutcome::ToggleModule {
                id: "fps".to_string(),
                enabled: Some(false)
            }
        );
        assert_eq!(
            run(".toggle watermark on", &mut ctx),
            CommandOutcome::ToggleModule {
                id: "watermark".to_string(),
                enabled: Some(true)
            }
        );
    }

    #[test]
    fn toggle_accepts_unique_prefixes_and_exact_ids() {
        let mut ctx = context();
        // "wat" is only the watermark.
        assert_eq!(
            run(".toggle wat", &mut ctx),
            CommandOutcome::ToggleModule {
                id: "watermark".to_string(),
                enabled: Some(true)
            }
        );
        // Every registry id resolves by exact match, even ids that prefix others.
        for def in modules::REGISTRY {
            let outcome = run(&format!(".toggle {}", def.id), &mut ctx);
            match outcome {
                CommandOutcome::ToggleModule { id, enabled } => {
                    assert_eq!(id, def.id);
                    assert!(enabled.is_some());
                }
                other => panic!("{} did not match: {other:?}", def.id),
            }
        }
    }

    #[test]
    fn toggle_ambiguous_prefix_names_candidates() {
        let mut ctx = context();
        let reason = invalid_reason(run(".toggle co", &mut ctx));
        assert!(reason.starts_with("ambiguous module 'co':"), "{reason}");
        assert!(reason.contains("coordinates"), "{reason}");
        assert!(reason.contains("combo"), "{reason}");
        // Bounded: at most MAX_CANDIDATES_SHOWN names plus a remainder count.
        assert!(reason.len() <= 200, "{reason}");
        assert!(ctx.enabled.is_empty(), "ambiguous toggles never mutate state");
    }

    #[test]
    fn toggle_unknown_module_and_bad_value() {
        let mut ctx = context();
        assert!(invalid_reason(run(".toggle nope", &mut ctx)).contains("unknown module 'nope'"));
        assert!(invalid_reason(run(".toggle fps maybe", &mut ctx)).contains("expected on or off"));
        assert!(invalid_reason(run(".toggle fps on extra", &mut ctx)).contains("usage"));
        assert!(ctx.enabled.is_empty());
    }

    #[test]
    fn toggle_without_args_lists_modules() {
        let mut ctx = context();
        assert_eq!(run(".toggle", &mut ctx), CommandOutcome::ListModules);
        assert!(ctx.enabled.is_empty());
    }

    #[test]
    fn waypoint_add_remove_and_list() {
        let mut ctx = context();
        assert_eq!(
            run(".waypoint add \"my base\" 10 64 -20", &mut ctx),
            CommandOutcome::Waypoint(WaypointCommand {
                add: Some(("my base".to_string(), 10, 64, -20)),
                remove: None,
                list: false,
            })
        );
        assert_eq!(
            ctx.waypoints,
            vec![("my base".to_string(), 10, 64, -20)]
        );
        // Listing does not mutate.
        assert_eq!(
            run(".waypoint list", &mut ctx),
            CommandOutcome::Waypoint(WaypointCommand {
                add: None,
                remove: None,
                list: true,
            })
        );
        assert_eq!(
            run(".waypoint remove \"my base\"", &mut ctx),
            CommandOutcome::Waypoint(WaypointCommand {
                add: None,
                remove: Some("my base".to_string()),
                list: false,
            })
        );
        assert!(ctx.waypoints.is_empty());
    }

    #[test]
    fn waypoint_invalid_paths() {
        let mut ctx = context();
        assert!(invalid_reason(run(".waypoint", &mut ctx)).contains("usage"));
        assert!(invalid_reason(run(".waypoint add onlyname 1 2", &mut ctx)).contains("usage"));
        assert!(invalid_reason(run(".waypoint add base 1 2 nope", &mut ctx)).contains("bad coordinate"));
        assert!(invalid_reason(run(".waypoint remove missing", &mut ctx)).contains("no waypoint"));
        assert!(invalid_reason(run(".waypoint list extra", &mut ctx)).contains("usage"));
        assert!(invalid_reason(run(".waypoint dance", &mut ctx)).contains("unknown subcommand"));
        run(".waypoint add base 0 0 0", &mut ctx);
        assert!(invalid_reason(run(".waypoint add base 1 1 1", &mut ctx)).contains("already exists"));
        assert_eq!(ctx.waypoints.len(), 1);
    }

    #[test]
    fn hud_lists_sets_and_rejects_unknown() {
        let mut ctx = context();
        assert_eq!(run(".hud", &mut ctx), CommandOutcome::Hud(None));
        // Key lookup is case-insensitive and returns the stored spelling.
        assert_eq!(
            run(".hud KeyStrokes", &mut ctx),
            CommandOutcome::Hud(Some("keystrokes".to_string()))
        );
        assert!(invalid_reason(run(".hud nope", &mut ctx)).contains("unknown hud element"));
        assert!(invalid_reason(run(".hud fps extra", &mut ctx)).contains("usage"));
    }

    #[test]
    fn config_is_registered_but_not_wired() {
        let mut ctx = context();
        let reason = invalid_reason(run(".config", &mut ctx));
        assert_eq!(reason, "not wired yet");
        assert!(parse_command(".config").is_some());
    }

    #[test]
    fn help_outcome_and_extra_args() {
        let mut ctx = context();
        assert_eq!(run(".help", &mut ctx), CommandOutcome::Help);
        assert!(invalid_reason(run(".help toggle", &mut ctx)).contains("usage"));
    }

    #[test]
    fn unknown_command_is_reported_verbatim() {
        let mut ctx = context();
        assert_eq!(
            run(".Nope", &mut ctx),
            CommandOutcome::Unknown("Nope".to_string())
        );
        assert!(ctx.enabled.is_empty() && ctx.waypoints.is_empty());
    }

    #[test]
    fn help_lists_every_registered_command_exactly_once() {
        let registry = CommandRegistry::default();
        let help = registry.help_text();
        let names: Vec<&str> = registry.names().collect();
        assert_eq!(
            names,
            vec!["config", "help", "hud", "toggle", "waypoint"],
            "the table is the source of truth"
        );
        assert_eq!(help.len(), names.len());
        for name in &names {
            let matching = help
                .iter()
                .filter(|line| line.starts_with(&format!(".{name} ")) || line.as_str() == format!(".{name} -") || line.starts_with(&format!(".{name}")))
                .count();
            assert_eq!(matching, 1, "{name} appears {matching} times in {help:?}");
            let line = help.iter().find(|line| line.contains(name)).unwrap();
            assert!(line.starts_with(&format!(".{name}")), "{line}");
            assert!(line.contains(" - "), "usage or summary missing: {line}");
            assert!(registry.usage(name).is_some());
        }
        // Bounded: short lines, one per command.
        assert!(help.iter().all(|line| line.chars().count() <= 120));
    }

    #[test]
    fn dispatch_is_case_insensitive_on_the_command_name() {
        let mut ctx = context();
        assert_eq!(
            run(".HELP", &mut ctx),
            CommandOutcome::Help,
            "command names match case-insensitively"
        );
    }
}
