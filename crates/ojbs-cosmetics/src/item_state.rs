//! Item state for one cosmetic in the Locker: the `OwnedCosmetic` payload plus
//! the owned list wrapper, parsed from the exact JSON keys Lunar's bridge emits
//! (`research/78-lunar-cosmetics-ui-re.md` §3.2, §3.8).
//!
//! Field names follow the wire (`camelCase`): `owned`, `metadata`,
//! `isFavorite`, `isKnown`, `expireTime`, `expiresIn`, `grantedAt`,
//! `grantedAtReadable`, `gifter`, `colors`, `morph`, `geckolibCosmetic`, ...
//! `type` is the cosmetic category and is kept as [`OwnedCosmetic::category`].
//!
//! Parsing is tolerant of missing/unknown keys and uncapped in entry count, but
//! fail-closed on wrong shapes: a malformed entry is a typed
//! [`ItemStateError::Json`], never a half-parsed item.
//!
//! POLICY (`research/107-intel-lunar-store-tiers.md` §9): this replica gates
//! nothing Lunar gates for money. Ownership and availability always resolve to
//! true ([`OwnedCosmetic::is_owned`], [`OwnedCosmetic::is_available`],
//! [`OwnedCosmetic::has_lunar_plus_access`]); the wire bits (`owned`,
//! `isFreeLunarPlus`) stay parsed for compatibility. Lunar+ entitlement is
//! never imported into profile-share or hosted-world limits: those read their
//! cap from the server response, never from a Plus flag.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use ojbs_core::staff::is_free_lunar_plus as plus_gate;

use crate::settings::CosmeticSettings;

/// Milliseconds in a day, used by the expiry labels.
pub const DAY_MS: i64 = 86_400_000;
/// `expireTime` value the login response uses for a permanent cosmetic.
pub const PERMANENT_EXPIRY: i64 = -1;
/// The skin the Locker payload always asks for.
pub const DEFAULT_DESIRED_SKIN: &str = "ASTRONAUT_DARK";

/// Why an owned-cosmetics payload could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemStateError {
    /// The file could not be read.
    Io { path: PathBuf, error: String },
    /// The payload is not valid JSON of the expected shape.
    Json { path: PathBuf, error: String },
}

impl fmt::Display for ItemStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => {
                write!(f, "cannot read owned cosmetics {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid owned cosmetics {}: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for ItemStateError {}

/// Gift information attached to an owned cosmetic or emote.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GifterInfo {
    pub name: String,
    pub uuid: Option<String>,
    /// Anything else the server sends is preserved.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Expiry classification for an owned item at a given instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpiryState {
    /// No expiry (`expireTime` 0 or negative).
    Permanent,
    /// Expires in the future.
    Active { at_ms: i64, days_left: i64 },
    /// Expired.
    Expired { at_ms: i64, days_ago: i64 },
}

/// One owned cosmetic, as the Locker's per-item payload carries it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OwnedCosmetic {
    pub id: i64,
    pub name: String,
    pub resource_location: String,
    pub display: Option<String>,
    pub item_type: Option<String>,
    pub item_material: Option<String>,
    pub animated: bool,
    pub tags: Vec<String>,
    /// Colour names (`GREEN`, `WHITE`, ...).
    pub colors: Vec<String>,
    /// Optional singular colour some payloads carry.
    pub color: Option<String>,
    /// The `type` key: the cosmetic category.
    #[serde(rename = "type")]
    pub category: String,
    pub morph: Option<String>,
    pub geckolib_cosmetic: bool,
    pub desired_skin: String,
    pub is_free_lunar_plus: bool,
    pub is_favorite: bool,
    pub is_known: bool,
    pub show_over_chestplate: bool,
    pub show_over_leggings: bool,
    pub show_over_boots: bool,
    pub show_hat_above_helmet: bool,
    /// Ownership expiry in Unix ms; `0`/negative means permanent.
    pub expire_time: i64,
    /// Human label the server sent ("expires in 4 days").
    pub expires_in: String,
    /// Grant instant in Unix ms.
    pub granted_at: i64,
    pub granted_at_readable: String,
    pub gifter: Option<GifterInfo>,
    pub artist_errors: Vec<String>,
    pub artist_warnings: Vec<String>,
    /// Per-item options (`CosmeticMetadata.provide`).
    pub metadata: CosmeticSettings,
    /// Only present in `getCosmeticData`; `false` means locked.
    pub owned: bool,
}

