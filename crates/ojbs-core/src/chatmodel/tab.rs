//! [`ChatTab`], its wildcard/negation match patterns, and the [`ChatTabs`] registry.
//!
//! Lunar's tab model base is `...rwnyhxxezmbuzr.fciwkoxbtqrfrv` (id, type, name, lines,
//! unread, input prefix); the tab type enum is
//! `...rwnyhxxezmbuzr.jxdzbotdyseewr.lritxotvzixfss` (ALL, PM, PARTY, GUILD, COOP,
//! SOCIAL, players, custom); custom tabs are `...rwnyhxxezmbuzr.jmgyxkbdffjuxk` with a
//! query matcher that supports wildcards and negation; the registry and ordering is
//! `...bimwsywvsvgghp.ifxqsrmtloogur`; per-tab settings
//! (`chatTabHideFromAll`, `chatTabUnreadBadge`, custom name/rule/input prefix) are
//! `...gqnbbyiyclvrkh.*`.
//!
//! This port keeps the four kinds the ticket names - ALL, PM, PLAYER, CUSTOM - plus the
//! per-tab fields the corpus shows: input prefix, hide-from-all and unread. Matching is
//! case-insensitive; `*` matches any run (including empty), `?` exactly one char, and a
//! pattern that starts with `-` is a negation. Glob matching is the iterative
//! star-backtracking form, bounded by [`MAX_PATTERN_CHARS`] and [`MAX_MESSAGE_CHARS`], so a
//! hostile pattern cannot backtrack exponentially.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::chatmodel::{
    MAX_MESSAGE_CHARS, MAX_PATTERN_CHARS, MAX_STACK_COUNT, MAX_TAB_NAME_CHARS,
    MAX_TAB_PATTERNS, MAX_TAB_PREFIX_CHARS, MAX_TABS, MAX_UUID_CHARS, TAB_ALL, TAB_PM,
};
use crate::chatmodel::message::ChatMessage;
use crate::serverdata::colour::cap_chars;

/// What kind of tab this is (Lunar's tab type enum, folded to the four the ticket names).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ChatTabKind {
    /// Everything.
    #[default]
    All,
    /// Private messages.
    Pm,
    /// One player's messages and mentions.
    Player,
    /// Pattern-driven tab.
    Custom,
}

impl ChatTabKind {
    /// Wire name (`ALL`, `PM`, `PLAYER`, `CUSTOM`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Pm => "PM",
            Self::Player => "PLAYER",
            Self::Custom => "CUSTOM",
        }
    }
}

/// One match pattern: a glob over the plain chat text, optionally negated with a
/// leading `-`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TabPattern {
    /// Glob text (`*`, `?`); literal otherwise.
    pub pattern: String,
    /// When true, a hit excludes the tab instead of including it.
    pub negate: bool,
}

impl TabPattern {
    /// Parse `"pattern"` or `"-pattern"`. Returns `None` for an empty body.
    pub fn parse(spec: &str) -> Option<Self> {
        let spec = spec.trim();
        let (negate, body) = match spec.strip_prefix('-') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, spec),
        };
        if body.is_empty() {
            return None;
        }
        Some(Self { pattern: cap_chars(body, MAX_PATTERN_CHARS), negate })
    }

    /// The spec this pattern round-trips to (`-pattern` when negated).
    pub fn spec(&self) -> String {
        if self.negate {
            format!("-{}", self.pattern)
        } else {
            self.pattern.clone()
        }
    }

    /// True when the pattern hits `text` (ignoring negation - [`ChatTab`] combines).
    pub fn hits(&self, text: &str) -> bool {
        glob_match(&self.pattern, text)
    }

    /// Cap the pattern text and drop an empty body.
    pub fn normalize(&mut self) {
        self.pattern = cap_chars(self.pattern.trim(), MAX_PATTERN_CHARS);
    }
}

