//! [`ChatMessage`]: one chat line with its styled segments, channel, tab and mentions.
//!
//! Lunar's message model lives on the tab model base
//! (`...rwnyhxxezmbuzr.fciwkoxbtqrfrv`: id, type, name, lines, unread, input prefix) and
//! its channel routing is split between the PM/whisper detector
//! (`...bimwsywvsvgghp.daigjicihyptfk`: `"^From ..."`, `"whispers to you:"`, `"^To ..."`)
//! and the Hypixel channel filters (`...oviaglhduxflaa.rgilyhosqgvrlc`: `"Party > "`,
//! guild/team/PM hiding). Sender and channel detection here follow those shapes, they
//! are heuristics over the plain line and are documented as such.
//!
//! Mentions follow `...iuribgnvrjlohh.ppsxwuxgaosxhc` (`chatPing`, `chatPingExactMatch`):
//! a name counts only as a whole word, and `@name` tokens are always mentioned.
//! Everything is bounded - the raw line at [`MAX_MESSAGE_CHARS`], mentions at
//! [`MAX_MENTIONS`], each name at [`MAX_MENTION_CHARS`].

use serde::{Deserialize, Serialize};

use crate::chatmodel::{
    MAX_MENTION_CHARS, MAX_MENTION_NAMES, MAX_MENTIONS, MAX_MESSAGE_CHARS,
    MAX_STACK_COUNT, MAX_UUID_CHARS,
};
use crate::serverdata::colour::{cap_chars, StyledRun};
use crate::chatmodel::text::{parse_segments, plain_text};

/// Which chat surface a line belongs to.
///
/// `Other` round-trips an unknown name from a config file instead of dropping the line.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatChannel {
    /// Ordinary chat.
    #[default]
    General,
    /// Party chat (`Party > `, `[Party]`).
    Party,
    /// Guild chat (`Guild > `, `[Guild]`).
    Guild,
    /// Team chat (`Team > `, `[Team]`).
    Team,
    /// Private messages (`From X:`, `To X:`, `whispers to you:`).
    Private,
    /// Co-op chat (`Coop > `).
    Coop,
    /// Friends/social chat (`Social > `, `Friends > `).
    Social,
    /// System/notification text.
    System,
    /// Any other named channel.
    Other(String),
}

impl ChatChannel {
    /// Stable wire name (`general`, `party`, ... or the `Other` payload).
    pub fn as_str(&self) -> &str {
        match self {
            Self::General => "general",
            Self::Party => "party",
            Self::Guild => "guild",
            Self::Team => "team",
            Self::Private => "private",
            Self::Coop => "coop",
            Self::Social => "social",
            Self::System => "system",
            Self::Other(name) => name,
        }
    }

    /// True for the private-message channel.
    pub const fn is_private(&self) -> bool {
        matches!(self, Self::Private)
    }

    /// Classify a plain (colour-stripped) line from its documented prefixes.
    ///
    /// Recognised, in this order: `[Party]`/`Party >`/`Party:`, guild, team, co-op,
    /// social/friends, then the PM shapes `From <name>:` / `To <name>:` /
    /// `... whispers to you:`. Everything else is [`ChatChannel::General`] - the
    /// caller knows things the line does not (Apollo pushes, system notices) and can
    /// override with [`ChatMessage::with_channel`].
    pub fn detect(plain: &str) -> Self {
        let text = plain.trim_start();
        if text.starts_with("Party >") || text.starts_with("[Party]") || text.starts_with("Party:") {
            return Self::Party;
        }
        if text.starts_with("Guild >") || text.starts_with("[Guild]") || text.starts_with("Guild:")
        {
            return Self::Guild;
        }
        if text.starts_with("Team >") || text.starts_with("[Team]") || text.starts_with("Team:") {
            return Self::Team;
        }
        if text.starts_with("Coop >") || text.starts_with("[Coop]") {
            return Self::Coop;
        }
        if text.starts_with("Social >") || text.starts_with("Friends >") {
            return Self::Social;
        }
        if text.contains("whispers to you:") {
            return Self::Private;
        }
        if (text.starts_with("From ") || text.starts_with("To ")) && text.contains(':') {
            return Self::Private;
        }
        Self::General
    }
}

