//! Chat filters: profanity masking and channel hiding.
//!
//! From the corpus map: the profanity filter is `...iuribgnvrjlohh.oxtclneydiyyuc`
//! (tiers plus `profanity_filter.txt`), and the Hypixel channel filters are
//! `...oviaglhduxflaa.rgilyhosqgvrlc` (`shortChannelNames`, hiding party/guild/team/PM,
//! join/leave, MOTD collapse).
//!
//! The profanity mask is word-based: a token of alphanumerics/underscore is compared
//! case-insensitively against the configured word list, and a hit keeps its first char
//! (when `keepFirst`) and masks the rest. Masking preserves character count, which lets
//! [`ChatFilters::apply`] rebuild the styled segments from the masked plain text without
//! losing any style run. Whole-token only - `class` is not masked by `ass`.
//!
//! Hidden channels are policy, not deletion: [`ChatFilters::apply`] returns `false` and
//! the caller decides whether to keep the line.

use serde::{Deserialize, Serialize};

use crate::chatmodel::{
    MAX_MESSAGE_CHARS, MAX_PROFANITY_WORD_CHARS, MAX_PROFANITY_WORDS,
};
use crate::chatmodel::message::{ChatChannel, ChatMessage};
use crate::serverdata::colour::{cap_chars, is_legacy_code, StyledRun};

/// Most channel names one filter hides.
pub const MAX_HIDDEN_CHANNELS: usize = 32;

/// Word-list profanity mask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProfanityFilter {
    /// When false, [`ChatFilters::apply`] leaves the text alone.
    pub enabled: bool,
    /// Words to mask, compared case-insensitively as whole tokens.
    pub words: Vec<String>,
    /// Replacement character.
    pub mask: char,
    /// Keep the first character of a masked word (`f***` instead of `****`).
    pub keep_first: bool,
}

impl Default for ProfanityFilter {
    fn default() -> Self {
        Self { enabled: false, words: Vec::new(), mask: '*', keep_first: true }
    }
}

impl ProfanityFilter {
    /// Lowercase, trim, dedupe and cap the word list; force a printable mask.
    pub fn normalize(&mut self) {
        if self.mask.is_control() || self.mask.is_whitespace() {
            self.mask = '*';
        }
        let mut words: Vec<String> = Vec::new();
        for word in std::mem::take(&mut self.words) {
            let word = cap_chars(word.trim(), MAX_PROFANITY_WORD_CHARS).to_lowercase();
            if word.is_empty() || words.len() >= MAX_PROFANITY_WORDS {
                continue;
            }
            if !words.contains(&word) {
                words.push(word);
            }
        }
        self.words = words;
    }

    /// True when `token` is in the word list (case-insensitive, exact token).
    pub fn is_profane(&self, token: &str) -> bool {
        let token = token.to_lowercase();
        !token.is_empty() && self.words.iter().any(|word| *word == token)
    }

