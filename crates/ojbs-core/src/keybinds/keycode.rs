//! Minecraft 1.8.9 key names.
//!
//! 1.8.9 names every key with an uppercase token (`A`, `F1`, `LSHIFT`, `MOUSE1`) and
//! Lunar's `KeyCode` enum keeps that vocabulary behind a `KEY_` prefix. This module is
//! the canonical table: a name survives [`canonical_key_name`] only when 1.8.9 has a
//! key for it, so a corrupt config disables a bind instead of inventing one.
//!
//! [`KEY_SUFFIXES`] is Lunar's `KeyCode` enum without the prefix, in declaration order.
//! Mouse buttons are part of it (`MOUSE1`..=`MOUSE16`) and map 0-based button numbers
//! through [`from_mouse_button`] / [`mouse_button`].

/// The unbound key.
pub const KEY_NONE: &str = "KEY_NONE";

/// Number of mouse buttons the game reports (`KEY_MOUSE1`..=`KEY_MOUSE16`).
pub const MOUSE_BUTTONS: u8 = 16;

/// Keyboard and mouse suffixes (without the `KEY_` prefix), in the order of Lunar's
/// `KeyCode` enum.
pub const KEY_SUFFIXES: &[&str] = &[
    "NONE",
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
    "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
    "RSHIFT", "LSHIFT", "FUNCTION", "LCONTROL", "RCONTROL", "LCOMMAND", "RCOMMAND",
    "LWINDOWS", "RWINDOWS", "CLEAR", "LMENU", "RMENU", "RETURN", "ESCAPE", "GRAVE",
    "TAB", "UP", "BACK", "LEFT", "RIGHT", "HOME", "PGUP", "PGDOWN", "PG", "END",
    "DELETE",
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "DOWN", "SPACE",
    "MOUSE1", "MOUSE2", "MOUSE3", "MOUSE4", "MOUSE5", "MOUSE6", "MOUSE7", "MOUSE8",
    "MOUSE9", "MOUSE10", "MOUSE11", "MOUSE12", "MOUSE13", "MOUSE14", "MOUSE15",
    "MOUSE16",
    "MINUS", "EQUALS", "LBRACKET", "RBRACKET", "SEMICOLON", "APOSTROPHE",
    "BACKSLASH", "COMMA", "PERIOD", "SLASH", "MULTIPLY", "CAPITAL", "NUMLOCK",
    "SCROLL", "PRINTSC",
    "NUMPAD7", "NUMPAD8", "NUMPAD9", "SUBTRACT", "NUMPAD4", "NUMPAD5", "NUMPAD6",
    "ADD", "NUMPAD1", "NUMPAD2", "NUMPAD3", "NUMPAD0", "DECIMAL",
    "F13", "F14", "F15", "F16", "F17", "F18", "F19",
    "NUMPADEQUALS", "NUMPADENTER", "DIVIDE", "PAUSE", "INSERT",
];

/// Canonicalises a key name into the game's `KEY_*` spelling.
///
/// Accepts, case-insensitively:
///
/// - already canonical names: `"KEY_Y"`, `"KEY_LSHIFT"`, `"KEY_MOUSE3"`;
/// - bare 1.8.9 tokens: `"y"`, `"f7"`, `"7"`, `"space"`, `"lmenu"`;
/// - mouse aliases: `"MOUSE_LEFT"`, `"MOUSE_RIGHT"`, `"MOUSE_MIDDLE"`, `"MOUSE5"`;
/// - vanilla language keys: `"key.keyboard.a"`, `"key.keyboard.left.shift"`,
///   `"key.mouse.left"`;
/// - punctuation: `";"`, `"="`, `"["`, `"`"`.
///
/// Returns `None` for anything the game has no key for (`"KEY_"`, `"NOTAKEY"`,
/// `"MOUSE17"`, an empty string).
pub fn canonical_key_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let upper = trimmed.to_ascii_uppercase();

    // Vanilla language keys: key.keyboard.a / key.mouse.left / key.keyboard.left.shift
    if let Some(rest) = upper.strip_prefix("KEY.KEYBOARD.") {
        return canonical_suffix(&rest.replace('.', "_"));
    }
    if let Some(rest) = upper.strip_prefix("KEY.MOUSE.") {
        return canonical_suffix(&format!("MOUSE_{rest}"));
    }
    if let Some(rest) = upper.strip_prefix("KEY.") {
        return canonical_suffix(&rest.replace('.', "_"));
    }

    canonical_suffix(&upper)
}

