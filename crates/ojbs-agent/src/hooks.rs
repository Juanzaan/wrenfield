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
//! - `ave` = Minecraft: `s()V` = runTick, `h()V` = updateDisplay
//! - `biu` = RenderManager: `a(Lpk;DDDFFZ)Z` = per-entity dispatcher (see
//!   `EntityRenderSlots`; the entity render hook fires once per rendered entity)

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
    /// Per-entity render hook (`biu.a(Lpk;DDDFFZ)Z` → `OjbsWorld.onEntityRender`).
    pub entity: bool,
}

impl Default for HookFlags {
    fn default() -> Self {
        Self {
            chat: true,
            payload_in: true,
            payload_out: true,
            tick: false,
            frame: false,
            entity: false,
        }
    }
}

impl HookFlags {
    pub fn any(&self) -> bool {
        self.chat || self.payload_in || self.payload_out || self.tick || self.frame || self.entity
    }

    /// Parse `hooks=chat|payload|send|tick|frame|entity` (also accepts `inbound`/`outbound`/
    /// `render`/`hud`/`entities`/`model`/`entity-render`/`none`/`all`). `|` and `+` separate
    /// names because `,` separates agent options on the command line.
    pub fn parse(value: &str) -> Self {
        let mut flags = Self {
            chat: false,
            payload_in: false,
            payload_out: false,
            tick: false,
            frame: false,
            entity: false,
        };
        for part in value.split('|').flat_map(|p| p.split('+')).flat_map(|p| p.split(',')) {
            match part.trim().to_ascii_lowercase().as_str() {
                "all" => {
                    flags = Self::default();
                    flags.tick = true;
                    flags.frame = true;
                    flags.entity = true;
                }
                "none" | "off" => flags = Self {
                    chat: false,
                    payload_in: false,
                    payload_out: false,
                    tick: false,
                    frame: false,
                    entity: false,
                },
                "chat" => flags.chat = true,
                "payload" | "payload-in" | "payloadin" | "in" | "inbound" => flags.payload_in = true,
                "payload-out" | "payloadout" | "out" | "outbound" | "send" => flags.payload_out = true,
                "tick" => flags.tick = true,
                "frame" | "render" | "hud" => flags.frame = true,
                "entity" | "entities" | "model" | "entity-render" => flags.entity = true,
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
    EntityRender,
}

impl HookKind {
    pub fn label(self) -> &'static str {
        match self {
            HookKind::Chat => "chat",
            HookKind::PayloadIn => "payload-in",
            HookKind::PayloadOut => "payload-out",
            HookKind::Tick => "tick",
            HookKind::Frame => "frame",
            HookKind::EntityRender => "entity-render",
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
    pub entity_renders: u64,
}

impl HookState {
    pub fn lookup(&self, method: usize) -> Option<HookKind> {
        self.breakpoints.get(&method).copied()
    }
}

/// One parameter of a method descriptor and the JVM local-variable slot it starts at.
/// Test-only: it pins [`EntityRenderSlots::BIU`] to the descriptor layout.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamSlot {
    /// First character of the parameter type: `L` for an object or array, else `D`, `F`, `J`,
    /// `I`, `Z`, ...
    pub ty: char,
    /// Local-variable slot at method entry (`0` holds `this` for an instance method).
    pub slot: usize,
}

#[cfg(test)]
impl ParamSlot {
    /// Slots occupied by this parameter (`long`/`double` take two, JVMS §2.6.1).
    pub fn width(&self) -> usize {
        if self.ty == 'J' || self.ty == 'D' {
            2
        } else {
            1
        }
    }
}

/// Local-variable slots of the `biu.a(Lpk;DDDFFZ)Z` arguments at breakpoint entry.
///
/// `RenderManager.a(Entity, double, double, double, float, float, boolean)` is an instance
/// method, so slot 0 is `this` and the parameters start at 1. `double` occupies two slots, so
/// x/y/z sit at 2/4/6 and the two floats at 8/9 (not 2/3/4/5/6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityRenderSlots {
    pub entity: usize,
    pub x: usize,
    pub y: usize,
    pub z: usize,
    pub yaw: usize,
    pub partial_ticks: usize,
}

impl EntityRenderSlots {
    /// Descriptor armed for [`HookKind::EntityRender`] (test-only: the slot-layout test).
    #[cfg(test)]
    pub const DESCRIPTOR: &'static str = "(Lpk;DDDFFZ)Z";
    /// `biu.a` - the per-entity dispatcher.
    pub const BIU: EntityRenderSlots = EntityRenderSlots {
        entity: 1,
        x: 2,
        y: 4,
        z: 6,
        yaw: 8,
        partial_ticks: 9,
    };

    /// Split a method descriptor's parameter list into type/slot pairs. Pure: used to pin
    /// [`Self::BIU`] in tests so a wrong hard-coded slot can never silently read half of a
    /// `double`.
    #[cfg(test)]
    pub fn descriptor_params(descriptor: &str) -> Option<Vec<ParamSlot>> {
        let rest = descriptor.strip_prefix('(')?;
        let end = rest.find(')')?;
        let params: Vec<char> = rest[..end].chars().collect();
        let mut out = Vec::new();
        let mut slot = 1usize;
        let mut i = 0usize;
        while i < params.len() {
            // Array prefixes do not change the slot width; the component type decides it.
            while i < params.len() && params[i] == '[' {
                i += 1;
            }
            let ty = match params.get(i) {
                Some('L') => {
                    while i < params.len() && params[i] != ';' {
                        i += 1;
                    }
                    if i < params.len() {
                        i += 1;
                    }
                    'L'
                }
                Some(&primitive) => {
                    i += 1;
                    primitive
                }
                None => return None,
            };
            let param = ParamSlot { ty, slot };
            slot += param.width();
            out.push(param);
        }
        Some(out)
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
        for alias in ["entity", "entities", "model", "entity-render", "ENTITY"] {
            let parsed = HookFlags::parse(alias);
            assert!(parsed.entity && parsed.any(), "hooks={alias}");
            assert!(
                !parsed.chat && !parsed.payload_in && !parsed.payload_out && !parsed.tick && !parsed.frame,
                "hooks={alias} arms only the entity hook"
            );
        }
        assert!(!defaults.entity, "the entity hook stays off unless requested");
        assert!(HookFlags::parse("all").entity, "all includes the entity hook");
        assert!(!HookFlags::parse("none").entity);
        let mixed = HookFlags::parse("chat|entity");
        assert!(mixed.chat && mixed.entity && !mixed.frame);
    }

    #[test]
    fn entity_render_kind_labels() {
        assert_eq!(HookKind::EntityRender.label(), "entity-render");
        assert_eq!(HookKind::Frame.label(), "frame");
    }

    #[test]
    fn entity_render_slots_follow_the_descriptor() {
        let params = EntityRenderSlots::descriptor_params(EntityRenderSlots::DESCRIPTOR)
            .expect("biu descriptor parses");
        assert_eq!(
            params.iter().map(|p| p.ty).collect::<Vec<_>>(),
            vec!['L', 'D', 'D', 'D', 'F', 'F', 'Z']
        );
        // doubles occupy two slots each: 1, 2/3, 4/5, 6/7, then 8, 9, 10.
        assert_eq!(
            params.iter().map(|p| p.slot).collect::<Vec<_>>(),
            vec![1, 2, 4, 6, 8, 9, 10]
        );
        let biu = EntityRenderSlots::BIU;
        let pinned = [biu.entity, biu.x, biu.y, biu.z, biu.yaw, biu.partial_ticks];
        assert_eq!(pinned, [1, 2, 4, 6, 8, 9]);
        assert_eq!(
            params[..6].iter().map(|p| p.slot).collect::<Vec<_>>(),
            pinned.to_vec(),
            "BIU must match the descriptor-derived slots"
        );

        // bln.a(Lbet;DDDFF)V - player render, same shape without the boolean.
        let player = EntityRenderSlots::descriptor_params("(Lbet;DDDFF)V").expect("bln parses");
        assert_eq!(
            player.iter().map(|p| p.slot).collect::<Vec<_>>(),
            vec![1, 2, 4, 6, 8, 9]
        );

        // bjl.b(Lpr;DDD)V - renderName (nametag rule): receiver, entity, three doubles.
        let render_name = EntityRenderSlots::descriptor_params("(Lpr;DDD)V").expect("bjl parses");
        assert_eq!(
            render_name.iter().map(|p| p.ty).collect::<Vec<_>>(),
            vec!['L', 'D', 'D', 'D']
        );
        assert_eq!(
            render_name.iter().map(|p| p.slot).collect::<Vec<_>>(),
            vec![1, 2, 4, 6]
        );

        // bbj.a(Lpk;FFFFFF)V - ModelBase.render (limb/glow rules): receiver, entity, six floats.
        let model = EntityRenderSlots::descriptor_params("(Lpk;FFFFFF)V").expect("bbj parses");
        assert_eq!(
            model.iter().map(|p| p.ty).collect::<Vec<_>>(),
            vec!['L', 'F', 'F', 'F', 'F', 'F', 'F']
        );
        assert_eq!(
            model.iter().map(|p| p.slot).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6, 7]
        );

        // long takes two slots too; a static descriptor would start at 0 (not used here).
        let long = EntityRenderSlots::descriptor_params("(JIF)V").expect("long parses");
        assert_eq!(
            long.iter().map(|p| p.slot).collect::<Vec<_>>(),
            vec![1, 3, 4]
        );
        assert!(EntityRenderSlots::descriptor_params("not a descriptor").is_none());
        assert!(EntityRenderSlots::descriptor_params("()V").unwrap().is_empty());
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
