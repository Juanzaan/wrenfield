//! Sensitive-setting filtering for shared profiles (`research/147` §1.4).
//!
//! A shared profile must never carry the sender's hotkeys, chat aliases,
//! whitelists, recording paths or staff-only toggles. `tbmhsjppsmcami` holds two
//! key sets - one for `general.json`, one for `mods.json` - and applies them in
//! opposite directions:
//!
//! - **Export** ([`filter_for_export`]): the keys are removed from the JSON
//!   that is uploaded.
//! - **Import** ([`filter_for_import`]): the *importer's* local values are
//!   merged back in (or the key is dropped when the importer has none), so the
//!   sender's values can never overwrite the receiver's.
//!
//! The staff key `SKYBLOCK_INVENTORY_BUTTONS` is special: it is not in the
//! removal set; on import it is only *added* from the importer's local
//! `mods.json` when the incoming JSON lacks it.
//!
//! Imported JSON is re-serialised with every non-ASCII character escaped as
//! `\uXXXX` (Gson-style), matching the client's write step.

use std::fmt;

use serde_json::{Map, Value};

/// Keys stripped from `general.json` on both share and import.
pub const GENERAL_SENSITIVE_KEYS: &[&str] = &[
    "verifyTransfers",
    "promptOnApolloLinkOpens",
    "maliciousServerIpWhitelist",
    "maliciousUrlWhitelist",
    "apolloButtonCommandWhitelist",
    "apolloButtonUrlWhitelist",
    "serverCommandPermissionWhitelist",
    "serverCommandPermissionBlacklist",
];

/// Keys stripped from `mods.json` on both share and import.
pub const MODS_SENSITIVE_KEYS: &[&str] = &[
    "CHAT_COMMAND_ALIASES_CHILD",
    "AUTO_TEXT_HOTKEY",
    "SKYBLOCK_CHAT_COMMANDS",
    "STICKY_NOTES",
    "autoGGMessage",
    "customWhitelistedDomains",
    "sbUserDefinedSubCommands",
    "melodyStart",
    "melody25",
    "melody50",
    "melody75",
    "melodyComplete",
    "leapMessage",
    "announce270Message",
    "announce300Message",
    "announceDoneMessageCavern",
    "announceDoneMessageForest",
    "announceDoneMessageHaunted",
    "announceDoneMessageIcy",
    "recordingPath",
    "cachePath",
    "renderPath",
];

/// Staff-only `mods.json` keys carried over from the importer when missing.
pub const MODS_STAFF_ADDITIVE_KEYS: &[&str] = &["SKYBLOCK_INVENTORY_BUTTONS"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterError {
    /// The shared JSON is not valid JSON.
    InvalidJson(String),
    /// The shared JSON is valid but not an object.
    NotAnObject,
    /// The filtered value could not be serialised (never expected for JSON).
    Serialize(String),
}

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FilterError::InvalidJson(detail) => write!(f, "shared settings are not valid JSON: {detail}"),
            FilterError::NotAnObject => write!(f, "shared settings must be a JSON object"),
            FilterError::Serialize(detail) => write!(f, "filtered settings could not be serialized: {detail}"),
        }
    }
}

impl std::error::Error for FilterError {}

/// The sensitive key list that applies to a relative profile path, if any.
pub fn sensitive_keys_for(path: &str) -> Option<&'static [&'static str]> {
    match path {
        "general.json" => Some(GENERAL_SENSITIVE_KEYS),
        "mods.json" => Some(MODS_SENSITIVE_KEYS),
        _ => None,
    }
}

/// Strips the sender's sensitive keys before a profile is uploaded. Non-JSON
/// files and JSON files without a key set pass through unchanged.
pub fn filter_for_export(path: &str, content: &str) -> Result<String, FilterError> {
    let Some(keys) = sensitive_keys_for(path) else {
        return Ok(content.to_string());
    };
    let mut object = parse_object(content)?;
    for key in keys {
        object.remove(*key);
    }
    serialize(&Value::Object(object))
}

