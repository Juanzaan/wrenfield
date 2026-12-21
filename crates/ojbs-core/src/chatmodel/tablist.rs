//! [`TabListEntry`], the tab-list header/footer and sorting.
//!
//! The serverdata tab-list parser ([`crate::serverdata::tablist`]) already turns one
//! displayed row into prefix/name/suffix/ping/team colour. This module is the chat-facing
//! model on top of it: identity (uuid), display name, ping, game mode and team, plus the
//! header/footer lines and the sort orders the Lunar tab list offers.
//!
//! Bounds match the serverdata parser: at most [`MAX_TABLIST_ENTRIES`] entries, text
//! capped at [`MAX_TABLIST_TEXT_CHARS`], ping clamped to `MAX_PING` (`9999`; unknown is
//! `None`, never a negative number - `u16` cannot hold one).

use serde::{Deserialize, Serialize};

use crate::chatmodel::{
    MAX_TABLIST_ENTRIES, MAX_TABLIST_TEXT_CHARS, MAX_TEAM_CHARS, MAX_UUID_CHARS,
};
use crate::serverdata::colour::cap_chars;
use crate::serverdata::tablist::MAX_PING;

/// The game mode a tab-list entry reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    /// Survival.
    #[default]
    Survival,
    /// Creative.
    Creative,
    /// Adventure.
    Adventure,
    /// Spectator.
    Spectator,
    /// Anything else, round-tripped by name.
    Other(String),
}

impl GameMode {
    /// Stable wire name.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
            Self::Other(name) => name,
        }
    }

    /// Sort rank: the four vanilla modes in server order, then `Other`.
    pub const fn rank(&self) -> u8 {
        match self {
            Self::Survival => 0,
            Self::Creative => 1,
            Self::Adventure => 2,
            Self::Spectator => 3,
            Self::Other(_) => 4,
        }
    }
}

/// One row of the tab list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TabListEntry {
    /// Player UUID as sent by the server (kept as a string - no uuid dependency).
    pub uuid: String,
    /// Plain player name.
    pub name: String,
    /// Display name, possibly with colour codes.
    pub display_name: String,
    /// Latency in milliseconds; `None` when the server reports it as unknown.
    pub ping: Option<u16>,
    /// Game mode.
    pub game_mode: GameMode,
    /// Scoreboard team name, when the entry belongs to one.
    pub team: Option<String>,
}

impl TabListEntry {
    /// A bare entry with the default game mode.
    pub fn new(uuid: impl Into<String>, name: impl Into<String>) -> Self {
        Self { uuid: uuid.into(), name: name.into(), ..Default::default() }
    }

    /// Cap every string and clamp the ping.
    pub fn normalize(&mut self) {
        self.uuid = cap_chars(self.uuid.trim(), MAX_UUID_CHARS);
        self.name = cap_chars(self.name.trim(), MAX_TABLIST_TEXT_CHARS);
        self.display_name = cap_chars(&self.display_name, MAX_TABLIST_TEXT_CHARS);
        if self.display_name.is_empty() {
            self.display_name = self.name.clone();
        }
        self.ping = self.ping.map(|ping| ping.min(MAX_PING));
        self.team = self
            .team
            .as_deref()
            .map(|team| cap_chars(team.trim(), MAX_TEAM_CHARS))
            .filter(|team| !team.is_empty());
    }

    /// Sort key for the plain name, case-insensitive.
    fn name_key(&self) -> String {
        self.name.to_lowercase()
    }
}

/// Tab-list errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabListError {
    /// The list already holds [`MAX_TABLIST_ENTRIES`] distinct entries.
    Full,
}

impl std::fmt::Display for TabListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Full => write!(f, "tab list is full (max {MAX_TABLIST_ENTRIES})"),
        }
    }
}

impl std::error::Error for TabListError {}

/// How [`TabList::sorted`] orders entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabSortKey {
    /// Alphabetical by name.
    #[default]
    Name,
    /// Lowest ping first; unknown pings last.
    Ping,
    /// Team name, then player name.
    Team,
    /// Game mode, then player name.
    GameMode,
    /// Arrival order (the list as stored).
    Insertion,
}

/// The tab list: entries plus header and footer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TabList {
    /// Entries in arrival order; use [`sorted`](Self::sorted) for display order.
    pub entries: Vec<TabListEntry>,
    /// Header text (may carry colour codes).
    pub header: String,
    /// Footer text (may carry colour codes).
    pub footer: String,
}