/// Bounded, case-insensitive glob: `*` any run, `?` one char, all else literal.
///
/// Iterative with star backtracking - no recursion, no exponential blowup. Pattern is
/// capped at [`MAX_PATTERN_CHARS`] chars and text at [`MAX_MESSAGE_CHARS`].
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().take(MAX_PATTERN_CHARS).collect();
    let t: Vec<char> = text.chars().take(MAX_MESSAGE_CHARS).collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi].eq_ignore_ascii_case(&t[ti])) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// One chat tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatTab {
    /// Stable id: `ALL`, `PM`, a UUID for custom tabs, a player name for player tabs.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Kind.
    pub kind: ChatTabKind,
    /// Inclusion/negation patterns (only consulted for [`ChatTabKind::Custom`]).
    pub patterns: Vec<TabPattern>,
    /// Unread lines since the tab was last active.
    pub unread: u32,
    /// True for the tab currently shown.
    pub active: bool,
    /// Text prefixed into the input box when this tab is active (`/msg `, `player:`).
    pub input_prefix: String,
    /// Lines routed here are also hidden from the ALL tab (`chatTabHideFromAll`).
    pub hide_from_all: bool,
}

impl Default for ChatTab {
    fn default() -> Self {
        Self {
            id: TAB_ALL.to_string(),
            name: "All".to_string(),
            kind: ChatTabKind::All,
            patterns: Vec::new(),
            unread: 0,
            active: false,
            input_prefix: String::new(),
            hide_from_all: false,
        }
    }
}

impl ChatTab {
    /// A tab with no patterns.
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: ChatTabKind) -> Self {
        let mut tab = Self { id: id.into(), name: name.into(), kind, ..Default::default() };
        tab.normalize();
        tab
    }

    /// One of the built-in tabs (ALL or PM), which [`ChatTabs::remove`] refuses.
    pub fn builtin(id: &str, name: &str, kind: ChatTabKind) -> Self {
        Self::new(id, name, kind)
    }

    /// True for the ALL and PM tabs that always exist.
    pub fn is_builtin(&self) -> bool {
        matches!(self.kind, ChatTabKind::All | ChatTabKind::Pm)
    }

    /// Add a pattern from its spec string. Returns the pattern count.
    pub fn add_pattern(&mut self, spec: &str) -> Result<usize, TabError> {
        if self.patterns.len() >= MAX_TAB_PATTERNS {
            return Err(TabError::TooManyPatterns(self.id.clone()));
        }
        let pattern = TabPattern::parse(spec).ok_or_else(|| TabError::InvalidPattern(spec.to_string()))?;
        self.patterns.push(pattern);
        Ok(self.patterns.len())
    }

    /// Remove every pattern at `index`-matching spec; returns how many were removed.
    pub fn remove_pattern(&mut self, spec: &str) -> usize {
        let before = self.patterns.len();
        self.patterns.retain(|p| p.spec() != spec);
        before - self.patterns.len()
    }

    /// Does this tab take `message`?
    ///
    /// - ALL: everything.
    /// - PM: the private channel.
    /// - PLAYER: the sender or a mention is this tab's name.
    /// - CUSTOM: the patterns decide. Positive patterns must hit at least one of the
    ///   message text, sender or channel name; any negated pattern that hits excludes.
    ///   A custom tab with no positive patterns starts from "match".
    pub fn matches(&self, message: &ChatMessage) -> bool {
        match self.kind {
            ChatTabKind::All => true,
            ChatTabKind::Pm => message.channel.is_private(),
            ChatTabKind::Player => {
                message
                    .sender
                    .as_deref()
                    .is_some_and(|sender| sender.eq_ignore_ascii_case(&self.name))
                    || message.has_mention(&self.name)
            }
            ChatTabKind::Custom => self.patterns_match(message),
        }
    }

    fn patterns_match(&self, message: &ChatMessage) -> bool {
        let channel = message.channel.as_str();
        let mut haystacks: Vec<&str> = vec![message.plain.as_str(), channel];
        if let Some(sender) = message.sender.as_deref() {
            haystacks.push(sender);
        }
        let mut positive_hit = false;
        let mut has_positive = false;
        for pattern in &self.patterns {
            let hit = haystacks.iter().any(|text| pattern.hits(text));
            if pattern.negate {
                if hit {
                    return false;
                }
            } else {
                has_positive = true;
                positive_hit |= hit;
            }
        }
        !has_positive || positive_hit
    }

    /// Cap every field and drop dead patterns.
    pub fn normalize(&mut self) {
        self.id = cap_chars(self.id.trim(), MAX_UUID_CHARS);
        if self.id.is_empty() {
            self.id = TAB_ALL.to_string();
        }
        self.name = cap_chars(self.name.trim(), MAX_TAB_NAME_CHARS);
        if self.name.is_empty() {
            self.name = self.id.clone();
        }
        self.input_prefix = cap_chars(self.input_prefix.trim(), MAX_TAB_PREFIX_CHARS);
        self.unread = self.unread.min(MAX_STACK_COUNT);
        let mut patterns = Vec::new();
        for mut pattern in std::mem::take(&mut self.patterns) {
            pattern.normalize();
            if pattern.pattern.is_empty() || patterns.len() >= MAX_TAB_PATTERNS {
                continue;
            }
            patterns.push(pattern);
        }
        self.patterns = patterns;
    }
}

