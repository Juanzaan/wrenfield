//! Capture rules as pure helpers.
//!
//! The widget arms on a chip click and then translates one event:
//!
//! - `Esc` clears the bind to `KEY_NONE` and disarms.
//! - A left click while armed clears too.
//! - Mouse buttons map through `KEY_MOUSE(n+1)` (`2` -> `KEY_MOUSE3`).
//! - Any other key becomes a [`KeyCombo`] with the modifiers held at that moment.
//!
//! Holding is separate: a press held longer than [`HOLD_THRESHOLD_MS`] fires the long
//! hold listener, otherwise the short one. Time comes in as milliseconds so the
//! rules stay testable without a clock.

use super::combo::{KeyCombo, KeyModifiers};
use super::keycode::{canonical_key_name, from_mouse_button, KEY_NONE};

/// Hold threshold in milliseconds (`AbstractKeybindOption.holdThreshold = 200`).
pub const HOLD_THRESHOLD_MS: u64 = 200;

/// What the capture widget does with one event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureAction {
    /// Write `KEY_NONE`.
    Clear,
    /// Commit this value.
    Set(KeyCombo),
    /// Not a capture input; leave the bind alone.
    Ignore,
}

/// One input the capture widget can see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEvent {
    /// The Escape key.
    Escape,
    /// Left mouse button.
    LeftClick,
    /// Any mouse button, 0-based (`0` = left).
    MouseButton(u8),
    /// A keyboard key, in any spelling [`canonical_key_name`] accepts.
    Key(String),
}

/// Translates one event while the widget is armed.
///
/// `held` is the modifier state at the moment of the event. Escape and left click
/// clear regardless of modifiers; an unknown key is ignored rather than clearing.
pub fn apply_capture(event: CaptureEvent, held: KeyModifiers) -> CaptureAction {
    match event {
        CaptureEvent::Escape => CaptureAction::Clear,
        CaptureEvent::LeftClick => CaptureAction::Clear,
        CaptureEvent::MouseButton(0) => CaptureAction::Clear,
        CaptureEvent::MouseButton(button) => match capture_mouse_button(button) {
            Some(combo) => CaptureAction::Set(combo),
            None => CaptureAction::Ignore,
        },
        CaptureEvent::Key(key) => match capture_key(&key, held) {
            Some(combo) => CaptureAction::Set(combo),
            None => CaptureAction::Ignore,
        },
    }
}

/// Esc's capture result: the unbound combo.
pub fn capture_escape() -> KeyCombo {
    KeyCombo::none()
}

/// `KEY_MOUSE(n+1)` for a 0-based mouse button, or `None` past the sixteen the game
/// reports. Button 0 (left) is the clear gesture, so it has no combo.
pub fn capture_mouse_button(button: u8) -> Option<KeyCombo> {
    if button == 0 {
        return None;
    }
    from_mouse_button(button).map(|key| KeyCombo {
        key,
        modifiers: KeyModifiers::NONE,
    })
}

/// A keyboard key captured with the modifiers held at that moment.
pub fn capture_key(key: &str, held: KeyModifiers) -> Option<KeyCombo> {
    let key = canonical_key_name(key)?;
    if key == KEY_NONE {
        return Some(KeyCombo::none());
    }
    Some(KeyCombo {
        key,
        modifiers: held,
    })
}

/// A multi-key chord captured from several keys held at once (`K`+`L`), with the
/// modifiers held at commit. Keys canonicalise through the 1.8.9 table, duplicates
/// collapse, and `KEY_NONE` contributes nothing.
pub fn capture_chord<I, S>(keys: I, held: KeyModifiers) -> Option<KeyCombo>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut combo = KeyCombo::none();
    for key in keys {
        let key = canonical_key_name(key.as_ref())?;
        combo.push_key(&key);
    }
    if combo.is_unbound() {
        return Some(KeyCombo::none());
    }
    combo.modifiers = held;
    Some(combo)
}