/// Re-applies the importer's local values after a profile is downloaded.
///
/// `local` is the importer's own parsed copy of the same file, when it exists.
/// Every `.json` file is parsed (invalid JSON fails the import); non-JSON files
/// pass through untouched.
pub fn filter_for_import(
    path: &str,
    content: &str,
    local: Option<&Value>,
) -> Result<String, FilterError> {
    if !path.ends_with(".json") {
        return Ok(content.to_string());
    }
    let mut object = parse_object(content)?;
    if let Some(keys) = sensitive_keys_for(path) {
        let local_object = local.and_then(Value::as_object);
        for key in keys {
            match local_object.and_then(|map| map.get(*key)) {
                Some(local_value) => {
                    object.insert((*key).to_string(), local_value.clone());
                }
                None => {
                    object.remove(*key);
                }
            }
        }
        if path == "mods.json" {
            for key in MODS_STAFF_ADDITIVE_KEYS {
                if !object.contains_key(*key) {
                    if let Some(local_value) = local_object.and_then(|map| map.get(*key)) {
                        object.insert((*key).to_string(), local_value.clone());
                    }
                }
            }
        }
    }
    let text = serialize(&Value::Object(object))?;
    Ok(escape_non_ascii(&text))
}

fn parse_object(content: &str) -> Result<Map<String, Value>, FilterError> {
    let value: Value = serde_json::from_str(content)
        .map_err(|error| FilterError::InvalidJson(error.to_string()))?;
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(FilterError::NotAnObject),
    }
}

fn serialize(value: &Value) -> Result<String, FilterError> {
    serde_json::to_string(value).map_err(|error| FilterError::Serialize(error.to_string()))
}