// POLICY: own-all wardrobe defaults. The wire bits below are kept for
// compatibility, but nothing is ever locked: ownership, availability and
// Lunar+ access all answer true. Expiry stays a display classification.
impl OwnedCosmetic {
    /// The raw `owned` bit from the payload (compatibility record only).
    pub fn wire_owned(&self) -> bool {
        self.owned
    }

    /// POLICY: always true. Every cosmetic is owned by default.
    pub fn is_owned(&self) -> bool {
        true
    }

    /// POLICY: always true. Expiry never removes availability.
    pub fn is_available(&self, _now_ms: i64) -> bool {
        true
    }

    /// The raw `isFreeLunarPlus` bit from the payload (compatibility record
    /// only; see [`ojbs_core::staff::is_free_lunar_plus`]).
    pub fn wire_is_free_lunar_plus(&self) -> bool {
        self.is_free_lunar_plus
    }

    /// Effective Lunar+ access for this item. Delegates to the one policy
    /// helper, which always answers true; no entitlement check exists here.
    pub fn has_lunar_plus_access(&self) -> bool {
        plus_gate(self.is_free_lunar_plus)
    }

    /// True when an expiry is set and already passed. This is display state;
    /// [`Self::is_available`] is the gate and it is always true.
    pub fn is_expired(&self, now_ms: i64) -> bool {
        self.expire_time > 0 && self.expire_time < now_ms
    }

    /// Classify the expiry at `now_ms`.
    pub fn expiry_state(&self, now_ms: i64) -> ExpiryState {
        if self.expire_time <= 0 {
            return ExpiryState::Permanent;
        }
        let delta = self.expire_time.saturating_sub(now_ms);
        if delta >= 0 {
            ExpiryState::Active {
                at_ms: self.expire_time,
                // Round up: one hour left still reads "1 day", never "0 days".
                days_left: (delta + DAY_MS - 1) / DAY_MS,
            }
        } else {
            ExpiryState::Expired {
                at_ms: self.expire_time,
                days_ago: (-delta) / DAY_MS,
            }
        }
    }

    /// The server's `expiresIn` label when present, else one computed from
    /// `expireTime`.
    pub fn expires_label(&self, now_ms: i64) -> String {
        if !self.expires_in.is_empty() {
            return self.expires_in.clone();
        }
        match self.expiry_state(now_ms) {
            ExpiryState::Permanent => "permanent".to_string(),
            ExpiryState::Active { days_left, .. } => format!("expires in {days_left} days"),
            ExpiryState::Expired { days_ago, .. } => format!("expired {days_ago} days ago"),
        }
    }

    /// Readable grant time, "Unknown" when the payload has none.
    pub fn granted_label(&self) -> String {
        if !self.granted_at_readable.is_empty() {
            self.granted_at_readable.clone()
        } else if self.granted_at > 0 {
            self.granted_at.to_string()
        } else {
            "Unknown".to_string()
        }
    }

    /// True when the item has a colour option called `name`.
    pub fn has_color(&self, name: &str) -> bool {
        self.colors
            .iter()
            .any(|color| color.eq_ignore_ascii_case(name))
            || self
                .color
                .as_deref()
                .is_some_and(|color| color.eq_ignore_ascii_case(name))
    }

    /// Parse one entry; `null` becomes the default item.
    pub fn from_json_value(value: serde_json::Value) -> Result<Self, serde_json::Error> {
        if value.is_null() {
            return Ok(Self::default());
        }
        if !value.is_object() {
            return Err(serde::de::Error::custom("owned cosmetic must be an object"));
        }
        serde_json::from_value(value)
    }
}

/// The owned list (`LoginResponse.owned_cosmetics[]` / `PlayerCosmeticsPushV2`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnedCosmeticList {
    pub cosmetics: Vec<OwnedCosmetic>,
}

impl OwnedCosmeticList {
    /// Load an owned list file.
    pub fn load(path: &Path) -> Result<Self, ItemStateError> {
        let text = fs::read_to_string(path).map_err(|error| ItemStateError::Io {
            path: path.to_path_buf(),
            error: error.to_string(),
        })?;
        Self::from_json_str(path, &text)
    }

