//! Lunar staff grants, rank/badge metadata and the nametag/tab display record.
//!
//! This is the decision layer from `research/102-lunar-staff-rank-badge-re.md`:
//!
//! - **Staff mods** come from Apollo `EnableStaffModsMessage` /
//!   `DisableStaffModsMessage`. Each mod keeps three independent booleans:
//!   `unlocked` (the server grant), `enabled` (the player's ordinary toggle) and
//!   `armed` (the runtime state, cleared whenever the server changes the grant).
//!   `enabled_by_default` grants *and* turns the mod on; `false` grants it and
//!   leaves the player's toggle alone. A disable always clears both flags. The
//!   state persists in Lunar's `staff_mods.json` envelope (`version` 44,
//!   `coreVersion` 4, then one extension object per staff mod).
//! - **Rank** is a server-defined `{id, name, colorHex}` triple. `NONE` is
//!   unranked; the seven ids observed on the live appearance API are in
//!   [`KNOWN_RANKS`] and unknown ids keep their wire data.
//! - **Identity** is four independent axes, not one rank: rank, logo colour,
//!   Lunar+ plus colour and equipped badge ([`IdentityAxes`]). Rank colour is
//!   only the logo's default; the logo colour is user-customisable.
//! - **Lunar+** is modelled for wire compatibility only: the 19-entry tenure
//!   colour ladder ([`PLUS_COLOR_LADDER`]), `available_plus_colors`,
//!   `plus_free_ids` and `has_all_flag` ([`LunarPlusState`]). Policy is
//!   [`GATE_NOTHING_POLICY`]: every gate resolves to available.
//! - **Badges** are the local `badges.json` catalogue plus an owned-badge record
//!   (`grantedAt`, `expiresAt`, `isLunarPlus`, `expirationReason`) and the
//!   `EquipBadgeRequest` shape (`badgeId`, with `-1` clearing the badge).
//! - **Display** is one per-player record feeding both the nametag and the tab
//!   list: RGB name colour, optional plus colour, badge id, logo flags and pure
//!   width/prefix helpers. The tab row grows by [`TAB_ELEMENT_WIDTH_PX`] (9 px)
//!   for every enabled element.
//!
//! Parsing is tolerant of missing or unknown fields and of both the appearance
//! API (camelCase/hex strings) and the cosmetic push (snake_case/ARGB ints).
//! Wrong JSON types fail closed, every collection has a cap, and text kept from
//! the wire is bounded.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::apollo::staffmod::StaffMod;

/// Hard ceiling on staff-mod ids considered from one Apollo message. The Apollo
/// codec already caps repeated fields, so this is the pure-state twin of that cap.
pub const MAX_STAFF_MOD_IDS: usize = 64;
/// Hard ceiling on one `staff_mods.json` file.
pub const MAX_STAFF_CONFIG_BYTES: usize = 1024 * 1024;
/// Hard ceiling on one `badges.json` file.
pub const MAX_BADGE_FILE_BYTES: usize = 4 * 1024 * 1024;
/// Hard ceiling on catalogue entries kept from `badges.json`.
pub const MAX_BADGES: usize = 1024;
/// Hard ceiling on owned badges accepted from one login/refresh payload.
pub const MAX_OWNED_BADGES: usize = 512;
/// Longest name/description/reason string kept from the wire.
pub const MAX_TEXT_CHARS: usize = 256;
/// Longest colour/rank id string kept from the wire.
pub const MAX_COLOR_TEXT_CHARS: usize = 64;
/// Lunar's current settings schema version, written into `staff_mods.json`.
pub const LUNAR_SETTINGS_VERSION: u32 = 44;
/// Lunar's current settings core version, written into `staff_mods.json`.
pub const LUNAR_CORE_VERSION: u32 = 4;
/// Lunar's per-profile staff settings file name.
pub const STAFF_MODS_FILE: &str = "staff_mods.json";
/// Width one enabled tab-list element adds to the row, in GUI pixels.
pub const TAB_ELEMENT_WIDTH_PX: u32 = 9;
/// One day in milliseconds, used by the owned-badge expiry labels.
pub const DAY_MS: i64 = 86_400_000;
/// Badge id that clears the equipped badge in an `EquipBadgeRequest`.
pub const CLEAR_BADGE_ID: i32 = -1;
/// The unranked rank id: no prefix and no rank colour.
pub const RANK_NONE: &str = "NONE";
/// Owner rank id.
pub const RANK_OWNER: &str = "OWNER";
/// Admin rank id.
pub const RANK_ADMIN: &str = "ADMIN";
/// Developer rank id.
pub const RANK_DEVELOPER: &str = "DEVELOPER";
/// Agent rank id.
pub const RANK_AGENT: &str = "AGENT";
/// Support rank id (the staff page's "Staff" section maps to it).
pub const RANK_SUPPORT: &str = "SUPPORT";
/// Tester rank id.
pub const RANK_TESTER: &str = "TESTER";

/// `OWNER`'s attested colour.
pub const OWNER_COLOR_HEX: &str = "#AA0000";
/// `ADMIN`'s attested colour.
pub const ADMIN_COLOR_HEX: &str = "#FF5555";
/// `DEVELOPER`'s attested colour.
pub const DEVELOPER_COLOR_HEX: &str = "#55FFFF";
/// `AGENT`'s attested colour.
pub const AGENT_COLOR_HEX: &str = "#AA00AA";
/// `SUPPORT`'s attested colour.
pub const SUPPORT_COLOR_HEX: &str = "#00AAAA";
/// `TESTER`'s attested colour.
pub const TESTER_COLOR_HEX: &str = "#FFFF55";
/// `NONE`'s white display fallback; [`RankDisplay`] treats `NONE` as unranked,
/// so this is never used as a rank colour.
pub const NONE_COLOR_HEX: &str = "#FFFFFF";

/// Trophy is the only animated badge in the shipped catalogue.
pub const TROPHY_BADGE_ID: i32 = 1;
/// Hard ceiling on plus colours kept from one login response.
pub const MAX_PLUS_COLORS: usize = 64;
/// Hard ceiling on plus-free cosmetic ids kept from one login response.
pub const MAX_PLUS_FREE_IDS: usize = 4096;

/// Policy shared by every Lunar+ compatibility field in this workspace: this
/// replica gates nothing Lunar gates for money.
pub const GATE_NOTHING_POLICY: &str =
    "gate nothing: every Lunar+ check resolves to available; fields stay for wire compatibility";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Why a staff/rank/badge document could not be used.
#[derive(Debug)]
pub enum StaffError {
    /// File system failure.
    Io(io::Error),
    /// JSON that does not match the expected shape.
    Json(serde_json::Error),
    /// A document exceeded a named byte cap.
    TooLarge {
        what: &'static str,
        bytes: usize,
        max: usize,
    },
    /// A collection exceeded a named entry cap.
    TooMany {
        what: &'static str,
        count: usize,
        max: usize,
    },
    /// A value had the right JSON type but an impossible value.
    Invalid {
        what: &'static str,
        detail: String,
    },
}

impl fmt::Display for StaffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "staff io error: {error}"),
            Self::Json(error) => write!(f, "staff json error: {error}"),
            Self::TooLarge { what, bytes, max } => {
                write!(f, "{what} is {bytes} bytes, cap is {max}")
            }
            Self::TooMany { what, count, max } => {
                write!(f, "{what} has {count} entries, cap is {max}")
            }
            Self::Invalid { what, detail } => write!(f, "invalid {what}: {detail}"),
        }
    }
}

impl std::error::Error for StaffError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for StaffError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for StaffError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

// ---------------------------------------------------------------------------
// Shared bounded parsing helpers
// ---------------------------------------------------------------------------

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Trim and keep at most `max` characters. The wire is allowed to send more; it
/// is never allowed to make us allocate it all.
fn bounded_text(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
}

fn json_object(value: &Value) -> Option<&serde_json::Map<String, Value>> {
    value.as_object()
}

/// First present field among `names` (`null` counts as absent).
fn field<'a>(value: &'a Value, names: &[&str]) -> Option<&'a Value> {
    let object = json_object(value)?;
    for name in names {
        match object.get(*name) {
            Some(Value::Null) | None => {}
            Some(found) => return Some(found),
        }
    }
    None
}

fn text_field(value: &Value, names: &[&str]) -> Option<String> {
    field(value, names).and_then(|found| match found {
        Value::String(text) => Some(bounded_text(text, MAX_TEXT_CHARS)),
        _ => None,
    })
}

fn bool_field(value: &Value, names: &[&str]) -> Option<bool> {
    field(value, names).and_then(Value::as_bool)
}

/// Read a file with a byte cap checked before and after the read.
fn read_bounded_text(path: &Path, what: &'static str, max: usize) -> Result<String, StaffError> {
    let metadata = fs::metadata(path)?;
    let declared = metadata.len() as usize;
    if declared > max {
        return Err(StaffError::TooLarge {
            what,
            bytes: declared,
            max,
        });
    }
    let text = fs::read_to_string(path)?;
    if text.len() > max {
        return Err(StaffError::TooLarge {
            what,
            bytes: text.len(),
            max,
        });
    }
    Ok(text)
}

/// Atomic save through a sibling `.ojbs-tmp` file.
fn atomic_write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".ojbs-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    if let Err(first) = fs::rename(&tmp, path) {
        let removed = path.exists() && fs::remove_file(path).is_ok();
        if !removed || fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(first);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Staff mods
// ---------------------------------------------------------------------------

impl StaffMod {
    /// Alias for [`StaffMod::Unspecified`], matching the proto spelling.
    pub const UNSPECIFIED: Self = Self::Unspecified;
    /// Alias for [`StaffMod::Xray`], matching the proto spelling.
    pub const XRAY: Self = Self::Xray;
    /// Alias for [`StaffMod::Bhop`], matching the proto spelling.
    pub const BHOP: Self = Self::Bhop;
    /// Alias for [`StaffMod::Nametags`], matching the proto spelling.
    pub const NAMETAGS: Self = Self::Nametags;
    /// The three mods that can actually be granted (`UNSPECIFIED` cannot).
    pub const GRANTABLE: [Self; 3] = [Self::Xray, Self::Bhop, Self::Nametags];

    /// The protobuf numeric value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Recognise a protobuf enum value. Unknown/open values return `None`.
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Xray),
            2 => Some(Self::Bhop),
            3 => Some(Self::Nametags),
            _ => None,
        }
    }

    /// Stable upper-case label used by logs and config keys.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unspecified => "UNSPECIFIED",
            Self::Xray => "XRAY",
            Self::Bhop => "BHOP",
            Self::Nametags => "NAMETAGS",
        }
    }

    /// Key used in `staff_mods.json` for this mod (`None` for unspecified).
    pub const fn config_key(self) -> Option<&'static str> {
        match self {
            Self::Unspecified => None,
            other => Some(other.label()),
        }
    }

    /// Case-insensitive config lookup, accepting `XRAY`, `xray`, `STAFF_XRAY`.
    pub fn from_config_key(key: &str) -> Option<Self> {
        let key = key.trim();
        let key = key
            .strip_prefix("STAFF_")
            .or_else(|| key.strip_prefix("staff_"))
            .unwrap_or(key);
        match key.to_ascii_uppercase().as_str() {
            "UNSPECIFIED" => Some(Self::Unspecified),
            "XRAY" => Some(Self::Xray),
            "BHOP" => Some(Self::Bhop),
            "NAMETAGS" | "NAMETAG" => Some(Self::Nametags),
            _ => None,
        }
    }
}

