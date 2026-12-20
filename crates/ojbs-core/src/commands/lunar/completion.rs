//! Tab-completion tree, derived from the same definitions the parser uses.
//!
//! Literal names become edges, arguments become typed nodes, and a query walks the
//! complete tokens of a line before offering the children of the node it reached:
//! literal names by prefix, enum values, player names or duration suffixes.

use std::collections::BTreeMap;

use super::model::{
    ArgKind, ArgSpec, CommandDef, SkyblockCommandDef, Subcommand,
};
use super::parser::parse_duration;

/// One completion for the token under the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// Replacement text for the token.
    pub value: String,
    /// Char offset of the token inside the full line (prefix included).
    pub start: usize,
}

#[derive(Debug, Clone, Default)]
struct Node {
    literals: BTreeMap<&'static str, Node>,
    argument: Option<Argument>,
}

#[derive(Debug, Clone)]
struct Argument {
    kind: ArgKind,
    suggestions: &'static [&'static str],
    child: Box<Node>,
}

/// Completion tree for one command registry.
#[derive(Debug, Clone, Default)]
pub struct CompletionTree {
    root: Node,
}

impl CompletionTree {
    pub fn from_commands(commands: &[CommandDef]) -> Self {
        let mut tree = Self::default();
        for def in commands {
            tree.insert(def.name, def.args, def.subcommands);
            for alias in def.aliases {
                tree.insert(alias, def.args, def.subcommands);
            }
        }
        tree
    }

    pub fn from_skyblock(commands: &[SkyblockCommandDef]) -> Self {
        let mut tree = Self::default();
        for def in commands {
            tree.insert(def.name, def.args, &[]);
            for alias in def.aliases {
                tree.insert(alias.name, def.args, &[]);
            }
        }
        tree
    }

    fn insert(
        &mut self,
        name: &'static str,
        args: &'static [ArgSpec],
        subcommands: &'static [Subcommand],
    ) {
        let node = self.root.literals.entry(name).or_default();
        insert_chain(node, args, subcommands);
    }

    /// Suggestions for `line`, which must start with `prefix`.
    ///
    /// `players` supplies the online names a `Player` argument can suggest.
    pub fn suggest(&self, prefix: char, line: &str, players: &[&str]) -> Vec<Suggestion> {
        let Some(body) = line.strip_prefix(prefix) else {
            return Vec::new();
        };
        let (tokens, offset, partial) = split_input(body);
        let mut node = &self.root;
        for token in tokens {
            match descend(node, token) {
                Some(next) => node = next,
                None => return Vec::new(),
            }
        }
        let mut values = Vec::new();
        for literal in node.literals.keys() {
            if literal.starts_with(partial) {
                values.push((*literal).to_string());
            }
        }
        if let Some(argument) = &node.argument {
            values.extend(argument_suggestions(argument, partial, players));
        }
        values.sort();
        values.dedup();
        values
            .into_iter()
            .map(|value| Suggestion {
                value,
                // The prefix is one char.
                start: offset + 1,
            })
            .collect()
    }
}

fn insert_chain(node: &mut Node, args: &[ArgSpec], subcommands: &[Subcommand]) {
    if !subcommands.is_empty() {
        for sub in subcommands {
            let child = node.literals.entry(sub.name).or_default();
            insert_chain(child, sub.args, sub.subcommands);
        }
        return;
    }
    match args.split_first() {
        None => {}
        Some((spec, rest)) => {
            let argument = node.argument.get_or_insert_with(|| Argument {
                kind: spec.kind,
                suggestions: spec.suggestions,
                child: Box::default(),
            });
            insert_chain(&mut argument.child, rest, &[]);
        }
    }
}

fn descend<'a>(node: &'a Node, token: &str) -> Option<&'a Node> {
    if let Some(child) = node.literals.get(token) {
        return Some(child);
    }
    let argument = node.argument.as_ref()?;
    if accepts(argument, token) {
        Some(argument.child.as_ref())
    } else {
        None
    }
}

/// Whether a complete token can be bound to `argument`.
fn accepts(argument: &Argument, token: &str) -> bool {
    match argument.kind {
        ArgKind::Enum => argument.suggestions.contains(&token),
        ArgKind::Int => token.parse::<i32>().is_ok(),
        ArgKind::Double => token.parse::<f64>().is_ok(),
        ArgKind::Duration => parse_duration(token).is_ok(),
        ArgKind::String | ArgKind::Greedy | ArgKind::Player => true,
    }
}

fn argument_suggestions(argument: &Argument, partial: &str, players: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    match argument.kind {
        ArgKind::Enum | ArgKind::String => {
            out.extend(
                argument
                    .suggestions
                    .iter()
                    .filter(|value| value.starts_with(partial))
                    .map(|value| (*value).to_string()),
            );
        }
        ArgKind::Player => {
            let lower = partial.to_ascii_lowercase();
            for player in players {
                if player.to_ascii_lowercase().starts_with(&lower) {
                    out.push((*player).to_string());
                }
            }
        }
        ArgKind::Duration => out.extend(duration_suggestions(partial)),
        ArgKind::Greedy | ArgKind::Int | ArgKind::Double => {}
    }
    out
}

/// `s`/`m`/`h`/`d` suffixes for a numeric (or empty) partial.
fn duration_suggestions(partial: &str) -> Vec<String> {
    if partial.is_empty() || partial.chars().all(|ch| ch.is_ascii_digit()) {
        ["s", "m", "h", "d"]
            .iter()
            .map(|suffix| format!("{partial}{suffix}"))
            .collect()
    } else {
        Vec::new()
    }
}

/// Splits `body` into complete tokens plus the partial token under the cursor and its
/// char offset.
fn split_input(body: &str) -> (Vec<&str>, usize, &str) {
    let mut tokens = Vec::new();
    let mut rest = body;
    let mut offset = 0usize;
    loop {
        let trimmed = rest.trim_start();
        offset += rest[..rest.len() - trimmed.len()].chars().count();
        rest = trimmed;
        if rest.is_empty() {
            return (tokens, offset, "");
        }
        match rest.find(char::is_whitespace) {
            Some(index) => {
                let token = &rest[..index];
                tokens.push(token);
                offset += token.chars().count();
                rest = &rest[index..];
            }
            None => return (tokens, offset, rest),
        }
    }
}