/// Tab registry errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabError {
    /// A tab with this id already exists.
    DuplicateId(String),
    /// No tab with this id.
    NotFound(String),
    /// ALL and PM cannot be removed.
    BuiltIn(String),
    /// The registry already holds [`MAX_TABS`].
    Full,
    /// Empty or invalid tab name.
    InvalidName,
    /// The pattern is empty.
    InvalidPattern(String),
    /// The tab already holds [`MAX_TAB_PATTERNS`].
    TooManyPatterns(String),
    /// Reorder input is not a permutation of the current ids.
    InvalidOrder,
}

impl fmt::Display for TabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateId(id) => write!(f, "tab id already exists: {id}"),
            Self::NotFound(id) => write!(f, "no such tab: {id}"),
            Self::BuiltIn(id) => write!(f, "built-in tab cannot be removed: {id}"),
            Self::Full => write!(f, "tab registry is full (max {MAX_TABS})"),
            Self::InvalidName => f.write_str("tab name is empty or invalid"),
            Self::InvalidPattern(spec) => write!(f, "invalid tab pattern: {spec:?}"),
            Self::TooManyPatterns(id) => {
                write!(f, "tab {id} already has {MAX_TAB_PATTERNS} patterns")
            }
            Self::InvalidOrder => f.write_str("reorder is not a permutation of the tab ids"),
        }
    }
}

impl std::error::Error for TabError {}

/// The tab registry: ordered tabs, one active, unread counts, and line routing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatTabs {
    /// Tabs in display order.
    pub tabs: Vec<ChatTab>,
}

impl Default for ChatTabs {
    fn default() -> Self {
        Self {
            tabs: vec![
                ChatTab::builtin(TAB_ALL, "All", ChatTabKind::All),
                ChatTab::builtin(TAB_PM, "PM", ChatTabKind::Pm),
            ],
        }
    }
}

impl ChatTabs {
    /// An empty registry (no built-ins); call [`normalize`](Self::normalize) to add them.
    pub fn empty() -> Self {
        Self { tabs: Vec::new() }
    }

    /// Look up a tab by id.
    pub fn find(&self, id: &str) -> Option<&ChatTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    /// Look up a tab by id, mutably.
    pub fn find_mut(&mut self, id: &str) -> Option<&mut ChatTab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    /// The active tab's id.
    pub fn active_id(&self) -> Option<&str> {
        self.tabs.iter().find(|tab| tab.active).map(|tab| tab.id.as_str())
    }