/// The three independent flags one staff mod carries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StaffModState {
    /// The server granted the mod. This is the authoritative capability bit.
    pub unlocked: bool,
    /// The ordinary mod on/off toggle.
    pub enabled: bool,
    /// Runtime armed state (for example the Xray render hook being live).
    pub armed: bool,
}

impl StaffModState {
    pub const fn new(unlocked: bool, enabled: bool, armed: bool) -> Self {
        Self {
            unlocked,
            enabled,
            armed,
        }
    }

    /// True when the mod is both granted and toggled on.
    pub const fn is_active(self) -> bool {
        self.unlocked && self.enabled
    }

    /// Set the grant. Losing the grant clears the toggle and the armed state.
    pub fn set_unlocked(&mut self, unlocked: bool) {
        self.unlocked = unlocked;
        if !unlocked {
            self.enabled = false;
            self.armed = false;
        }
    }

    /// Set the ordinary toggle. Returns `false` when enabling without a grant.
    pub fn set_enabled(&mut self, enabled: bool) -> bool {
        if enabled && !self.unlocked {
            return false;
        }
        self.enabled = enabled;
        if !enabled {
            self.armed = false;
        }
        true
    }

    /// Set the runtime armed state. Arming needs an unlocked, enabled mod.
    pub fn set_armed(&mut self, armed: bool) -> bool {
        if armed && !(self.unlocked && self.enabled) {
            return false;
        }
        self.armed = armed;
        true
    }

    /// Drop every flag.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Restore the invariant `enabled/armed => unlocked` and `armed => enabled`.
    pub fn normalize(&mut self) {
        if !self.unlocked {
            self.enabled = false;
        }
        if !self.enabled {
            self.armed = false;
        }
    }
}

/// Per-mod staff state. The fields are the three grantable mods; unknown Apollo
/// enum values are ignored rather than inventing a fourth drawer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StaffMods {
    #[serde(
        alias = "XRAY",
        alias = "staffXray",
        alias = "staff_xray",
        alias = "STAFF_XRAY"
    )]
    pub xray: StaffModState,
    #[serde(
        alias = "BHOP",
        alias = "staffBhop",
        alias = "staff_bhop",
        alias = "STAFF_BHOP"
    )]
    pub bhop: StaffModState,
    #[serde(
        alias = "NAMETAGS",
        alias = "staffNametags",
        alias = "staff_nametags",
        alias = "STAFF_NAMETAGS"
    )]
    pub nametags: StaffModState,
}

impl StaffMods {
    /// State for a grantable mod; `UNSPECIFIED` reads as the default.
    pub fn state(&self, staff_mod: StaffMod) -> StaffModState {
        match staff_mod {
            StaffMod::Xray => self.xray,
            StaffMod::Bhop => self.bhop,
            StaffMod::Nametags => self.nametags,
            StaffMod::Unspecified => StaffModState::default(),
        }
    }

    /// Mutable state for a grantable mod.
    pub fn state_mut(&mut self, staff_mod: StaffMod) -> Option<&mut StaffModState> {
        match staff_mod {
            StaffMod::Xray => Some(&mut self.xray),
            StaffMod::Bhop => Some(&mut self.bhop),
            StaffMod::Nametags => Some(&mut self.nametags),
            StaffMod::Unspecified => None,
        }
    }

    /// `(mod, state)` pairs in protocol order.
    pub fn entries(&self) -> impl Iterator<Item = (StaffMod, StaffModState)> + '_ {
        StaffMod::GRANTABLE
            .into_iter()
            .map(|staff_mod| (staff_mod, self.state(staff_mod)))
    }

    pub fn is_unlocked(&self, staff_mod: StaffMod) -> bool {
        self.state(staff_mod).unlocked
    }

    pub fn is_enabled(&self, staff_mod: StaffMod) -> bool {
        self.state(staff_mod).enabled
    }

    pub fn is_armed(&self, staff_mod: StaffMod) -> bool {
        self.state(staff_mod).armed
    }

    /// Every mod currently granted.
    pub fn unlocked(&self) -> Vec<StaffMod> {
        self.entries()
            .filter(|(_, state)| state.unlocked)
            .map(|(staff_mod, _)| staff_mod)
            .collect()
    }

    /// Every mod currently granted and toggled on.
    pub fn active(&self) -> Vec<StaffMod> {
        self.entries()
            .filter(|(_, state)| state.is_active())
            .map(|(staff_mod, _)| staff_mod)
            .collect()
    }

    pub fn any_unlocked(&self) -> bool {
        Self::entries(self).any(|(_, state)| state.unlocked)
    }

    pub fn enabled_count(&self) -> usize {
        self.entries().filter(|(_, state)| state.enabled).count()
    }

    /// Apply `EnableStaffModsMessage` semantics.
    pub fn apply_enable(&mut self, message: &crate::apollo::staffmod::EnableStaffMods) -> StaffModUpdate {
        self.apply_ids(&message.staff_mods, message.enabled_by_default, false)
    }

    /// Apply `DisableStaffModsMessage` semantics.
    pub fn apply_disable(
        &mut self,
        message: &crate::apollo::staffmod::DisableStaffMods,
    ) -> StaffModUpdate {
        self.apply_ids(&message.staff_mods, false, true)
    }

    /// Apply either Apollo staff-mod message.
    pub fn apply_message(
        &mut self,
        message: &crate::apollo::staffmod::StaffModMessage,
    ) -> StaffModUpdate {
        match message {
            crate::apollo::staffmod::StaffModMessage::Enable(enable) => self.apply_enable(enable),
            crate::apollo::staffmod::StaffModMessage::Disable(disable) => self.apply_disable(disable),
        }
    }

    fn apply_ids(&mut self, ids: &[i32], enabled_by_default: bool, disable: bool) -> StaffModUpdate {
        let mut update = StaffModUpdate::default();
        for &id in ids.iter().take(MAX_STAFF_MOD_IDS) {
            let Some(staff_mod) = StaffMod::from_i32(id) else {
                if !update.ignored.contains(&id) {
                    update.ignored.push(id);
                }
                continue;
            };
            if staff_mod == StaffMod::Unspecified {
                if !update.ignored.contains(&id) {
                    update.ignored.push(id);
                }
                continue;
            }
            if let Some(state) = self.state_mut(staff_mod) {
                // Any server change disarms the mod; the grant is the source of truth.
                state.armed = false;
                if disable {
                    state.set_unlocked(false);
                } else {
                    state.set_unlocked(true);
                    if enabled_by_default {
                        let _ = state.set_enabled(true);
                    }
                    state.normalize();
                }
            }
            if !update.applied.contains(&staff_mod) {
                update.applied.push(staff_mod);
            }
        }
        update.truncated = ids.len() > MAX_STAFF_MOD_IDS;
        update
    }

    /// Player toggle. Enabling needs a grant; disabling always disarms.
    pub fn set_enabled(&mut self, staff_mod: StaffMod, enabled: bool) -> bool {
        self.state_mut(staff_mod)
            .is_some_and(|state| state.set_enabled(enabled))
    }

    /// Player/runtime arm toggle. Needs an unlocked and enabled mod.
    pub fn set_armed(&mut self, staff_mod: StaffMod, armed: bool) -> bool {
        self.state_mut(staff_mod)
            .is_some_and(|state| state.set_armed(armed))
    }

    /// Clear `armed` on every mod (server/world change).
    pub fn reset_armed(&mut self) {
        for (_, state) in [
            (StaffMod::Xray, &mut self.xray),
            (StaffMod::Bhop, &mut self.bhop),
            (StaffMod::Nametags, &mut self.nametags),
        ] {
            state.armed = false;
        }
    }

    /// Restore every flag invariant.
    pub fn normalize(&mut self) {
        self.xray.normalize();
        self.bhop.normalize();
        self.nametags.normalize();
    }
}

/// What one Apollo staff-mod message changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StaffModUpdate {
    /// Grantable mods named by the message, first occurrence order.
    pub applied: Vec<StaffMod>,
    /// Raw ids that were `UNSPECIFIED` or outside the known enum.
    pub ignored: Vec<i32>,
    /// True when the input had more than [`MAX_STAFF_MOD_IDS`] entries.
    pub truncated: bool,
}

impl StaffModUpdate {
    pub fn is_empty(&self) -> bool {
        self.applied.is_empty() && self.ignored.is_empty() && !self.truncated
    }
}

/// On-disk `staff_mods.json`: Lunar's settings envelope followed by one staff
/// extension object per mod (`xray`, `bhop`, `nametags`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StaffModsConfig {
    pub version: u32,
    pub core_version: u32,
    #[serde(flatten)]
    pub mods: StaffMods,
}

impl Default for StaffModsConfig {
    fn default() -> Self {
        Self {
            version: LUNAR_SETTINGS_VERSION,
            core_version: LUNAR_CORE_VERSION,
            mods: StaffMods::default(),
        }
    }
}

impl StaffModsConfig {
    /// Parse one bounded JSON document. A nested `"mods"` object is accepted as
    /// well as Lunar's flat extension keys; unknown envelope keys are ignored.
    pub fn from_json_str(text: &str) -> Result<Self, StaffError> {
        if text.len() > MAX_STAFF_CONFIG_BYTES {
            return Err(StaffError::TooLarge {
                what: STAFF_MODS_FILE,
                bytes: text.len(),
                max: MAX_STAFF_CONFIG_BYTES,
            });
        }
        let value: Value = serde_json::from_str(strip_bom(text))?;
        let mut config: Self = serde_json::from_value(value.clone())?;
        if let Some(nested) = json_object(&value).and_then(|object| object.get("mods")) {
            if !nested.is_null() {
                config.mods = serde_json::from_value(nested.clone())?;
            }
        }
        config.mods.normalize();
        Ok(config)
    }

    pub fn to_json_string(&self) -> Result<String, StaffError> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    pub fn load(path: &Path) -> Result<Self, StaffError> {
        let text = read_bounded_text(path, STAFF_MODS_FILE, MAX_STAFF_CONFIG_BYTES)?;
        Self::from_json_str(&text)
    }

