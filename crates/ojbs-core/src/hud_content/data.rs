//! Inputs the HUD content formatter reads.
//!
//! [`HudData`] is one frame of game state: only the fields an element needs are
//! `Some`, and a formatter returns `None` rather than inventing a value when its
//! input is missing. The per-element records carry the recovered option
//! defaults next to the value, because the same number prints differently with
//! an option flipped (`showFPSText`, `reverseOrder`, `decimalCoordinates`, ...).
//!
//! Every record is plain data: no references into the game, no clock reads.

/// One armour slot in the armour-status element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ArmourSlot {
    /// Helmet.
    #[default]
    Helmet,
    /// Chestplate.
    Chestplate,
    /// Leggings.
    Leggings,
    /// Boots.
    Boots,
    /// Offhand item.
    Offhand,
}

impl ArmourSlot {
    /// Every slot the element can show.
    pub const ALL: [ArmourSlot; 5] = [
        ArmourSlot::Helmet,
        ArmourSlot::Chestplate,
        ArmourSlot::Leggings,
        ArmourSlot::Boots,
        ArmourSlot::Offhand,
    ];

    /// Lower-case id, matching the item slot name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Helmet => "helmet",
            Self::Chestplate => "chestplate",
            Self::Leggings => "leggings",
            Self::Boots => "boots",
            Self::Offhand => "offhand",
        }
    }
}

/// A key box in the keystrokes element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KeyLabel {
    /// Forward.
    #[default]
    W,
    /// Left.
    A,
    /// Back.
    S,
    /// Right.
    D,
    /// Jump.
    Space,
    /// Attack.
    Lmb,
    /// Use item.
    Rmb,
    /// The mouse tracker box.
    MouseTracker,
}

impl KeyLabel {
    /// The label Lunar draws in the box (`wopwowcpwtdbjs` key names).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::W => "W",
            Self::A => "A",
            Self::S => "S",
            Self::D => "D",
            Self::Space => "SPACE",
            Self::Lmb => "LMB",
            Self::Rmb => "RMB",
            Self::MouseTracker => "MOUSE",
        }
    }
}

/// One keystroke box: which key and whether it is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyState {
    /// The key.
    pub key: KeyLabel,
    /// Pressed this frame.
    pub pressed: bool,
}

/// FPS element inputs (`hadjrtjisvdgqk`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FpsData {
    /// Frames per second.
    pub fps: i32,
    /// `showFPSText` (default `true`).
    pub show_text: bool,
    /// `reverseOrder` (default `false`).
    pub reverse_order: bool,
}

impl Default for FpsData {
    fn default() -> Self {
        Self {
            fps: 0,
            show_text: true,
            reverse_order: false,
        }
    }
}

/// CPS element inputs (`wjmcbencrjuuwo$msevhooihvhnsd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpsData {
    /// Left clicks per second.
    pub left: i32,
    /// Right clicks per second.
    pub right: i32,
    /// `rightClick` (default `false`): show the right-button count.
    pub right_click: bool,
    /// `showCPSText` (default `true`): append the `CPS` suffix.
    pub show_text: bool,
    /// `reverseText` (default `false`): suffix first.
    pub reverse_text: bool,
}

impl CpsData {
    /// Lunar's defaults with both counters.
    pub fn new(left: i32, right: i32) -> Self {
        Self {
            left,
            right,
            show_text: true,
            ..Self::default()
        }
    }
}

