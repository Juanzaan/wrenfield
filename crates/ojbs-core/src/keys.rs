//! Key-name -> Windows virtual-key code. Names are matched case-insensitively.
//! Unknown names return `None` so a typo in config disables the bind instead of misfiring.

pub fn vk_from_name(name: &str) -> Option<u16> {
    let n = name.trim().to_ascii_uppercase();
    if n.is_empty() {
        return None;
    }

    // F1..F24 -> 0x70..0x87
    if let Some(rest) = n.strip_prefix('F') {
        if !rest.is_empty() && rest.len() <= 2 && rest.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(k) = rest.parse::<u16>() {
                if (1..=24).contains(&k) {
                    return Some(0x6F + k);
                }
            }
        }
    }

    if n.len() == 1 {
        let b = n.as_bytes()[0];
        // 'A'..'Z' = 0x41..0x5A, '0'..'9' = 0x30..0x39 on Windows.
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as u16);
        }
    }

    let vk = match n.as_str() {
        "SPACE" | "SPACEBAR" => 0x20,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "BACKSPACE" | "BACK" => 0x08,
        "SHIFT" | "LSHIFT" => 0xA0,
        "RSHIFT" => 0xA1,
        "CTRL" | "CONTROL" | "LCTRL" => 0xA2,
        "RCTRL" | "RCONTROL" => 0xA3,
        "ALT" | "LALT" | "MENU" => 0xA4,
        "RALT" | "RALTMENU" => 0xA5,
        "CAPSLOCK" | "CAPITAL" => 0x14,
        "INSERT" | "INS" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "UP" | "ARROWUP" => 0x26,
        "DOWN" | "ARROWDOWN" => 0x28,
        "LEFT" | "ARROWLEFT" => 0x25,
        "RIGHT" | "ARROWRIGHT" => 0x27,
        "NUMPAD0" => 0x60,
        "NUMPAD1" => 0x61,
        "NUMPAD2" => 0x62,
        "NUMPAD3" => 0x63,
        "NUMPAD4" => 0x64,
        "NUMPAD5" => 0x65,
        "NUMPAD6" => 0x66,
        "NUMPAD7" => 0x67,
        "NUMPAD8" => 0x68,
        "NUMPAD9" => 0x69,
        "MULTIPLY" => 0x6A,
        "ADD" => 0x6B,
        "SUBTRACT" => 0x6D,
        "DECIMAL" => 0x6E,
        "DIVIDE" => 0x6F,
        "SEMICOLON" | ";" => 0xBA,
        "EQUALS" | "=" | "PLUS" => 0xBB,
        "COMMA" | "," => 0xBC,
        "MINUS" | "-" | "UNDERSCORE" => 0xBD,
        "PERIOD" | "." => 0xBE,
        "SLASH" | "/" => 0xBF,
        "BACKTICK" | "GRAVE" | "`" | "~" => 0xC0,
        "LBRACKET" | "[" | "BRACKETLEFT" => 0xDB,
        "BACKSLASH" | "\\" | "|" => 0xDC,
        "RBRACKET" | "]" | "BRACKETRIGHT" => 0xDD,
        "APOSTROPHE" | "'" | "QUOTE" => 0xDE,
        _ => return None,
    };
    Some(vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_function_keys() {
        assert_eq!(vk_from_name("w"), Some(0x57));
        assert_eq!(vk_from_name("A"), Some(0x41));
        assert_eq!(vk_from_name("7"), Some(0x37));
        assert_eq!(vk_from_name("F1"), Some(0x70));
        assert_eq!(vk_from_name("f6"), Some(0x75));
        assert_eq!(vk_from_name("F12"), Some(0x7B));
        assert_eq!(vk_from_name("F24"), Some(0x87));
        assert_eq!(vk_from_name("F0"), None);
        assert_eq!(vk_from_name("F25"), None);
    }

    #[test]
    fn named_keys_and_aliases() {
        assert_eq!(vk_from_name("RShift"), Some(0xA1));
        assert_eq!(vk_from_name("end"), Some(0x23));
        assert_eq!(vk_from_name("Space"), Some(0x20));
        assert_eq!(vk_from_name("Numpad5"), Some(0x65));
        assert_eq!(vk_from_name("PgDn"), Some(0x22));
    }

    #[test]
    fn garbage_is_rejected() {
        assert_eq!(vk_from_name(""), None);
        assert_eq!(vk_from_name("   "), None);
        assert_eq!(vk_from_name("NOTAKEY"), None);
        assert_eq!(vk_from_name("F99"), None);
        assert_eq!(vk_from_name("Ctrl+F6"), None);
        assert_eq!(vk_from_name("AB"), None);
    }
}