/// Lunar's hold split: a press held longer than the threshold is a long hold.
/// `<= threshold` is short, matching `now - lastPress <= holdThreshold`.
pub fn is_long_hold(pressed_at_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(pressed_at_ms) > HOLD_THRESHOLD_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modifiers(shift: bool, control: bool, alt: bool) -> KeyModifiers {
        KeyModifiers {
            shift,
            control,
            alt,
        }
    }

    #[test]
    fn escape_and_left_click_clear() {
        assert_eq!(apply_capture(CaptureEvent::Escape, modifiers(true, true, true)), CaptureAction::Clear);
        assert_eq!(apply_capture(CaptureEvent::LeftClick, KeyModifiers::NONE), CaptureAction::Clear);
        assert_eq!(apply_capture(CaptureEvent::MouseButton(0), KeyModifiers::NONE), CaptureAction::Clear);
        assert_eq!(capture_escape(), KeyCombo::none());
    }

    #[test]
    fn mouse_buttons_map_through_the_enum() {
        for button in 2..=5u8 {
            let action = apply_capture(CaptureEvent::MouseButton(button), KeyModifiers::NONE);
            assert_eq!(
                action,
                CaptureAction::Set(KeyCombo {
                    key: format!("KEY_MOUSE{}", button + 1),
                    modifiers: KeyModifiers::NONE,
                }),
                "button {button}"
            );
        }
        assert_eq!(capture_mouse_button(15).unwrap().key, "KEY_MOUSE16");
        assert_eq!(capture_mouse_button(16), None);
    }

    #[test]
    fn modifiers_are_recorded_while_held() {
        let held = modifiers(true, true, false);
        assert_eq!(
            apply_capture(CaptureEvent::Key("y".to_owned()), held),
            CaptureAction::Set(KeyCombo {
                key: "KEY_Y".to_owned(),
                modifiers: held,
            })
        );
        let combo = capture_key("key.keyboard.left.shift", modifiers(true, false, true)).unwrap();
        assert_eq!(combo.key, "KEY_LSHIFT");
        assert!(combo.modifiers.shift);
        assert!(combo.modifiers.alt);
    }

    #[test]
    fn unknown_keys_are_ignored_not_cleared() {
        assert_eq!(
            apply_capture(CaptureEvent::Key("NOTAKEY".to_owned()), KeyModifiers::NONE),
            CaptureAction::Ignore
        );
        assert_eq!(capture_key("KEY_", KeyModifiers::NONE), None);
        assert_eq!(capture_key("KEY_NONE", modifiers(true, false, false)), Some(KeyCombo::none()));
    }

    #[test]
    fn chords_capture_every_held_key() {
        let held = modifiers(false, true, false);
        let chord = capture_chord(["k", "l"], held).unwrap();
        assert_eq!(chord.key, "KEY_K+KEY_L");
        assert_eq!(chord.modifiers, held);
        // Duplicates collapse and the table canonicalises aliases.
        assert_eq!(
            capture_chord(["KEY_K", "k", "MOUSE_LEFT"], KeyModifiers::NONE)
                .unwrap()
                .key,
            "KEY_K+KEY_MOUSE1"
        );
        assert_eq!(capture_chord(["NOTAKEY"], KeyModifiers::NONE), None);
        assert_eq!(
            capture_chord(["KEY_NONE"], modifiers(true, true, true)),
            Some(KeyCombo::none())
        );
    }

    #[test]
    fn hold_threshold_is_200ms_and_inclusive() {
        assert_eq!(HOLD_THRESHOLD_MS, 200);
        assert!(!is_long_hold(1_000, 1_000));
        assert!(!is_long_hold(1_000, 1_199));
        assert!(!is_long_hold(1_000, 1_200));
        assert!(is_long_hold(1_000, 1_201));
        // A clock that went backwards is a zero-length press, never a long hold.
        assert!(!is_long_hold(1_000, 500));
    }
}
