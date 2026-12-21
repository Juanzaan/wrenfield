//! Per-element format specification.
//!
//! Each [`ElementId`] carries the Lunar module id, the corpus class the format
//! was recovered from, the option fields that change the text, the literal
//! pieces the element emits, and how complete the recovery is. The specs are
//! the contract the formatter in [`super::format`] implements and the tests
//! assert against.

use std::fmt;

/// One HUD element this crate models.
///
/// The ids are our module ids (`fps`, `armor-status`, ...), matching
/// `crates/ojbs-core/src/modules.rs`; [`ElementId::lunar_id`] is Lunar's own
/// uppercase module id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ElementId {
    /// Frames per second.
    #[default]
    Fps,
    /// Clicks per second.
    Cps,
    /// Player position, chunks, biome and facing.
    Coordinates,
    /// Latency and ping bars.
    Ping,
    /// Active potion effects.
    PotionEffects,
    /// Armour durability.
    ArmourStatus,
    /// Server sidebar.
    Scoreboard,
    /// Local time.
    Clock,
    /// Heap usage.
    Memory,
    /// World day.
    DayCounter,
    /// Potion count.
    PotionCounter,
    /// Session timer.
    Playtime,
    /// Movement speed.
    Momentum,
    /// Last hit distance.
    ReachDisplay,
    /// Hit combo.
    Combo,
    /// Connected server address.
    ServerAddress,
    /// WASD and mouse key boxes.
    Keystrokes,
    /// Team-view markers.
    TeamView,
    /// Chat overlay.
    Chat,
    /// Field of view.
    Fov,
}

impl ElementId {
    /// Every modelled element, in registry order.
    pub const ALL: [ElementId; 20] = [
        ElementId::Fps,
        ElementId::Cps,
        ElementId::Coordinates,
        ElementId::Ping,
        ElementId::PotionEffects,
        ElementId::ArmourStatus,
        ElementId::Scoreboard,
        ElementId::Clock,
        ElementId::Memory,
        ElementId::DayCounter,
        ElementId::PotionCounter,
        ElementId::Playtime,
        ElementId::Momentum,
        ElementId::ReachDisplay,
        ElementId::Combo,
        ElementId::ServerAddress,
        ElementId::Keystrokes,
        ElementId::TeamView,
        ElementId::Chat,
        ElementId::Fov,
    ];

    /// Our module id (`fps`, `armor-status`, ...).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fps => "fps",
            Self::Cps => "cps",
            Self::Coordinates => "coordinates",
            Self::Ping => "ping",
            Self::PotionEffects => "potion-effects",
            Self::ArmourStatus => "armor-status",
            Self::Scoreboard => "scoreboard",
            Self::Clock => "clock",
            Self::Memory => "memory",
            Self::DayCounter => "day-counter",
            Self::PotionCounter => "potion-counter",
            Self::Playtime => "playtime",
            Self::Momentum => "momentum",
            Self::ReachDisplay => "reach",
            Self::Combo => "combo",
            Self::ServerAddress => "server-address",
            Self::Keystrokes => "keystrokes",
            Self::TeamView => "teamview",
            Self::Chat => "chat",
            Self::Fov => "fov",
        }
    }

    /// Lunar's module id (`FPS`, `ARMORSTATUS`, ...).
    pub const fn lunar_id(self) -> &'static str {
        match self {
            Self::Fps => "FPS",
            Self::Cps => "CPS",
            Self::Coordinates => "COORDINATES",
            Self::Ping => "PING",
            Self::PotionEffects => "POTION_EFFECTS",
            Self::ArmourStatus => "ARMORSTATUS",
            Self::Scoreboard => "SCOREBOARD",
            Self::Clock => "CLOCK",
            Self::Memory => "MEMORY",
            Self::DayCounter => "DAY_COUNTER",
            Self::PotionCounter => "POTION_COUNTER",
            Self::Playtime => "PLAYTIME",
            Self::Momentum => "MOMENTUM",
            Self::ReachDisplay => "REACH_DISPLAY",
            Self::Combo => "COMBO",
            Self::ServerAddress => "SERVER_ADDRESS",
            Self::Keystrokes => "KEYSTROKES",
            Self::TeamView => "TEAM_VIEW",
            Self::Chat => "CHAT",
            Self::Fov => "FOV",
        }
    }

    /// The format specification for this element.
    pub const fn spec(self) -> ElementSpec {
        match self {
            Self::Fps => FPS,
            Self::Cps => CPS,
            Self::Coordinates => COORDINATES,
            Self::Ping => PING,
            Self::PotionEffects => POTION_EFFECTS,
            Self::ArmourStatus => ARMOUR_STATUS,
            Self::Scoreboard => SCOREBOARD,
            Self::Clock => CLOCK,
            Self::Memory => MEMORY,
            Self::DayCounter => DAY_COUNTER,
            Self::PotionCounter => POTION_COUNTER,
            Self::Playtime => PLAYTIME,
            Self::Momentum => MOMENTUM,
            Self::ReachDisplay => REACH_DISPLAY,
            Self::Combo => COMBO,
            Self::ServerAddress => SERVER_ADDRESS,
            Self::Keystrokes => KEYSTROKES,
            Self::TeamView => TEAM_VIEW,
            Self::Chat => CHAT,
            Self::Fov => FOV,
        }
    }
}