    /// Missing file is the default document; every other error is preserved.
    pub fn load_or_default(path: &Path) -> Result<Self, StaffError> {
        match Self::load(path) {
            Ok(config) => Ok(config),
            Err(StaffError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                Ok(Self::default())
            }
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), StaffError> {
        let text = self.to_json_string()?;
        atomic_write_text(path, &text)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Rank display data
// ---------------------------------------------------------------------------

/// One documented rank tier. The backend owns the full id set; this table only
/// records ids whose meaning/colour are actually attested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownRank {
    pub id: &'static str,
    pub name: &'static str,
    pub color_hex: Option<&'static str>,
}

/// Known rank table.
///
/// All seven rank ids observed on the live appearance API, with their attested
/// colours (`research/107-intel-lunar-store-tiers.md` §2). `NONE` means
/// unranked: [`RankDisplay`] collapses it to no prefix and no rank colour, so
/// its white entry is only a display fallback. The order carries no priority;
/// the backend owns rank ordering, which is not public.
pub const KNOWN_RANKS: &[KnownRank] = &[
    KnownRank {
        id: RANK_OWNER,
        name: "Owner",
        color_hex: Some(OWNER_COLOR_HEX),
    },
    KnownRank {
        id: RANK_ADMIN,
        name: "Admin",
        color_hex: Some(ADMIN_COLOR_HEX),
    },
    KnownRank {
        id: RANK_DEVELOPER,
        name: "Developer",
        color_hex: Some(DEVELOPER_COLOR_HEX),
    },
    KnownRank {
        id: RANK_AGENT,
        name: "Agent",
        color_hex: Some(AGENT_COLOR_HEX),
    },
    KnownRank {
        id: RANK_SUPPORT,
        name: "Support",
        color_hex: Some(SUPPORT_COLOR_HEX),
    },
    KnownRank {
        id: RANK_TESTER,
        name: "Tester",
        color_hex: Some(TESTER_COLOR_HEX),
    },
    KnownRank {
        id: RANK_NONE,
        name: "None",
        color_hex: Some(NONE_COLOR_HEX),
    },
];

/// Case-insensitive lookup in [`KNOWN_RANKS`].
pub fn known_rank(id: &str) -> Option<KnownRank> {
    KNOWN_RANKS
        .iter()
        .copied()
        .find(|rank| rank.id.eq_ignore_ascii_case(id))
}

fn color_text_from_value(value: &Value) -> Option<String> {
    Rgb::from_json_value(value).map(|rgb| rgb.to_hex())
}

fn deserialize_optional_color_text<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value.as_ref().and_then(color_text_from_value))
}

/// Normalised rank metadata from the appearance API or a cosmetic push.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RankDisplay {
    #[serde(alias = "rankId", alias = "rank_id")]
    pub id: String,
    #[serde(
        alias = "displayName",
        alias = "display_name",
        alias = "rankName",
        alias = "rank_name"
    )]
    pub name: String,
    #[serde(
        default,
        alias = "color",
        alias = "color_hex",
        alias = "rankColor",
        alias = "rank_color",
        deserialize_with = "deserialize_optional_color_text"
    )]
    pub color_hex: Option<String>,
}

impl RankDisplay {
    pub fn none() -> Self {
        Self::default()
    }

    /// Build from a rank id, filling attested name/colour from [`KNOWN_RANKS`].
    pub fn from_id(id: &str) -> Self {
        let id = bounded_text(id, MAX_COLOR_TEXT_CHARS);
        if id.is_empty() || id.eq_ignore_ascii_case(RANK_NONE) {
            return Self::none();
        }
        match known_rank(&id) {
            Some(known) => Self {
                id: known.id.to_string(),
                name: known.name.to_string(),
                color_hex: known.color_hex.map(str::to_string),
            },
            None => Self {
                id: id.clone(),
                name: id,
                color_hex: None,
            },
        }
    }

    /// Explicit triple, bounded and with `NONE` collapsing to unranked.
    pub fn new(id: impl Into<String>, name: impl Into<String>, color_hex: Option<String>) -> Self {
        let id = bounded_text(&id.into(), MAX_COLOR_TEXT_CHARS);
        if id.is_empty() || id.eq_ignore_ascii_case(RANK_NONE) {
            return Self::none();
        }
        let mut rank = Self {
            id,
            name: bounded_text(&name.into(), MAX_TEXT_CHARS),
            color_hex: color_hex.and_then(|text| Rgb::from_hex(&text).map(|rgb| rgb.to_hex())),
        };
        rank.fill_known();
        rank
    }

    fn fill_known(&mut self) {
        let Some(known) = known_rank(&self.id) else {
            return;
        };
        if self.name.is_empty() {
            self.name = known.name.to_string();
        }
        if self.color_hex.is_none() {
            self.color_hex = known.color_hex.map(str::to_string);
        }
    }

    /// `NONE`, empty, or a blank id/name with no colour is unranked.
    pub fn is_unranked(&self) -> bool {
        self.id.eq_ignore_ascii_case(RANK_NONE)
            || (self.id.is_empty() && self.name.is_empty())
    }

    /// Name to show, falling back to the id.
    pub fn display_name(&self) -> &str {
        if !self.name.is_empty() {
            &self.name
        } else {
            &self.id
        }
    }

    pub fn color_rgb(&self) -> Option<Rgb> {
        self.color_hex.as_deref().and_then(Rgb::from_hex)
    }

    /// `"[Developer] "` for a ranked user, `""` for `NONE`.
    pub fn prefix(&self) -> String {
        if self.is_unranked() {
            String::new()
        } else {
            format!("[{}] ", self.display_name())
        }
    }

    /// Parse a rank object or a bare rank id/name.
    pub fn from_json_value(value: &Value) -> Self {
        match value {
            Value::String(text) => Self::from_id(text),
            Value::Object(_) => {
                let mut id = text_field(value, &["id", "rankId", "rank_id"]).unwrap_or_default();
                let mut name = text_field(
                    value,
                    &["name", "displayName", "display_name", "rankName", "rank_name"],
                )
                .unwrap_or_default();
                let color = field(
                    value,
                    &[
                        "colorHex",
                        "color_hex",
                        "color",
                        "rankColor",
                        "rank_color",
                    ],
                )
                .and_then(color_text_from_value);
                if id.is_empty() && name.is_empty() {
                    if let Some(inner) = field(value, &["rank"]) {
                        return Self::from_json_value(inner);
                    }
                }
                if id.eq_ignore_ascii_case(RANK_NONE) {
                    return Self::none();
                }
                if id.is_empty() {
                    id = bounded_text(&name, MAX_COLOR_TEXT_CHARS);
                }
                if name.is_empty() {
                    name = id.clone();
                }
                let mut rank = Self {
                    id: bounded_text(&id, MAX_COLOR_TEXT_CHARS),
                    name: bounded_text(&name, MAX_TEXT_CHARS),
                    color_hex: color,
                };
                rank.fill_known();
                rank
            }
            _ => Self::none(),
        }
    }

    /// Rank from `GET /v1/user/{uuid}/appearance` (`rank`, `rankName`,
    /// `logoColorHex`).
    pub fn from_appearance(value: &Value) -> Self {
        let mut rank = field(value, &["rank"])
            .map(Self::from_json_value)
            .unwrap_or_default();
        if rank.is_unranked() {
            if let Some(name) = text_field(value, &["rankName", "rank_name"]) {
                rank = Self::from_id(&name);
            }
        }
        if rank.color_hex.is_none() {
            rank.color_hex = field(
                value,
                &[
                    "rankColorHex",
                    "rank_color_hex",
                    "logoColorHex",
                    "logo_color",
                    "logoColor",
                ],
            )
            .and_then(color_text_from_value);
        }
        rank.fill_known();
        rank
    }

    /// Rank from `PlayerCosmeticsPushV2` / tab-logo/friend shapes
    /// (`rank_name`, `logo_color`).
    pub fn from_cosmetic_push(value: &Value) -> Self {
        let mut rank = field(value, &["rank"])
            .map(Self::from_json_value)
            .unwrap_or_default();
        if rank.is_unranked() {
            if let Some(name) = text_field(value, &["rankName", "rank_name"]) {
                rank = Self::from_id(&name);
            }
        }
        if rank.color_hex.is_none() {
            rank.color_hex = field(
                value,
                &["rankColorHex", "rank_color_hex", "logoColor", "logo_color"],
            )
            .and_then(color_text_from_value);
        }
        rank.fill_known();
        rank
    }
}

// ---------------------------------------------------------------------------
// RGB / ARGB colour
// ---------------------------------------------------------------------------

/// 8-bit RGB. Lunar sends ARGB packed ints on the websocket and `#RRGGBB`
/// strings from the appearance API; alpha is discarded here and applied at draw
/// time by the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Default for Rgb {
    fn default() -> Self {
        Self::WHITE
    }
}

impl Rgb {
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255 };
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Drop ARGB alpha and keep the RGB bytes.
    pub const fn from_argb(argb: u32) -> Self {
        Self {
            r: ((argb >> 16) & 0xFF) as u8,
            g: ((argb >> 8) & 0xFF) as u8,
            b: (argb & 0xFF) as u8,
        }
    }

    /// Pack as opaque ARGB.
    pub const fn to_argb(self) -> u32 {
        0xFF00_0000 | ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }

    /// `#RRGGBB`, `RRGGBB`, `0xRRGGBB`, `#AARRGGBB`, `#RGB` or `0xRGB`.
    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.trim();
        let hex = text
            .strip_prefix('#')
            .or_else(|| text.strip_prefix("0x"))
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text);
        if hex.is_empty() || hex.len() > 8 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            3 => {
                let r = ((value >> 8) & 0xF) as u8;
                let g = ((value >> 4) & 0xF) as u8;
                let b = (value & 0xF) as u8;
                Some(Self::new(r * 17, g * 17, b * 17))
            }
            6 => Some(Self::from_argb(value)),
            8 => Some(Self::from_argb(value)),
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Tolerant colour parser: hex string, packed ARGB/RGB number, `{value: n}`,
    /// `{r,g,b}` or `[r,g,b]`.
    pub fn from_json_value(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => Self::from_hex(text),
            Value::Number(number) => number
                .as_i64()
                .map(|raw| Self::from_argb(raw as u32)),
            Value::Array(items) if items.len() >= 3 => {
                let channel = |index: usize| -> Option<u8> {
                    items[index]
                        .as_u64()
                        .and_then(|value| u8::try_from(value).ok())
                };
                Some(Self::new(channel(0)?, channel(1)?, channel(2)?))
            }
            Value::Object(_) => {
                if let Some(inner) = field(value, &["value", "color", "argb", "rgb"]) {
                    return Self::from_json_value(inner);
                }
                let red = field(value, &["r", "red"])?.as_u64()?;
                let green = field(value, &["g", "green"])?.as_u64()?;
                let blue = field(value, &["b", "blue"])?.as_u64()?;
                Some(Self::new(
                    u8::try_from(red).ok()?,
                    u8::try_from(green).ok()?,
                    u8::try_from(blue).ok()?,
                ))
            }
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Lunar+ tenure ladder and entitlement state
// ---------------------------------------------------------------------------

/// Months between two plus-colour unlocks.
pub const PLUS_COLOR_STEP_MONTHS: u32 = 3;
/// The plus colour every Lunar+ account gets: the "Included" swatch.
pub const INCLUDED_PLUS_COLOR_HEX: &str = "#00e519";

/// One rung of the Lunar+ tenure ladder. Subscription time is cumulative and
/// does not reset on cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlusColorMilestone {
    /// Cumulative subscription months needed for this colour.
    pub months: u32,
    /// Store-page label.
    pub label: &'static str,
    /// Published `#RRGGBB` value.
    pub color_hex: &'static str,
}

