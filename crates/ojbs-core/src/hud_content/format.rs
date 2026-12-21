//! Renders one HUD element's content from a [`HudData`] frame.
//!
//! Every format here is from a recovered Lunar element body or its language
//! entry; [`super::spec`] names the source per element. When the data an
//! element needs is absent, or the element's draw body was not recovered, the
//! formatter returns `None` - it never substitutes a plausible value.

use super::content::{Bar, ColourRole, HudContent, Icon, IconKind, Rows, TextLine};
use super::data::{
    ArmourItem, ArmourTextMode, CoordsData, HudData, MemoryMode, PlaytimeFormat, PotionEffect,
    VelocityRounding,
};
use super::spec::ElementId;

/// `$0 FPS` from `lang/lunar/en_US.json` (`FPS.info.fps`).
pub const FPS_SUFFIX: &str = " FPS";
/// `FPS: $0` from the same entry (`FPS.info.reverse`).
pub const FPS_REVERSE_LABEL: &str = "FPS: ";
/// `CPS` from `shared_info.cps`.
pub const CPS_TEXT: &str = "CPS";
/// ` ms` from `shared_info.ms` - the leading space is in the language value.
pub const MS_SUFFIX: &str = " ms";
/// ` blocks` from `shared_info.blocks`.
pub const BLOCKS_SUFFIX: &str = " blocks";
/// `Blocks: ` - `StringUtil.capitalize("blocks") + ": "`.
pub const REACH_REVERSE_LABEL: &str = "Blocks: ";
/// `Mem: $0` from `MEMORY.info.memory`.
pub const MEMORY_LABEL: &str = "Mem: ";
/// `Biome` from the coordinates language entry.
pub const BIOME_LABEL: &str = "Biome";
/// The default ping prefix (`pingPrefix`).
pub const PING_PREFIX: &str = "Ping: ";

/// Maximum scoreboard rows Lunar draws (`> 15` is skipped).
pub const MAX_SCOREBOARD_ROWS: usize = 15;
/// Upper bound on potion rows; a player can hold at most a few dozen effects.
pub const MAX_POTION_ROWS: usize = 32;
/// Upper bound on armour entries: four armour slots, offhand and hotbar.
pub const MAX_ARMOUR_ITEMS: usize = 8;
/// Upper bound on team markers drawn as text.
pub const MAX_TEAM_MARKERS: usize = 128;
/// Upper bound on keystroke boxes.
pub const MAX_KEYSTROKES: usize = 16;

/// Which colour role a ping number falls into (`lokgcxqfcjmtws` tiers).
///
/// The tiers are `< 65`, `< 120`, `< 250`, else extreme; a negative ping is the
/// plain text colour. The element applies its configured colours.
pub fn ping_tier(ping: i32) -> u8 {
    if ping < 0 {
        0
    } else if ping < 65 {
        1
    } else if ping < 120 {
        2
    } else if ping < 250 {
        3
    } else {
        4
    }
}

/// Filled ping bars for `ping` (`<0 -> 0; <150 -> 5; <300 -> 4; <600 -> 3;
/// <1000 -> 2; else 1`).
pub fn ping_bars(ping: i32) -> u8 {
    if ping < 0 {
        0
    } else if ping < 150 {
        5
    } else if ping < 300 {
        4
    } else if ping < 600 {
        3
    } else if ping < 1000 {
        2
    } else {
        1
    }
}

/// Compass name for a yaw, matching `lihnjxamuuxrmj#pbdxknecfwtckv`.
pub fn cardinal_direction(yaw: f32) -> &'static str {
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let mut angle = yaw % 360.0;
    if angle >= 180.0 {
        angle -= 360.0;
    }
    if angle < -180.0 {
        angle += 360.0;
    }
    angle += 180.0;
    angle += 22.5;
    angle %= 360.0;
    angle /= 45.0;
    NAMES[(angle as i32).clamp(0, 7) as usize]
}