/// One chat line.
///
/// `raw` is the original formatted text (capped); `plain` is its colour-stripped form
/// used for matching, filtering and stacking; `segments` are the styled runs from the
/// core colour parser. `stack_count` starts at 1 and grows when
/// [`ChatLog`](crate::chatmodel::ChatLog) folds an identical line into this one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatMessage {
    /// Arrival time, milliseconds since the Unix epoch (or any monotonic millis).
    pub timestamp: u64,
    /// First player name found in the line, when one is.
    pub sender: Option<String>,
    /// Original formatted line, capped at [`MAX_MESSAGE_CHARS`].
    pub raw: String,
    /// Visible text with colour codes removed, capped.
    pub plain: String,
    /// Styled runs, at most [`MAX_SEGMENTS`].
    pub segments: Vec<StyledRun>,
    /// Detected or assigned channel.
    pub channel: ChatChannel,
    /// Tab this line was routed into, when it was.
    pub tab_id: Option<String>,
    /// Player names mentioned (whole-word names and `@name` tokens).
    pub mentions: Vec<String>,
    /// How many identical consecutive lines this one represents.
    pub stack_count: u32,
}

impl Default for ChatMessage {
    fn default() -> Self {
        Self {
            timestamp: 0,
            sender: None,
            raw: String::new(),
            plain: String::new(),
            segments: Vec::new(),
            channel: ChatChannel::General,
            tab_id: None,
            mentions: Vec::new(),
            stack_count: 1,
        }
    }
}

impl ChatMessage {
    /// Parse a raw formatted line. Timestamp is whatever clock the caller uses
    /// (milliseconds); channel and sender are detected from the plain text.
    pub fn new(timestamp: u64, raw: &str) -> Self {
        let raw = cap_chars(raw, MAX_MESSAGE_CHARS);
        let plain = plain_text(&raw);
        Self {
            timestamp,
            sender: extract_sender(&plain),
            segments: parse_segments(&raw),
            channel: ChatChannel::detect(&plain),
            mentions: at_mentions(&plain),
            raw,
            plain,
            tab_id: None,
            stack_count: 1,
        }
    }

    /// Assign a channel explicitly (Apollo pushes, system notices).
    pub fn with_channel(mut self, channel: ChatChannel) -> Self {
        self.channel = channel;
        self
    }

    /// Assign the tab this line belongs to.
    pub fn with_tab(mut self, tab_id: impl Into<String>) -> Self {
        self.tab_id = Some(cap_chars(&tab_id.into(), MAX_UUID_CHARS));
        self
    }

    /// Add whole-word mentions for `names` (the local player and friends, typically).
    /// Returns how many new mentions were recorded. At most [`MAX_MENTION_NAMES`]
    /// names are scanned and at most [`MAX_MENTIONS`] mentions kept.
    pub fn detect_mentions(&mut self, names: &[&str]) -> usize {
        let mut added = 0;
        for name in names.iter().take(MAX_MENTION_NAMES) {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > MAX_MENTION_CHARS {
                continue;
            }
            if self.mentions.len() >= MAX_MENTIONS {
                break;
            }
            if self.has_mention(name) {
                continue;
            }
            if contains_word(&self.plain, name) {
                self.mentions.push(name.to_string());
                added += 1;
            }
        }
        added
    }

    /// True when `name` is mentioned, case-insensitively.
    pub fn has_mention(&self, name: &str) -> bool {
        self.mentions.iter().any(|m| m.eq_ignore_ascii_case(name))
    }

    /// Bump the stack count, saturating at [`MAX_STACK_COUNT`].
    pub fn stack(&mut self) {
        self.stack_count = self.stack_count.saturating_add(1).min(MAX_STACK_COUNT);
    }

    /// Re-apply every cap and re-derive the display fields from `raw`.
    ///
    /// Called on insert and after deserialising untrusted data. Filters that rewrite
    /// `plain`/`segments` run after this, never before.
    pub fn normalize(&mut self) {
        self.raw = cap_chars(&self.raw, MAX_MESSAGE_CHARS);
        self.plain = plain_text(&self.raw);
        self.segments = parse_segments(&self.raw);
        if self.sender.is_none() {
            self.sender = extract_sender(&self.plain);
        }
        if let Some(sender) = &mut self.sender {
            *sender = cap_chars(sender.trim(), MAX_MENTION_CHARS);
            if sender.is_empty() {
                self.sender = None;
            }
        }
        self.tab_id = self
            .tab_id
            .as_deref()
            .map(|id| cap_chars(id, MAX_UUID_CHARS))
            .filter(|id| !id.is_empty());
        let mut mentions: Vec<String> = Vec::new();
        for mention in std::mem::take(&mut self.mentions) {
            let mention = cap_chars(mention.trim(), MAX_MENTION_CHARS);
            if mention.is_empty() || mentions.len() >= MAX_MENTIONS {
                continue;
            }
            if !mentions.iter().any(|m| m.eq_ignore_ascii_case(&mention)) {
                mentions.push(mention);
            }
        }
        self.mentions = mentions;
        self.stack_count = self.stack_count.clamp(1, MAX_STACK_COUNT);
    }
}