impl fmt::Display for ElementId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The specification for `id`; same as [`ElementId::spec`].
pub const fn spec(id: ElementId) -> ElementSpec {
    id.spec()
}

/// How much of an element's content the corpus yielded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentStatus {
    /// Every text piece is recovered and the formatter renders it.
    Recovered,
    /// The main pieces are recovered; layout or a minor piece is not.
    Partial,
    /// The draw body is not in this corpus slice, so the formatter returns
    /// `None` instead of inventing a format.
    Unreachable,
}

impl ContentStatus {
    /// Short lowercase id.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Recovered => "recovered",
            Self::Partial => "partial",
            Self::Unreachable => "unreachable",
        }
    }
}

/// What one element prints and which options change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementSpec {
    /// The element.
    pub id: ElementId,
    /// Lunar class and method/field the format came from.
    pub source: &'static str,
    /// Option ids the element reads.
    pub fields: &'static [&'static str],
    /// Literal text pieces the element emits, in source order. `$0` is a
    /// language placeholder, `<...>` is a computed value.
    pub pieces: &'static [&'static str],
    /// Recovery completeness.
    pub status: ContentStatus,
}

/// Every element's specification, in [`ElementId::ALL`] order.
pub const SPECS: [ElementSpec; 20] = [
    FPS,
    CPS,
    COORDINATES,
    PING,
    POTION_EFFECTS,
    ARMOUR_STATUS,
    SCOREBOARD,
    CLOCK,
    MEMORY,
    DAY_COUNTER,
    POTION_COUNTER,
    PLAYTIME,
    MOMENTUM,
    REACH_DISPLAY,
    COMBO,
    SERVER_ADDRESS,
    KEYSTROKES,
    TEAM_VIEW,
    CHAT,
    FOV,
];

pub const FPS: ElementSpec = ElementSpec {
    id: ElementId::Fps,
    source: "ilsmdzftggkrtu#hadjrtjisvdgqk#getDisplayText",
    fields: &["showFPSText", "reverseOrder"],
    pieces: &["$0 FPS", "FPS: $0", "$0"],
    status: ContentStatus::Recovered,
};

pub const CPS: ElementSpec = ElementSpec {
    id: ElementId::Cps,
    source: "synckasigeeemw#wjmcbencrjuuwo$msevhooihvhnsd#abtnhyyxfufnce",
    fields: &[
        "rightClick",
        "showCPSText",
        "reverseText",
        "ignoreCancelledClicks",
        "lineColor",
    ],
    pieces: &["<left>", "<right>", "  ", " ", "CPS"],
    status: ContentStatus::Recovered,
};

pub const COORDINATES: ElementSpec = ElementSpec {
    id: ElementId::Coordinates,
    source: "ejoyfeojgbrsmp#lihnjxamuuxrmj$orihotrmwehchv#akboiyxvoozonj",
    fields: &[
        "mode",
        "textShadow",
        "background",
        "border",
        "borderThickness",
        "backgroundColor",
        "borderColor",
        "copyCoords",
        "moveChildrenIndividually",
        "decimalCoordinates",
        "decimalPlaces",
    ],
    pieces: &[
        "X: ",
        "Y: ",
        "Z: ",
        "C: ",
        "Biome: ",
        ", ",
        "(",
        ")",
        " (-)",
        " (+)",
        "N",
        "NE",
        "E",
        "SE",
        "S",
        "SW",
        "W",
        "NW",
    ],
    status: ContentStatus::Recovered,
};