impl PlusColorMilestone {
    pub fn rgb(self) -> Option<Rgb> {
        Rgb::from_hex(self.color_hex)
    }
}

/// 19 entries: Included plus every 3 months through 54 months (4 years 6
/// months), as rendered on the Lunar+ store page (`research/107` §3.3).
pub const PLUS_COLOR_LADDER: &[PlusColorMilestone] = &[
    PlusColorMilestone {
        months: 0,
        label: "Included",
        color_hex: INCLUDED_PLUS_COLOR_HEX,
    },
    PlusColorMilestone {
        months: 3,
        label: "3 Months",
        color_hex: "#ffff55",
    },
    PlusColorMilestone {
        months: 6,
        label: "6 Months",
        color_hex: "#55ffff",
    },
    PlusColorMilestone {
        months: 9,
        label: "9 Months",
        color_hex: "#ffaa00",
    },
    PlusColorMilestone {
        months: 12,
        label: "1 Year",
        color_hex: "#5555ff",
    },
    PlusColorMilestone {
        months: 15,
        label: "1 Year 3 Months",
        color_hex: "#FF55FF",
    },
    PlusColorMilestone {
        months: 18,
        label: "1 Year 6 Months",
        color_hex: "#00AAAA",
    },
    PlusColorMilestone {
        months: 21,
        label: "1 Year 9 Months",
        color_hex: "#008000",
    },
    PlusColorMilestone {
        months: 24,
        label: "2 Years",
        color_hex: "#FD349C",
    },
    PlusColorMilestone {
        months: 27,
        label: "2 Years 3 Months",
        color_hex: "#BC243C",
    },
    PlusColorMilestone {
        months: 30,
        label: "2 Years 6 Months",
        color_hex: "#FFFFFF",
    },
    PlusColorMilestone {
        months: 33,
        label: "2 Years 9 Months",
        color_hex: "#C4FC18",
    },
    PlusColorMilestone {
        months: 36,
        label: "3 Years",
        color_hex: "#111174",
    },
    PlusColorMilestone {
        months: 39,
        label: "3 Years 3 Months",
        color_hex: "#FC3D03",
    },
    PlusColorMilestone {
        months: 42,
        label: "3 Years 6 Months",
        color_hex: "#FF8AFF",
    },
    PlusColorMilestone {
        months: 45,
        label: "3 Years 9 Months",
        color_hex: "#7B68EE",
    },
    PlusColorMilestone {
        months: 48,
        label: "4 Years",
        color_hex: "#FFD700",
    },
    PlusColorMilestone {
        months: 51,
        label: "4 Years 3 Months",
        color_hex: "#20B2AA",
    },
    PlusColorMilestone {
        months: 54,
        label: "4 Years 6 Months",
        color_hex: "#FF6347",
    },
];

/// Index of the rung `months` resolves to: every 3 months is one step, gaps
/// round down and anything past the last rung clamps to it.
pub fn plus_color_index_for_months(months: u32) -> usize {
    let index = (months / PLUS_COLOR_STEP_MONTHS) as usize;
    index.min(PLUS_COLOR_LADDER.len() - 1)
}

/// The plus colour unlocked at `months` of cumulative subscription.
pub fn plus_color_for_months(months: u32) -> PlusColorMilestone {
    PLUS_COLOR_LADDER[plus_color_index_for_months(months)]
}

/// Every ladder colour, deduplicated, in tenure order. This is the own-all
/// default for `available_plus_colors`: no colour is ever withheld.
pub fn available_plus_colors() -> Vec<Rgb> {
    let mut colors = Vec::with_capacity(PLUS_COLOR_LADDER.len());
    for milestone in PLUS_COLOR_LADDER {
        if let Some(rgb) = milestone.rgb() {
            if !colors.contains(&rgb) {
                colors.push(rgb);
            }
        }
    }
    colors
}

/// The Lunar+ fields of `CosmeticService.LoginResponse` (also the emote and
/// spray login responses), kept parseable for wire compatibility.
///
/// POLICY: [`GATE_NOTHING_POLICY`]. [`Self::has_all`], [`Self::is_plus_free`]
/// and [`Self::can_select_color`] always answer `true`; the fields are for
/// display and round-tripping only. Never use them to deny content, and never
/// copy them into profile-share or hosted-world limits -- those read their cap
/// from the server response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarPlusState {
    /// Equipped plus colour (`plus_color`, `lunarPlusColorHex`).
    pub plus_rgb: Option<Rgb>,
    /// `available_plus_colors`: the tenure colours, always the full ladder
    /// plus any extra wire colour.
    pub available_plus_colors: Vec<Rgb>,
    /// `plus_free_ids`: cosmetic ids reserved for Lunar+ on the wire.
    pub plus_free_ids: BTreeSet<i64>,
    /// `has_all_flag` exactly as sent.
    pub has_all_flag: bool,
}

impl Default for LunarPlusState {
    fn default() -> Self {
        Self::all_available()
    }
}

impl LunarPlusState {
    /// Own-all default: the whole ladder is available and `has_all` is set.
    pub fn all_available() -> Self {
        Self {
            plus_rgb: None,
            available_plus_colors: available_plus_colors(),
            plus_free_ids: BTreeSet::new(),
            has_all_flag: true,
        }
    }

    /// Parse the login-response / push shape. The wire list is merged into the
    /// full ladder because no plus colour is ever withheld here.
    pub fn from_json_value(value: &Value) -> Self {
        let plus_rgb = field(
            value,
            &[
                "plusColor",
                "plus_color",
                "plusColorHex",
                "plus_color_hex",
                "lunarPlusColorHex",
                "lunar_plus_color_hex",
            ],
        )
        .and_then(Rgb::from_json_value);

        let mut available = available_plus_colors();
        if let Some(Value::Array(items)) = field(
            value,
            &[
                "availablePlusColors",
                "available_plus_colors",
                "availableLunarPlusColors",
                "available_lunar_plus_colors",
            ],
        ) {
            for item in items.iter().take(MAX_PLUS_COLORS) {
                if available.len() >= MAX_PLUS_COLORS {
                    break;
                }
                if let Some(rgb) = Rgb::from_json_value(item) {
                    if !available.contains(&rgb) {
                        available.push(rgb);
                    }
                }
            }
        }

        let mut plus_free_ids = BTreeSet::new();
        if let Some(Value::Array(items)) = field(
            value,
            &[
                "plusFreeIds",
                "plus_free_ids",
                "lunarPlusFreeCosmeticIds",
                "lunar_plus_free_cosmetic_ids",
            ],
        ) {
            for item in items.iter().take(MAX_PLUS_FREE_IDS) {
                let id = match item {
                    Value::Number(number) => number.as_i64(),
                    Value::String(text) => text.trim().parse::<i64>().ok(),
                    _ => None,
                };
                if let Some(id) = id {
                    plus_free_ids.insert(id);
                }
            }
        }

        Self {
            plus_rgb,
            available_plus_colors: available,
            plus_free_ids,
            has_all_flag: bool_field(value, &["hasAllFlag", "has_all_flag", "hasAll", "has_all"])
                .unwrap_or(true),
        }
    }

    /// POLICY: always true. See [`GATE_NOTHING_POLICY`].
    pub fn has_all(&self) -> bool {
        true
    }

    /// POLICY: always true. See [`GATE_NOTHING_POLICY`].
    pub fn is_plus_free(&self, _cosmetic_id: i64) -> bool {
        true
    }

    /// POLICY: always true. See [`GATE_NOTHING_POLICY`].
    pub fn can_select_color(&self, _rgb: Rgb) -> bool {
        true
    }

    /// The `has_all_flag` bit as sent (compatibility record only).
    pub fn wire_has_all_flag(&self) -> bool {
        self.has_all_flag
    }

    /// Membership in the wire `plus_free_ids` set (compatibility record only).
    pub fn wire_is_plus_free(&self, cosmetic_id: i64) -> bool {
        self.plus_free_ids.contains(&cosmetic_id)
    }

    /// Effective available colours (always the full ladder by default).
    pub fn available_colors(&self) -> &[Rgb] {
        &self.available_plus_colors
    }
}

/// Effective value of the `isFreeLunarPlus` compatibility bit.
///
/// POLICY: this replica gates nothing Lunar gates for money
/// ([`GATE_NOTHING_POLICY`]). The wire bit is accepted and ignored; the answer
/// is always `true`. Callers keep the field for parsing, never for a gate.
pub fn is_free_lunar_plus(_wire_is_free_lunar_plus: bool) -> bool {
    true
}

// ---------------------------------------------------------------------------
// Badge catalogue
// ---------------------------------------------------------------------------

/// One entry from `badges.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Badge {
    pub id: i32,
    pub name: String,
    pub description: String,
    /// `lunar:badges/<file>.webp`.
    pub resource: String,
    #[serde(alias = "released_at")]
    pub released_at: Option<String>,
    pub animated: bool,
}

impl Badge {
    pub fn is_animated(&self) -> bool {
        self.animated
    }

    pub fn is_static(&self) -> bool {
        !self.animated
    }

    pub fn is_trophy(&self) -> bool {
        self.id == TROPHY_BADGE_ID
    }

    /// UI texture resource: animated badges swap `.webp` for `.gif`.
    pub fn ui_resource(&self) -> String {
        if !self.animated {
            return self.resource.clone();
        }
        match self.resource.strip_suffix(".webp") {
            Some(stem) => format!("{stem}.gif"),
            None => self.resource.clone(),
        }
    }

    fn bound_text(&mut self) {
        self.name = bounded_text(&self.name, MAX_TEXT_CHARS);
        self.description = bounded_text(&self.description, MAX_TEXT_CHARS);
        self.resource = bounded_text(&self.resource, MAX_TEXT_CHARS);
        self.released_at = self
            .released_at
            .as_deref()
            .map(|text| bounded_text(text, MAX_TEXT_CHARS));
    }
}

/// `badges.json` indexed by id. Accepts a bare array or `{"badges": [...]}`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BadgeCatalogue {
    by_id: BTreeMap<i32, Badge>,
}

impl BadgeCatalogue {
    pub fn from_entries(entries: impl IntoIterator<Item = Badge>) -> Self {
        let mut by_id = BTreeMap::new();
        for mut badge in entries {
            if badge.id <= 0 {
                continue;
            }
            badge.bound_text();
            by_id.insert(badge.id, badge);
        }
        Self { by_id }
    }

