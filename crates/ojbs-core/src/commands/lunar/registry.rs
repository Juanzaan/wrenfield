//! Registries: the parsed/dispatchable view of the command tables.
//!
//! [`LunarRegistry`] covers the slash-prefixed client commands, [`SkyblockRegistry`] the
//! bang-prefixed chat pack. Both build their completion tree once and answer parse,
//! dispatch and suggestion queries from the same definitions.

use super::action::{LunarAction, SkyblockAction};
use super::catalog;
use super::completion::{CompletionTree, Suggestion};
use super::model::{
    CommandDef, Invocation, SkyblockCommandDef, COMMAND_PREFIX, SKYBLOCK_COMMAND_PREFIX,
};
use super::parser::{self, LunarParse, SkyblockParse};

/// The Lunar client-command registry.
#[derive(Debug, Clone)]
pub struct LunarRegistry<'a> {
    commands: &'a [CommandDef],
    tree: CompletionTree,
}

impl<'a> LunarRegistry<'a> {
    pub fn new(commands: &'a [CommandDef]) -> Self {
        Self {
            commands,
            tree: CompletionTree::from_commands(commands),
        }
    }

    pub fn commands(&self) -> &'a [CommandDef] {
        self.commands
    }

    /// Exact, case-sensitive lookup by name or alias.
    pub fn find(&self, name: &str) -> Option<&'a CommandDef> {
        self.commands.iter().find(|def| def.matches(name))
    }

    pub fn parse(&self, line: &str) -> LunarParse {
        parser::parse(self.commands, line)
    }

    /// Runs a parsed invocation through its command's handler stub.
    pub fn dispatch(&self, invocation: &Invocation) -> LunarAction {
        match self.find(invocation.command) {
            Some(def) => (def.handler)(invocation),
            None => LunarAction::Unwired,
        }
    }

    /// Tab completions for the token under the cursor; `players` feeds player args.
    pub fn suggest(&self, line: &str, players: &[&str]) -> Vec<Suggestion> {
        self.tree.suggest(COMMAND_PREFIX, line, players)
    }

    /// One line per command: `usage - summary`.
    pub fn help_text(&self) -> Vec<String> {
        self.commands
            .iter()
            .map(|def| format!("{} - {}", def.usage, def.summary))
            .collect()
    }
}

impl LunarRegistry<'static> {
    /// Registry over the full client-command table (modern and legacy).
    pub fn client() -> Self {
        Self::new(catalog::CLIENT_COMMANDS)
    }
}

impl Default for LunarRegistry<'static> {
    fn default() -> Self {
        Self::client()
    }
}

/// The SkyBlock chat-command registry.
#[derive(Debug, Clone)]
pub struct SkyblockRegistry<'a> {
    commands: &'a [SkyblockCommandDef],
    prefix: char,
    tree: CompletionTree,
}

impl<'a> SkyblockRegistry<'a> {
    pub fn new(commands: &'a [SkyblockCommandDef]) -> Self {
        Self::with_prefix(commands, SKYBLOCK_COMMAND_PREFIX)
    }

    /// The Lunar prefix is configurable (`commandPrefix`), so callers may override it.
    pub fn with_prefix(commands: &'a [SkyblockCommandDef], prefix: char) -> Self {
        Self {
            commands,
            prefix,
            tree: CompletionTree::from_skyblock(commands),
        }
    }

    pub fn commands(&self) -> &'a [SkyblockCommandDef] {
        self.commands
    }

    pub fn prefix(&self) -> char {
        self.prefix
    }

    pub fn parse(&self, line: &str) -> SkyblockParse {
        parser::parse_skyblock(self.commands, self.prefix, line)
    }

    pub fn suggest(&self, line: &str, players: &[&str]) -> Vec<Suggestion> {
        self.tree.suggest(self.prefix, line, players)
    }

    /// Resolves a typed name or alias to its command and action.
    pub fn find(&self, name: &str) -> Option<SkyblockMatch<'a>> {
        let lower = name.to_ascii_lowercase();
        let command = self
            .commands
            .iter()
            .find(|command| command.matches(&lower))?;
        let alias_action = command.alias_action(&lower);
        Some(SkyblockMatch {
            command,
            action: alias_action.unwrap_or(command.action),
            alias: command.name != lower,
        })
    }
}

impl Default for SkyblockRegistry<'static> {
    fn default() -> Self {
        Self::new(catalog::SKYBLOCK_COMMANDS)
    }
}

/// One resolved SkyBlock command name or alias.
#[derive(Debug, Clone, Copy)]
pub struct SkyblockMatch<'a> {
    pub command: &'a SkyblockCommandDef,
    /// The alias override or the command's own action.
    pub action: SkyblockAction,
    /// True when the typed token was an alias rather than the command name.
    pub alias: bool,
}