pub const PING: ElementSpec = ElementSpec {
    id: ElementId::Ping,
    source: "phthzboijltadx#tqtvufchfjvpzy$lozxwlnjkjcgta#medjksdegoufvr",
    fields: &[
        "pingIconColor",
        "pingIconBackgroundColor",
        "background",
        "brackets",
        "staticBackgroundWidth",
        "staticBackgroundHeight",
        "backgroundWidth",
        "backgroundHeight",
        "border",
        "textShadow",
        "iconShadow",
        "overridePingTextColor",
        "pingPrefixColor",
        "pingTextColor",
        "backgroundColor",
        "bracketColor",
        "borderColor",
        "borderThickness",
        "iconMode",
        "dynamicIconColor",
    ],
    pieces: &["...", " ms", "[", "]", "Ping: "],
    status: ContentStatus::Recovered,
};

pub const POTION_EFFECTS: ElementSpec = ElementSpec {
    id: ElementId::PotionEffects,
    source: "mcqgaalqtllgbd#zlxivioiwjqwss#rvgueneacwreng / #mjlzqbwmorfdxi#chuqtdegiaoopn",
    fields: &[
        "background",
        "textShadow",
        "borderThickness",
        "backgroundColor",
        "borderColor",
        "effectName",
        "effectDuration",
        "effectAmplifier",
        "potionBlink",
        "blinkDuration",
    ],
    pieces: &[
        "<effect name>",
        " ",
        "II",
        "III",
        "IV",
        "V",
        "VI",
        "VII",
        "VIII",
        "IX",
        "X",
        "**:**",
        "<m:ss>",
        "<1m 5s>",
    ],
    status: ContentStatus::Recovered,
};

pub const ARMOUR_STATUS: ElementSpec = ElementSpec {
    id: ElementId::ArmourStatus,
    source: "ogfqushcdmvqdh#surngnqnkwokep#tiiqppqynzbbxq",
    fields: &[
        "itemCount",
        "itemName",
        "damageOverlay",
        "background",
        "border",
        "vanillaMode",
        "hotbarAnchor",
    ],
    pieces: &["<remaining>", "/", "<max>", "%"],
    status: ContentStatus::Recovered,
};

pub const SCOREBOARD: ElementSpec = ElementSpec {
    id: ElementId::Scoreboard,
    source: "giltpdfyoaucdx#gtsytwlbifmrwl$rwhugammruexzt#medjksdegoufvr",
    fields: &[
        "numbers",
        "hideScoreboard",
        "textShadow",
        "backgroundColor",
        "headerColor",
        "border",
        "borderColor",
        "borderThickness",
        "lockToVanillaPosition",
        "toggleHideScoreboard",
        "displayToggleMessage",
    ],
    pieces: &["<title>", "<name>", "<score>"],
    status: ContentStatus::Recovered,
};

pub const CLOCK: ElementSpec = ElementSpec {
    id: ElementId::Clock,
    source: "jzgzmfwljrgbaq#deipurofucbldj#trlgynahomugkx",
    fields: &["militaryTime", "showAmPm"],
    pieces: &["HH:mm", "h:mm a", "h:mm"],
    status: ContentStatus::Recovered,
};

pub const MEMORY: ElementSpec = ElementSpec {
    id: ElementId::Memory,
    source: "nhaqkwuvqwyubv#mgrcfmypzbujdx$ipqrrawvbattdd#abtnhyyxfufnce",
    fields: &["displayMode", "colorBasedOnUsage", "lowMemColor", "medMemColor", "highMemColor"],
    pieces: &["Mem: ", "%", " MB", " GB", "/"],
    status: ContentStatus::Recovered,
};

pub const DAY_COUNTER: ElementSpec = ElementSpec {
    id: ElementId::DayCounter,
    source: "lobxkaimrkmfyh#atxgmroisokfuu$fntrqpthpnokmz#abtnhyyxfufnce",
    fields: &["useWorldType"],
    pieces: &["$0 Day", "$0 Days"],
    status: ContentStatus::Recovered,
};

pub const POTION_COUNTER: ElementSpec = ElementSpec {
    id: ElementId::PotionCounter,
    source: "bpuoycnxvfixlo#zmsfqqerbmjmfo$csekznvvpuoprp#abtnhyyxfufnce",
    fields: &["potionCounter"],
    pieces: &[" pot", " pots", " soup", " soups"],
    status: ContentStatus::Recovered,
};