/// True when `name` canonicalises to a real key.
pub fn is_known_key(name: &str) -> bool {
    canonical_key_name(name).is_some()
}

fn canonical_suffix(raw: &str) -> Option<String> {
    let text = raw.trim();
    let text = text.strip_prefix("KEY_").unwrap_or(text);

    // Mouse forms: MOUSE1, MOUSE_LEFT, MOUSE_RIGHT, MOUSE_MIDDLE.
    if let Some(rest) = text.strip_prefix("MOUSE") {
        let rest = rest.trim_start_matches('_');
        let button = match rest {
            "LEFT" => Some(1),
            "RIGHT" => Some(2),
            "MIDDLE" => Some(3),
            digits => digits
                .parse::<u8>()
                .ok()
                .filter(|button| (1..=MOUSE_BUTTONS).contains(button)),
        };
        return button.map(|button| format!("KEY_MOUSE{button}"));
    }

    let text = alias(text);
    KEY_SUFFIXES
        .contains(&text)
        .then(|| format!("KEY_{text}"))
}

/// Maps the spellings people and configs actually use onto the enum's names.
fn alias(suffix: &str) -> &str {
    match suffix {
        "ESC" => "ESCAPE",
        "ENTER" => "RETURN",
        "BACKSPACE" => "BACK",
        "SHIFT" => "LSHIFT",
        "CTRL" | "CONTROL" => "LCONTROL",
        "RCTRL" => "RCONTROL",
        "ALT" | "MENU" | "LALT" => "LMENU",
        "RALT" | "RALTMENU" => "RMENU",
        "LCTRL" => "LCONTROL",
        "WIN" | "WINDOWS" => "LWINDOWS",
        "RWIN" => "RWINDOWS",
        "CMD" | "COMMAND" => "LCOMMAND",
        "RCMD" => "RCOMMAND",
        "FN" => "FUNCTION",
        "CAPS" | "CAPSLOCK" => "CAPITAL",
        "PAGEUP" | "PRIOR" => "PGUP",
        "PAGEDOWN" | "NEXT" => "PGDOWN",
        "DEL" => "DELETE",
        "INS" => "INSERT",
        "PRINTSCREEN" | "SYSRQ" => "PRINTSC",
        "SCROLLLOCK" => "SCROLL",
        "BACKTICK" | "TILDE" => "GRAVE",
        "BRACKETLEFT" => "LBRACKET",
        "BRACKETRIGHT" => "RBRACKET",
        "QUOTE" => "APOSTROPHE",
        "LEFT_SHIFT" => "LSHIFT",
        "RIGHT_SHIFT" => "RSHIFT",
        "LEFT_CONTROL" => "LCONTROL",
        "RIGHT_CONTROL" => "RCONTROL",
        "LEFT_ALT" => "LMENU",
        "RIGHT_ALT" => "RMENU",
        "LEFT_WIN" => "LWINDOWS",
        "RIGHT_WIN" => "RWINDOWS",
        ";" => "SEMICOLON",
        "=" | "+" => "EQUALS",
        "," => "COMMA",
        "-" | "_" => "MINUS",
        "." => "PERIOD",
        "/" => "SLASH",
        "`" => "GRAVE",
        "[" => "LBRACKET",
        "]" => "RBRACKET",
        "\\" => "BACKSLASH",
        "'" => "APOSTROPHE",
        " " => "SPACE",
        other => other,
    }
}