/// Renders one element, or `None` when its data is absent or its body was not
/// recovered.
pub fn format(element: ElementId, data: &HudData) -> Option<HudContent> {
    match element {
        ElementId::Fps => format_fps(data),
        ElementId::Cps => format_cps(data),
        ElementId::Coordinates => format_coordinates(data),
        ElementId::Ping => format_ping(data),
        ElementId::PotionEffects => format_potion_effects(data),
        ElementId::ArmourStatus => format_armour(data),
        ElementId::Scoreboard => format_scoreboard(data),
        ElementId::Clock => format_clock(data),
        ElementId::Memory => format_memory(data),
        ElementId::DayCounter => format_day(data),
        ElementId::PotionCounter => format_potion_count(data),
        ElementId::Playtime => format_playtime(data),
        ElementId::Momentum => format_momentum(data),
        ElementId::ReachDisplay => format_reach(data),
        ElementId::Combo => format_combo(data),
        ElementId::ServerAddress => format_server_address(data),
        ElementId::Keystrokes => format_keystrokes(data),
        ElementId::TeamView => format_team_view(data),
        // The chat overlay's body is not in the corpus slice, and FOV is a
        // camera mod with no HUD text element. Neither gets a made-up format.
        ElementId::Chat | ElementId::Fov => None,
    }
}

fn text(value: impl Into<String>, colour: ColourRole) -> TextLine {
    TextLine::new(value).with_colour(colour)
}

fn line(spans: Vec<TextLine>) -> HudContent {
    HudContent::Line(spans)
}

fn with_icon(icon: Option<Icon>, content: HudContent) -> HudContent {
    match icon {
        Some(icon) => HudContent::Composite(vec![HudContent::Icon(icon), content]),
        None => content,
    }
}

fn format_fps(data: &HudData) -> Option<HudContent> {
    let d = data.fps.as_ref()?;
    let number = d.fps.to_string();
    let text_line = if !d.show_text {
        TextLine::new(number)
    } else if d.reverse_order {
        TextLine {
            label: FPS_REVERSE_LABEL.to_string(),
            value: number,
            ..TextLine::default()
        }
    } else {
        TextLine {
            value: number,
            suffix: FPS_SUFFIX.to_string(),
            ..TextLine::default()
        }
    };
    Some(line(vec![text_line]))
}

fn format_cps(data: &HudData) -> Option<HudContent> {
    let d = data.cps.as_ref()?;
    let right = if d.right_click {
        d.right.to_string()
    } else {
        String::new()
    };
    let right_separator = if d.right_click { "  " } else { "" };
    let text_separator = if d.show_text { " " } else { "" };
    let word = if d.show_text { CPS_TEXT } else { "" };
    let text_line = if d.reverse_text {
        TextLine {
            label: format!("{word}{text_separator}"),
            value: d.left.to_string(),
            suffix: format!("{right_separator}{right}"),
            colour: ColourRole::Text,
        }
    } else {
        TextLine {
            value: d.left.to_string(),
            suffix: format!("{right_separator}{right}{text_separator}{word}"),
            ..TextLine::default()
        }
    };
    Some(line(vec![text_line]))
}

fn format_coordinates(data: &HudData) -> Option<HudContent> {
    let d = data.coords.as_ref()?;
    if d.horizontal {
        format_coordinates_horizontal(d)
    } else {
        format_coordinates_vertical(d)
    }
}