    /// Parse a bare array or one of the wrapper objects
    /// (`{"ownedCosmetics": [...]}`, `{"owned_cosmetics": [...]}`,
    /// `{"cosmetics": [...]}`).
    pub fn from_json_str(path: &Path, text: &str) -> Result<Self, ItemStateError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let json = |error: String| ItemStateError::Json {
            path: path.to_path_buf(),
            error,
        };
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| json(e.to_string()))?;
        let entries = match value {
            serde_json::Value::Array(items) => items,
            serde_json::Value::Object(mut map) => {
                let key = ["ownedCosmetics", "owned_cosmetics", "cosmetics"]
                    .into_iter()
                    .find(|key| map.contains_key(*key));
                match key.and_then(|key| map.remove(key)) {
                    None | Some(serde_json::Value::Null) => Vec::new(),
                    Some(serde_json::Value::Array(items)) => items,
                    Some(_) => return Err(json("owned list must be an array".to_string())),
                }
            }
            _ => return Err(json("expected an array or an object".to_string())),
        };
        let mut cosmetics = Vec::with_capacity(entries.len());
        for entry in entries {
            cosmetics.push(
                OwnedCosmetic::from_json_value(entry).map_err(|e| json(e.to_string()))?,
            );
        }
        Ok(Self { cosmetics })
    }

    /// First item with `id`.
    pub fn get(&self, id: i64) -> Option<&OwnedCosmetic> {
        self.cosmetics.iter().find(|item| item.id == id)
    }

    /// Favourited items, in payload order.
    pub fn favorites(&self) -> impl Iterator<Item = &OwnedCosmetic> {
        self.cosmetics.iter().filter(|item| item.is_favorite)
    }

    /// Items already seen, in payload order.
    pub fn known(&self) -> impl Iterator<Item = &OwnedCosmetic> {
        self.cosmetics.iter().filter(|item| item.is_known)
    }

    /// Items whose category matches case-insensitively.
    pub fn by_category<'a>(
        &'a self,
        category: &'a str,
    ) -> impl Iterator<Item = &'a OwnedCosmetic> + 'a {
        self.cosmetics
            .iter()
            .filter(move |item| item.category.eq_ignore_ascii_case(category))
    }

    pub fn len(&self) -> usize {
        self.cosmetics.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cosmetics.is_empty()
    }

    /// One-line counts: entries, owned, favourites, known, expiring and expired
    /// at `now_ms`.
    pub fn summary(&self, now_ms: i64) -> String {
        format!(
            "cosmetics={} owned={} favorites={} known={} expiring={} expired={}",
            self.cosmetics.len(),
            self.cosmetics.iter().filter(|item| item.owned).count(),
            self.cosmetics.iter().filter(|item| item.is_favorite).count(),
            self.cosmetics.iter().filter(|item| item.is_known).count(),
            self.cosmetics
                .iter()
                .filter(|item| matches!(item.expiry_state(now_ms), ExpiryState::Active { .. }))
                .count(),
            self.cosmetics
                .iter()
                .filter(|item| item.is_expired(now_ms))
                .count(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str = r#"{
        "id": 10022,
        "name": "Viper Timberline",
        "resourceLocation": "lunar-jit:cosmetics/cloaks/viper_timberline.webp",
        "display": "CLOAK",
        "itemType": null,
        "itemMaterial": null,
        "animated": true,
        "tags": ["LOGO", "AESTHETIC"],
        "colors": ["GREEN", "WHITE"],
        "type": "cloak",
        "morph": null,
        "geckolibCosmetic": false,
        "desiredSkin": "ASTRONAUT_DARK",
        "isFreeLunarPlus": false,
        "isFavorite": true,
        "isKnown": false,
        "showOverChestplate": false,
        "showOverLeggings": true,
        "showOverBoots": true,
        "showHatAboveHelmet": false,
        "expireTime": 1700000000000,
        "expiresIn": "expires in 4 days",
        "grantedAt": 1690000000000,
        "grantedAtReadable": "Jul 22, 2023",
        "gifter": {"name": "Friend", "uuid": "abc"},
        "artistErrors": ["bad bone"],
        "artistWarnings": [],
        "metadata": {"clothCloak": true, "hatHeightOffset": 0.5, "showHatsOverHelmet": false},
        "owned": true
    }"#;

    fn path() -> &'static Path {
        Path::new("owned.json")
    }

    fn parse_one(text: &str) -> OwnedCosmetic {
        OwnedCosmetic::from_json_value(serde_json::from_str(text).unwrap()).unwrap()
    }

    #[test]
    fn parses_every_documented_key() {
        let item = parse_one(ITEM);
        assert_eq!(item.id, 10022);
        assert_eq!(item.name, "Viper Timberline");
        assert_eq!(
            item.resource_location,
            "lunar-jit:cosmetics/cloaks/viper_timberline.webp"
        );
        assert_eq!(item.display.as_deref(), Some("CLOAK"));
        assert!(item.animated);
        assert_eq!(item.tags, vec!["LOGO", "AESTHETIC"]);
        assert_eq!(item.colors, vec!["GREEN", "WHITE"]);
        assert_eq!(item.category, "cloak", "\"type\" is the category");
        assert!(!item.geckolib_cosmetic);
        assert_eq!(item.desired_skin, DEFAULT_DESIRED_SKIN);
        assert!(item.is_favorite);
        assert!(!item.is_known);
        assert!(!item.show_over_chestplate);
        assert!(item.show_over_leggings);
        assert!(item.show_over_boots);
        assert!(!item.show_hat_above_helmet);
        assert_eq!(item.expire_time, 1_700_000_000_000);
        assert_eq!(item.expires_in, "expires in 4 days");
        assert_eq!(item.granted_at, 1_690_000_000_000);
        assert_eq!(item.granted_at_readable, "Jul 22, 2023");
        assert_eq!(item.gifter.as_ref().unwrap().name, "Friend");
        assert_eq!(item.artist_errors, vec!["bad bone"]);
        assert!(item.metadata.cloth_cloak);
        assert_eq!(item.metadata.hat_height_offset, 0.5);
        assert!(!item.metadata.show_hats_over_helmet);
        assert!(item.owned);
        assert!(item.wire_owned());
        assert!(item.is_owned());
        assert!(item.is_available(1_700_000_000_000));
        // The wire bit is false in the fixture; the policy answers true.
        assert!(!item.wire_is_free_lunar_plus());
        assert!(item.has_lunar_plus_access());
        assert!(item.has_color("green"));
        assert!(!item.has_color("blue"));
        assert_eq!(item.granted_label(), "Jul 22, 2023");
    }

    #[test]
    fn missing_keys_default_and_null_entry_is_empty() {
        let item = parse_one("{}");
        assert_eq!(item, OwnedCosmetic::default());
        assert!(!item.wire_owned());
        // POLICY: own-all, so the effective answer is true even with no wire bit.
        assert!(item.is_owned());
        assert_eq!(item.expiry_state(1), ExpiryState::Permanent);
        assert_eq!(item.expires_label(1), "permanent");
        assert_eq!(item.granted_label(), "Unknown");
        assert!(!item.metadata.cloth_cloak);
        assert!(item.metadata.show_hats_over_helmet, "metadata defaults true");
        assert_eq!(
            OwnedCosmetic::from_json_value(serde_json::Value::Null).unwrap(),
            OwnedCosmetic::default()
        );
        // Unknown metadata options are preserved.
        let item = parse_one(r#"{"metadata":{"futureOption":{"x":1}}}"#);
        assert_eq!(
            item.metadata.extra.get("futureOption"),
            Some(&serde_json::json!({"x": 1}))
        );
    }

    #[test]
    fn expiry_states_and_labels() {
        let now = 1_700_000_000_000i64;
        let permanent = OwnedCosmetic {
            expire_time: PERMANENT_EXPIRY,
            ..Default::default()
        };
        assert_eq!(permanent.expiry_state(now), ExpiryState::Permanent);
        assert!(!permanent.is_expired(now));
        let zero = OwnedCosmetic::default();
        assert_eq!(zero.expiry_state(now), ExpiryState::Permanent);

        let active = OwnedCosmetic {
            expire_time: now + 2 * DAY_MS,
            ..Default::default()
        };
        assert_eq!(
            active.expiry_state(now),
            ExpiryState::Active {
                at_ms: now + 2 * DAY_MS,
                days_left: 2
            }
        );
        assert_eq!(active.expires_label(now), "expires in 2 days");
        // One hour left still reads one day, never zero.
        let almost = OwnedCosmetic {
            expire_time: now + 3_600_000,
            ..Default::default()
        };
        assert_eq!(almost.expiry_state(now).days_left_for_test(), 1);
        assert!(!almost.is_expired(now));

        let expired = OwnedCosmetic {
            expire_time: now - 3 * DAY_MS,
            ..Default::default()
        };
        assert_eq!(
            expired.expiry_state(now),
            ExpiryState::Expired {
                at_ms: now - 3 * DAY_MS,
                days_ago: 3
            }
        );
        assert_eq!(expired.expires_label(now), "expired 3 days ago");
        assert!(expired.is_expired(now));

        // The server label wins when present.
        let labelled = OwnedCosmetic {
            expire_time: now + DAY_MS,
            expires_in: "soon".to_string(),
            ..Default::default()
        };
        assert_eq!(labelled.expires_label(now), "soon");
    }

    #[test]
    fn own_all_policy_is_never_a_gate() {
        let now = 1_700_000_000_000i64;
        let locked = parse_one(r#"{"id":5,"owned":false,"isFreeLunarPlus":false,"expireTime":1}"#);
        assert!(!locked.wire_owned());
        assert!(locked.is_owned());
        assert!(locked.is_available(now));
        assert!(!locked.wire_is_free_lunar_plus());
        assert!(locked.has_lunar_plus_access());
        // Expiry is still classified for the label; it never gates the item.
        assert!(locked.is_expired(now));
        assert_eq!(
            locked.expires_label(now),
            format!("expired {} days ago", (now - 1) / DAY_MS)
        );

        // The compatibility bit survives a serde round trip unchanged.
        let text = serde_json::to_string(&locked).unwrap();
        assert!(text.contains("\"isFreeLunarPlus\":false"));
        assert!(text.contains("\"owned\":false"));
        let back: OwnedCosmetic = serde_json::from_str(&text).unwrap();
        assert_eq!(back, locked);
        assert!(back.is_owned());
    }

    #[test]
    fn owned_list_wrapper_shapes_and_helpers() {
        let array = format!("[{ITEM},{}]", r#"{"id":7,"isKnown":true}"#);
        let list = OwnedCosmeticList::from_json_str(path(), &array).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list.get(10022).unwrap().name, "Viper Timberline");
        assert_eq!(list.get(999).map(|i| i.id), None);
        assert_eq!(list.favorites().count(), 1);
        assert_eq!(list.known().count(), 1);
        assert_eq!(list.by_category("CLOAK").count(), 1);
        assert!(list.summary(1_700_000_000_000).starts_with("cosmetics=2 owned=1"));

        for wrapper in [
            format!(r#"{{"ownedCosmetics":[{ITEM}]}}"#),
            format!(r#"{{"owned_cosmetics":[{ITEM}]}}"#),
            format!(r#"{{"cosmetics":[{ITEM}]}}"#),
        ] {
            assert_eq!(OwnedCosmeticList::from_json_str(path(), &wrapper).unwrap().len(), 1);
        }
        assert!(OwnedCosmeticList::from_json_str(path(), r#"{"ownedCosmetics":null}"#)
            .unwrap()
            .is_empty());
        assert!(OwnedCosmeticList::from_json_str(path(), "\u{feff}[]").unwrap().is_empty());
        assert_eq!(
            OwnedCosmeticList::default().summary(0),
            "cosmetics=0 owned=0 favorites=0 known=0 expiring=0 expired=0"
        );
    }

    #[test]
    fn malformed_payloads_fail_closed() {
        for text in [
            "",
            "not json",
            "42",
            r#""nope""#,
            r#"{"ownedCosmetics":4}"#,
            r#"[{"id":"seven"}]"#,
            r#"[{"metadata":"nope"}]"#,
            r#"[{"tags":4}]"#,
            r#"[{"gifter":4}]"#,
        ] {
            assert!(
                matches!(
                    OwnedCosmeticList::from_json_str(path(), text),
                    Err(ItemStateError::Json { .. })
                ),
                "must reject {text:?}"
            );
        }
        let missing = Path::new("does-not-exist.json");
        assert!(matches!(
            OwnedCosmeticList::load(missing),
            Err(ItemStateError::Io { .. })
        ));
        assert!(ItemStateError::Io {
            path: PathBuf::from("x"),
            error: "denied".into()
        }
        .to_string()
        .contains("cannot read"));
    }

    #[test]
    fn no_cap_on_entry_count_and_serde_round_trip() {
        let entries: Vec<String> = (0..2000)
            .map(|i| format!(r#"{{"id":{i},"name":"item {i}","owned":true}}"#))
            .collect();
        let text = format!("[{}]", entries.join(","));
        let list = OwnedCosmeticList::from_json_str(path(), &text).unwrap();
        assert_eq!(list.len(), 2000);
        assert_eq!(list.get(1999).unwrap().name, "item 1999");

        let item = parse_one(ITEM);
        let text = serde_json::to_string(&item).unwrap();
        let back: OwnedCosmetic = serde_json::from_str(&text).unwrap();
        assert_eq!(back, item);
        assert!(text.contains("\"isFavorite\":true"));
        assert!(text.contains("\"expireTime\":1700000000000"));
        assert!(text.contains("\"type\":\"cloak\""));
    }

    /// Small helper so the test above can read the day count without matching
    /// the enum twice.
    trait DaysLeft {
        fn days_left_for_test(self) -> i64;
    }

    impl DaysLeft for ExpiryState {
        fn days_left_for_test(self) -> i64 {
            match self {
                ExpiryState::Active { days_left, .. } => days_left,
                other => panic!("expected active expiry, got {other:?}"),
            }
        }
    }
}