/// Coordinates element inputs (`lihnjxamuuxrmj$orihotrmwehchv`).
#[derive(Debug, Clone, PartialEq)]
pub struct CoordsData {
    /// Player X.
    pub x: f64,
    /// Player bounding-box minimum Y.
    pub y: f64,
    /// Player Z.
    pub z: f64,
    /// `(unculled, maximum)` render chunk counts, the `C:` value.
    pub chunks: Option<(i32, i32)>,
    /// Biome display name.
    pub biome: Option<String>,
    /// Player yaw in degrees.
    pub yaw: Option<f32>,
    /// `decimalPlaces` (default `2`, range `0..=10`).
    pub decimal_places: u8,
    /// `decimalCoordinates` (default `false`): decimals instead of whole numbers.
    pub show_decimals: bool,
    /// `showLabel` (default `true`): draw `X: ` beside the number.
    pub show_labels: bool,
    /// `mode == HORIZONTAL` (default is `VERTICAL`).
    pub horizontal: bool,
    /// `background` (default `true`); horizontal mode wraps the values in
    /// parentheses when it is off.
    pub background: bool,
    /// Show the X child.
    pub show_x: bool,
    /// Show the Y child.
    pub show_y: bool,
    /// Show the Z child.
    pub show_z: bool,
    /// Show the chunk child.
    pub show_chunks: bool,
    /// Show the biome child (vertical mode only, as in Lunar).
    pub show_biome: bool,
    /// Show the direction child.
    pub show_direction: bool,
    /// `directionAffect` (default `true`): append `+`/`-` to the matching axis.
    pub direction_affect: bool,
}

impl Default for CoordsData {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            chunks: None,
            biome: None,
            yaw: None,
            decimal_places: 2,
            show_decimals: false,
            show_labels: true,
            horizontal: false,
            background: true,
            show_x: true,
            show_y: true,
            show_z: true,
            show_chunks: false,
            show_biome: false,
            show_direction: true,
            direction_affect: true,
        }
    }
}

/// Ping element inputs (`tqtvufchfjvpzy$lozxwlnjkjcgta`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingData {
    /// Ping in milliseconds; a negative value renders as `...`.
    pub ping: i32,
    /// `brackets` (default `true`), drawn only when there is no background.
    pub brackets: bool,
    /// `background` (default `true`).
    pub background: bool,
    /// Optional `Ping: ` prefix text.
    pub prefix: Option<String>,
    /// `pingShowMs` (default `true`): append ` ms`.
    pub show_ms: bool,
    /// `iconMode` (default `false`): draw the five ping bars.
    pub show_icon: bool,
}

impl Default for PingData {
    fn default() -> Self {
        Self {
            ping: -1,
            brackets: true,
            background: true,
            prefix: None,
            show_ms: true,
            show_icon: false,
        }
    }
}

/// One active potion effect (`nyspplrifsdhsj`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PotionEffect {
    /// Display name, already localised.
    pub name: String,
    /// Zero-based amplifier: `1` prints `II`.
    pub amplifier: i32,
    /// Remaining duration in ticks (20 ticks = 1 s).
    pub duration_ticks: f32,
    /// Maximum duration in ticks, for the bar.
    pub max_duration_ticks: f32,
    /// `effectName` (default `true`).
    pub show_name: bool,
    /// `effectAmplifier` (default `true`).
    pub show_amplifier: bool,
    /// `effectDuration` (default `true`).
    pub show_duration: bool,
    /// Exact words form (`1m 5s`) instead of the vanilla `m:ss`.
    pub show_exact_duration: bool,
    /// `uppercaseName` (default `false`).
    pub uppercase_name: bool,
    /// The effect has an icon.
    pub has_icon: bool,
    /// Duration is infinite (`**:**`).
    pub infinite: bool,
}

impl PotionEffect {
    /// A normal effect with Lunar's default flags.
    pub fn new(name: impl Into<String>, amplifier: i32, duration_ticks: f32) -> Self {
        Self {
            name: name.into(),
            amplifier,
            duration_ticks,
            max_duration_ticks: duration_ticks.max(0.0),
            show_name: true,
            show_amplifier: true,
            show_duration: true,
            ..Self::default()
        }
    }
}

/// How the armour durability value is printed (`fengyvcmzbquwl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ArmourTextMode {
    /// Remaining durability, optionally `remaining/max`.
    #[default]
    Value,
    /// Remaining durability as a percentage.
    Percent,
    /// No durability text.
    None,
}