fn format_coordinates_horizontal(d: &CoordsData) -> Option<HudContent> {
    let direction = d.yaw.map(cardinal_direction);
    let has_values = d.show_x || d.show_y || d.show_z || d.show_chunks;
    let mut spans = Vec::new();
    let mut first = true;
    let wrap = !d.background && has_values;
    if wrap {
        spans.push(text("(", ColourRole::Value));
    }

    if d.show_x {
        push_coord(&mut spans, &mut first, d, "X: ", d.x);
        if d.direction_affect {
            if let Some(dir) = direction {
                if dir.contains('W') {
                    spans.push(text(" (-)", ColourRole::Direction));
                } else if dir.contains('E') {
                    spans.push(text(" (+)", ColourRole::Direction));
                }
            }
        }
    }
    if d.show_y {
        push_coord(&mut spans, &mut first, d, "Y: ", d.y);
    }
    if d.show_z {
        push_coord(&mut spans, &mut first, d, "Z: ", d.z);
        if d.direction_affect {
            if let Some(dir) = direction {
                if dir.contains('N') {
                    spans.push(text(" (-)", ColourRole::Direction));
                } else if dir.contains('S') {
                    spans.push(text(" (+)", ColourRole::Direction));
                }
            }
        }
    }
    if d.show_chunks {
        if let Some((unculled, maximum)) = d.chunks {
            push_coord_text(&mut spans, &mut first, d, "C: ", format!("{unculled}/{maximum}"));
        }
    }

    if wrap {
        spans.push(text(")", ColourRole::Value));
    }
    if d.show_direction {
        if let Some(dir) = direction {
            let value = if has_values {
                format!(" {dir}")
            } else {
                dir.to_string()
            };
            spans.push(text(value, ColourRole::Direction));
        }
    }

    if spans.is_empty() {
        None
    } else {
        Some(line(spans))
    }
}

fn format_coordinates_vertical(d: &CoordsData) -> Option<HudContent> {
    let direction = d.yaw.map(cardinal_direction);
    let mut rows = Rows::new();

    if d.show_x {
        let mut row = coord_row(d, "X: ", d.x);
        if d.direction_affect {
            if let Some(dir) = direction {
                if dir.contains('W') {
                    row.push(text(" -", ColourRole::Direction));
                } else if dir.contains('E') {
                    row.push(text(" +", ColourRole::Direction));
                }
            }
        }
        rows.push_row(row);
    }
    if d.show_y {
        rows.push_row(coord_row(d, "Y: ", d.y));
    }
    if d.show_z {
        let mut row = coord_row(d, "Z: ", d.z);
        if d.direction_affect {
            if let Some(dir) = direction {
                if dir.contains('N') {
                    row.push(text(" -", ColourRole::Direction));
                } else if dir.contains('S') {
                    row.push(text(" +", ColourRole::Direction));
                }
            }
        }
        rows.push_row(row);
    }
    if d.show_chunks {
        if let Some((unculled, maximum)) = d.chunks {
            rows.push_row(vec![
                text("C: ", ColourRole::Label),
                text(format!("{unculled}/{maximum}"), ColourRole::Value),
            ]);
        }
    }
    if d.show_biome {
        if let Some(biome) = &d.biome {
            rows.push_row(vec![
                text(format!("{BIOME_LABEL}: "), ColourRole::Label),
                text(biome.clone(), ColourRole::Biome),
            ]);
        }
    }
    // Lunar draws this marker beside an axis row; the content model keeps it
    // as its own row so the text and colour survive without layout maths.
    if d.show_direction {
        if let Some(dir) = direction {
            rows.push_row(vec![text(dir, ColourRole::Direction)]);
        }
    }

    if rows.is_empty() {
        None
    } else {
        Some(HudContent::Rows(rows))
    }
}

fn push_coord(spans: &mut Vec<TextLine>, first: &mut bool, d: &CoordsData, label: &str, value: f64) {
    push_coord_text(spans, first, d, label, coordinate_value(value, d));
}

fn push_coord_text(
    spans: &mut Vec<TextLine>,
    first: &mut bool,
    d: &CoordsData,
    label: &str,
    value: String,
) {
    if !*first {
        spans.push(text(", ", ColourRole::Value));
    }
    *first = false;
    if d.show_labels {
        spans.push(text(label, ColourRole::Label));
    }
    spans.push(text(value, ColourRole::Value));
}