impl TabList {
    /// An empty tab list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace an entry. Matching is by UUID when the entry has one, by name
    /// otherwise. Returns the entry's index. A new entry on a full list is refused.
    pub fn upsert(&mut self, entry: TabListEntry) -> Result<usize, TabListError> {
        let mut entry = entry;
        entry.normalize();
        let existing = self.entries.iter().position(|current| {
            if !entry.uuid.is_empty() && !current.uuid.is_empty() {
                current.uuid == entry.uuid
            } else {
                !entry.name.is_empty() && current.name == entry.name
            }
        });
        match existing {
            Some(index) => {
                self.entries[index] = entry;
                Ok(index)
            }
            None => {
                if self.entries.len() >= MAX_TABLIST_ENTRIES {
                    return Err(TabListError::Full);
                }
                self.entries.push(entry);
                Ok(self.entries.len() - 1)
            }
        }
    }

    /// Remove by UUID (or by name when `key` is not a known UUID). Returns the entry.
    pub fn remove(&mut self, key: &str) -> Option<TabListEntry> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.uuid == key)
            .or_else(|| self.entries.iter().position(|entry| entry.name == key))?;
        Some(self.entries.remove(index))
    }

    /// Drop every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Set the header and footer, capped.
    pub fn set_header_footer(&mut self, header: &str, footer: &str) {
        self.header = cap_chars(header, MAX_TABLIST_TEXT_CHARS);
        self.footer = cap_chars(footer, MAX_TABLIST_TEXT_CHARS);
    }

    /// Update one entry's ping. Returns false when the entry is not in the list.
    pub fn set_ping(&mut self, uuid: &str, ping: Option<u16>) -> bool {
        match self.entries.iter_mut().find(|entry| entry.uuid == uuid) {
            Some(entry) => {
                entry.ping = ping.map(|ping| ping.min(MAX_PING));
                true
            }
            None => false,
        }
    }

    /// Entries in `key` order. The sort is stable, so ties keep arrival order.
    pub fn sorted(&self, key: TabSortKey) -> Vec<&TabListEntry> {
        let mut entries: Vec<&TabListEntry> = self.entries.iter().collect();
        entries.sort_by(|a, b| compare(a, b, key));
        entries
    }

    /// Sort the stored list in place.
    pub fn sort(&mut self, key: TabSortKey) {
        self.entries.sort_by(|a, b| compare(a, b, key));
    }

    /// Cap text and drop duplicate entries (same UUID, keeping the last), then truncate
    /// to the entry cap.
    pub fn normalize(&mut self) {
        self.header = cap_chars(&self.header, MAX_TABLIST_TEXT_CHARS);
        self.footer = cap_chars(&self.footer, MAX_TABLIST_TEXT_CHARS);
        for entry in &mut self.entries {
            entry.normalize();
        }
        let mut seen: Vec<String> = Vec::new();
        let mut deduped: Vec<TabListEntry> = Vec::new();
        for entry in self.entries.drain(..).rev() {
            if !entry.uuid.is_empty() && seen.iter().any(|uuid| *uuid == entry.uuid) {
                continue;
            }
            if !entry.uuid.is_empty() {
                seen.push(entry.uuid.clone());
            }
            deduped.push(entry);
        }
        deduped.reverse();
        deduped.truncate(MAX_TABLIST_ENTRIES);
        self.entries = deduped;
    }
}