pub const PLAYTIME: ElementSpec = ElementSpec {
    id: ElementId::Playtime,
    source: "akrabeoqhgqqls#hjdcssvcitguxt / fftjrqifrrnigb$rgericqdjxbzbz",
    fields: &["timeDisplayOption"],
    pieces: &[
        "%d:%02d:%02d",
        "%d:%02d",
        "%d:%02d:%02d.%03d",
        "%d:%02d:%02d:%03d",
        "%d : %02d : %02d",
        "%d : %02d",
        "%d : %02d : %02d . %03d",
        "%d : %02d : %02d : %03d",
        "%dh %02dm",
        "%dh %02dm %02ds",
        "%dh %02dm %02ds %03dms",
        "%d.%03ds",
        "%dms",
    ],
    status: ContentStatus::Recovered,
};

pub const MOMENTUM: ElementSpec = ElementSpec {
    id: ElementId::Momentum,
    source: "bsdlglkvwlpncv#eqktphddpwkbqg#jaorpxkscswdnj",
    fields: &["useGroundSpeed", "useAverageVelocity", "averagingPeriod", "rounding"],
    pieces: &["<value> m/s"],
    status: ContentStatus::Recovered,
};

pub const REACH_DISPLAY: ElementSpec = ElementSpec {
    id: ElementId::ReachDisplay,
    source: "ikyhayuwskuacp#ycmnnbdinlrmdb#supplier",
    fields: &["reverseOrder", "hideZero", "highlightAttackablePlayers", "highlightColor"],
    pieces: &["<value> blocks", "Blocks: <value>"],
    status: ContentStatus::Recovered,
};

pub const COMBO: ElementSpec = ElementSpec {
    id: ElementId::Combo,
    source: "sptyvufvqlakkf#taikdofidwjfgo#supplier",
    fields: &[],
    pieces: &["$0 Combo", "No Combo"],
    status: ContentStatus::Recovered,
};

pub const SERVER_ADDRESS: ElementSpec = ElementSpec {
    id: ElementId::ServerAddress,
    source: "kevyywnskfndlr#ebukhhqzgxfotw$xkmxrkjpxbrgyt",
    fields: &["serverIcon"],
    pieces: &["<address>", "<username>'s World", "[", "]"],
    status: ContentStatus::Recovered,
};

pub const KEYSTROKES: ElementSpec = ElementSpec {
    id: ElementId::Keystrokes,
    source: "mcbprrhorsyjvs#qbktdjeawytlvh / wopwowcpwtdbjs",
    fields: &[
        "keyStrokesMovement",
        "keyStrokesSpacebar",
        "keyStrokesClicks",
        "mode",
        "boxSize",
        "borderThickness",
        "backgroundColor",
        "backgroundPressedColor",
        "textColor",
        "textPressedColor",
    ],
    pieces: &["W", "A", "S", "D", "SPACE", "LMB", "RMB", "MOUSE"],
    status: ContentStatus::Partial,
};

pub const TEAM_VIEW: ElementSpec = ElementSpec {
    id: ElementId::TeamView,
    source: "sbmhhurucwazbr#iwjenyegsuypqh#wdebywiiotfkba",
    fields: &[
        "apolloTeams",
        "teamviewHypixel",
        "hypixelTeamColor",
        "hypixelPartyColor",
    ],
    pieces: &["<name>", "(<distance>m)"],
    status: ContentStatus::Partial,
};

pub const CHAT: ElementSpec = ElementSpec {
    id: ElementId::Chat,
    source: "iuribgnvrjlohh",
    fields: &[
        "chatShadow",
        "unlimitedChat",
        "smoothChat",
        "chatBackgroundOpacity",
        "inputFieldOpacity",
        "chatHeads",
        "stackMessages",
        "messageTimestamps",
        "showBrackets",
        "twelveHourClock",
        "timestampItalics",
        "chatTabsRememberTab",
        "chatPopupsMaxShown",
        "chatPopupsDurationSeconds",
    ],
    pieces: &[],
    status: ContentStatus::Unreachable,
};

pub const FOV: ElementSpec = ElementSpec {
    id: ElementId::Fov,
    source: "gxkoyhklezuosf#ugdhzfyyddozku",
    fields: &[
        "staticFOV",
        "defaultFov",
        "smoothFov",
        "dynamicFlying",
        "flyingFov",
        "dynamicEffects",
        "dynamicSprint",
        "dynamicBow",
    ],
    pieces: &[],
    status: ContentStatus::Unreachable,
};