/// Pull a player name out of a plain chat line.
///
/// Documented shapes: `<Name> text` (vanilla), and any `prefix Name: text` form where
/// prefix may be rank tags (`[MVP+] `) or a whisper verb (`From `, `To `). The name is
/// the last whitespace-separated token before the first colon, must be
/// ASCII alphanumeric/underscore and at most [`MAX_MENTION_CHARS`] chars.
pub fn extract_sender(plain: &str) -> Option<String> {
    let text = plain.trim_start();
    if let Some(rest) = text.strip_prefix('<') {
        let end = rest.find('>')?;
        return sanitize_name(&rest[..end]);
    }
    let colon = text.find(':')?;
    let mut before = &text[..colon];
    // Drop leading bracket tags: "[MVP+] Notch" -> "Notch".
    loop {
        let trimmed = before.trim_start();
        if let Some(rest) = trimmed.strip_prefix('[') {
            match rest.find(']') {
                Some(end) => {
                    before = &rest[end + 1..];
                    continue;
                }
                None => return None,
            }
        }
        before = trimmed;
        break;
    }
    let candidate = before.split_whitespace().last()?;
    sanitize_name(candidate)
}

fn sanitize_name(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_MENTION_CHARS {
        return None;
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(text.to_string())
}

/// `@name` tokens; the `@` must start a token, so e-mail addresses do not count.
fn at_mentions(plain: &str) -> Vec<String> {
    let mut mentions: Vec<String> = Vec::new();
    let chars: Vec<char> = plain.chars().collect();
    let mut i = 0usize;
    while i < chars.len() && mentions.len() < MAX_MENTIONS {
        if chars[i] == '@' && (i == 0 || !is_word_char(chars[i - 1])) {
            let start = i + 1;
            let mut end = start;
            while end < chars.len() && is_word_char(chars[end]) && end - start < MAX_MENTION_CHARS
            {
                end += 1;
            }
            let token: String = chars[start..end].iter().collect();
            if let Some(name) = sanitize_name(&token) {
                if !mentions.iter().any(|m| m.eq_ignore_ascii_case(&name)) {
                    mentions.push(name);
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    mentions
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whole-word, case-insensitive search. A name inside a larger word does not count.
fn contains_word(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let hay: Vec<char> = haystack.chars().collect();
    let pat: Vec<char> = needle.chars().collect();
    if pat.len() > hay.len() {
        return false;
    }
    let mut i = 0usize;
    while i + pat.len() <= hay.len() {
        let boundary_before = i == 0 || !is_word_char(hay[i - 1]);
        let boundary_after = i + pat.len() == hay.len() || !is_word_char(hay[i + pat.len()]);
        if boundary_before
            && boundary_after
            && hay[i..i + pat.len()]
                .iter()
                .zip(&pat)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_vanilla_line() {
        let message = ChatMessage::new(1_000, "§7<§fNotch§7> §fhello §cthere");
        assert_eq!(message.timestamp, 1_000);
        assert_eq!(message.sender.as_deref(), Some("Notch"));
        assert_eq!(message.plain, "<Notch> hello there");
        assert_eq!(message.channel, ChatChannel::General);
        assert_eq!(message.stack_count, 1);
        assert!(!message.segments.is_empty());
    }

    #[test]
    fn sender_shapes() {
        assert_eq!(extract_sender("<Notch> hi").as_deref(), Some("Notch"));
        assert_eq!(extract_sender("[MVP+] Notch: hi").as_deref(), Some("Notch"));
        assert_eq!(extract_sender("From Notch: hi").as_deref(), Some("Notch"));
        assert_eq!(extract_sender("To Notch: hi").as_deref(), Some("Notch"));
        assert_eq!(extract_sender("Party > Notch: hi").as_deref(), Some("Notch"));
        assert_eq!(extract_sender("no colon here"), None);
        assert_eq!(extract_sender("<broken"), None);
        assert_eq!(extract_sender("[unclosed Notch: hi"), None);
        assert_eq!(extract_sender("weird name!: hi"), None);
        assert_eq!(extract_sender(": empty"), None);
    }

    #[test]
    fn channel_detection_follows_the_documented_prefixes() {
        assert_eq!(ChatChannel::detect("Party > Notch: hi"), ChatChannel::Party);
        assert_eq!(ChatChannel::detect("[Party] hi"), ChatChannel::Party);
        assert_eq!(ChatChannel::detect("Guild > Notch: hi"), ChatChannel::Guild);
        assert_eq!(ChatChannel::detect("Team > Notch: hi"), ChatChannel::Team);
        assert_eq!(ChatChannel::detect("Coop > Notch: hi"), ChatChannel::Coop);
        assert_eq!(ChatChannel::detect("Social > Notch: hi"), ChatChannel::Social);
        assert_eq!(ChatChannel::detect("From Notch: hi"), ChatChannel::Private);
        assert_eq!(ChatChannel::detect("To Notch: hi"), ChatChannel::Private);
        assert_eq!(
            ChatChannel::detect("Notch whispers to you: hi"),
            ChatChannel::Private
        );
        assert_eq!(ChatChannel::detect("hello everyone"), ChatChannel::General);
        assert_eq!(ChatChannel::detect("From the bench: hi"), ChatChannel::Private);
        let party = ChatMessage::new(0, "§9Party §8> §fNotch: §ahi");
        assert_eq!(party.channel, ChatChannel::Party);
        let general = ChatMessage::new(0, "plain").with_channel(ChatChannel::System);
        assert_eq!(general.channel, ChatChannel::System);
    }

    #[test]
    fn mentions_are_whole_words_and_at_tokens() {
        let mut message = ChatMessage::new(0, "hey Notch and @Alex, notch again; Notchx no");
        assert_eq!(message.mentions, vec!["Alex".to_string()]);
        let added = message.detect_mentions(&["Notch", "Alex", "Steve"]);
        assert_eq!(added, 1); // Notch, Alex already present
        assert!(message.has_mention("notch"));
        assert!(message.has_mention("ALEX"));
        assert!(!message.has_mention("Steve"));
        assert!(!message.has_mention("Notchx"));

        let mut email = ChatMessage::new(0, "mail me at a@b.com");
        assert!(email.mentions.is_empty());
        email.detect_mentions(&["b"]);
        // "b" is a whole word inside "b.com"? '.' is a boundary, so it matches - but
        // mention detection is name-based and the caller only passes real names.
        assert!(email.has_mention("b"));
    }

    #[test]
    fn mention_caps_hold() {
        let mut message = ChatMessage::new(0, &"word ".repeat(MAX_MESSAGE_CHARS / 5));
        let names: Vec<String> = (0..MAX_MENTION_NAMES + 50).map(|i| format!("name{}", i)).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        message.detect_mentions(&refs);
        assert!(message.mentions.len() <= MAX_MENTIONS);
        for mention in &message.mentions {
            assert!(mention.chars().count() <= MAX_MENTION_CHARS);
        }
    }

    #[test]
    fn normalize_caps_hostile_fields() {
        let mut message = ChatMessage {
            raw: "§c".repeat(MAX_MESSAGE_CHARS),
            sender: Some("x".repeat(MAX_MENTION_CHARS * 4)),
            tab_id: Some("t".repeat(MAX_UUID_CHARS * 4)),
            mentions: vec!["M".repeat(MAX_MENTION_CHARS * 4); MAX_MENTIONS * 4],
            stack_count: 0,
            ..Default::default()
        };
        message.normalize();
        assert!(message.raw.chars().count() <= MAX_MESSAGE_CHARS);
        assert!(message.sender.as_ref().unwrap().chars().count() <= MAX_MENTION_CHARS);
        assert!(message.tab_id.as_ref().unwrap().chars().count() <= MAX_UUID_CHARS);
        assert!(message.mentions.len() <= MAX_MENTIONS);
        assert_eq!(message.stack_count, 1);
    }

    #[test]
    fn stacking_saturates() {
        let mut message = ChatMessage::new(0, "hi");
        for _ in 0..(MAX_STACK_COUNT + 100) {
            message.stack();
        }
        assert_eq!(message.stack_count, MAX_STACK_COUNT);
    }

    #[test]
    fn serde_round_trip() {
        let message = ChatMessage::new(42, "§ahello §lworld");
        let json = serde_json::to_string(&message).unwrap();
        let back: ChatMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(back, message);
        // Missing fields take defaults, including stack_count 1.
        let minimal: ChatMessage = serde_json::from_str("{}").unwrap();
        assert_eq!(minimal.stack_count, 1);
        assert_eq!(minimal.channel, ChatChannel::General);
    }
}