/// Escapes every non-ASCII character as JSON `\uXXXX` (surrogate pairs above
/// the BMP). The result is still valid JSON and is pure ASCII.
pub fn escape_non_ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        if code < 0x80 {
            out.push(ch);
        } else if code <= 0xFFFF {
            out.push_str(&format!("\\u{code:04x}"));
        } else {
            let code = code - 0x1_0000;
            let high = 0xD800 + (code >> 10);
            let low = 0xDC00 + (code & 0x3FF);
            out.push_str(&format!("\\u{high:04x}\\u{low:04x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn export_strips_every_sensitive_general_key() {
        let incoming = json!({
            "verifyTransfers": true,
            "promptOnApolloLinkOpens": true,
            "maliciousServerIpWhitelist": ["1.2.3.4"],
            "maliciousUrlWhitelist": ["https://x"],
            "apolloButtonCommandWhitelist": ["/x"],
            "apolloButtonUrlWhitelist": ["https://y"],
            "serverCommandPermissionWhitelist": ["a"],
            "serverCommandPermissionBlacklist": ["b"],
            "keepMe": 7
        })
        .to_string();
        let filtered: Value = serde_json::from_str(&filter_for_export("general.json", &incoming).unwrap()).unwrap();
        for key in GENERAL_SENSITIVE_KEYS {
            assert!(filtered.get(*key).is_none(), "{key}");
        }
        assert_eq!(filtered["keepMe"], json!(7));
    }

    #[test]
    fn export_strips_every_sensitive_mods_key() {
        let mut object = Map::new();
        for key in MODS_SENSITIVE_KEYS {
            object.insert((*key).to_string(), json!("secret"));
        }
        object.insert("keepMe".to_string(), json!(true));
        let incoming = Value::Object(object).to_string();
        let filtered: Value = serde_json::from_str(&filter_for_export("mods.json", &incoming).unwrap()).unwrap();
        for key in MODS_SENSITIVE_KEYS {
            assert!(filtered.get(*key).is_none(), "{key}");
        }
        assert_eq!(filtered["keepMe"], json!(true));
    }

    #[test]
    fn export_passes_other_files_through() {
        assert_eq!(filter_for_export("controls.json", "{\"a\":1}").unwrap(), "{\"a\":1}");
        assert_eq!(filter_for_export("sound.txt", "raw\ntext").unwrap(), "raw\ntext");
        // No key set means no JSON requirement either.
        assert_eq!(filter_for_export("controls.json", "not json").unwrap(), "not json");
    }

    #[test]
    fn import_restores_local_values_and_drops_unknown_ones() {
        let incoming = json!({
            "verifyTransfers": false,
            "promptOnApolloLinkOpens": false,
            "keep": 1
        })
        .to_string();
        let local = json!({"verifyTransfers": true});
        let filtered = filter_for_import("general.json", &incoming, Some(&local)).unwrap();
        let parsed: Value = serde_json::from_str(&filtered).unwrap();
        // Present locally: the importer's value wins.
        assert_eq!(parsed["verifyTransfers"], json!(true));
        // Absent locally: the sender's value is removed.
        assert!(parsed.get("promptOnApolloLinkOpens").is_none());
        assert_eq!(parsed["keep"], json!(1));

        // No local file at all: every sensitive key goes.
        let filtered = filter_for_import("general.json", &incoming, None).unwrap();
        let parsed: Value = serde_json::from_str(&filtered).unwrap();
        assert!(parsed.get("verifyTransfers").is_none());
    }

    #[test]
    fn import_adds_the_staff_key_only_when_missing() {
        let local = json!({"SKYBLOCK_INVENTORY_BUTTONS": {"x": 1}});
        let incoming = json!({"other": 2}).to_string();
        let parsed: Value =
            serde_json::from_str(&filter_for_import("mods.json", &incoming, Some(&local)).unwrap()).unwrap();
        assert_eq!(parsed["SKYBLOCK_INVENTORY_BUTTONS"], json!({"x": 1}));

        // Already present in the shared file: the shared value is kept.
        let incoming = json!({"SKYBLOCK_INVENTORY_BUTTONS": {"y": 2}}).to_string();
        let parsed: Value =
            serde_json::from_str(&filter_for_import("mods.json", &incoming, Some(&local)).unwrap()).unwrap();
        assert_eq!(parsed["SKYBLOCK_INVENTORY_BUTTONS"], json!({"y": 2}));

        // The key is not stripped on export (it is additive, not sensitive).
        let exported: Value =
            serde_json::from_str(&filter_for_export("mods.json", &incoming).unwrap()).unwrap();
        assert_eq!(exported["SKYBLOCK_INVENTORY_BUTTONS"], json!({"y": 2}));
    }

    #[test]
    fn import_escapes_non_ascii_and_keeps_json_valid() {
        let incoming = json!({"name": "café", "emoji": "😀"}).to_string();
        let filtered = filter_for_import("controls.json", &incoming, None).unwrap();
        assert!(!filtered.chars().any(|c| !c.is_ascii()), "{filtered}");
        assert!(filtered.contains("caf\\u00e9"), "{filtered}");
        assert!(filtered.contains("\\ud83d\\ude00"), "{filtered}");
        let parsed: Value = serde_json::from_str(&filtered).unwrap();
        assert_eq!(parsed["name"], json!("café"));
        assert_eq!(parsed["emoji"], json!("😀"));
    }

    #[test]
    fn import_passes_txt_through_unfiltered() {
        assert_eq!(filter_for_import("sound_settings.txt", "café", None).unwrap(), "café");
    }

    #[test]
    fn malformed_shared_json_fails_closed() {
        assert!(matches!(filter_for_export("general.json", "{"), Err(FilterError::InvalidJson(_))));
        assert!(matches!(filter_for_import("controls.json", "[]", None), Err(FilterError::NotAnObject)));
        assert!(matches!(filter_for_import("mods.json", "null", None), Err(FilterError::NotAnObject)));
        // A non-sensitive file is not parsed on export.
        assert!(filter_for_export("controls.json", "{").is_ok());
    }

    #[test]
    fn escape_non_ascii_edges() {
        assert_eq!(escape_non_ascii("plain"), "plain");
        assert_eq!(escape_non_ascii("\u{7f}"), "\u{7f}");
        assert_eq!(escape_non_ascii("é"), "\\u00e9");
        assert_eq!(escape_non_ascii("€"), "\\u20ac");
        assert_eq!(escape_non_ascii("𝄞"), "\\ud834\\udd1e");
    }
}
