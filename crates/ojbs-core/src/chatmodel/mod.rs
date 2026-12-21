//! Lunar's chat and tab-list data models.
//!
//! Ported from the corpus map in `research/lunar-map/chat-social.md`, which folds the
//! `research/29` (chat UI), `research/65` (chat/main-menu), `research/95` and `research/98`
//! (chat geometry) dossiers, and from the named Lunar corpus. The classes behind each
//! piece, as mapped there:
//!
//! - **chat root**: CHAT mod root (`iuribgnvrjlohh.rdllifgjhgpiin`) owns every chat child.
//! - **message model**: tab model base (`...rwnyhxxezmbuzr.fciwkoxbtqrfrv`) carries id,
//!   type, name, lines, unread count and input prefix; drawn-line cap is 500
//!   (`...iuribgnvrjlohh.jloveddphwmcgc`).
//! - **stacking**: `...iuribgnvrjlohh.xzxmacmreuzkdq` - `stackMessages`,
//!   `stackMessagesTimeBased`, `timeBasedStackMessagesTimeframe`, `Data(stackSize,
//!   timestamp)` and the `" [x"` suffix.
//! - **tabs**: tab manager (`...bimwsywvsvgghp.nmcvfunzagpggg`), tab registry and
//!   ordering (`...bimwsywvsvgghp.ifxqsrmtloogur`), tab type enum
//!   (`...rwnyhxxezmbuzr.jxdzbotdyseewr.lritxotvzixfss` - ALL, PM, PARTY, GUILD, COOP,
//!   SOCIAL, players, custom), custom-rule tab (`...rwnyhxxezmbuzr.jmgyxkbdffjuxk`)
//!   with wildcards and negation, and the tab strip renderer
//!   (`...bimwsywvsvgghp.cdzdjetwkvytkd`).
//! - **profanity**: `...iuribgnvrjlohh.oxtclneydiyyuc` - tiers plus
//!   `profanity_filter.txt`.
//! - **channel filters**: `...oviaglhduxflaa.rgilyhosqgvrlc` - short channel names and
//!   hiding party/guild/team/PM/join/leave.
//! - **mentions**: `...iuribgnvrjlohh.ppsxwuxgaosxhc` - `chatPing`, `chatPingSound`,
//!   `chatPingExactMatch`.
//! - **timestamps**: `...iuribgnvrjlohh.zhmwxuazgwvbat`.
//!
//! Everything here is platform-free: no game state, no Windows. Text is bounded at
//! every entry point ([`MAX_MESSAGE_CHARS`], [`MAX_TABS`], [`MAX_TABLIST_ENTRIES`], ...)
//! and hostile input is capped, truncated or refused rather than allowed to allocate
//! without limit.
//!
//! ## Modules
//!
//! - [`text`] - formatted text: section-sign codes into colour/style runs.
//! - [`message`] - [`ChatMessage`], channel and sender detection.
//! - [`tab`] - [`ChatTab`], wildcard/negation patterns and the tab registry.
//! - [`tablist`] - [`TabListEntry`], header/footer and sorting.
//! - [`filter`] - profanity masking and channel filters.
//! - [`log`] - bounded ring store and 10-second message stacking.
//! - [`config`] - serde configuration with clamping on load.

pub mod config;
pub mod filter;
pub mod log;
pub mod message;
pub mod tab;
pub mod tablist;
pub mod text;

pub use config::ChatModelConfig;
pub use filter::{ChatFilters, ProfanityFilter};
pub use log::{ChatLog, PushOutcome, RingStore};
pub use message::{extract_sender, ChatChannel, ChatMessage};
pub use tab::{
    glob_match, ChatTab, ChatTabKind, ChatTabs, TabError, TabPattern,
};
pub use tablist::{GameMode, TabList, TabListEntry, TabListError, TabSortKey};
pub use text::{parse_segments, plain_text};

#[cfg(test)]
mod tests;

/// Most chat lines one log holds. Matches the 500 drawn-line cap in Lunar's chat
/// renderer (`jloveddphwmcgc`).
pub const MAX_MESSAGES: usize = 500;
/// Longest raw chat line kept, in chars.
pub const MAX_MESSAGE_CHARS: usize = 4096;
/// Most styled segments kept per message (the core colour parser's run cap).
pub const MAX_SEGMENTS: usize = 64;
/// Most tabs one registry holds.
pub const MAX_TABS: usize = 32;
/// Longest tab name, in chars.
pub const MAX_TAB_NAME_CHARS: usize = 32;
/// Longest tab input prefix (`/msg `, `player:`), in chars.
pub const MAX_TAB_PREFIX_CHARS: usize = 32;
/// Most match patterns one tab holds.
pub const MAX_TAB_PATTERNS: usize = 16;
/// Longest one tab pattern, in chars.
pub const MAX_PATTERN_CHARS: usize = 128;
/// Most tab-list entries kept (`MAX_TAB_ENTRIES` in the serverdata parser is 80).
pub const MAX_TABLIST_ENTRIES: usize = 80;
/// Longest tab-list display name / header / footer, in chars.
pub const MAX_TABLIST_TEXT_CHARS: usize = 256;
/// Longest UUID string kept for a tab-list entry, in chars.
pub const MAX_UUID_CHARS: usize = 64;
/// Longest team name kept for a tab-list entry, in chars.
pub const MAX_TEAM_CHARS: usize = 32;
/// Most mentions recorded on one message.
pub const MAX_MENTIONS: usize = 16;
/// Longest mention / player name recorded, in chars.
pub const MAX_MENTION_CHARS: usize = 32;
/// Most player names one mention scan considers.
pub const MAX_MENTION_NAMES: usize = 256;
/// Default stacking window: the 10 seconds Lunar's time-based stacking uses.
pub const STACK_WINDOW_MS: u64 = 10_000;
/// Largest stacking window a config may set, in milliseconds.
pub const MAX_STACK_WINDOW_MS: u64 = 300_000;
/// Stack count ceiling; past this the count stays at the ceiling.
pub const MAX_STACK_COUNT: u32 = 999;
/// Most profanity words one filter holds.
pub const MAX_PROFANITY_WORDS: usize = 512;
/// Longest one profanity word, in chars.
pub const MAX_PROFANITY_WORD_CHARS: usize = 64;
/// Largest ring store capacity a config may set (the chat log caps at [`MAX_MESSAGES`]).
pub const MAX_RING_ITEMS: usize = 4096;
/// Built-in tab id for the "everything" tab.
pub const TAB_ALL: &str = "ALL";
/// Built-in tab id for the private-message tab.
pub const TAB_PM: &str = "PM";
