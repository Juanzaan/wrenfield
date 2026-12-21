//! Typed HUD content blocks.
//!
//! Lunar's HUD elements do not hand the renderer one string; they hand it a
//! short sequence of coloured pieces, a panel of rows, an icon or a progress
//! bar. These types keep that shape: a [`TextLine`] is one styled run
//! (`label + value + suffix`), and a visual line is an ordered list of runs.
//! [`Rows`] groups runs into rows, [`Bar`] and [`Icon`] carry the non-text
//! pieces, and [`HudContent`] is what one element produced.
//!
//! The model is data only - no font metrics, no drawing. A renderer walks the
//! pieces in order and paints each with its [`ColourRole`].

use super::data::{ArmourSlot, KeyLabel};

/// Which configured colour a piece is drawn with.
///
/// Lunar elements own a colour option per piece rather than one colour for the
/// whole line: coordinates have separate label, value, biome and direction
/// colours, ping has a bracket colour beside its text and prefix colours, and
/// the scoreboard has a header colour beside its body colour. The role names
/// the option; the renderer resolves it against the element's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColourRole {
    /// The element's main text colour.
    #[default]
    Text,
    /// A field label such as `X: `.
    Label,
    /// A field value such as `500`.
    Value,
    /// Brackets around ping or server address text.
    Bracket,
    /// The biome name in the coordinates element.
    Biome,
    /// The compass marker (`N`, `NE`, ...).
    Direction,
    /// A potion effect name, level or duration.
    Potion,
    /// An armour item name or durability value.
    Armour,
    /// The scoreboard title.
    Header,
    /// A scoreboard row.
    Body,
    /// A team-view marker name or distance.
    Team,
    /// A chat line.
    Chat,
    /// The ping prefix (`Ping: `).
    Prefix,
    /// The ping number itself (dynamic colour tiers hang off this).
    Ping,
}

/// One styled run of text: `label`, `value` and `suffix` concatenated, all in
/// `colour`.
///
/// The split exists so a formatter can put the dynamic part in `value` while
/// keeping fixed text in `label`/`suffix` - `X: ` + `500` + `, ` - without
/// losing the exact ordering Lunar emits.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextLine {
    /// Fixed text before the value.
    pub label: String,
    /// The dynamic part of the run.
    pub value: String,
    /// Fixed text after the value.
    pub suffix: String,
    /// Colour option this run is drawn with.
    pub colour: ColourRole,
}

impl TextLine {
    /// A plain run holding `value` in the element's text colour.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            ..Self::default()
        }
    }

    /// A run with a leading label, e.g. `X: `.
    pub fn labelled(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            ..Self::default()
        }
    }

    /// Sets the colour role.
    pub fn with_colour(mut self, colour: ColourRole) -> Self {
        self.colour = colour;
        self
    }

    /// Sets the leading label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets the trailing suffix.
    pub fn with_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    /// The full run as it is painted: `label + value + suffix`.
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.label.len() + self.value.len() + self.suffix.len());
        text.push_str(&self.label);
        text.push_str(&self.value);
        text.push_str(&self.suffix);
        text
    }
}

/// A progress bar: a clamped fraction plus the colour option it uses.
///
/// Used for potion duration (remaining / maximum) and armour durability
/// (remaining / maximum).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bar {
    /// Filled fraction, always `0.0..=1.0`; non-finite input becomes `0.0`.
    pub fraction: f32,
    /// Colour option the bar is drawn with.
    pub colour: ColourRole,
}

impl Bar {
    /// Builds a bar, clamping the fraction into `0.0..=1.0`.
    pub fn new(fraction: f32, colour: ColourRole) -> Self {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self { fraction, colour }
    }
}

/// A non-text HUD piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// What to draw.
    pub kind: IconKind,
}

impl Icon {
    /// Wraps an icon kind.
    pub const fn new(kind: IconKind) -> Self {
        Self { kind }
    }

    /// The five-bar ping icon with `filled` bars lit.
    pub fn ping_bars(filled: u8) -> Self {
        Self::new(IconKind::PingBars {
            filled: filled.min(IconKind::PING_BARS),
        })
    }
}

