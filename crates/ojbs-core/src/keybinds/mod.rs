//! Lunar's keybind system, modelled from `research/87-lunar-settings-keybinds-re.md`.
//!
//! Five pieces, kept apart on purpose:
//!
//! - [`keycode`] is the Minecraft 1.8.9 key-name table. A name is canonical only when
//!   the game has that key, so corrupt input fails closed instead of inventing a bind.
//! - [`combo`] is the value model: [`KeyCombo`] (reused from
//!   [`crate::options::keybind`]) parsed from and written to both Lunar shapes - the
//!   bare `"KEY_Y"` string and the `{value, shift, control, alt}` object - plus the V0
//!   flat form (`"toggleChat"` with `toggleChatShift/Control/Alt` siblings).
//! - [`registration`] is the option table. Every module and HUD element gets a
//!   `<modId>ToggleKeybind` automatically, with a category, a default and per-option
//!   opt-outs.
//! - [`conflict`] is the clash engine. It keys clashes on `(key, shift, alt, control)`,
//!   records LUNAR and MINECRAFT origins, skips hidden/disabled/opted-out options and
//!   defers badge flushes behind a depth counter.
//! - [`persistence`] is the JSON document: non-default values only, deep merge,
//!   unknown fields preserved, atomic save.
//! - [`capture`] is the capture state machine as pure helpers: Esc clears, mouse
//!   buttons map through `KEY_MOUSE(n+1)`, held modifiers are recorded, and the hold
//!   threshold is 200 ms.
//!
//! Nothing here touches a window, a file handle it does not own, or the game. The HUD
//! feeds input events and config paths in; this module returns values and state.

mod capture;
mod combo;
mod conflict;
mod keycode;
mod persistence;
mod registration;

pub use capture::{
    apply_capture, capture_escape, capture_key, capture_mouse_button, is_long_hold, CaptureAction,
    CaptureEvent, HOLD_THRESHOLD_MS,
};
pub use combo::{
    combo_from_json, combo_from_legacy_flat, combo_to_json, combo_to_legacy_flat, display_combo,
    key_display_name, key_is_none, parse_combo, KeyCombo, KeyModifiers, KeybindKind,
};
pub use conflict::{
    clashes_to_json, compute_clashes, option_participates, ClashBadges, ClashEntry, ClashKey,
    ClashReport, ConflictEngine, KeybindOrigin, VanillaKeyBinding,
};
pub use keycode::{
    canonical_key_name, display_name, from_mouse_button, is_known_key, is_modifier, is_mouse,
    mouse_button, vk, KEY_NONE, KEY_SUFFIXES, MOUSE_BUTTONS,
};
pub use persistence::KeybindsDocument;
pub use registration::{
    mod_id_to_option_id, KeybindOption, KeybindRegistry, RegistrationPolicy, DEFAULT_CATEGORY,
    TOGGLE_KEYBIND_SUFFIX,
};