/// One armour item (`surngnqnkwokep`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArmourItem {
    /// Slot the item came from.
    pub slot: ArmourSlot,
    /// Item display name, drawn when `show_name`.
    pub name: String,
    /// Remaining durability.
    pub remaining: i32,
    /// Maximum durability.
    pub max: i32,
    /// How to print the durability.
    pub text_mode: ArmourTextMode,
    /// Append `/max` in value mode.
    pub show_max: bool,
    /// Draw the item name.
    pub show_name_text: bool,
}

impl ArmourItem {
    /// Remaining durability as a whole percentage (`remaining * 100 / max`).
    pub fn percent(&self) -> i32 {
        if self.max <= 0 {
            return 0;
        }
        (self.remaining as i64 * 100 / self.max as i64) as i32
    }
}

/// One scoreboard sidebar row (`ffjovyhlypizta`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScoreRow {
    /// Formatted player name.
    pub name: String,
    /// Score points.
    pub score: i32,
}

/// Scoreboard element inputs (`gtsytwlbifmrwl$rwhugammruexzt`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScoreboardData {
    /// Objective display name.
    pub title: String,
    /// Rows in scoreboard order (highest first, as the game returns them).
    pub rows: Vec<ScoreRow>,
    /// The `numbers` option: draw the score at the right edge.
    pub show_numbers: bool,
}

/// One team-view marker (`iwjenyegsuypqh`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TeamMember {
    /// Display name; empty when the marker has no name.
    pub name: String,
    /// Distance in metres for waypoint markers; players have none.
    pub distance_m: Option<f32>,
}

/// One chat message. Lunar's chat element body is not in the corpus slice, so
/// the formatter does not render these.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatMessage {
    /// Message text.
    pub text: String,
    /// Pre-formatted timestamp, when one was attached.
    pub timestamp: Option<String>,
}

/// Clock element inputs (`deipurofucbldj`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClockData {
    /// Hour, `0..=23`.
    pub hour: u32,
    /// Minute, `0..=59`.
    pub minute: u32,
    /// `militaryTime` (default `false`): `HH:mm`.
    pub military_time: bool,
    /// `showAmPm` (default `true`): `h:mm a`.
    pub show_am_pm: bool,
}

/// How the memory element prints usage (`laknxiqlghfuah`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MemoryMode {
    /// Used percentage.
    #[default]
    Percentage,
    /// `used/max MB`.
    Megabytes,
    /// `used/max GB`.
    Gigabytes,
}

/// Memory element inputs (`ipqrrawvbattdd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemoryData {
    /// Heap in use.
    pub used_bytes: i64,
    /// Maximum heap.
    pub max_bytes: i64,
    /// Display mode.
    pub mode: MemoryMode,
}

/// Day counter inputs (`fntrqpthpnokmz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DayData {
    /// World day number.
    pub day: i64,
}

/// Potion counter inputs (`csekznvvpuoprp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PotionCountData {
    /// Number of potions (or soups) held.
    pub count: i32,
    /// Count mushroom stew instead of potions.
    pub soup: bool,
}

/// The formats `PLAYTIME` can use (`ldvhczisnoezzu` / `rgericqdjxbzbz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlaytimeFormat {
    /// `12:34:56` - `%d:%02d:%02d` over hours, minutes, seconds.
    #[default]
    Default,
    /// `12:34` - hours and minutes.
    Compact1,
    /// `12:34:56.789` - hours, minutes, seconds, milliseconds.
    Compact2,
    /// `12:34:56:789` - hours, minutes, seconds, milliseconds with a colon.
    Compact3,
    /// `12 : 34 : 56`.
    Spread1,
    /// `12 : 34`.
    Spread2,
    /// `12 : 34 : 56 . 789`.
    Spread3,
    /// `12 : 34 : 56 : 789`.
    Spread4,
    /// `12h 34m`.
    Easy1,
    /// `12h 34m 56s`.
    Easy2,
    /// `12h 34m 56s 789ms`.
    Easy3,
    /// `123.456s`.
    Stopwatch,
    /// `12345ms`.
    Milliseconds,
}