/// The icon shapes named by the recovered element bodies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconKind {
    /// Ping bars: five 1 px bars on a 2 px pitch, `filled` of them lit.
    PingBars { filled: u8 },
    /// A potion effect icon.
    Potion,
    /// An armour item icon.
    Armour { slot: ArmourSlot },
    /// The server icon beside the server address.
    Server,
    /// A team-view marker.
    TeamMarker,
    /// One keystroke box with its label and pressed state.
    Key { key: KeyLabel, pressed: bool },
}

impl IconKind {
    /// Number of ping bars Lunar draws.
    pub const PING_BARS: u8 = 5;
}

/// A block of rows, each row an ordered list of [`TextLine`]s.
///
/// The scoreboard uses `title` for its header; the rows below it are the
/// sidebar lines. Other elements leave `title` empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rows {
    /// Optional header row drawn above the rest.
    pub title: Option<TextLine>,
    /// One entry per visual row; each entry is an ordered run list.
    pub rows: Vec<Vec<TextLine>>,
}

impl Rows {
    /// Empty rows.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the header row.
    pub fn with_title(mut self, title: TextLine) -> Self {
        self.title = Some(title);
        self
    }

    /// Appends one row made of a single run.
    pub fn push_line(&mut self, line: TextLine) {
        self.rows.push(vec![line]);
    }

    /// Appends one row of runs.
    pub fn push_row(&mut self, row: Vec<TextLine>) {
        self.rows.push(row);
    }

    /// Number of rows, excluding the title.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// True when there is no title and no row.
    pub fn is_empty(&self) -> bool {
        self.title.is_none() && self.rows.is_empty()
    }
}

/// Everything one HUD element produced this frame.
///
/// `Line` is one visual line of runs; `Rows` is a multi-row block; `Bar` and
/// `Icon` are the non-text pieces; `Composite` keeps the order when an element
/// emits several of them (potion effects: rows, bar and icon per effect).
#[derive(Debug, Clone, PartialEq)]
pub enum HudContent {
    /// One visual line, in run order.
    Line(Vec<TextLine>),
    /// A multi-row block.
    Rows(Rows),
    /// A progress bar.
    Bar(Bar),
    /// A single icon.
    Icon(Icon),
    /// Several blocks in draw order.
    Composite(Vec<HudContent>),
}

impl HudContent {
    /// One visual line from runs.
    pub fn line(lines: impl IntoIterator<Item = TextLine>) -> Self {
        Self::Line(lines.into_iter().collect())
    }

    /// One row block.
    pub fn rows(rows: Rows) -> Self {
        Self::Rows(rows)
    }

    /// A progress bar.
    pub fn bar(fraction: f32, colour: ColourRole) -> Self {
        Self::Bar(Bar::new(fraction, colour))
    }

    /// An icon.
    pub fn icon(icon: Icon) -> Self {
        Self::Icon(icon)
    }

    /// True when nothing would be drawn.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Line(lines) => lines.iter().all(|line| line.text().is_empty()),
            Self::Rows(rows) => rows.is_empty(),
            Self::Bar(_) | Self::Icon(_) => false,
            Self::Composite(blocks) => blocks.iter().all(Self::is_empty),
        }
    }

    /// Flattens the text blocks into plain strings, one per visual row.
    ///
    /// Non-text blocks ([`Self::Bar`], [`Self::Icon`]) contribute nothing.
    /// This is a debugging and testing view: it concatenates runs, so a
    /// renderer that positions pieces separately (the scoreboard's right
    /// aligned score) should walk the typed blocks instead.
    pub fn plain_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_plain_lines(&mut out);
        out
    }

    fn collect_plain_lines(&self, out: &mut Vec<String>) {
        match self {
            Self::Line(lines) => out.push(concat(lines)),
            Self::Rows(rows) => {
                if let Some(title) = &rows.title {
                    out.push(title.text());
                }
                for row in &rows.rows {
                    out.push(concat(row));
                }
            }
            Self::Bar(_) | Self::Icon(_) => {}
            Self::Composite(blocks) => {
                for block in blocks {
                    block.collect_plain_lines(out);
                }
            }
        }
    }
}

fn concat(lines: &[TextLine]) -> String {
    lines.iter().map(TextLine::text).collect()
}