/// True for the `KEY_MOUSE*` family.
pub fn is_mouse(name: &str) -> bool {
    mouse_button(name).is_some()
}

/// The 0-based mouse button for a `KEY_MOUSE*` name, matching
/// `KeyCode.fromMouseButton` in reverse.
pub fn mouse_button(name: &str) -> Option<u8> {
    let digits = name.strip_prefix("KEY_MOUSE")?;
    let button = digits.parse::<u8>().ok()?;
    if (1..=MOUSE_BUTTONS).contains(&button) {
        Some(button - 1)
    } else {
        None
    }
}

/// The `KEY_MOUSE*` name for a 0-based mouse button, `KeyCode.fromMouseButton`.
pub fn from_mouse_button(button: u8) -> Option<String> {
    if button < MOUSE_BUTTONS {
        Some(format!("KEY_MOUSE{}", button + 1))
    } else {
        None
    }
}

/// True for keys that act as a modifier (shift, control, alt, command).
pub fn is_modifier(name: &str) -> bool {
    matches!(
        name,
        "KEY_LSHIFT"
            | "KEY_RSHIFT"
            | "KEY_LCONTROL"
            | "KEY_RCONTROL"
            | "KEY_LMENU"
            | "KEY_RMENU"
            | "KEY_LCOMMAND"
            | "KEY_RCOMMAND"
    )
}

/// The chip label Lunar shows for a key: the suffix, with `MENU` renamed to `ALT`
/// (`KeyCode.getName`).
pub fn display_name(name: &str) -> String {
    let suffix = name.strip_prefix("KEY_").unwrap_or(name);
    suffix.replace("MENU", "ALT")
}

