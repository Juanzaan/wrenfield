//! [`ChatModelConfig`]: serde configuration for the chat model, clamped on load.
//!
//! Mirrors the option names the corpus maps to the chat modules: `stackMessages`,
//! `timeBasedStackMessagesTimeframe` (`...iuribgnvrjlohh.xzxmacmreuzkdq`), the
//! `chatTab*` settings (`...gqnbbyiyclvrkh.*`), the profanity filter and channel
//! filters. Every value is clamped by [`ChatModelConfig::normalize`] before use:
//! `maxMessages` to [`MAX_MESSAGES`], `stackWindowMs` to [`MAX_STACK_WINDOW_MS`], the
//! tab list to [`MAX_TABS`], the word list to [`MAX_PROFANITY_WORDS`].
//!
//! A config file with unknown fields loads (serde ignores them); a missing field takes
//! its default. Wrong JSON types are an error, never a half-loaded config.

use serde::{Deserialize, Serialize};

use crate::chatmodel::{
    ChatFilters, ChatLog, ChatTab, ChatTabs, TabSortKey, MAX_MESSAGES, MAX_STACK_WINDOW_MS,
    MAX_TABS, STACK_WINDOW_MS,
};

/// Everything the chat model reads from config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatModelConfig {
    /// Rows of chat history to keep.
    pub max_messages: usize,
    /// Fold repeated lines into one row.
    pub stack_messages: bool,
    /// Stacking window, milliseconds.
    pub stack_window_ms: u64,
    /// Channel and profanity filters.
    pub filters: ChatFilters,
    /// Tabs, in display order.
    pub tabs: Vec<ChatTab>,
    /// Tab-list display order.
    pub tab_sort: TabSortKey,
    /// Classify each line's channel from its prefixes.
    pub detect_channels: bool,
}

impl Default for ChatModelConfig {
    fn default() -> Self {
        Self {
            max_messages: MAX_MESSAGES,
            stack_messages: true,
            stack_window_ms: STACK_WINDOW_MS,
            filters: ChatFilters::default(),
            tabs: ChatTabs::default().tabs,
            tab_sort: TabSortKey::Name,
            detect_channels: true,
        }
    }
}

impl ChatModelConfig {
    /// Clamp every value to its cap and normalise the nested filters and tabs.
    pub fn normalize(&mut self) {
        self.max_messages = self.max_messages.min(MAX_MESSAGES);
        self.stack_window_ms = self.stack_window_ms.min(MAX_STACK_WINDOW_MS);
        self.filters.normalize();
        let mut tabs = ChatTabs { tabs: std::mem::take(&mut self.tabs) };
        tabs.normalize();
        tabs.tabs.truncate(MAX_TABS);
        self.tabs = tabs.tabs;
    }

    /// A log configured from this config.
    pub fn to_log(&self) -> ChatLog {
        let mut log = ChatLog::new(self.max_messages);
        log.set_stack_enabled(self.stack_messages);
        log.set_stack_window_ms(self.stack_window_ms);
        log
    }

    /// The tab registry configured from this config.
    pub fn to_tabs(&self) -> ChatTabs {
        let mut tabs = ChatTabs { tabs: self.tabs.clone() };
        tabs.normalize();
        tabs
    }

    /// A copy of the filters.
    pub fn to_filters(&self) -> ChatFilters {
        self.filters.clone()
    }

    /// Parse and clamp from JSON.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let mut config: Self = serde_json::from_str(json)?;
        config.normalize();
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chatmodel::{MAX_PROFANITY_WORDS, MAX_TAB_NAME_CHARS, TAB_ALL, TAB_PM};

    #[test]
    fn defaults_match_the_built_in_shape() {
        let config = ChatModelConfig::default();
        assert_eq!(config.max_messages, MAX_MESSAGES);
        assert!(config.stack_messages);
        assert_eq!(config.stack_window_ms, STACK_WINDOW_MS);
        assert_eq!(config.tabs.len(), 2);
        assert_eq!(config.tabs[0].id, TAB_ALL);
        assert_eq!(config.tabs[1].id, TAB_PM);
        assert_eq!(config.tab_sort, TabSortKey::Name);
    }

    #[test]
    fn round_trip() {
        let config = ChatModelConfig::default();
        let json = serde_json::to_string(&config).unwrap();
        let back: ChatModelConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, config);
    }

    #[test]
    fn missing_fields_take_defaults_and_unknown_fields_are_ignored() {
        let config: ChatModelConfig =
            serde_json::from_str(r#"{"maxMessages": 12, "somethingNew": true}"#).unwrap();
        assert_eq!(config.max_messages, 12);
        assert_eq!(config.stack_window_ms, STACK_WINDOW_MS);
        assert_eq!(config.tabs.len(), 2);
        let empty: ChatModelConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ChatModelConfig::default());
    }

    #[test]
    fn hostile_values_are_clamped() {
        let mut config = ChatModelConfig::default();
        config.max_messages = usize::MAX;
        config.stack_window_ms = u64::MAX;
        config.tabs = (0..MAX_TABS * 3)
            .map(|i| ChatTab::new(format!("custom:{i}"), "n".repeat(1000), crate::chatmodel::ChatTabKind::Custom))
            .collect();
        config.filters.profanity.words =
            (0..MAX_PROFANITY_WORDS * 2).map(|i| format!("w{i}")).collect();
        config.normalize();
        assert_eq!(config.max_messages, MAX_MESSAGES);
        assert_eq!(config.stack_window_ms, MAX_STACK_WINDOW_MS);
        assert!(config.tabs.len() <= MAX_TABS);
        assert!(config.tabs.iter().any(|tab| tab.id == TAB_ALL));
        assert!(config.tabs.iter().any(|tab| tab.id == TAB_PM));
        assert!(config.tabs.iter().all(|tab| tab.name.chars().count() <= MAX_TAB_NAME_CHARS));
        assert_eq!(config.filters.profanity.words.len(), MAX_PROFANITY_WORDS);
    }

    #[test]
    fn builders_apply_config() {
        let mut config = ChatModelConfig::default();
        config.max_messages = 3;
        config.stack_messages = false;
        config.stack_window_ms = 5_000;
        let log = config.to_log();
        assert_eq!(log.cap(), 3);
        let tabs = config.to_tabs();
        assert_eq!(tabs.tabs.len(), 2);
        assert!(tabs.active_id().is_some());
        let filters = config.to_filters();
        assert!(!filters.profanity.enabled);
    }

    #[test]
    fn from_json_clamps() {
        let config = ChatModelConfig::from_json(
            r#"{"maxMessages": 999999, "stackWindowMs": 999999999, "tabs": []}"#,
        )
        .unwrap();
        assert_eq!(config.max_messages, MAX_MESSAGES);
        assert_eq!(config.stack_window_ms, MAX_STACK_WINDOW_MS);
        assert_eq!(config.tabs.len(), 2);
        assert!(ChatModelConfig::from_json("{").is_err());
    }
}