fn coord_row(d: &CoordsData, label: &str, value: f64) -> Vec<TextLine> {
    let mut row = Vec::new();
    if d.show_labels {
        row.push(text(label, ColourRole::Label));
    }
    row.push(text(coordinate_value(value, d), ColourRole::Value));
    row
}

fn coordinate_value(value: f64, d: &CoordsData) -> String {
    if d.show_decimals {
        format!("{:.*}", usize::from(d.decimal_places.min(10)), value)
    } else {
        // `mlrchuglmitnky#paplyjdrqiaomb` is a C-style cast, i.e. truncation.
        format!("{}", value as i64)
    }
}

fn format_ping(data: &HudData) -> Option<HudContent> {
    let d = data.ping.as_ref()?;
    let number = if d.ping < 0 {
        "...".to_string()
    } else {
        d.ping.to_string()
    };
    let ms = if d.show_ms { MS_SUFFIX } else { "" };
    let brackets = d.brackets && !d.background;
    let mut spans = Vec::new();
    if brackets {
        spans.push(text("[", ColourRole::Bracket));
    }
    if let Some(prefix) = &d.prefix {
        spans.push(text(prefix.clone(), ColourRole::Prefix));
    }
    spans.push(TextLine {
        value: number,
        suffix: ms.to_string(),
        colour: ColourRole::Ping,
        ..TextLine::default()
    });
    if brackets {
        spans.push(text("]", ColourRole::Bracket));
    }

    let icon = if d.show_icon {
        Some(Icon::ping_bars(ping_bars(d.ping)))
    } else {
        None
    };
    Some(with_icon(icon, line(spans)))
}

fn format_potion_effects(data: &HudData) -> Option<HudContent> {
    if data.potions.is_empty() {
        return None;
    }
    let mut blocks = Vec::new();
    for effect in data.potions.iter().take(MAX_POTION_ROWS) {
        let mut rows = Rows::new();
        let mut name_row = Vec::new();
        if effect.show_name {
            let name = if effect.uppercase_name {
                effect.name.to_uppercase()
            } else {
                effect.name.clone()
            };
            name_row.push(text(name, ColourRole::Potion));
        }
        if effect.show_name && effect.show_amplifier {
            // Lunar appends the separator even when the level string is empty.
            name_row.push(text(" ", ColourRole::Potion));
        }
        if effect.show_amplifier {
            let level = roman_level(effect.amplifier);
            if !level.is_empty() {
                name_row.push(text(level, ColourRole::Potion));
            }
        }
        if !name_row.is_empty() {
            rows.push_row(name_row);
        }
        if effect.show_duration {
            rows.push_line(text(potion_duration(effect), ColourRole::Potion));
        }
        if !rows.is_empty() {
            blocks.push(HudContent::Rows(rows));
        }
        blocks.push(HudContent::Bar(Bar::new(
            potion_fraction(effect),
            ColourRole::Potion,
        )));
        if effect.has_icon {
            blocks.push(HudContent::Icon(Icon::new(IconKind::Potion)));
        }
    }
    if blocks.is_empty() {
        None
    } else {
        Some(HudContent::Composite(blocks))
    }
}

/// Lunar's potion level names (`mjlzqbwmorfdxi#ciuveofbfuhujv`), zero-based
/// amplifier in: `1 -> II`, `9 -> X`, `10 -> 11`.
pub fn roman_level(amplifier: i32) -> String {
    match amplifier {
        1 => "II".into(),
        2 => "III".into(),
        3 => "IV".into(),
        4 => "V".into(),
        5 => "VI".into(),
        6 => "VII".into(),
        7 => "VIII".into(),
        8 => "IX".into(),
        9 => "X".into(),
        n if n > 9 => (n + 1).to_string(),
        _ => String::new(),
    }
}