    pub fn from_json_str(text: &str) -> Result<Self, StaffError> {
        if text.len() > MAX_BADGE_FILE_BYTES {
            return Err(StaffError::TooLarge {
                what: "badges.json",
                bytes: text.len(),
                max: MAX_BADGE_FILE_BYTES,
            });
        }
        let value: Value = serde_json::from_str(strip_bom(text))?;
        Self::from_json_value(&value)
    }

    pub fn from_json_value(value: &Value) -> Result<Self, StaffError> {
        let entries: &[Value] = match value {
            Value::Array(items) => items,
            Value::Object(_) => match field(value, &["badges"]) {
                Some(Value::Array(items)) => items,
                Some(_) => {
                    return Err(StaffError::Invalid {
                        what: "badges.json",
                        detail: "'badges' must be an array".to_string(),
                    })
                }
                None => &[],
            },
            _ => {
                return Err(StaffError::Invalid {
                    what: "badges.json",
                    detail: "expected an array or an object with a badges array".to_string(),
                })
            }
        };
        if entries.len() > MAX_BADGES {
            return Err(StaffError::TooMany {
                what: "badges",
                count: entries.len(),
                max: MAX_BADGES,
            });
        }
        let mut badges = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.is_null() {
                continue;
            }
            if !entry.is_object() {
                return Err(StaffError::Invalid {
                    what: "badge entry",
                    detail: "expected an object".to_string(),
                });
            }
            let badge: Badge = serde_json::from_value(entry.clone())?;
            badges.push(badge);
        }
        Ok(Self::from_entries(badges))
    }

    pub fn load(path: &Path) -> Result<Self, StaffError> {
        let text = read_bounded_text(path, "badges.json", MAX_BADGE_FILE_BYTES)?;
        Self::from_json_str(&text)
    }

    pub fn get(&self, id: i32) -> Option<&Badge> {
        self.by_id.get(&id)
    }

    pub fn contains(&self, id: i32) -> bool {
        self.by_id.contains_key(&id)
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Badge> {
        self.by_id.values()
    }

    pub fn ids(&self) -> impl Iterator<Item = i32> + '_ {
        self.by_id.keys().copied()
    }

    pub fn animated_count(&self) -> usize {
        self.iter().filter(|badge| badge.animated).count()
    }

    pub fn static_count(&self) -> usize {
        self.iter().filter(|badge| !badge.animated).count()
    }

    pub fn min_id(&self) -> Option<i32> {
        self.by_id.keys().next().copied()
    }

    pub fn max_id(&self) -> Option<i32> {
        self.by_id.keys().next_back().copied()
    }

    pub fn trophy(&self) -> Option<&Badge> {
        self.get(TROPHY_BADGE_ID)
    }

    pub fn summary(&self) -> String {
        format!(
            "badges={} animated={} static={} range={}..{}",
            self.len(),
            self.animated_count(),
            self.static_count(),
            self.min_id().unwrap_or(0),
            self.max_id().unwrap_or(0),
        )
    }
}

// ---------------------------------------------------------------------------
// Owned badges and expiry
// ---------------------------------------------------------------------------

/// Expiry classification for an owned badge at one instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeExpiry {
    /// `expiresAt` is absent/zero/negative.
    Permanent,
    /// Expires in the future. `days_left` is rounded up.
    Active { at_ms: i64, days_left: i64 },
    /// Already expired. `days_ago` is rounded down.
    Expired { at_ms: i64, days_ago: i64 },
}

/// One badge owned by the account, from the badge login response or refresh
/// push. `expiration_reason` is kept as text so a new server enum can never turn
/// an otherwise valid owned badge into a parse failure.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OwnedBadge {
    #[serde(alias = "badge_id")]
    pub badge_id: i32,
    #[serde(alias = "granted_at")]
    pub granted_at: i64,
    #[serde(alias = "expires_at")]
    pub expires_at: i64,
    #[serde(alias = "is_lunar_plus")]
    pub is_lunar_plus: bool,
    #[serde(alias = "expiration_reason")]
    pub expiration_reason: String,
}

impl OwnedBadge {
    pub fn new(badge_id: i32, granted_at: i64, expires_at: i64) -> Self {
        Self {
            badge_id,
            granted_at,
            expires_at,
            is_lunar_plus: false,
            expiration_reason: String::new(),
        }
    }

    /// Parse a `badge` object/embedded id as well as a flat `badgeId`.
    pub fn from_json_value(value: Value) -> Result<Self, StaffError> {
        let mut value = value;
        if let Value::Object(object) = &mut value {
            let has_flat = object.contains_key("badgeId") || object.contains_key("badge_id");
            if !has_flat {
                if let Some(badge) = object.get("badge").filter(|badge| !badge.is_null()) {
                    let Some(id) = badge_id_from_json(badge) else {
                        return Err(StaffError::Invalid {
                            what: "owned badge",
                            detail: "badge reference has no positive id".to_string(),
                        });
                    };
                    object.insert("badgeId".to_string(), Value::from(id));
                }
            }
        }
        let mut owned: Self = serde_json::from_value(value)?;
        owned.expiration_reason =
            bounded_text(&owned.expiration_reason, MAX_TEXT_CHARS);
        Ok(owned)
    }

    /// Parse a bare array or `{"ownedBadges": [...]}` / `{"badges": [...]}`.
    pub fn list_from_json_value(value: &Value) -> Result<Vec<Self>, StaffError> {
        let entries: &[Value] = match value {
            Value::Array(items) => items,
            Value::Object(_) => match field(value, &["ownedBadges", "owned_badges", "badges"]) {
                Some(Value::Array(items)) => items,
                Some(_) => {
                    return Err(StaffError::Invalid {
                        what: "owned badges",
                        detail: "expected an array".to_string(),
                    })
                }
                None => &[],
            },
            _ => {
                return Err(StaffError::Invalid {
                    what: "owned badges",
                    detail: "expected an array or an object with an owned-badge array"
                        .to_string(),
                })
            }
        };
        if entries.len() > MAX_OWNED_BADGES {
            return Err(StaffError::TooMany {
                what: "owned badges",
                count: entries.len(),
                max: MAX_OWNED_BADGES,
            });
        }
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            out.push(Self::from_json_value(entry.clone())?);
        }
        Ok(out)
    }

    /// Classify the expiry at `now_ms`. Non-positive `expiresAt` is permanent.
    pub fn expiry_state(&self, now_ms: i64) -> BadgeExpiry {
        if self.expires_at <= 0 {
            return BadgeExpiry::Permanent;
        }
        let delta = self.expires_at.saturating_sub(now_ms);
        if delta > 0 {
            BadgeExpiry::Active {
                at_ms: self.expires_at,
                days_left: (delta + DAY_MS - 1) / DAY_MS,
            }
        } else {
            BadgeExpiry::Expired {
                at_ms: self.expires_at,
                days_ago: (-delta) / DAY_MS,
            }
        }
    }

    pub fn is_expired(&self, now_ms: i64) -> bool {
        matches!(self.expiry_state(now_ms), BadgeExpiry::Expired { .. })
    }

    /// Human expiry text: `permanent`, `expires in N days`, `expired N days ago`.
    pub fn expires_text(&self, now_ms: i64) -> String {
        match self.expiry_state(now_ms) {
            BadgeExpiry::Permanent => "permanent".to_string(),
            BadgeExpiry::Active { days_left, .. } => format!("expires in {days_left} days"),
            BadgeExpiry::Expired { days_ago, .. } => format!("expired {days_ago} days ago"),
        }
    }

    /// Readable grant time; the raw Unix-ms value when no formatted label is
    /// available, or `Unknown` when the field is absent.
    pub fn granted_text(&self) -> String {
        if self.granted_at > 0 {
            self.granted_at.to_string()
        } else {
            "Unknown".to_string()
        }
    }

    /// Resolve this owned badge against the local catalogue.
    pub fn resolve<'a>(&self, catalogue: &'a BadgeCatalogue) -> Option<&'a Badge> {
        catalogue.get(self.badge_id)
    }
}

/// `EquipBadgeRequest.badge_id`: a positive catalogue id, or `-1` to clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquipBadgeRequest {
    pub badge_id: i32,
}

impl Default for EquipBadgeRequest {
    fn default() -> Self {
        Self::clear()
    }
}

impl EquipBadgeRequest {
    pub const fn new(badge_id: i32) -> Self {
        Self { badge_id }
    }

    pub const fn clear() -> Self {
        Self {
            badge_id: CLEAR_BADGE_ID,
        }
    }

    pub const fn is_clear(self) -> bool {
        self.badge_id == CLEAR_BADGE_ID
    }

    /// Structural check: `-1` or a positive id. Catalogue membership is checked
    /// by [`Self::validate`].
    pub fn validate_shape(self) -> Result<(), StaffError> {
        if self.badge_id == CLEAR_BADGE_ID || self.badge_id > 0 {
            Ok(())
        } else {
            Err(StaffError::Invalid {
                what: "equip badge request",
                detail: format!(
                    "badge id must be -1 (clear) or positive, got {}",
                    self.badge_id
                ),
            })
        }
    }

    /// `-1` clears; anything else must exist in the catalogue.
    pub fn validate(self, catalogue: &BadgeCatalogue) -> Result<(), StaffError> {
        self.validate_shape()?;
        if self.is_clear() || catalogue.contains(self.badge_id) {
            Ok(())
        } else {
            Err(StaffError::Invalid {
                what: "equip badge request",
                detail: format!("badge {} is not in the catalogue", self.badge_id),
            })
        }
    }

    pub fn from_json_str(text: &str) -> Result<Self, StaffError> {
        if text.len() > MAX_STAFF_CONFIG_BYTES {
            return Err(StaffError::TooLarge {
                what: "equip badge request",
                bytes: text.len(),
                max: MAX_STAFF_CONFIG_BYTES,
            });
        }
        let request: Self = serde_json::from_str(strip_bom(text))?;
        request.validate_shape()?;
        Ok(request)
    }

    pub fn to_json_string(self) -> Result<String, StaffError> {
        Ok(serde_json::to_string(&self)?)
    }
}

fn badge_id_from_json(value: &Value) -> Option<i32> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .and_then(|raw| i32::try_from(raw).ok())
            .filter(|id| *id > 0),
        Value::String(text) => text
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|id| *id > 0),
        Value::Object(_) => {
            for key in ["id", "badgeId", "badge_id", "badge"] {
                if let Some(found) = json_object(value).and_then(|object| object.get(key)) {
                    if let Some(id) = badge_id_from_json(found) {
                        return Some(id);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Display model
// ---------------------------------------------------------------------------

/// Per-element toggles for the nametag and tab list. Defaults match Lunar's
/// shipped `GeneralSettings` (everything on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaySettings {
    pub nametag_logo: bool,
    pub nametag_badge: bool,
    pub tab_logo: bool,
    pub tab_badge: bool,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            nametag_logo: true,
            nametag_badge: true,
            tab_logo: true,
            tab_badge: true,
        }
    }
}

/// Elements drawn beside a name. Each enabled element is one 9 px tab slot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayElements {
    pub logo: bool,
    pub plus: bool,
    pub badge: bool,
}