/// Windows virtual-key code for a key name, reusing [`crate::keys::vk_from_name`].
/// `KEY_NONE`, mouse buttons and keys with no Windows equivalent return `None`.
pub fn vk(name: &str) -> Option<u16> {
    let suffix = name.strip_prefix("KEY_")?;
    if suffix.starts_with("MOUSE") {
        return None;
    }
    let mapped = match suffix {
        "NONE" => return None,
        "LMENU" => "LALT",
        "RMENU" => "RALT",
        "LCONTROL" => "LCTRL",
        "RCONTROL" => "RCTRL",
        "RETURN" => "ENTER",
        "ESCAPE" => "ESC",
        "PGUP" => "PAGEUP",
        "PGDOWN" => "PAGEDOWN",
        "GRAVE" => "BACKTICK",
        "CAPITAL" => "CAPSLOCK",
        "NUMPADEQUALS" => "EQUALS",
        "NUMPADENTER" => "ENTER",
        "BACK" => "BACKSPACE",
        "LWINDOWS" | "RWINDOWS" | "LCOMMAND" | "RCOMMAND" | "FUNCTION" | "CLEAR"
        | "PRINTSC" | "PG" | "PAUSE" => return None,
        other => other,
    };
    crate::keys::vk_from_name(mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_names_accept_lunar_and_bare_spellings() {
        assert_eq!(canonical_key_name("KEY_Y").as_deref(), Some("KEY_Y"));
        assert_eq!(canonical_key_name("y").as_deref(), Some("KEY_Y"));
        assert_eq!(canonical_key_name(" f7 ").as_deref(), Some("KEY_F7"));
        assert_eq!(canonical_key_name("7").as_deref(), Some("KEY_7"));
        assert_eq!(canonical_key_name("space").as_deref(), Some("KEY_SPACE"));
        assert_eq!(canonical_key_name("KEY_NONE").as_deref(), Some(KEY_NONE));
        assert_eq!(canonical_key_name("none").as_deref(), Some(KEY_NONE));
    }

    #[test]
    fn canonical_names_accept_vanilla_language_keys() {
        assert_eq!(canonical_key_name("key.keyboard.a").as_deref(), Some("KEY_A"));
        assert_eq!(
            canonical_key_name("key.keyboard.left.shift").as_deref(),
            Some("KEY_LSHIFT")
        );
        assert_eq!(
            canonical_key_name("key.mouse.left").as_deref(),
            Some("KEY_MOUSE1")
        );
        assert_eq!(canonical_key_name("key.escape").as_deref(), Some("KEY_ESCAPE"));
    }

    #[test]
    fn mouse_names_map_both_ways() {
        assert_eq!(canonical_key_name("MOUSE_LEFT").as_deref(), Some("KEY_MOUSE1"));
        assert_eq!(canonical_key_name("MOUSE_RIGHT").as_deref(), Some("KEY_MOUSE2"));
        assert_eq!(canonical_key_name("MOUSE_MIDDLE").as_deref(), Some("KEY_MOUSE3"));
        assert_eq!(canonical_key_name("mouse5").as_deref(), Some("KEY_MOUSE5"));
        assert_eq!(from_mouse_button(0).as_deref(), Some("KEY_MOUSE1"));
        assert_eq!(from_mouse_button(15).as_deref(), Some("KEY_MOUSE16"));
        assert_eq!(from_mouse_button(16), None);
        for button in 0..MOUSE_BUTTONS {
            let name = from_mouse_button(button).unwrap();
            assert_eq!(mouse_button(&name), Some(button));
            assert!(is_mouse(&name));
        }
        assert_eq!(mouse_button("KEY_Y"), None);
        assert!(!is_mouse("KEY_Y"));
        assert_eq!(canonical_key_name("MOUSE17"), None);
    }

    #[test]
    fn punctuation_and_aliases_resolve() {
        assert_eq!(canonical_key_name(";").as_deref(), Some("KEY_SEMICOLON"));
        assert_eq!(canonical_key_name("`").as_deref(), Some("KEY_GRAVE"));
        assert_eq!(canonical_key_name("lalt").as_deref(), Some("KEY_LMENU"));
        assert_eq!(canonical_key_name("pageup").as_deref(), Some("KEY_PGUP"));
        assert_eq!(canonical_key_name("enter").as_deref(), Some("KEY_RETURN"));
        assert_eq!(canonical_key_name("capslock").as_deref(), Some("KEY_CAPITAL"));
    }

    #[test]
    fn unknown_keys_are_rejected() {
        for bad in ["", "   ", "KEY_", "NOTAKEY", "hello world", "KEY_MOUSE0", "key;drop"] {
            assert_eq!(canonical_key_name(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn modifiers_are_the_six_held_keys() {
        for name in ["KEY_LSHIFT", "KEY_RSHIFT", "KEY_LCONTROL", "KEY_RCONTROL", "KEY_LMENU", "KEY_RMENU"] {
            assert!(is_modifier(name), "{name}");
        }
        assert!(!is_modifier("KEY_Y"));
        assert!(!is_modifier("KEY_MOUSE1"));
    }

    #[test]
    fn display_names_rename_menu_to_alt() {
        assert_eq!(display_name("KEY_LMENU"), "LALT");
        assert_eq!(display_name("KEY_RMENU"), "RALT");
        assert_eq!(display_name("KEY_Y"), "Y");
        assert_eq!(display_name("KEY_MOUSE3"), "MOUSE3");
        assert_eq!(display_name("KEY_NONE"), "NONE");
    }

    #[test]
    fn virtual_keys_bridge_to_the_hud_key_table() {
        assert_eq!(vk("KEY_A"), Some(0x41));
        assert_eq!(vk("KEY_7"), Some(0x37));
        assert_eq!(vk("KEY_LMENU"), Some(0xA4));
        assert_eq!(vk("KEY_RETURN"), Some(0x0D));
        assert_eq!(vk("KEY_F19"), Some(0x82));
        assert_eq!(vk("KEY_NONE"), None);
        assert_eq!(vk("KEY_MOUSE1"), None);
        assert_eq!(vk("KEY_PRINTSC"), None);
    }
}
