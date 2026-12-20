//! Port of Lunar's client-command model into `ojbs-core`.
//!
//! Three pieces, matching `research/120-lunar-client-commands-re.md`:
//!
//! - [`model`] and [`catalog`]: every command as data - name, aliases, typed argument
//!   specs (string/greedy/int/double/duration/player/enum), usage and feedback - for the
//!   19 modern `ClientCommand` registrations, the legacy `EventCommand` roots and the
//!   SkyBlock bang pack.
//! - [`parser`]: Lunar's own parsing rules - fixed `/` prefix (or the pack's `!`),
//!   case-sensitive literals, whitespace-only tokenising, no quoting, a terminal greedy
//!   argument, and failure on extra arguments.
//! - [`registry`] and [`completion`]: lookup, dispatch to typed [`action`] stubs, and
//!   tab completion over the same tree.
//!
//! This is separate from the `ojbs` command registry in the parent module (`.toggle`,
//! `.waypoint`, `.hud`, `.help`, `.config`), which keeps its own prefix and quoting rules.

pub mod action;
pub mod catalog;
pub mod completion;
pub mod model;
pub mod parser;
pub mod registry;

#[cfg(test)]
mod tests;

pub use action::{FpsDataAction, ItemModelAction, LunarAction, SkyblockAction};
pub use catalog::{CLIENT_COMMANDS, SKYBLOCK_COMMANDS};
pub use completion::{CompletionTree, Suggestion};
pub use model::{
    ArgKind, ArgSpec, ArgValue, BoundArg, CommandDef, CommandOrigin, Invocation, SkyblockAlias,
    SkyblockCommandDef, Subcommand, COMMAND_PREFIX, SKYBLOCK_COMMAND_PREFIX,
};
pub use parser::{
    parse, parse_duration, parse_skyblock, LunarParse, LunarParseError, SkyblockInvocation,
    SkyblockParse,
};
pub use registry::{LunarRegistry, SkyblockMatch, SkyblockRegistry};