/// The rounding used by `MOMENTUM` (`aurvvmkigwikhh`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VelocityRounding {
    /// `#` - whole number.
    Nearest,
    /// `#.#` - Lunar's default.
    #[default]
    Decimal1,
    /// `#.##`.
    Decimal2,
    /// `#.###`.
    Decimal3,
}

impl VelocityRounding {
    /// Maximum fraction digits for this rounding.
    pub const fn max_fraction_digits(self) -> usize {
        match self {
            Self::Nearest => 0,
            Self::Decimal1 => 1,
            Self::Decimal2 => 2,
            Self::Decimal3 => 3,
        }
    }
}

/// Playtime element inputs (`hjdcssvcitguxt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlaytimeData {
    /// Elapsed session time in milliseconds.
    pub elapsed_ms: i64,
    /// Selected display format.
    pub format: PlaytimeFormat,
}

/// Momentum element inputs (`jaorpxkscswdnj`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VelocityData {
    /// Speed in blocks per second.
    pub speed: f64,
    /// Selected rounding.
    pub rounding: VelocityRounding,
}

/// Reach display inputs (`ycmnnbdinlrmdb`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReachData {
    /// Last hit distance in blocks.
    pub distance: f64,
    /// `reverseOrder`: `Blocks: ` before the number.
    pub reverse_order: bool,
    /// `hideZero`: hide the element when the distance is zero.
    pub hide_zero: bool,
}

/// Combo counter inputs (`taikdofidwjfgo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ComboData {
    /// Current combo length.
    pub combo: u32,
}

/// Server address inputs (`xkmxrkjpxbrgyt`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerAddressData {
    /// Server IP, domain, or `username's World`.
    pub address: String,
    /// Wrap the address in brackets (Lunar does this with no background).
    pub brackets: bool,
    /// Draw the server icon.
    pub show_icon: bool,
}

/// Keystrokes element inputs (`qbktdjeawytlvh`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeystrokesData {
    /// One entry per key box.
    pub keys: Vec<KeyState>,
}

/// One frame of HUD state.
///
/// Every field is optional except the list fields, which are empty when there
/// is nothing to show. The formatter reads only the fields its element needs,
/// so a caller can fill one element's record and leave the rest default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HudData {
    /// FPS element.
    pub fps: Option<FpsData>,
    /// CPS element.
    pub cps: Option<CpsData>,
    /// Coordinates element.
    pub coords: Option<CoordsData>,
    /// Ping element.
    pub ping: Option<PingData>,
    /// Active potion effects.
    pub potions: Vec<PotionEffect>,
    /// Armour items.
    pub armour: Vec<ArmourItem>,
    /// Scoreboard sidebar.
    pub scoreboard: Option<ScoreboardData>,
    /// Team-view markers.
    pub team: Vec<TeamMember>,
    /// Chat messages.
    pub chat: Vec<ChatMessage>,
    /// Clock element.
    pub clock: Option<ClockData>,
    /// Memory element.
    pub memory: Option<MemoryData>,
    /// Day counter element.
    pub day: Option<DayData>,
    /// Potion counter element.
    pub potion_count: Option<PotionCountData>,
    /// Playtime element.
    pub playtime: Option<PlaytimeData>,
    /// Momentum element.
    pub velocity: Option<VelocityData>,
    /// Reach display element.
    pub reach: Option<ReachData>,
    /// Combo counter element.
    pub combo: Option<ComboData>,
    /// Server address element.
    pub server_address: Option<ServerAddressData>,
    /// Keystrokes element.
    pub keystrokes: Option<KeystrokesData>,
    /// Current FOV in degrees.
    pub fov: Option<f32>,
}
