//! Runtime hook bookkeeping and chat-derived waypoint parsing.
//!
//! The agent intercepts gameplay methods with JVMTI breakpoints (armed from the
//! `ClassPrepare` event, fired on the target method's first bytecode). Breakpoints
//! give read access to `this` and arguments without transforming the class bytes.
//!
//! Verified 1.8.9 obfuscated names (see `ARCHITECT-CHECK.md`):
//! - `bcy` = NetHandlerPlayClient
//!   - `a(Lfy;)V` = handleChat (inbound chat)
//!   - `a(Lgg;)V` = handleCustomPayload (inbound plugin message)
//!   - `a(Lff;)V` = addToSendQueue (outbound packets, e.g. `im` custom payload)
//! - `fy` = S02PacketChat: field `a` (`Leu;` IChatComponent, `c()` unformatted text), `b` (`B` type)
//! - `gg` = S3FPacketCustomPayload: `a` (`Ljava/lang/String;` channel), `b` (`Lem;` buffer)
//! - `im` = C17PacketCustomPayload: same fields as `gg`
//! - `ave` = Minecraft: `s()V` = runTick

use std::collections::HashMap;

/// Which runtime hooks to arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HookFlags {
    pub chat: bool,
    pub payload_in: bool,
    pub payload_out: bool,
    pub tick: bool,
    /// Per-frame in-game helper (`ave.h()V` → `OjbsHelper.onFrame` HUD/menu POC).
    pub frame: bool,
}

impl Default for HookFlags {
    fn default() -> Self {
        Self {
            chat: true,
            payload_in: true,
            payload_out: true,
            tick: false,
            frame: false,
        }
    }
}

impl HookFlags {
    pub fn any(&self) -> bool {
        self.chat || self.payload_in || self.payload_out || self.tick || self.frame
    }

    /// Parse `hooks=chat|payload|send|tick|frame` (also accepts `inbound`/`outbound`/`render`/
    /// `hud`/`none`/`all`). `|` and `+` separate names because `,` separates agent options on
    /// the command line.
    pub fn parse(value: &str) -> Self {
        let mut flags = Self {
            chat: false,
            payload_in: false,
            payload_out: false,
            tick: false,
            frame: false,
        };
        for part in value.split('|').flat_map(|p| p.split('+')).flat_map(|p| p.split(',')) {
            match part.trim().to_ascii_lowercase().as_str() {
                "all" => {
                    flags = Self::default();
                    flags.tick = true;
                    flags.frame = true;
                }
                "none" | "off" => flags = Self {
                    chat: false,
                    payload_in: false,
                    payload_out: false,
                    tick: false,
                    frame: false,
                },
                "chat" => flags.chat = true,
                "payload" | "payload-in" | "payloadin" | "in" | "inbound" => flags.payload_in = true,
                "payload-out" | "payloadout" | "out" | "outbound" | "send" => flags.payload_out = true,
                "tick" => flags.tick = true,
                "frame" | "render" | "hud" => flags.frame = true,
                _ => {}
            }
        }
        flags
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookKind {
    Chat,
    PayloadIn,
    PayloadOut,
    Tick,
    Frame,
}

impl HookKind {
    pub fn label(self) -> &'static str {
        match self {
            HookKind::Chat => "chat",
            HookKind::PayloadIn => "payload-in",
            HookKind::PayloadOut => "payload-out",
            HookKind::Tick => "tick",
            HookKind::Frame => "frame",
        }
    }
}

/// State shared between callbacks.
#[derive(Debug, Default)]
pub struct HookState {
    /// Armed breakpoints keyed by `jmethodID` address.
    pub breakpoints: HashMap<usize, HookKind>,
    pub classes_prepared: u64,
    pub armed: u64,
    pub chat_messages: u64,
    pub payloads_in: u64,
    pub payloads_out: u64,
    pub ticks: u64,
}

impl HookState {
    pub fn lookup(&self, method: usize) -> Option<HookKind> {
        self.breakpoints.get(&method).copied()
    }
}

/// A coordinate triple parsed out of chat text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coords {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Coords {
    pub fn label(&self) -> String {
        format!("x={}, y={}, z={}", fmt_num(self.x), fmt_num(self.y), fmt_num(self.z))
    }
}

fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Self { bytes: text.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn eat(&mut self, b: u8) -> bool {
        if self.peek() == Some(b) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_ci(&mut self, b: u8) -> bool {
        if matches!(self.peek(), Some(c) if c.eq_ignore_ascii_case(&b)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_optional_space(&mut self) {
        while matches!(self.peek(), Some(b' ') | Some(b'\t')) {
            self.pos += 1;
        }
    }

    /// Optional `X:` / `Y:` / `Z:` label followed by an optional single space.
    fn eat_label(&mut self, label: u8) {
        let save = self.pos;
        if self.eat_ci(label) && self.eat(b':') {
            self.eat_optional_space();
        } else {
            self.pos = save;
        }
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start = self.pos;
        let mut seen_digit = false;
        if self.eat(b'-') {
            // sign consumed; a number must follow
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                seen_digit = true;
                self.pos += 1;
            } else if c == b'.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if !seen_digit {
            self.pos = start;
            return None;
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        let value: f64 = slice.parse().ok()?;
        if !value.is_finite() {
            self.pos = start;
            return None;
        }
        Some(value)
    }

    /// Separator between coordinate components. Lunar's pattern is `,? ?`: a comma, a space,
    /// or both are accepted, so `"100 64 -200"` and `"X: 1 Y: 2 Z: 3"` parse like `"1, 2, 3"`.
    /// At least one of the two must be present, so `1-2-3` is not read as a triple.
    fn eat_separator(&mut self) -> bool {
        let comma = self.eat(b',');
        let before_space = self.pos;
        self.eat_optional_space();
        comma || self.pos != before_space
    }

    fn try_triple(&mut self) -> Option<Coords> {
        let start = self.pos;
        self.eat_optional_space();
        self.eat_label(b'X');
        let x = self.parse_number()?;
        if !self.eat_separator() {
            self.pos = start;
            return None;
        }
        self.eat_label(b'Y');
        let y = self.parse_number()?;
        if !self.eat_separator() {
            self.pos = start;
            return None;
        }
        self.eat_label(b'Z');
        let z = self.parse_number()?;
        Some(Coords { x, y, z })
    }
}

/// Extract every coordinate triple from chat text.
///
/// Mirrors Lunar's two `waypoint-patterns.json` regexes:
/// - `coordinates`: `(?:X: ?)?x,? (?:Y: ?)?y,? (?:Z: ?)?z`
/// - `hcf`: `[x, y, z]`
///
/// A trailing `.` or `,` after the final number is left to the caller (the number parser stops
/// at a second dot), while a bracket wrapper is ignored naturally because it is not a digit.
pub fn extract_coords(text: &str) -> Vec<Coords> {
    let mut found = Vec::new();
    let mut scanner = Scanner::new(text);
    while scanner.pos < scanner.bytes.len() {
        let before = scanner.pos;
        let ch = scanner.bytes[scanner.pos];
        let boundary_ok = scanner.pos == 0
            || !matches!(scanner.bytes[scanner.pos - 1], b'0'..=b'9' | b'.' | b'-');
        if boundary_ok && (ch.is_ascii_digit() || ch == b'-' || matches!(ch, b'X' | b'x')) {
            if let Some(coords) = scanner.try_triple() {
                // Reject a match glued to a preceding word character (e.g. "abcX: 1").
                let preceded_by_word = before > 0
                    && matches!(scanner.bytes[before - 1], b'A'..=b'Z' | b'a'..=b'z' | b'_');
                if !preceded_by_word {
                    found.push(coords);
                    continue;
                }
            }
        }
        // Advance one UTF-8 char (coordinates syntax is ASCII; skip multibyte safely).
        scanner.pos = before + 1;
        while scanner.pos < scanner.bytes.len() && (scanner.bytes[scanner.pos] & 0xC0) == 0x80 {
            scanner.pos += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_flags_parse() {
        let defaults = HookFlags::default();
        assert!(defaults.chat && defaults.payload_in && defaults.payload_out && !defaults.tick);
        assert!(!defaults.frame, "frame/render helper stays off unless requested");
        let chat_only = HookFlags::parse("chat");
        assert!(chat_only.chat && !chat_only.payload_in && !chat_only.payload_out);
        let send = HookFlags::parse("send");
        assert!(send.payload_out && !send.chat);
        let all = HookFlags::parse("all");
        assert!(all.chat && all.payload_in && all.payload_out && all.tick && all.frame);
        let none = HookFlags::parse("none");
        assert!(!none.any());
        let combo = HookFlags::parse("chat|payload|tick");
        assert!(combo.chat && combo.payload_in && !combo.payload_out && combo.tick && !combo.frame);
        for alias in ["frame", "render", "hud"] {
            let parsed = HookFlags::parse(alias);
            assert!(parsed.frame && parsed.any(), "hooks={alias}");
            assert!(!parsed.chat && !parsed.payload_in && !parsed.payload_out && !parsed.tick);
        }
    }

    #[test]
    fn parses_labelled_coordinates() {
        let coords = extract_coords("[Faction] Rally point set at X: -123, Y: 64, Z: 456");
        assert_eq!(coords, vec![Coords { x: -123.0, y: 64.0, z: 456.0 }]);
        let no_labels = extract_coords("Rally: 10, 20, 30");
        assert_eq!(no_labels, vec![Coords { x: 10.0, y: 20.0, z: 30.0 }]);
        let decimals = extract_coords("X: -12.5, Y: 64.0, Z: 100.25");
        assert_eq!(decimals, vec![Coords { x: -12.5, y: 64.0, z: 100.25 }]);
    }

    #[test]
    fn parses_bracket_coordinates() {
        let coords = extract_coords("Rally at [100, 64, -200]");
        assert_eq!(coords, vec![Coords { x: 100.0, y: 64.0, z: -200.0 }]);
        let negative_compact = extract_coords("[-1, -2, -3]");
        assert_eq!(negative_compact, vec![Coords { x: -1.0, y: -2.0, z: -3.0 }]);
    }

    #[test]
    fn multiple_and_rejections() {
        let both = extract_coords("[12, 34, 56] and X: 1, Y: 2, Z: 3");
        assert_eq!(
            both,
            vec![
                Coords { x: 12.0, y: 34.0, z: 56.0 },
                Coords { x: 1.0, y: 2.0, z: 3.0 }
            ]
        );
        assert!(extract_coords("[12, 34]").is_empty());
        assert!(extract_coords("hello world").is_empty());
        assert!(extract_coords("1, 2, abc").is_empty());
        // Boundary: a number glued to a preceding word must not match mid-number.
        let glued = extract_coords("abc12, 3, 4");
        assert!(glued.is_empty());
        // An unlabelled triple after a lost X label is still a valid coordinates-pattern match.
        let after_label = extract_coords("abcX: 1, Y: 2, Z: 3");
        assert_eq!(after_label, vec![Coords { x: 1.0, y: 2.0, z: 3.0 }]);
        // Extended chat around it still works.
        let mixed = extract_coords("[F] rallied! (X: 5, Y: 70, Z: -9) gl");
        assert_eq!(mixed, vec![Coords { x: 5.0, y: 70.0, z: -9.0 }]);
    }

    #[test]
    fn parses_space_separated_coordinates() {
        // Lunar's pattern uses `,? ?`, so the comma is optional.
        let bare = extract_coords("Rally at 100 64 -200 now");
        assert_eq!(bare, vec![Coords { x: 100.0, y: 64.0, z: -200.0 }]);
        let labelled = extract_coords("X: 1 Y: 2 Z: 3");
        assert_eq!(labelled, vec![Coords { x: 1.0, y: 2.0, z: 3.0 }]);
        let mixed = extract_coords("pos -12 70.5 3,4");
        assert_eq!(mixed, vec![Coords { x: -12.0, y: 70.5, z: 3.0 }]);
        // No separator at all is not a triple.
        assert!(extract_coords("1-2-3").is_empty());
        assert!(extract_coords("123456").is_empty());
    }

    #[test]
    fn coordinate_labels_format() {
        let c = Coords { x: -123.0, y: 64.5, z: 456.0 };
        assert_eq!(c.label(), "x=-123, y=64.5, z=456");
    }
}