fn compare(a: &TabListEntry, b: &TabListEntry, key: TabSortKey) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match key {
        TabSortKey::Name => a.name_key().cmp(&b.name_key()).then_with(|| a.uuid.cmp(&b.uuid)),
        TabSortKey::Ping => match (a.ping, b.ping) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| a.name_key().cmp(&b.name_key())),
        TabSortKey::Team => match (a.team.as_deref(), b.team.as_deref()) {
            (Some(x), Some(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| a.name_key().cmp(&b.name_key())),
        TabSortKey::GameMode => a
            .game_mode
            .rank()
            .cmp(&b.game_mode.rank())
            .then_with(|| a.game_mode.as_str().cmp(b.game_mode.as_str()))
            .then_with(|| a.name_key().cmp(&b.name_key())),
        TabSortKey::Insertion => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_replaces_by_uuid_or_name() {
        let mut list = TabList::new();
        assert_eq!(list.upsert(TabListEntry::new("u1", "Notch")).unwrap(), 0);
        assert_eq!(list.upsert(TabListEntry::new("u2", "Alex")).unwrap(), 1);
        let mut updated = TabListEntry::new("u1", "Notch");
        updated.ping = Some(42);
        assert_eq!(list.upsert(updated).unwrap(), 0);
        assert_eq!(list.entries.len(), 2);
        assert_eq!(list.entries[0].ping, Some(42));

        // No UUID: matched by name.
        let mut named = TabListEntry::new("", "Alex");
        named.team = Some("red".into());
        assert_eq!(list.upsert(named).unwrap(), 1);
        assert_eq!(list.entries[1].team.as_deref(), Some("red"));
    }

    #[test]
    fn remove_and_ping() {
        let mut list = TabList::new();
        list.upsert(TabListEntry::new("u1", "Notch")).unwrap();
        assert!(list.set_ping("u1", Some(1234)));
        assert_eq!(list.entries[0].ping, Some(1234));
        assert!(list.set_ping("u1", Some(u16::MAX)));
        assert_eq!(list.entries[0].ping, Some(MAX_PING));
        assert!(!list.set_ping("nope", Some(1)));
        assert_eq!(list.remove("Notch").unwrap().uuid, "u1");
        assert!(list.remove("u1").is_none());
    }

    #[test]
    fn header_footer_capped() {
        let mut list = TabList::new();
        list.set_header_footer(&"H".repeat(MAX_TABLIST_TEXT_CHARS * 3), "footer");
        assert_eq!(list.header.chars().count(), MAX_TABLIST_TEXT_CHARS);
        assert_eq!(list.footer, "footer");
    }

    #[test]
    fn sort_orders() {
        let mut list = TabList::new();
        let mut a = TabListEntry::new("u2", "bravo");
        a.ping = Some(200);
        a.team = Some("Zeta".into());
        a.game_mode = GameMode::Creative;
        let mut b = TabListEntry::new("u1", "Alpha");
        b.ping = None;
        b.team = None;
        b.game_mode = GameMode::Spectator;
        let mut c = TabListEntry::new("u3", "charlie");
        c.ping = Some(50);
        c.team = Some("alpha".into());
        c.game_mode = GameMode::Survival;
        for entry in [a, b, c] {
            list.upsert(entry).unwrap();
        }

        let names: Vec<&str> = list.sorted(TabSortKey::Name).iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "bravo", "charlie"]);

        let pings: Vec<Option<u16>> = list.sorted(TabSortKey::Ping).iter().map(|e| e.ping).collect();
        assert_eq!(pings, vec![Some(50), Some(200), None]);

        let teams: Vec<&str> = list
            .sorted(TabSortKey::Team)
            .iter()
            .map(|e| e.team.as_deref().unwrap_or("-"))
            .collect();
        assert_eq!(teams, vec!["alpha", "Zeta", "-"]);

        let modes: Vec<&str> = list
            .sorted(TabSortKey::GameMode)
            .iter()
            .map(|e| e.game_mode.as_str())
            .collect();
        assert_eq!(modes, vec!["survival", "creative", "spectator"]);

        let insertion: Vec<&str> = list.sorted(TabSortKey::Insertion).iter().map(|e| e.name.as_str()).collect();
        assert_eq!(insertion, vec!["bravo", "Alpha", "charlie"]);

        list.sort(TabSortKey::Ping);
        assert_eq!(list.entries[0].name, "charlie");
    }

    #[test]
    fn full_list_is_refused_and_normalize_dedupes() {
        let mut list = TabList::new();
        for i in 0..MAX_TABLIST_ENTRIES {
            list.upsert(TabListEntry::new(format!("u{i}"), format!("p{i}"))).unwrap();
        }
        assert_eq!(
            list.upsert(TabListEntry::new("overflow", "overflow")),
            Err(TabListError::Full)
        );

        let mut dupes = TabList {
            entries: vec![
                TabListEntry::new("same", "old"),
                TabListEntry::new("same", "new"),
                TabListEntry::new("keep", "keep"),
            ],
            ..Default::default()
        };
        dupes.normalize();
        assert_eq!(dupes.entries.len(), 2);
        assert_eq!(dupes.entries[0].name, "new");
    }

    #[test]
    fn hostile_entry_fields_are_capped() {
        let mut entry = TabListEntry::new(
            "u".repeat(MAX_UUID_CHARS * 4),
            "n".repeat(MAX_TABLIST_TEXT_CHARS * 4),
        );
        entry.display_name = "d".repeat(MAX_TABLIST_TEXT_CHARS * 4);
        entry.team = Some("t".repeat(MAX_TEAM_CHARS * 4));
        entry.ping = Some(u16::MAX);
        entry.normalize();
        assert!(entry.uuid.chars().count() <= MAX_UUID_CHARS);
        assert!(entry.name.chars().count() <= MAX_TABLIST_TEXT_CHARS);
        assert!(entry.display_name.chars().count() <= MAX_TABLIST_TEXT_CHARS);
        assert_eq!(entry.team.as_ref().unwrap().chars().count(), MAX_TEAM_CHARS);
        assert_eq!(entry.ping, Some(MAX_PING));
    }

    #[test]
    fn serde_round_trip() {
        let list = TabList {
            entries: vec![TabListEntry::new("u1", "Notch")],
            header: "§6Header".into(),
            footer: "footer".into(),
        };
        let json = serde_json::to_string(&list).unwrap();
        assert_eq!(serde_json::from_str::<TabList>(&json).unwrap(), list);
        let minimal: TabList = serde_json::from_str("{}").unwrap();
        assert!(minimal.entries.is_empty());
        assert_eq!(minimal.header, "");
    }
}
