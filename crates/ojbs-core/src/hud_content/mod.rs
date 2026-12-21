//! HUD element content model: what each Lunar HUD element prints, typed.
//!
//! The layout side of the HUD lives in [`crate::hud_model`] and
//! [`crate::hud_layout`]; this module owns the other half - the text, rows,
//! bars and icons an element produces. Formats are recovered from the Lunar
//! 1.8.9 corpus element bodies (`research/56`, `research/82` and the classes
//! named in [`spec`]) with the language strings from `lunar-lang.jar`.
//!
//! - [`content`] - [`TextLine`], [`Bar`], [`Icon`], [`Rows`], [`HudContent`].
//! - [`data`] - [`HudData`] and the per-element input records.
//! - [`format`] - [`format`] renders one element, or returns `None` when its
//!   data is absent or its body was not recovered.
//! - [`spec`] - per-element source, option fields and literal pieces.
//!
//! Nothing here draws, measures a font or reads a clock: a caller fills
//! [`HudData`] and hands the content to its canvas.

pub mod content;
pub mod data;
pub mod format;
pub mod spec;

#[cfg(test)]
mod tests;

pub use content::{Bar, ColourRole, HudContent, Icon, IconKind, Rows, TextLine};
pub use data::{
    ArmourItem, ArmourSlot, ArmourTextMode, ChatMessage, ClockData, ComboData, CoordsData, CpsData,
    DayData, FpsData, HudData, KeyLabel, KeyState, KeystrokesData, MemoryData, MemoryMode, PingData,
    PlaytimeData, PlaytimeFormat, PotionCountData, PotionEffect, ReachData, ScoreRow,
    ScoreboardData, ServerAddressData, TeamMember, VelocityData, VelocityRounding,
};
pub use format::{
    cardinal_direction, decimal_format, format, ping_bars, ping_tier, roman_level, BIOME_LABEL,
    BLOCKS_SUFFIX, CPS_TEXT, FPS_REVERSE_LABEL, FPS_SUFFIX, MAX_ARMOUR_ITEMS, MAX_KEYSTROKES,
    MAX_POTION_ROWS, MAX_SCOREBOARD_ROWS, MAX_TEAM_MARKERS, MEMORY_LABEL, MS_SUFFIX, PING_PREFIX,
    REACH_REVERSE_LABEL,
};
pub use spec::{spec, ContentStatus, ElementId, ElementSpec, SPECS};