    /// Mask every profane token in `text`.
    ///
    /// Character count is preserved: masked characters are replaced one for one, so
    /// styled segments can be rebuilt positionally. Input is capped at
    /// [`MAX_MESSAGE_CHARS`]. This applies the word list regardless of `enabled` -
    /// [`ChatFilters::apply`] is what checks the toggle.
    pub fn mask_text(&self, text: &str) -> String {
        let text = cap_chars(text, MAX_MESSAGE_CHARS);
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0usize;
        while i < chars.len() {
            // Legacy colour codes are separators, not word characters: `§cbad` is the
            // word `bad` in red, not the token `cbad`.
            if chars[i] == '§' {
                out.push(chars[i]);
                if i + 1 < chars.len() {
                    out.push(chars[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if chars[i] == '&' && i + 1 < chars.len() && is_legacy_code(chars[i + 1]) {
                out.push('&');
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if !is_token_char(chars[i]) {
                out.push(chars[i]);
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len() && is_token_char(chars[i]) {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            if self.is_profane(&token) {
                let mut first = true;
                for _ in 0..token.chars().count() {
                    if first && self.keep_first {
                        out.push(chars[start]);
                    } else {
                        out.push(self.mask);
                    }
                    first = false;
                }
            } else {
                out.push_str(&token);
            }
        }
        out
    }
}

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Profanity plus channel-hiding policy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatFilters {
    /// Word-list mask.
    pub profanity: ProfanityFilter,
    /// Hide party chat.
    pub hide_party: bool,
    /// Hide guild chat.
    pub hide_guild: bool,
    /// Hide team chat.
    pub hide_team: bool,
    /// Hide private messages.
    pub hide_private: bool,
    /// Hide join/leave notices.
    pub hide_join_leave: bool,
    /// Exact channels to hide, in addition to the flags.
    pub hidden_channels: Vec<ChatChannel>,
}

impl ChatFilters {
    /// Normalise the profanity list and dedupe/cap the hidden channels.
    pub fn normalize(&mut self) {
        self.profanity.normalize();
        let mut channels: Vec<ChatChannel> = Vec::new();
        for channel in std::mem::take(&mut self.hidden_channels) {
            if channels.len() >= MAX_HIDDEN_CHANNELS {
                break;
            }
            if !channels.contains(&channel) {
                channels.push(channel);
            }
        }
        self.hidden_channels = channels;
    }

    /// True when the channel policy lets `message` through.
    pub fn allows(&self, message: &ChatMessage) -> bool {
        if self.hidden_channels.iter().any(|hidden| *hidden == message.channel) {
            return false;
        }
        let channel_ok = match message.channel {
            ChatChannel::Party => !self.hide_party,
            ChatChannel::Guild => !self.hide_guild,
            ChatChannel::Team => !self.hide_team,
            ChatChannel::Private => !self.hide_private,
            _ => true,
        };
        if !channel_ok {
            return false;
        }
        if self.hide_join_leave && is_join_leave(&message.plain) {
            return false;
        }
        true
    }

    /// Apply the filter to `message` in place. Returns false when the channel policy
    /// hides it. When it returns true the profanity mask (if enabled) has been applied
    /// to `plain` and `segments`; `raw` always stays the original line.
    pub fn apply(&self, message: &mut ChatMessage) -> bool {
        if !self.allows(message) {
            return false;
        }
        if self.profanity.enabled {
            let masked = self.profanity.mask_text(&message.plain);
            if masked != message.plain {
                rebuild_segments(&mut message.segments, &masked);
                message.plain = masked;
            }
        }
        true
    }
}

/// True for join/leave notices, matched case-insensitively on the documented phrases.
pub fn is_join_leave(plain: &str) -> bool {
    let lower = plain.to_lowercase();
    [
        "joined the game",
        "left the game",
        "joined the lobby",
        "left the lobby",
        "has joined",
        "has left",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Re-slice segment text from `masked`, which must have the same char count as the
/// original plain text. Segments cover a prefix of the plain text, so this is exact.
fn rebuild_segments(segments: &mut [StyledRun], masked: &str) {
    let source: Vec<char> = masked.chars().collect();
    let mut index = 0usize;
    for segment in segments.iter_mut() {
        let len = segment.text.chars().count();
        if index + len > source.len() {
            break;
        }
        segment.text = source[index..index + len].iter().collect();
        index += len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chatmodel::tab::{ChatTab, ChatTabKind};

    fn filter(words: &[&str]) -> ProfanityFilter {
        let mut filter = ProfanityFilter {
            enabled: true,
            words: words.iter().map(|word| word.to_string()).collect(),
            ..Default::default()
        };
        filter.normalize();
        filter
    }

    #[test]
    fn masks_whole_words_only() {
        let filter = filter(&["fuck", "shit"]);
        assert_eq!(filter.mask_text("fuck this shit"), "f*** this s***");
        assert_eq!(filter.mask_text("FUCK"), "F***");
        // Whole token only: no substring hits.
        assert_eq!(filter.mask_text("classic shitake"), "classic shitake");
        assert_eq!(filter.mask_text("fucking"), "fucking");
        assert_eq!(filter.mask_text("fuck_this"), "fuck_this");
        // Punctuation boundaries still split tokens.
        assert_eq!(filter.mask_text("(fuck), shit!"), "(f***), s***!");
        // No first-char exemption.
        let mut all = filter.clone();
        all.keep_first = false;
        assert_eq!(all.mask_text("fuck"), "****");
    }

    #[test]
    fn masking_preserves_length_and_unicode() {
        let filter = filter(&["bad"]);
        let input = "héllo bad 世界";
        let output = filter.mask_text(input);
        assert_eq!(input.chars().count(), output.chars().count());
        assert_eq!(output, "héllo b** 世界");
        let long = "bad ".repeat(MAX_MESSAGE_CHARS);
        assert!(filter.mask_text(&long).chars().count() <= MAX_MESSAGE_CHARS);
    }

    #[test]
    fn apply_masks_across_style_runs() {
        let mut filters = ChatFilters {
            profanity: filter(&["fuck"]),
            ..Default::default()
        };
        filters.normalize();
        let mut message = ChatMessage::new(0, "§cfu§lck §rplease");
        assert_eq!(message.plain, "fuck please");
        assert_eq!(message.segments.len(), 3);
        assert!(filters.apply(&mut message));
        assert_eq!(message.plain, "f*** please");
        assert_eq!(message.segments.len(), 3);
        assert_eq!(message.segments[0].text, "f*");
        assert_eq!(message.segments[1].text, "** ");
        assert_eq!(message.segments[2].text, "please");
        // raw is untouched.
        assert_eq!(message.raw, "§cfu§lck §rplease");
    }

    #[test]
    fn channel_flags_and_hidden_channels() {
        let party = ChatMessage::new(0, "Party > Notch: hi");
        let guild = ChatMessage::new(0, "Guild > Notch: hi");
        let general = ChatMessage::new(0, "hello");
        let filters = ChatFilters { hide_party: true, ..Default::default() };
        assert!(!filters.allows(&party));
        assert!(filters.allows(&guild));
        assert!(filters.allows(&general));

        let hidden = ChatFilters {
            hidden_channels: vec![ChatChannel::Guild],
            ..Default::default()
        };
        assert!(!hidden.allows(&guild));
        assert!(hidden.allows(&party));

        let private = ChatFilters { hide_private: true, ..Default::default() };
        assert!(!private.allows(&ChatMessage::new(0, "From Alex: hi")));
        let team = ChatFilters { hide_team: true, ..Default::default() };
        assert!(!team.allows(&ChatMessage::new(0, "Team > Alex: hi")));
    }

    #[test]
    fn join_leave_hiding() {
        let filters = ChatFilters { hide_join_leave: true, ..Default::default() };
        for line in ["Notch joined the game", "Notch left the lobby", "Alex has joined"] {
            assert!(!filters.allows(&ChatMessage::new(0, line)), "{line}");
        }
        assert!(filters.allows(&ChatMessage::new(0, "Notch: joined the party")));
    }

    #[test]
    fn hidden_channel_and_word_caps() {
        let mut filters = ChatFilters {
            hidden_channels: vec![ChatChannel::Party; MAX_HIDDEN_CHANNELS * 3],
            profanity: ProfanityFilter {
                enabled: true,
                words: (0..MAX_PROFANITY_WORDS * 2).map(|i| format!("word{i}")).collect(),
                mask: '\u{0000}',
                keep_first: false,
            },
            ..Default::default()
        };
        filters.normalize();
        assert_eq!(filters.hidden_channels.len(), 1);
        assert_eq!(filters.profanity.words.len(), MAX_PROFANITY_WORDS);
        assert_eq!(filters.profanity.mask, '*');
        for word in &filters.profanity.words {
            assert!(word.chars().count() <= MAX_PROFANITY_WORD_CHARS);
        }
    }

    #[test]
    fn disabled_profanity_leaves_text_alone() {
        let filters = ChatFilters {
            profanity: ProfanityFilter { enabled: false, words: vec!["fuck".into()], ..Default::default() },
            ..Default::default()
        };
        let mut message = ChatMessage::new(0, "fuck");
        let before = message.plain.clone();
        assert!(filters.apply(&mut message));
        assert_eq!(message.plain, before);
    }

    #[test]
    fn hostile_masking_input() {
        let filter = filter(&["bad"]);
        let mut hostile = String::from("§c");
        hostile.push_str(&"bad §z ".repeat(2000));
        hostile.push('\u{0007}');
        hostile.push_str(&"x".repeat(MAX_MESSAGE_CHARS));
        let masked = filter.mask_text(&hostile);
        assert!(masked.chars().count() <= MAX_MESSAGE_CHARS);
        assert!(!masked.contains("bad"));
        // A tab is not involved, but keep the tab import honest: custom tab matching
        // consumes the same hostile text without hanging.
        let tab = ChatTab::new("c", "C", ChatTabKind::Custom);
        assert!(tab.matches(&ChatMessage::new(0, &hostile)));
    }
}