impl DisplayElements {
    pub fn count(self) -> u32 {
        u32::from(self.logo) + u32::from(self.plus) + u32::from(self.badge)
    }

    /// Width these elements add, in GUI pixels.
    pub fn width_px(self) -> u32 {
        self.count().saturating_mul(TAB_ELEMENT_WIDTH_PX)
    }

    /// Base row width plus this element set.
    pub fn tab_width(self, base_px: u32) -> u32 {
        base_px.saturating_add(self.width_px())
    }
}

/// One per-player record shared by the nametag, tab list, profile and launcher.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayModel {
    pub rank: RankDisplay,
    /// Effective name/logo RGB (logo colour first, rank colour fallback).
    pub name_rgb: Rgb,
    /// Plus glyph colour, absent when the player has no Lunar+.
    pub plus_rgb: Option<Rgb>,
    /// Equipped badge id, absent when none is equipped.
    pub badge_id: Option<i32>,
    /// Whether the Lunar logo is part of this record at all.
    pub show_logo: bool,
    /// Lunar's `logoAlwaysShow` nametag flag.
    pub logo_always_show: bool,
}

impl DisplayModel {
    pub fn new(rank: RankDisplay, name_rgb: Rgb) -> Self {
        Self {
            rank,
            name_rgb,
            ..Self::default()
        }
    }

    /// `"[Developer] "` / `""`; chat does not get this injected by Lunar, but
    /// profile and tab surfaces can.
    pub fn rank_prefix(&self) -> String {
        self.rank.prefix()
    }

    /// Colour a renderer should use for the name text.
    pub fn name_color(&self) -> Rgb {
        self.name_rgb
    }

    pub fn plus_color(&self) -> Option<Rgb> {
        self.plus_rgb
    }

    pub fn badge(&self) -> Option<i32> {
        self.badge_id
    }

    pub fn tab_elements(&self, settings: &DisplaySettings) -> DisplayElements {
        DisplayElements {
            logo: self.show_logo && settings.tab_logo,
            // The plus glyph is part of the same left-side logo cluster.
            plus: self.plus_rgb.is_some() && settings.tab_logo,
            badge: self.badge_id.is_some() && settings.tab_badge,
        }
    }

    pub fn nametag_elements(&self, settings: &DisplaySettings) -> DisplayElements {
        DisplayElements {
            logo: self.show_logo && settings.nametag_logo,
            plus: self.plus_rgb.is_some() && settings.nametag_logo,
            badge: self.badge_id.is_some() && settings.nametag_badge,
        }
    }

    /// Tab row width: `base_px` plus 9 px for every enabled element.
    pub fn tab_width(&self, base_px: u32, settings: &DisplaySettings) -> u32 {
        self.tab_elements(settings).tab_width(base_px)
    }

    /// Appearance API shape: `rank`, `logoColorHex`, `lunarPlusColorHex`,
    /// `equippedBadge`, `logoAlwaysShow`.
    pub fn from_appearance_json(value: &Value) -> Self {
        let axes = IdentityAxes::from_appearance_json(value);
        let name_rgb = axes.name_rgb();
        let show_logo = axes.show_logo();
        let badge_id = axes.badge_id();
        Self {
            rank: axes.rank,
            name_rgb,
            plus_rgb: axes.plus_rgb,
            badge_id,
            show_logo,
            logo_always_show: bool_field(value, &["logoAlwaysShow", "logo_always_show"])
                .unwrap_or(false),
        }
    }

    /// Cosmetic push / tab-logo / friend shape: `rank_name`, `logo_color`,
    /// `plus_color`, `badge_id`, `logo_always_show`.
    pub fn from_cosmetic_push_json(value: &Value) -> Self {
        let axes = IdentityAxes::from_cosmetic_push_json(value);
        let name_rgb = axes.name_rgb();
        let show_logo = axes.show_logo();
        let badge_id = axes.badge_id();
        Self {
            rank: axes.rank,
            name_rgb,
            plus_rgb: axes.plus_rgb,
            badge_id,
            show_logo,
            logo_always_show: bool_field(value, &["logoAlwaysShow", "logo_always_show"])
                .unwrap_or(false),
        }
    }
}

// ---------------------------------------------------------------------------
// Identity axes
// ---------------------------------------------------------------------------

/// One equipped badge reference (`equippedBadge{id,name,imageUrl}`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IdentityBadge {
    pub id: i32,
    pub name: String,
    pub image_url: String,
}

impl IdentityBadge {
    pub fn from_id(id: i32) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

fn identity_badge_from_json(value: &Value) -> Option<IdentityBadge> {
    let id = badge_id_from_json(value)?;
    Some(IdentityBadge {
        id,
        name: text_field(value, &["name", "badgeName", "badge_name"]).unwrap_or_default(),
        image_url: text_field(value, &["imageUrl", "image_url", "image"]).unwrap_or_default(),
    })
}

/// The four independent identity axes Lunar sends: rank, logo colour, Lunar+
/// plus colour and equipped badge. They are not one "rank": an unranked player
/// can still have a logo colour, a plus colour and a badge. Rank colour is only
/// the logo's default; the logo colour is user-customisable.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IdentityAxes {
    pub rank: RankDisplay,
    /// `logoColorHex` / `logo_color`; `None` means "use the rank colour".
    pub logo_rgb: Option<Rgb>,
    /// `lunarPlusColorHex` / `plus_color`; `None` without a plus colour.
    pub plus_rgb: Option<Rgb>,
    /// `equippedBadge` / `badge_id`.
    pub badge: Option<IdentityBadge>,
}

impl IdentityAxes {
    /// Appearance API shape (`rank`, `logoColorHex`, `lunarPlusColorHex`,
    /// `equippedBadge`).
    pub fn from_appearance_json(value: &Value) -> Self {
        Self {
            rank: RankDisplay::from_appearance(value),
            logo_rgb: field(
                value,
                &["logoColorHex", "logo_color_hex", "logoColor", "logo_color"],
            )
            .and_then(Rgb::from_json_value),
            plus_rgb: field(
                value,
                &[
                    "lunarPlusColorHex",
                    "lunar_plus_color_hex",
                    "plusColorHex",
                    "plus_color_hex",
                    "plusColor",
                    "plus_color",
                ],
            )
            .and_then(Rgb::from_json_value),
            badge: field(
                value,
                &["equippedBadge", "equipped_badge", "badgeId", "badge_id"],
            )
            .and_then(identity_badge_from_json),
        }
    }

    /// Cosmetic push / tab-logo / friend shape (`rank_name`, `logo_color`,
    /// `plus_color`, `badge_id`).
    pub fn from_cosmetic_push_json(value: &Value) -> Self {
        Self {
            rank: RankDisplay::from_cosmetic_push(value),
            logo_rgb: field(value, &["logoColor", "logo_color", "logoColorHex"])
                .and_then(Rgb::from_json_value),
            plus_rgb: field(value, &["plusColor", "plus_color", "plusColorHex"])
                .and_then(Rgb::from_json_value),
            badge: field(value, &["badgeId", "badge_id", "badge"])
                .and_then(identity_badge_from_json),
        }
    }

    /// Logo colour when set, else the rank's default colour.
    pub fn effective_logo_rgb(&self) -> Option<Rgb> {
        self.logo_rgb.or_else(|| self.rank.color_rgb())
    }

    /// Colour a renderer should use for the name text (white when nothing).
    pub fn name_rgb(&self) -> Rgb {
        self.effective_logo_rgb().unwrap_or(Rgb::WHITE)
    }

    pub fn badge_id(&self) -> Option<i32> {
        self.badge.as_ref().map(|badge| badge.id)
    }

    /// Whether the Lunar logo is part of this identity at all.
    pub fn show_logo(&self) -> bool {
        self.logo_rgb.is_some() || !self.rank.is_unranked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::staffmod::{DisableStaffMods, EnableStaffMods};
    use serde_json::json;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-staff-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn badge_asset_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("lunar-metadata")
            .join("reversal-2.22.35")
            .join("badges.json")
    }

    #[test]
    fn staff_mod_enum_ordinals_and_aliases() {
        assert_eq!(StaffMod::Unspecified as i32, 0);
        assert_eq!(StaffMod::Xray as i32, 1);
        assert_eq!(StaffMod::Bhop as i32, 2);
        assert_eq!(StaffMod::Nametags as i32, 3);
        assert_eq!(StaffMod::XRAY, StaffMod::Xray);
        assert_eq!(StaffMod::from_i32(2), Some(StaffMod::Bhop));
        assert_eq!(StaffMod::from_i32(9), None);
        assert_eq!(StaffMod::from_config_key("staff_nametag"), Some(StaffMod::Nametags));
        assert_eq!(StaffMod::GRANTABLE.len(), 3);
    }