fn potion_fraction(effect: &PotionEffect) -> f32 {
    if effect.max_duration_ticks <= 0.0 {
        1.0
    } else {
        (effect.duration_ticks / effect.max_duration_ticks).clamp(0.0, 1.0)
    }
}

fn potion_duration(effect: &PotionEffect) -> String {
    if effect.infinite {
        return "**:**".to_string();
    }
    if effect.show_exact_duration {
        let seconds = (effect.duration_ticks / 20.0) as i64;
        return duration_words(seconds * 1000);
    }
    if effect.duration_ticks > 144_000.0 {
        return "**:**".to_string();
    }
    let ticks = (effect.duration_ticks as i32).max(0);
    let seconds = ticks / 20;
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    format!("{minutes}:{seconds:02}")
}

/// `fftjrqifrrnigb#zcshyfsozqggen`: `d'd 'H'h 'm'm 's's'` with leading zero
/// units removed.
fn duration_words(ms: i64) -> String {
    if ms < 0 {
        return "now".to_string();
    }
    let total = ms / 1000;
    let days = total / 86_400;
    let hours = total / 3_600 % 24;
    let minutes = total / 60 % 60;
    let seconds = total % 60;
    let mut text = format!(" {days}d {hours}h {minutes}m {seconds}s");
    for unit in ["d", "h", "m", "s"] {
        let zero = format!(" 0{unit}");
        if text.starts_with(&zero) {
            text = text.replacen(&zero, "", 1);
        } else {
            break;
        }
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        "0s".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_armour(data: &HudData) -> Option<HudContent> {
    if data.armour.is_empty() {
        return None;
    }
    let mut blocks = Vec::new();
    for item in data.armour.iter().take(MAX_ARMOUR_ITEMS) {
        blocks.extend(armour_blocks(item));
    }
    Some(HudContent::Composite(blocks))
}

fn armour_blocks(item: &ArmourItem) -> Vec<HudContent> {
    let mut blocks = Vec::new();
    if item.show_name_text && !item.name.is_empty() {
        blocks.push(line(vec![text(item.name.clone(), ColourRole::Armour)]));
    }
    let fraction = if item.max <= 0 {
        1.0
    } else {
        item.percent() as f32 / 100.0
    };
    let value = if item.max <= 0 {
        String::new()
    } else {
        match item.text_mode {
            ArmourTextMode::Value => {
                if item.show_max {
                    format!("{}/{}", item.remaining, item.max)
                } else {
                    item.remaining.to_string()
                }
            }
            ArmourTextMode::Percent => format!("{}%", item.percent()),
            ArmourTextMode::None => String::new(),
        }
    };
    if !value.is_empty() {
        blocks.push(line(vec![text(value, ColourRole::Armour)]));
    }
    blocks.push(HudContent::Bar(Bar::new(fraction, ColourRole::Armour)));
    blocks.push(HudContent::Icon(Icon::new(IconKind::Armour {
        slot: item.slot,
    })));
    blocks
}

fn format_scoreboard(data: &HudData) -> Option<HudContent> {
    let d = data.scoreboard.as_ref()?;
    let mut entries: Vec<_> = d
        .rows
        .iter()
        .filter(|row| !row.name.starts_with('#'))
        .cloned()
        .collect();
    if entries.len() > MAX_SCOREBOARD_ROWS {
        let drop = entries.len() - MAX_SCOREBOARD_ROWS;
        entries.drain(..drop);
    }
    if entries.is_empty() && d.title.is_empty() {
        return None;
    }
    let mut rows = Rows::new();
    if !d.title.is_empty() {
        rows.title = Some(text(d.title.clone(), ColourRole::Header));
    }
    for entry in entries {
        let mut row = vec![TextLine {
            label: entry.name,
            ..TextLine::default()
        }];
        if d.show_numbers {
            row.push(TextLine {
                value: entry.score.to_string(),
                colour: ColourRole::Body,
                ..TextLine::default()
            });
        }
        rows.push_row(row);
    }
    Some(HudContent::Rows(rows))
}

fn format_clock(data: &HudData) -> Option<HudContent> {
    let d = data.clock.as_ref()?;
    let hour = d.hour % 24;
    let minute = d.minute % 60;
    let value = if d.military_time {
        format!("{hour:02}:{minute:02}")
    } else {
        let hour12 = match hour % 12 {
            0 => 12,
            h => h,
        };
        if d.show_am_pm {
            let suffix = if hour < 12 { "AM" } else { "PM" };
            format!("{hour12}:{minute:02} {suffix}")
        } else {
            format!("{hour12}:{minute:02}")
        }
    };
    Some(line(vec![TextLine::new(value)]))
}

fn format_memory(data: &HudData) -> Option<HudContent> {
    let d = data.memory.as_ref()?;
    let value = match d.mode {
        MemoryMode::Percentage => {
            let percent = if d.max_bytes > 0 {
                d.used_bytes * 100 / d.max_bytes
            } else {
                0
            };
            format!("{percent}%")
        }
        MemoryMode::Megabytes => format!(
            "{}/{} MB",
            d.used_bytes / 1_048_576,
            d.max_bytes / 1_048_576
        ),
        MemoryMode::Gigabytes => {
            // Lunar divides by 1.0737418E9F, an f32 constant.
            const GIGABYTE: f32 = 1.073_741_8e9;
            format!(
                "{:.2}/{:.2} GB",
                d.used_bytes as f32 / GIGABYTE,
                d.max_bytes as f32 / GIGABYTE
            )
        }
    };
    Some(line(vec![
        text(MEMORY_LABEL, ColourRole::Label),
        text(value, ColourRole::Value),
    ]))
}

fn format_day(data: &HudData) -> Option<HudContent> {
    let d = data.day.as_ref()?;
    let unit = if d.day == 1 { "Day" } else { "Days" };
    Some(line(vec![TextLine::new(format!("{} {unit}", d.day))]))
}

fn format_potion_count(data: &HudData) -> Option<HudContent> {
    let d = data.potion_count.as_ref()?;
    let noun = if d.soup { "soup" } else { "pot" };
    let noun = if d.count == 1 {
        noun.to_string()
    } else {
        format!("{noun}s")
    };
    Some(line(vec![TextLine::new(format!("{} {noun}", d.count))]))
}

fn format_playtime(data: &HudData) -> Option<HudContent> {
    let d = data.playtime.as_ref()?;
    Some(line(vec![TextLine::new(d.format.format(d.elapsed_ms))]))
}

fn format_momentum(data: &HudData) -> Option<HudContent> {
    let d = data.velocity.as_ref()?;
    Some(line(vec![TextLine::new(format!(
        "{} m/s",
        d.rounding.format(d.speed)
    ))]))
}

fn format_reach(data: &HudData) -> Option<HudContent> {
    let d = data.reach.as_ref()?;
    if d.hide_zero && d.distance == 0.0 {
        return None;
    }
    let value = decimal_format(d.distance, 2);
    let text_line = if d.reverse_order {
        TextLine {
            label: REACH_REVERSE_LABEL.to_string(),
            value,
            ..TextLine::default()
        }
    } else {
        TextLine {
            value,
            suffix: BLOCKS_SUFFIX.to_string(),
            ..TextLine::default()
        }
    };
    Some(line(vec![text_line]))
}

fn format_combo(data: &HudData) -> Option<HudContent> {
    let d = data.combo.as_ref()?;
    let value = if d.combo == 0 {
        "No Combo".to_string()
    } else {
        format!("{} Combo", d.combo)
    };
    Some(line(vec![TextLine::new(value)]))
}

fn format_server_address(data: &HudData) -> Option<HudContent> {
    let d = data.server_address.as_ref()?;
    if d.address.is_empty() {
        return None;
    }
    let mut spans = Vec::new();
    if d.brackets {
        spans.push(text("[", ColourRole::Bracket));
    }
    spans.push(text(d.address.clone(), ColourRole::Text));
    if d.brackets {
        spans.push(text("]", ColourRole::Bracket));
    }
    let icon = d.show_icon.then(|| Icon::new(IconKind::Server));
    Some(with_icon(icon, line(spans)))
}

fn format_keystrokes(data: &HudData) -> Option<HudContent> {
    let d = data.keystrokes.as_ref()?;
    if d.keys.is_empty() {
        return None;
    }
    let blocks: Vec<_> = d
        .keys
        .iter()
        .take(MAX_KEYSTROKES)
        .map(|key| {
            HudContent::Icon(Icon::new(IconKind::Key {
                key: key.key,
                pressed: key.pressed,
            }))
        })
        .collect();
    Some(HudContent::Composite(blocks))
}

fn format_team_view(data: &HudData) -> Option<HudContent> {
    if data.team.is_empty() {
        return None;
    }
    let mut rows = Rows::new();
    for member in data.team.iter().take(MAX_TEAM_MARKERS) {
        if !member.name.is_empty() {
            rows.push_line(text(member.name.clone(), ColourRole::Team));
        }
        if let Some(distance) = member.distance_m {
            rows.push_line(text(
                format!("({}m)", distance as i32),
                ColourRole::Team,
            ));
        }
    }
    if rows.is_empty() {
        None
    } else {
        Some(HudContent::Rows(rows))
    }
}

impl PlaytimeFormat {
    /// Formats elapsed milliseconds with this display option
    /// (`fftjrqifrrnigb$rgericqdjxbzbz`).
    pub fn format(self, elapsed_ms: i64) -> String {
        let ms = elapsed_ms.max(0);
        let hours = ms / 3_600_000 % 24;
        let minutes = ms / 60_000 % 60;
        let seconds = ms / 1000 % 60;
        let millis = ms % 1000;
        let total_seconds = ms / 1000;
        match self {
            Self::Default => format!("{hours}:{minutes:02}:{seconds:02}"),
            Self::Compact1 => format!("{hours}:{minutes:02}"),
            Self::Compact2 => format!("{hours}:{minutes:02}:{seconds:02}.{millis:03}"),
            Self::Compact3 => format!("{hours}:{minutes:02}:{seconds:02}:{millis:03}"),
            Self::Spread1 => format!("{hours} : {minutes:02} : {seconds:02}"),
            Self::Spread2 => format!("{hours} : {minutes:02}"),
            Self::Spread3 => format!("{hours} : {minutes:02} : {seconds:02} . {millis:03}"),
            Self::Spread4 => format!("{hours} : {minutes:02} : {seconds:02} : {millis:03}"),
            Self::Easy1 => format!("{hours}h {minutes:02}m"),
            Self::Easy2 => format!("{hours}h {minutes:02}m {seconds:02}s"),
            Self::Easy3 => format!("{hours}h {minutes:02}m {seconds:02}s {millis:03}ms"),
            Self::Stopwatch => format!("{total_seconds}.{millis:03}s"),
            Self::Milliseconds => format!("{ms}ms"),
        }
    }
}

impl VelocityRounding {
    /// Formats a speed with this rounding (`aurvvmkigwikhh#format`).
    pub fn format(self, value: f64) -> String {
        decimal_format(value, self.max_fraction_digits())
    }
}

/// Java `DecimalFormat("#.#")` style: fixed decimals, then trailing zeros and a
/// trailing decimal point removed. Ties follow the host's float formatting.
pub fn decimal_format(value: f64, max_fraction_digits: usize) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "∞" } else { "-∞" }.to_string();
    }
    if max_fraction_digits == 0 {
        return format!("{value:.0}");
    }
    let raw = format!("{value:.*}", max_fraction_digits);
    raw.trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}