    /// Append a tab. Returns its index. Adding an active tab deactivates the rest.
    pub fn add(&mut self, tab: ChatTab) -> Result<usize, TabError> {
        let mut tab = tab;
        tab.normalize();
        if self.find(&tab.id).is_some() {
            return Err(TabError::DuplicateId(tab.id));
        }
        if self.tabs.len() >= MAX_TABS {
            return Err(TabError::Full);
        }
        if tab.active {
            for other in &mut self.tabs {
                other.active = false;
            }
        }
        self.tabs.push(tab);
        Ok(self.tabs.len() - 1)
    }

    /// Rename a tab. The name is trimmed and capped; empty is refused.
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), TabError> {
        let name = cap_chars(name.trim(), MAX_TAB_NAME_CHARS);
        if name.is_empty() {
            return Err(TabError::InvalidName);
        }
        let tab = self.find_mut(id).ok_or_else(|| TabError::NotFound(id.to_string()))?;
        tab.name = name;
        Ok(())
    }

    /// Remove a tab and return it. ALL and PM are refused.
    pub fn remove(&mut self, id: &str) -> Result<ChatTab, TabError> {
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or_else(|| TabError::NotFound(id.to_string()))?;
        if self.tabs[index].is_builtin() {
            return Err(TabError::BuiltIn(id.to_string()));
        }
        let removed = self.tabs.remove(index);
        if removed.active {
            if let Some(first) = self.tabs.first_mut() {
                first.active = true;
            }
        }
        Ok(removed)
    }

    /// Move a tab to index `to` (clamped to the last slot). Returns the final index.
    pub fn move_tab(&mut self, id: &str, to: usize) -> Result<usize, TabError> {
        let from = self
            .tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or_else(|| TabError::NotFound(id.to_string()))?;
        let tab = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, tab);
        Ok(to)
    }

    /// Reorder to exactly `ids`. The slice must be a permutation of the current ids.
    pub fn reorder(&mut self, ids: &[&str]) -> Result<(), TabError> {
        if ids.len() != self.tabs.len() {
            return Err(TabError::InvalidOrder);
        }
        let mut reordered = Vec::with_capacity(ids.len());
        for id in ids {
            let index = self
                .tabs
                .iter()
                .position(|tab| tab.id == *id)
                .ok_or(TabError::InvalidOrder)?;
            if reordered.iter().any(|tab: &ChatTab| tab.id == *id) {
                return Err(TabError::InvalidOrder);
            }
            reordered.push(self.tabs[index].clone());
        }
        self.tabs = reordered;
        Ok(())
    }

    /// Make one tab active, clearing every other active flag.
    pub fn set_active(&mut self, id: &str) -> Result<(), TabError> {
        if self.find(id).is_none() {
            return Err(TabError::NotFound(id.to_string()));
        }
        for tab in &mut self.tabs {
            tab.active = tab.id == id;
        }
        if let Some(tab) = self.find_mut(id) {
            tab.unread = 0;
        }
        Ok(())
    }

    /// Clear one tab's unread count.
    pub fn clear_unread(&mut self, id: &str) -> bool {
        match self.find_mut(id) {
            Some(tab) => {
                tab.unread = 0;
                true
            }
            None => false,
        }
    }

    /// Ids of every tab that takes `message`, in registry order.
    ///
    /// The ALL tab is left out when a matching specific tab has `hide_from_all` set.
    pub fn matching_tabs(&self, message: &ChatMessage) -> Vec<String> {
        let matches: Vec<&ChatTab> = self.tabs.iter().filter(|tab| tab.matches(message)).collect();
        let hide_all = matches
            .iter()
            .any(|tab| tab.kind != ChatTabKind::All && tab.hide_from_all);
        matches
            .into_iter()
            .filter(|tab| !(tab.kind == ChatTabKind::All && hide_all))
            .map(|tab| tab.id.clone())
            .collect()
    }

    /// Route `message` into tabs: set `tab_id` to the first matching specific tab (or
    /// ALL), increment unread on every matching tab that is not active. Returns the
    /// matching ids.
    pub fn route(&mut self, message: &mut ChatMessage) -> Vec<String> {
        let matching = self.matching_tabs(message);
        if matching.is_empty() {
            message.tab_id = None;
            return matching;
        }
        let chosen = matching
            .iter()
            .find(|id| id.as_str() != TAB_ALL)
            .cloned()
            .unwrap_or_else(|| TAB_ALL.to_string());
        message.tab_id = Some(chosen);
        let active = self.active_id().map(str::to_string);
        for id in &matching {
            if active.as_deref() == Some(id.as_str()) {
                continue;
            }
            if let Some(tab) = self.find_mut(id) {
                tab.unread = tab.unread.saturating_add(1).min(MAX_STACK_COUNT);
            }
        }
        matching
    }

    /// Re-apply caps, dedupe ids, ensure ALL and PM exist, and keep exactly one active
    /// tab (ALL when none was). The active tab's unread count is cleared.
    pub fn normalize(&mut self) {
        let mut seen: Vec<String> = Vec::new();
        self.tabs.retain_mut(|tab| {
            tab.normalize();
            if seen.iter().any(|id| id.eq_ignore_ascii_case(&tab.id)) {
                return false;
            }
            seen.push(tab.id.clone());
            true
        });
        if !seen.iter().any(|id| id == TAB_ALL) {
            self.tabs.insert(0, ChatTab::builtin(TAB_ALL, "All", ChatTabKind::All));
        }
        if self.find(TAB_PM).is_none() {
            let index = self
                .tabs
                .iter()
                .position(|tab| tab.id == TAB_ALL)
                .map(|i| i + 1)
                .unwrap_or(0);
            self.tabs.insert(index, ChatTab::builtin(TAB_PM, "PM", ChatTabKind::Pm));
        }
        self.tabs.truncate(MAX_TABS);
        let active = self.tabs.iter().position(|tab| tab.active);
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            tab.active = Some(index) == active;
        }
        match active {
            Some(index) => self.tabs[index].unread = 0,
            None => {
                if let Some(first) = self.tabs.first_mut() {
                    first.active = true;
                    first.unread = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chatmodel::message::ChatChannel;

    #[test]
    fn glob_wildcards_and_case() {
        assert!(glob_match("hello", "hello"));
        assert!(glob_match("Hello*", "hello world"));
        assert!(glob_match("*world", "hello world"));
        assert!(glob_match("h?llo", "hello"));
        assert!(!glob_match("h?llo", "heello"));
        assert!(glob_match("*", ""));
        assert!(glob_match("a*b*c", "aXXbYYc"));
        assert!(!glob_match("a*b*c", "aXXbYY"));
        assert!(glob_match("[Party]", "[party]"));
        assert!(!glob_match("", "anything"));
    }

    #[test]
    fn glob_backtracking_is_bounded_and_correct() {
        // Pathological for naive recursion, linear for star backtracking.
        let pattern = "*a*a*a*a*a*a*a*a*b";
        let text = "a".repeat(1000);
        assert!(!glob_match(pattern, &text));
        assert!(glob_match(pattern, &(text + "b")));
    }

    #[test]
    fn pattern_parse_and_spec() {
        assert_eq!(TabPattern::parse("  hi* "), Some(TabPattern { pattern: "hi*".into(), negate: false }));
        assert_eq!(
            TabPattern::parse("-spam*"),
            Some(TabPattern { pattern: "spam*".into(), negate: true })
        );
        assert_eq!(TabPattern::parse("   "), None);
        assert_eq!(TabPattern::parse("-"), None);
        let pattern = TabPattern::parse("-x").unwrap();
        assert_eq!(pattern.spec(), "-x");
        assert!(pattern.hits("x"));
        assert!(!pattern.hits("xyz"));
    }

    #[test]
    fn tab_kinds_match() {
        let all = ChatTab::new(TAB_ALL, "All", ChatTabKind::All);
        let pm = ChatTab::new(TAB_PM, "PM", ChatTabKind::Pm);
        let player = ChatTab::new("player:Notch", "Notch", ChatTabKind::Player);
        let mut custom = ChatTab::new("custom:1", "Trade", ChatTabKind::Custom);
        custom.add_pattern("trade*").unwrap();

        let general = ChatMessage::new(0, "<Notch> hello");
        let private = ChatMessage::new(0, "From Alex: hi").with_channel(ChatChannel::Private);
        let trade = ChatMessage::new(0, "Trade request from Alex");
        assert!(all.matches(&general));
        assert!(!pm.matches(&general));
        assert!(pm.matches(&private));
        assert!(player.matches(&general));
        assert!(!player.matches(&trade));
        assert!(custom.matches(&trade));
        assert!(!custom.matches(&general));
    }

    #[test]
    fn negation_excludes() {
        let mut tab = ChatTab::new("custom:1", "No spam", ChatTabKind::Custom);
        tab.add_pattern("*").unwrap();
        tab.add_pattern("-spam*").unwrap();
        assert!(tab.matches(&ChatMessage::new(0, "hello")));
        assert!(!tab.matches(&ChatMessage::new(0, "spam hello")));
        // Only negations: match unless one hits.
        let mut only_neg = ChatTab::new("custom:2", "Only neg", ChatTabKind::Custom);
        only_neg.add_pattern("-spam*").unwrap();
        assert!(only_neg.matches(&ChatMessage::new(0, "hello")));
        assert!(!only_neg.matches(&ChatMessage::new(0, "spam")));
        // No patterns at all: custom matches everything.
        let empty = ChatTab::new("custom:3", "Empty", ChatTabKind::Custom);
        assert!(empty.matches(&ChatMessage::new(0, "anything")));
    }

    #[test]
    fn tab_add_rename_remove_reorder() {
        let mut tabs = ChatTabs::default();
        tabs.normalize();
        assert_eq!(tabs.tabs.len(), 2);
        assert_eq!(tabs.active_id(), Some(TAB_ALL));

        let index = tabs.add(ChatTab::new("custom:1", "Trade", ChatTabKind::Custom)).unwrap();
        assert_eq!(index, 2);
        assert_eq!(tabs.add(ChatTab::new("custom:1", "Dup", ChatTabKind::Custom)), Err(TabError::DuplicateId("custom:1".into())));

        tabs.rename("custom:1", "  Trading  ").unwrap();
        assert_eq!(tabs.find("custom:1").unwrap().name, "Trading");
        assert_eq!(tabs.rename("custom:1", "   "), Err(TabError::InvalidName));
        assert_eq!(tabs.rename("nope", "x"), Err(TabError::NotFound("nope".into())));

        assert_eq!(tabs.move_tab("custom:1", 0).unwrap(), 0);
        assert_eq!(tabs.tabs[0].id, "custom:1");
        tabs.reorder(&["ALL", "PM", "custom:1"]).unwrap();
        assert_eq!(tabs.tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["ALL", "PM", "custom:1"]);
        assert_eq!(tabs.reorder(&["ALL", "ALL", "custom:1"]), Err(TabError::InvalidOrder));
        assert_eq!(tabs.reorder(&["ALL", "PM"]), Err(TabError::InvalidOrder));

        assert_eq!(tabs.remove("ALL"), Err(TabError::BuiltIn("ALL".into())));
        assert_eq!(tabs.remove("PM"), Err(TabError::BuiltIn("PM".into())));
        assert_eq!(tabs.remove("custom:1").unwrap().id, "custom:1");
        assert_eq!(tabs.remove("custom:1"), Err(TabError::NotFound("custom:1".into())));
    }

    #[test]
    fn tab_capacity_and_pattern_cap() {
        let mut tabs = ChatTabs::default();
        for i in 0..(MAX_TABS + 10) {
            let _ = tabs.add(ChatTab::new(format!("custom:{i}"), format!("T{i}"), ChatTabKind::Custom));
        }
        assert_eq!(tabs.tabs.len(), MAX_TABS);
        let mut tab = ChatTab::new("c", "C", ChatTabKind::Custom);
        for i in 0..MAX_TAB_PATTERNS {
            tab.add_pattern(&format!("p{i}")).unwrap();
        }
        assert!(tab.add_pattern("one-too-many").is_err());
        assert_eq!(tab.remove_pattern("p0"), 1);
        assert_eq!(tab.remove_pattern("p0"), 0);
        tab.add_pattern("back").unwrap();
    }

    #[test]
    fn routing_sets_tab_and_unread() {
        let mut tabs = ChatTabs::default();
        tabs.normalize();
        tabs.set_active(TAB_ALL).unwrap();
        let party = ChatTab::new("party", "Party", ChatTabKind::Custom);
        let mut party = party;
        party.add_pattern("Party >*").unwrap();
        tabs.add(party).unwrap();

        let mut message = ChatMessage::new(0, "Party > Notch: hi");
        let matched = tabs.route(&mut message);
        assert_eq!(matched, vec!["ALL".to_string(), "party".to_string()]);
        assert_eq!(message.tab_id.as_deref(), Some("party"));
        assert_eq!(tabs.find("party").unwrap().unread, 1);
        assert_eq!(tabs.find(TAB_ALL).unwrap().unread, 0); // ALL is active
    }

    #[test]
    fn routing_respects_hide_from_all_and_active() {
        let mut tabs = ChatTabs::default();
        tabs.normalize();
        tabs.set_active("party").ok();
        let mut party = ChatTab::new("party", "Party", ChatTabKind::Custom);
        party.add_pattern("Party >*").unwrap();
        party.hide_from_all = true;
        tabs.add(party).unwrap();
        tabs.set_active("party").unwrap();

        let mut message = ChatMessage::new(0, "Party > Notch: hi");
        let matched = tabs.route(&mut message);
        assert_eq!(matched, vec!["party".to_string()]);
        assert_eq!(tabs.find("party").unwrap().unread, 0); // active
        assert_eq!(tabs.find(TAB_ALL).unwrap().unread, 0);

        let mut other = ChatMessage::new(0, "plain");
        tabs.route(&mut other);
        assert_eq!(tabs.find(TAB_ALL).unwrap().unread, 1);
    }

    #[test]
    fn normalize_restores_builtins_and_one_active() {
        let mut tabs = ChatTabs { tabs: vec![
            ChatTab { id: "x".into(), active: true, ..ChatTab::new("x", "X", ChatTabKind::Custom) },
            ChatTab { id: "x".into(), active: true, ..ChatTab::new("x", "X2", ChatTabKind::Custom) },
            ChatTab { id: "y".into(), active: true, ..ChatTab::new("y", "Y", ChatTabKind::Custom) },
        ] };
        tabs.normalize();
        assert!(tabs.find(TAB_ALL).is_some());
        assert!(tabs.find(TAB_PM).is_some());
        assert_eq!(tabs.tabs.iter().filter(|t| t.active).count(), 1);
        assert_eq!(tabs.tabs.iter().filter(|t| t.id == "x").count(), 1);
        assert_eq!(tabs.active_id(), Some("x"));
        assert_eq!(tabs.find("x").unwrap().unread, 0);

        tabs.set_active("y").unwrap();
        assert_eq!(tabs.active_id(), Some("y"));
        assert_eq!(tabs.tabs.iter().filter(|t| t.active).count(), 1);
    }

    #[test]
    fn hostile_patterns_and_names_are_capped() {
        let mut tab = ChatTab::new("t".repeat(MAX_UUID_CHARS * 4), "n".repeat(MAX_TAB_NAME_CHARS * 4), ChatTabKind::Custom);
        tab.add_pattern(&"*".repeat(MAX_PATTERN_CHARS * 4)).unwrap();
        tab.normalize();
        assert!(tab.id.chars().count() <= MAX_UUID_CHARS);
        assert!(tab.name.chars().count() <= MAX_TAB_NAME_CHARS);
        assert!(tab.patterns[0].pattern.chars().count() <= MAX_PATTERN_CHARS);
        assert!(glob_match(&"*".repeat(1000), &"x".repeat(MAX_MESSAGE_CHARS * 2)));
    }
}