    #[test]
    fn staff_enable_unlocks_and_honours_enabled_by_default() {
        let mut mods = StaffMods::default();
        let update = mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1, 2, 2, 0, 99],
            enabled_by_default: false,
        });
        assert_eq!(update.applied, vec![StaffMod::Xray, StaffMod::Bhop]);
        assert_eq!(update.ignored, vec![0, 99]);
        assert!(!update.truncated);
        assert!(mods.is_unlocked(StaffMod::Xray));
        assert!(!mods.is_enabled(StaffMod::Xray));

        let update = mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1],
            enabled_by_default: true,
        });
        assert_eq!(update.applied, vec![StaffMod::Xray]);
        assert!(mods.is_enabled(StaffMod::Xray));

        // A grant with enabled_by_default=false leaves the existing toggle alone.
        let mut mods = StaffMods::default();
        mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1],
            enabled_by_default: true,
        });
        mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1],
            enabled_by_default: false,
        });
        assert!(mods.is_enabled(StaffMod::Xray));
    }

    #[test]
    fn staff_disable_clears_both_flags_and_armed() {
        let mut mods = StaffMods::default();
        mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1],
            enabled_by_default: true,
        });
        assert!(mods.set_armed(StaffMod::Xray, true));
        assert!(mods.is_armed(StaffMod::Xray));

        mods.apply_disable(&DisableStaffMods {
            staff_mods: vec![1],
        });
        let state = mods.state(StaffMod::Xray);
        assert!(!state.unlocked);
        assert!(!state.enabled);
        assert!(!state.armed);
        assert!(!mods.set_enabled(StaffMod::Xray, true));
    }

    #[test]
    fn staff_server_change_resets_armed_but_keeps_toggle() {
        let mut mods = StaffMods::default();
        mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1],
            enabled_by_default: true,
        });
        assert!(mods.set_armed(StaffMod::Xray, true));

        mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1],
            enabled_by_default: false,
        });
        assert!(mods.is_unlocked(StaffMod::Xray));
        assert!(mods.is_enabled(StaffMod::Xray));
        assert!(!mods.is_armed(StaffMod::Xray));

        mods.set_armed(StaffMod::Xray, true);
        mods.reset_armed();
        assert!(!mods.is_armed(StaffMod::Xray));
        assert_eq!(mods.enabled_count(), 1);
    }

    #[test]
    fn staff_config_round_trips_and_normalizes() {
        let dir = temp_dir("config");
        let path = dir.join(STAFF_MODS_FILE);

        let mut mods = StaffMods::default();
        mods.apply_enable(&EnableStaffMods {
            staff_mods: vec![1, 3],
            enabled_by_default: true,
        });
        let config = StaffModsConfig {
            mods,
            ..StaffModsConfig::default()
        };
        config.save(&path).unwrap();
        let loaded = StaffModsConfig::load(&path).unwrap();
        assert_eq!(loaded, config);
        assert!(!dir.join("staff_mods.json.ojbs-tmp").exists());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\": 44"));
        assert!(text.contains("\"coreVersion\": 4"));
        assert!(text.contains("\"xray\""));

        let nested = StaffModsConfig::from_json_str(
            r#"{"version":44,"coreVersion":4,"mods":{"xray":{"unlocked":true,"enabled":true,"armed":false}}}"#,
        )
        .unwrap();
        assert!(nested.mods.is_enabled(StaffMod::Xray));

        // enabled without unlocked is normalized away (fail closed).
        let normalized = StaffModsConfig::from_json_str(
            r#"{"xray":{"unlocked":false,"enabled":true,"armed":true}}"#,
        )
        .unwrap();
        assert_eq!(normalized.mods.state(StaffMod::Xray), StaffModState::default());

        fs::write(&path, "{ not json").unwrap();
        assert!(StaffModsConfig::load(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rank_none_and_developer_table() {
        let none = RankDisplay::from_id("NONE");
        assert!(none.is_unranked());
        assert_eq!(none.prefix(), "");
        assert_eq!(none.color_rgb(), None);

        let developer = RankDisplay::from_id("DEVELOPER");
        assert!(!developer.is_unranked());
        assert_eq!(developer.name, "Developer");
        assert_eq!(developer.prefix(), "[Developer] ");
        assert_eq!(developer.color_rgb(), Rgb::from_hex("#55FFFF"));

        let unknown = RankDisplay::from_id("MOD");
        assert_eq!(unknown.prefix(), "[MOD] ");
        assert_eq!(unknown.color_hex, None);
    }

    #[test]
    fn rank_parses_appearance_and_push_shapes() {
        let appearance = json!({
            "rank": {"id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF"},
            "logoColorHex": "#112233",
            "lunarPlusColorHex": "#FFAA00",
            "equippedBadge": {"id": 1, "name": "Trophy"}
        });
        let rank = RankDisplay::from_appearance(&appearance);
        assert_eq!(rank.id, "DEVELOPER");
        assert_eq!(rank.color_rgb(), Some(Rgb::new(0x55, 0xFF, 0xFF)));

        let push = json!({
            "rank_name": "Plus",
            "logo_color": {"value": -1},
            "plus_color": 16_711_680,
            "badge_id": 2
        });
        let rank = RankDisplay::from_cosmetic_push(&push);
        assert_eq!(rank.display_name(), "Plus");
        assert_eq!(rank.color_rgb(), Some(Rgb::WHITE));

        let bare = RankDisplay::from_json_value(&json!("DEVELOPER"));
        assert_eq!(bare.name, "Developer");
        let none = RankDisplay::from_json_value(&json!({"id": "NONE", "name": "None"}));
        assert!(none.is_unranked());
    }

    #[test]
    fn rgb_hex_and_argb_conversion() {
        assert_eq!(Rgb::from_hex("#112233"), Some(Rgb::new(0x11, 0x22, 0x33)));
        assert_eq!(Rgb::from_hex("0xAABBCC"), Some(Rgb::new(0xAA, 0xBB, 0xCC)));
        assert_eq!(Rgb::from_hex("#AABBCCDD"), Some(Rgb::new(0xBB, 0xCC, 0xDD)));
        assert_eq!(Rgb::from_hex("#F0A"), Some(Rgb::new(0xFF, 0x00, 0xAA)));
        assert_eq!(Rgb::from_hex("nope"), None);
        assert_eq!(Rgb::from_argb(0xFF11_2233), Rgb::new(0x11, 0x22, 0x33));
        assert_eq!(Rgb::new(1, 2, 3).to_argb(), 0xFF01_0203);
        assert_eq!(Rgb::new(1, 2, 3).to_hex(), "#010203");
        assert_eq!(
            Rgb::from_json_value(&json!({"value": -1})),
            Some(Rgb::WHITE)
        );
        assert_eq!(
            Rgb::from_json_value(&json!([1, 2, 3])),
            Some(Rgb::new(1, 2, 3))
        );
    }

    #[test]
    fn badge_catalogue_reads_real_asset() {
        let catalogue = BadgeCatalogue::load(&badge_asset_path()).unwrap();
        assert_eq!(catalogue.len(), 42);
        assert_eq!(catalogue.min_id(), Some(1));
        assert_eq!(catalogue.max_id(), Some(289));
        assert_eq!(catalogue.animated_count(), 1);
        assert_eq!(catalogue.static_count(), 41);
        let trophy = catalogue.trophy().unwrap();
        assert_eq!(trophy.name, "Trophy");
        assert!(trophy.is_animated());
        assert!(!trophy.is_static());
        assert_eq!(trophy.ui_resource(), "lunar:badges/trophy.gif");
        assert_eq!(catalogue.get(2).unwrap().ui_resource(), "lunar:badges/plus.webp");
        assert!(catalogue.summary().contains("badges=42"));
    }

    #[test]
    fn badge_catalogue_accepts_wrapper_and_fails_closed() {
        let wrapped = BadgeCatalogue::from_json_str(
            r#"{"badges":[{"id":1,"name":"Trophy","animated":true},{"id":2,"name":"Plus"}]}"#,
        )
        .unwrap();
        assert_eq!(wrapped.len(), 2);
        assert!(wrapped.get(1).unwrap().animated);

        assert!(BadgeCatalogue::from_json_str(r#"{"badges":"nope"}"#).is_err());
        assert!(BadgeCatalogue::from_json_str(r#"[{"id":"one"}]"#).is_err());
        assert!(BadgeCatalogue::from_json_str(r#"[1]"#).is_err());
        assert!(BadgeCatalogue::from_json_str("{}").unwrap().is_empty());
    }

    #[test]
    fn owned_badge_expiry_text() {
        let now = 1_700_000_000_000i64;
        let permanent = OwnedBadge::new(1, 0, 0);
        assert_eq!(permanent.expiry_state(now), BadgeExpiry::Permanent);
        assert_eq!(permanent.expires_text(now), "permanent");
        assert_eq!(permanent.granted_text(), "Unknown");

        let active = OwnedBadge::new(1, now - DAY_MS, now + DAY_MS + 1);
        assert_eq!(
            active.expiry_state(now),
            BadgeExpiry::Active {
                at_ms: now + DAY_MS + 1,
                days_left: 2
            }
        );
        assert_eq!(active.expires_text(now), "expires in 2 days");

        let expired = OwnedBadge::new(1, now - 5 * DAY_MS, now - 3 * DAY_MS);
        assert!(expired.is_expired(now));
        assert_eq!(expired.expires_text(now), "expired 3 days ago");
        assert_eq!(expired.granted_text(), (now - 5 * DAY_MS).to_string());
    }

    #[test]
    fn owned_badge_parses_embedded_badge_and_list() {
        let owned = OwnedBadge::from_json_value(json!({
            "badge": {"id": 1, "name": "Trophy"},
            "granted_at": 10,
            "expiresAt": 20,
            "is_lunar_plus": true,
            "expirationReason": "GIFT"
        }))
        .unwrap();
        assert_eq!(owned.badge_id, 1);
        assert_eq!(owned.granted_at, 10);
        assert_eq!(owned.expires_at, 20);
        assert!(owned.is_lunar_plus);
        assert_eq!(owned.expiration_reason, "GIFT");

        let list = OwnedBadge::list_from_json_value(&json!({
            "ownedBadges": [
                {"badgeId": 2, "grantedAt": 1, "expiresAt": 0},
                {"badge": 3, "grantedAt": 2, "expiresAt": 3}
            ]
        }))
        .unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].badge_id, 3);

        assert!(OwnedBadge::from_json_value(Value::Null).is_err());
        assert!(OwnedBadge::from_json_value(json!({"grantedAt": "yesterday"})).is_err());
        assert!(OwnedBadge::from_json_value(json!({"badge": "not-an-id"})).is_err());
    }

    #[test]
    fn equip_badge_request_validates_and_round_trips() {
        let catalogue = BadgeCatalogue::from_json_str(
            r#"[{"id":1,"name":"Trophy"},{"id":2,"name":"Plus"}]"#,
        )
        .unwrap();
        assert!(EquipBadgeRequest::clear().is_clear());
        assert!(EquipBadgeRequest::clear().validate(&catalogue).is_ok());
        assert!(EquipBadgeRequest::new(2).validate(&catalogue).is_ok());
        assert!(EquipBadgeRequest::new(99).validate(&catalogue).is_err());
        assert!(EquipBadgeRequest::new(-2).validate(&catalogue).is_err());

        let text = EquipBadgeRequest::new(2).to_json_string().unwrap();
        assert_eq!(text, r#"{"badgeId":2}"#);
        assert_eq!(
            EquipBadgeRequest::from_json_str(&text).unwrap(),
            EquipBadgeRequest::new(2)
        );
        assert!(EquipBadgeRequest::from_json_str(r#"{"badgeId":-2}"#).is_err());
        assert!(EquipBadgeRequest::from_json_str("{}").is_err());
    }

    #[test]
    fn display_formats_rank_prefix_colours_and_tab_width() {
        let appearance = json!({
            "rank": {"id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF"},
            "logoColorHex": "#112233",
            "lunarPlusColorHex": "#FFAA00",
            "equippedBadge": {"id": 1}
        });
        let display = DisplayModel::from_appearance_json(&appearance);
        assert_eq!(display.rank_prefix(), "[Developer] ");
        assert_eq!(display.name_color(), Rgb::new(0x11, 0x22, 0x33));
        assert_eq!(display.plus_color(), Some(Rgb::new(0xFF, 0xAA, 0x00)));
        assert_eq!(display.badge(), Some(1));
        assert!(display.show_logo);

        let settings = DisplaySettings::default();
        assert_eq!(
            display.tab_elements(&settings),
            DisplayElements {
                logo: true,
                plus: true,
                badge: true
            }
        );
        assert_eq!(display.tab_width(100, &settings), 127);
        assert_eq!(DisplayElements::default().tab_width(100), 100);

        let badge_off = DisplaySettings {
            tab_badge: false,
            ..settings
        };
        assert_eq!(display.tab_width(100, &badge_off), 118);
        let logo_off = DisplaySettings {
            tab_logo: false,
            ..settings
        };
        assert_eq!(display.tab_width(100, &logo_off), 109);
    }

    #[test]
    fn display_parses_push_logo_flags() {
        let push = json!({
            "rank_name": "Plus",
            "logo_color": 0xFF00FF00u32,
            "plus_color": 0xFFFF0000u32,
            "badge_id": 2,
            "logo_always_show": true
        });
        let display = DisplayModel::from_cosmetic_push_json(&push);
        assert_eq!(display.rank_prefix(), "[Plus] ");
        assert_eq!(display.name_color(), Rgb::new(0, 0xFF, 0));
        assert_eq!(display.plus_color(), Some(Rgb::new(0xFF, 0, 0)));
        assert_eq!(display.badge(), Some(2));
        assert!(display.logo_always_show);

        let bare = DisplayModel::from_cosmetic_push_json(&json!({}));
        assert!(!bare.show_logo);
        assert_eq!(bare.name_color(), Rgb::WHITE);
        assert_eq!(bare.tab_width(50, &DisplaySettings::default()), 50);
    }

    #[test]
    fn tab_width_saturates() {
        let elements = DisplayElements {
            logo: true,
            plus: true,
            badge: true,
        };
        assert_eq!(elements.width_px(), 27);
        assert_eq!(elements.tab_width(u32::MAX), u32::MAX);
    }

    #[test]
    fn rank_table_covers_all_seven_verified_ids() {
        let expected = [
            (RANK_OWNER, "Owner", OWNER_COLOR_HEX),
            (RANK_ADMIN, "Admin", ADMIN_COLOR_HEX),
            (RANK_DEVELOPER, "Developer", DEVELOPER_COLOR_HEX),
            (RANK_AGENT, "Agent", AGENT_COLOR_HEX),
            (RANK_SUPPORT, "Support", SUPPORT_COLOR_HEX),
            (RANK_TESTER, "Tester", TESTER_COLOR_HEX),
            (RANK_NONE, "None", NONE_COLOR_HEX),
        ];
        assert_eq!(KNOWN_RANKS.len(), expected.len());
        for (id, name, hex) in expected {
            let known = known_rank(id).unwrap_or_else(|| panic!("missing rank {id}"));
            assert_eq!(known.id, id);
            assert_eq!(known.name, name);
            assert_eq!(known.color_hex, Some(hex));

            let rank = RankDisplay::from_id(id);
            if id == RANK_NONE {
                // NONE is unranked: no prefix and no rank colour.
                assert!(rank.is_unranked());
                assert_eq!(rank.color_rgb(), None);
            } else {
                assert!(!rank.is_unranked());
                assert_eq!(rank.name, name);
                assert_eq!(rank.prefix(), format!("[{name}] "));
                assert_eq!(rank.color_rgb(), Rgb::from_hex(hex));
            }
        }
        assert_eq!(known_rank("owner").map(|rank| rank.id), Some(RANK_OWNER));
    }

    #[test]
    fn unknown_rank_keeps_wire_data() {
        assert_eq!(known_rank("MOD"), None);
        assert_eq!(known_rank(""), None);
        let unknown = RankDisplay::from_id("MOD");
        assert_eq!(unknown.id, "MOD");
        assert_eq!(unknown.name, "MOD");
        assert_eq!(unknown.color_hex, None);
        assert_eq!(unknown.color_rgb(), None);
        assert!(!unknown.is_unranked());
        assert_eq!(unknown.prefix(), "[MOD] ");

        // An explicit wire colour survives even for an unknown id.
        let with_color = RankDisplay::from_json_value(&json!({
            "id": "MOD",
            "name": "Moderator",
            "colorHex": "#123456"
        }));
        assert_eq!(with_color.id, "MOD");
        assert_eq!(with_color.color_rgb(), Rgb::from_hex("#123456"));
    }

    #[test]
    fn plus_color_ladder_has_every_entry_and_boundaries() {
        assert_eq!(PLUS_COLOR_LADDER.len(), 19);
        assert_eq!(PLUS_COLOR_STEP_MONTHS, 3);
        for (index, entry) in PLUS_COLOR_LADDER.iter().enumerate() {
            assert_eq!(
                entry.months as usize,
                index * PLUS_COLOR_STEP_MONTHS as usize
            );
            assert_eq!(plus_color_index_for_months(entry.months), index);
            assert_eq!(plus_color_for_months(entry.months), *entry);
            assert!(entry.rgb().is_some(), "{} is not a colour", entry.color_hex);
            if index + 1 < PLUS_COLOR_LADDER.len() {
                // Months between rungs round down to the rung below.
                assert_eq!(plus_color_for_months(entry.months + 1), *entry);
                assert_eq!(plus_color_for_months(entry.months + 2), *entry);
                assert_eq!(
                    plus_color_for_months(entry.months + PLUS_COLOR_STEP_MONTHS),
                    PLUS_COLOR_LADDER[index + 1]
                );
            }
        }
        assert_eq!(plus_color_for_months(0).label, "Included");
        assert_eq!(plus_color_for_months(0).color_hex, INCLUDED_PLUS_COLOR_HEX);
        assert_eq!(plus_color_for_months(12).label, "1 Year");
        assert_eq!(plus_color_for_months(54).label, "4 Years 6 Months");
        assert_eq!(plus_color_for_months(55), PLUS_COLOR_LADDER[18]);
        assert_eq!(plus_color_for_months(u32::MAX), PLUS_COLOR_LADDER[18]);
        assert_eq!(available_plus_colors().len(), 19);
    }

    #[test]
    fn plus_state_parses_wire_and_gates_nothing() {
        let default = LunarPlusState::default();
        assert!(default.has_all());
        assert!(default.wire_has_all_flag());
        assert_eq!(default.available_colors().len(), 19);
        assert!(default.is_plus_free(12345));
        assert!(default.can_select_color(Rgb::WHITE));
        assert_eq!(default.plus_rgb, None);

        let push = json!({
            "plus_color": 0xFFFF0000u32,
            "available_plus_colors": [0xFF00FF00u32, "#112233", "not a colour"],
            "plus_free_ids": [7, 9, "11", "nope"],
            "has_all_flag": false
        });
        let parsed = LunarPlusState::from_json_value(&push);
        assert_eq!(parsed.plus_rgb, Some(Rgb::new(0xFF, 0, 0)));
        assert_eq!(parsed.available_colors().len(), 21);
        assert!(parsed.available_colors().contains(&Rgb::new(0, 0xFF, 0)));
        assert!(parsed
            .available_colors()
            .contains(&Rgb::new(0x11, 0x22, 0x33)));
        assert_eq!(parsed.plus_free_ids.len(), 3);
        assert!(parsed.wire_is_plus_free(7));
        assert!(parsed.wire_is_plus_free(11));
        assert!(!parsed.wire_is_plus_free(8));
        // The wire says "no"; the policy answers "available" anyway.
        assert!(!parsed.wire_has_all_flag());
        assert!(parsed.has_all());
        assert!(parsed.is_plus_free(8));
        assert!(parsed.can_select_color(Rgb::new(1, 2, 3)));

        // A short wire list never shrinks the ladder.
        let short = LunarPlusState::from_json_value(&json!({"available_plus_colors": []}));
        assert_eq!(short.available_colors().len(), 19);

        // Serde round trip keeps the compatibility record.
        let text = serde_json::to_string(&parsed).unwrap();
        let back: LunarPlusState = serde_json::from_str(&text).unwrap();
        assert_eq!(back, parsed);
    }

    #[test]
    fn plus_gate_helper_is_always_true() {
        assert!(is_free_lunar_plus(false));
        assert!(is_free_lunar_plus(true));
        assert!(GATE_NOTHING_POLICY.contains("gate nothing"));
    }

    #[test]
    fn identity_axes_parse_appearance_and_push_shapes() {
        let appearance = json!({
            "rank": {"id": "OWNER", "name": "Owner", "colorHex": "#AA0000"},
            "logoColorHex": "#112233",
            "lunarPlusColorHex": "#FFAA00",
            "equippedBadge": {"id": 56, "name": "Twitchcon", "imageUrl": "https://badge"}
        });
        let axes = IdentityAxes::from_appearance_json(&appearance);
        assert_eq!(axes.rank.id, RANK_OWNER);
        assert_eq!(axes.rank.color_rgb(), Rgb::from_hex(OWNER_COLOR_HEX));
        assert_eq!(axes.logo_rgb, Some(Rgb::new(0x11, 0x22, 0x33)));
        assert_eq!(axes.plus_rgb, Some(Rgb::new(0xFF, 0xAA, 0x00)));
        assert_eq!(axes.badge_id(), Some(56));
        assert_eq!(axes.badge.as_ref().unwrap().name, "Twitchcon");
        assert_eq!(
            axes.badge.as_ref().unwrap().image_url,
            "https://badge"
        );
        assert_eq!(axes.effective_logo_rgb(), Some(Rgb::new(0x11, 0x22, 0x33)));
        assert_eq!(axes.name_rgb(), Rgb::new(0x11, 0x22, 0x33));
        assert!(axes.show_logo());

        // Rank colour is only the logo default.
        let rank_only = IdentityAxes::from_appearance_json(&json!({
            "rank": {"id": "SUPPORT", "name": "Support", "colorHex": "#00AAAA"}
        }));
        assert_eq!(rank_only.logo_rgb, None);
        assert_eq!(
            rank_only.effective_logo_rgb(),
            Rgb::from_hex(SUPPORT_COLOR_HEX)
        );

        let push = json!({
            "rank_name": "Tester",
            "logo_color": 0xFF00FF00u32,
            "plus_color": 0xFFFF0000u32,
            "badge_id": 2
        });
        let axes = IdentityAxes::from_cosmetic_push_json(&push);
        assert_eq!(axes.rank.id, RANK_TESTER);
        assert_eq!(axes.logo_rgb, Some(Rgb::new(0, 0xFF, 0)));
        assert_eq!(axes.plus_rgb, Some(Rgb::new(0xFF, 0, 0)));
        assert_eq!(axes.badge_id(), Some(2));

        // Unranked still carries the other axes.
        let unranked = IdentityAxes::from_cosmetic_push_json(&json!({
            "rank_name": "NONE",
            "plus_color": "#FFFFFF",
            "badge_id": 1
        }));
        assert!(unranked.rank.is_unranked());
        assert_eq!(unranked.plus_rgb, Some(Rgb::WHITE));
        assert_eq!(unranked.badge_id(), Some(1));

        let round_trip: IdentityAxes =
            serde_json::from_str(&serde_json::to_string(&axes).unwrap()).unwrap();
        assert_eq!(round_trip, axes);
    }
}
