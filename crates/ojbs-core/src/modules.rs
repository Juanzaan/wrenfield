//! Module registry. One entry per module the client menus declare; config defaults are
//! generated from these, so adding a module here is enough for it to appear in
//! `default_config()` and hotkey scans.
//!
//! The registry has two layers: the HUD modules this client implements
//! (`implemented: true`), and one inert row per Lunar/Apollo catalog mod that is not
//! implemented yet (`implemented: false`). `lunar_id` bridges a row to the catalogs
//! under `research/apollo/` (`mod-options-full.json` from the Apollo docs and
//! `mod-options-reversal.json` from the Reversal harvest); see the mapping rules above
//! [`REGISTRY`].

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::mods_spec::{ModCatalog, ModSpec};

// The generated option table lives at `src/module_options.rs`; the `#[path]`
// keeps it a child of this module without a second declaration in `lib.rs`.
#[path = "module_options.rs"]
pub mod module_options;

/// Where a module sits relative to the game's client area. `dx`/`dy` always point inward
/// (positive `dx` on a right anchor moves left), so a layout survives resolution changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Hud,
    Gameplay,
    Misc,
}

pub struct ModuleDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: Category,
    pub default_enabled: bool,
    /// Empty means "no hotkey".
    pub default_keybind: &'static str,
    pub default_anchor: Anchor,
    pub default_dx: i32,
    pub default_dy: i32,
    /// Module-specific options; values are stored as strings and parsed by the consumer.
    pub default_options: &'static [(&'static str, &'static str)],
    /// True when the HUD has a draw/update path for this id. Inert rows are still
    /// declared so menus, config and coverage see the whole Lunar surface.
    pub implemented: bool,
    /// Lunar/Apollo catalog id this row corresponds to, or empty when the HUD module
    /// has no catalog twin. Kept in the catalog's own spelling; `id` is the mapped one.
    pub lunar_id: &'static str,
}

impl ModuleDef {
    /// Option specs generated from the Lunar catalogs for this module id.
    ///
    /// Empty when the module has no options. The table is
    /// [`module_options::module_options`]; `default_options` above stays the HUD's
    /// own hand-written defaults.
    pub const fn options(&self) -> &'static [crate::options::ConstOptionSpec] {
        module_options::module_options(self.id)
    }
}

/// Builds an inert catalog row: declared on the menu surface, not drawn yet.
///
/// Every default is the "off and out of the way" value, so a catalog row can never
/// turn itself on or collide with a HUD layout:
/// `default_enabled: false`, empty keybind, [`Anchor::TopLeft`], `dx`/`dy` 0, no options.
const fn lunar_mod(
    lunar_id: &'static str,
    name: &'static str,
    description: &'static str,
    category: Category,
) -> ModuleDef {
    ModuleDef {
        id: lunar_id,
        name,
        description,
        category,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[],
        implemented: false,
        lunar_id,
    }
}

/// Words that mark a catalog mod as drawing an on-screen element.
const HUD_WORDS: &[&str] = &[
    "hud",
    "display",
    "overlay",
    "indicator",
    "counter",
    "crosshair",
    "scoreboard",
    "tab",
    "chat",
    "minimap",
    "nametag",
    "tooltip",
    "title",
    "timer",
    "stopwatch",
    "debug",
    "cooldown",
    "preview",
    "angle",
    "bar",
    "subtitle",
    "marker",
    "waypoint",
    "locator",
    "screenshot",
    "track",
];

/// Heuristic category for a catalog mod, applied when generating catalog rows:
/// [`Category::Hud`] when the display name or description mentions an on-screen
/// element (a word in [`HUD_WORDS`], prefix-matched so "Displays" and "Markers"
/// count), [`Category::Gameplay`] otherwise. The catalog carries no category field,
/// so the name and description are the only signal available.
pub fn catalog_category(spec: &ModSpec) -> Category {
    let mut text = String::from(spec.name.as_str());
    text.push(' ');
    if let Some(description) = &spec.description {
        text.push_str(description);
    }
    let hud = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_ascii_lowercase)
        .any(|token| HUD_WORDS.iter().any(|word| token.starts_with(*word)));
    if hud {
        Category::Hud
    } else {
        Category::Gameplay
    }
}

/// Every module the client surfaces, HUD and catalog alike.
///
/// The first block is the implemented HUD modules (`implemented: true`). The second
/// block is one row per catalog mod not already covered by the first block. Two
/// catalogs feed it, deduplicated by id:
///
/// - `research/apollo/mod-options-full.json` - the Apollo docs extract.
/// - `research/apollo/mod-options-reversal.json` - the player-facing subset of the
///   Reversal harvest (`research/data/lunar-reversal-modules.json`), with ids mapped
///   to this file's convention: lowercase, separators removed (`ATTACK_INDICATOR` ->
///   `attackindicator`). Debug/dev tools, internal HUD elements and handlers, and
///   repeated ids are left out; the skip list lives next to the reversal tests below.
///
/// Rules used to generate the catalog rows:
///
/// - `id`: the catalog id lowercased with `_` replaced by `-`. Every current catalog
///   id is already lowercase alphanumeric, so `id == lunar_id` today; `lunar_id`
///   always keeps the catalog's own spelling.
/// - Coverage: a catalog mod is already covered when its id or display name matches a
///   HUD id case-insensitively with separators removed (the same rule as
///   [`ModCatalog::hud_registry_overlap`]). Those mods do not get a second row; their
///   HUD row carries the catalog id in `lunar_id` instead.
/// - `name`/`description`: the catalog display name and description, the description
///   cut to at most 96 chars with a trailing `...` when it was longer, and
///   `"Lunar mod: <name>."` when the catalog has no description.
/// - `category`: [`catalog_category`]; all other defaults come from [`lunar_mod`].
///
/// Regenerate the block when either catalog changes; the coverage tests fail loudly
/// until it is back in sync.
///
/// HUD anchor/offset/enabled defaults mirror Lunar's constructors and are shared with
/// `java/ojbs-helper`'s `hudApplyDefaults`/`lunarEnabled` block. Single source:
/// `research/data/lunar-hud-defaults.json`. Update the JSON first, then both consumers;
/// `hud_defaults_match_lunar_json` below fails when this registry drifts from it.
pub const REGISTRY: &[ModuleDef] = &[
    ModuleDef {
        id: "watermark",
        name: "Watermark",
        description: "Client name badge in the corner.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 14,
        default_options: &[("text", "ojbs")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "clock",
        name: "Clock",
        description: "Local time display.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("use24h", "false")],
        implemented: true,
        lunar_id: "clock",
    },
    ModuleDef {
        id: "cps",
        name: "CPS",
        description: "Left and right clicks per second.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "F7",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[],
        implemented: true,
        lunar_id: "cps",
    },
    ModuleDef {
        id: "keystrokes",
        name: "Keystrokes",
        description: "WASD, space, LMB/RMB boxes with live CPS.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "F6",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[],
        implemented: true,
        lunar_id: "keystrokes",
    },
    ModuleDef {
        id: "coordinates",
        name: "Coordinates",
        description: "Player XYZ and chunk coordinates from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true"), ("labels", "true")],
        implemented: true,
        lunar_id: "coordinates",
    },
    ModuleDef {
        id: "direction",
        name: "Direction",
        description: "Facing compass direction and yaw/pitch from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "fps",
        name: "FPS",
        description: "Frames per second reported by the game client.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "fps",
    },
    ModuleDef {
        id: "ping",
        name: "Ping",
        description: "Latency to the connected server, in milliseconds.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "ping",
    },
    ModuleDef {
        id: "armor-status",
        name: "Armor Status",
        description: "Percentage of armor slots filled from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "armorstatus",
    },
    ModuleDef {
        id: "potion-effects",
        name: "Potion Effects",
        description: "Active potion effects with amplifier and remaining time.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::Center,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true"), ("textShadow", "true")],
        implemented: true,
        lunar_id: "potioneffects",
    },
    ModuleDef {
        id: "saturation",
        name: "Saturation",
        description: "Saturation and food level from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "saturation",
    },
    ModuleDef {
        id: "potion-counter",
        name: "Potion Counter",
        description: "Number of active potion effects.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 62,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "potioncounter",
    },
    ModuleDef {
        id: "day-counter",
        name: "Day Counter",
        description: "Current in-game day number.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "daycounter",
    },
    ModuleDef {
        id: "server-address",
        name: "Server Address",
        description: "Address of the connected multiplayer server.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "serveraddress",
    },
    ModuleDef {
        id: "memory",
        name: "Memory",
        description: "JVM heap usage reported by the game process.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "memory",
    },
    ModuleDef {
        id: "playtime",
        name: "Playtime",
        description: "Time spent in a world this HUD session.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "playtime",
    },
    ModuleDef {
        id: "velocity",
        name: "Velocity",
        description: "Horizontal speed in blocks per second from the player's motion.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 56,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "reach",
        name: "Reach",
        description: "Last attack reach in blocks, or -- when no hit was recorded.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "scoreboard",
        name: "Scoreboard",
        description: "Server scoreboard sidebar title and lines.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::Center,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true"), ("textShadow", "true")],
        implemented: true,
        lunar_id: "scoreboard",
    },
    ModuleDef {
        id: "staff_list",
        name: "Staff List",
        description: "Visible tab-list players with a configurable panel title.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 160,
        default_options: &[("background", "true"), ("title", "Staff List")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "item_counter",
        name: "Item Counter",
        description: "Held item display name and stack size.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 0,
        default_dy: 0,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "itemcounter",
    },
    ModuleDef {
        id: "xp_bar",
        name: "XP Bar",
        description: "Experience progress bar with the current level.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 152,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "food_bar",
        name: "Food Bar",
        description: "Food level bar from the live game state.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 184,
        default_options: &[("background", "true")],
        implemented: true,
        lunar_id: "",
    },
    lunar_mod("2ditems", "2D Items", "Render blocks and items in a 2D perspective or with sprites.", Category::Gameplay),
    lunar_mod("3dskins", "3D Skins", "Adds additional depth and detail to player and skull models.", Category::Gameplay),
    lunar_mod("actionbar", "Action Bar", "Allows you to move and scale Minecraft's action bar.", Category::Hud),
    lunar_mod("attackindicator", "Attack Indicator", "Allows you to customize the crosshair attack indicator", Category::Hud),
    lunar_mod("audiosubtitles", "Audio Subtitles", "Allows you to customize Minecraft's audio subtitles, if enabled.", Category::Hud),
    lunar_mod("autotextactions", "Auto Text Actions", "Allows you to set up certain actions to be triggered on received chat messages.", Category::Hud),
    lunar_mod("autotexthotkey", "Auto Text Hot Key", "Allows you to set a key or key combination that will send a command or chat message when pres...", Category::Hud),
    lunar_mod("blockoutline", "Block Outline", "Allows you to customize the outline or add an overlay to the block you are pointing at.", Category::Hud),
    lunar_mod("bossbar", "Boss Bar", "Allows you to hide, move or customize the Minecraft boss bar.", Category::Hud),
    lunar_mod("chat", "Chat", "Customize your chat options to your liking.", Category::Hud),
    lunar_mod("chunkborders", "Chunk Borders", "View the border of the current chunk", Category::Gameplay),
    lunar_mod("colorsaturation", "Color Saturation", "Lunar mod: Color Saturation.", Category::Gameplay),
    lunar_mod("combo", "Combo Counter", "Displays how often you have hit another player within a certain amount of time on the HUD.", Category::Hud),
    lunar_mod("cooldowns", "Cooldowns", "Allows servers to display items or abilities that are on cooldown on the HUD.", Category::Hud),
    lunar_mod("crosshair", "Crosshair", "Replace the default Minecraft crosshair with a customizable crosshair.", Category::Hud),
    lunar_mod("customdroppeditems", "Dropped Item Size", "Lunar mod: Dropped Item Size.", Category::Gameplay),
    lunar_mod("customhelditems", "First Person Items", "Lunar mod: First Person Items.", Category::Gameplay),
    lunar_mod("damagetint", "Damage Tint", "Adds a tint to the screen when you are low on health.", Category::Gameplay),
    lunar_mod("directionhud", "Direction HUD", "Display your cardinal direction on the HUD.", Category::Hud),
    lunar_mod("f3display", "F3 Display", "Allows you to move and customize the F3 Debug Screen.", Category::Hud),
    lunar_mod("fog", "Fog Customizer", "Allows you to adjust the strength of fog for various fog types", Category::Gameplay),
    lunar_mod("fov", "FOV Changer", "Allows you to customize your field of view for different potion or speed states.", Category::Gameplay),
    lunar_mod("freelook", "Freelook", "When activated, allows you to change your camera perspective without rotating your player.", Category::Gameplay),
    lunar_mod("glintcolorizer", "Glint Colorizer", "Customize the color of enchantment glints", Category::Gameplay),
    lunar_mod("guiscale", "GUI Scale", "Allows you to set a custom GUI scale different from the Minecraft settings.", Category::Gameplay),
    lunar_mod("heightlimit", "Height Limit", "Block overlay and HUD display to help you build up to map height limits", Category::Hud),
    lunar_mod("helditemanimations", "Animations", "Customize various held item animations", Category::Gameplay),
    lunar_mod("hitbox", "Hitbox", "Customize the hitbox displayed in F3+B", Category::Hud),
    lunar_mod("hitcolor", "Hit Color", "Changes the color of the damage indicator.", Category::Hud),
    lunar_mod("horsestats", "Horse Stats", "Display the stats of the horse you are riding in the horse's inventory.", Category::Hud),
    lunar_mod("hotbarkeyoverlay", "Hotbar Key Overlay", "Show hotbar slot keybinds in the hotbar", Category::Hud),
    lunar_mod("hurtcam", "Hurt Cam", "Manage the hurt camera shaking animation.", Category::Gameplay),
    lunar_mod("hypixelbedwars", "Hypixel Bedwars", "Various enhancements to assist you when playing Hypixel Bedwars", Category::Gameplay),
    lunar_mod("hypixelmod", "Hypixel Mods", "A collection of mods that directly integrate with the Hypixel server network.", Category::Gameplay),
    lunar_mod("hypixelstats", "Hypixel Stats", "Tracks stats across different Hypixel games.", Category::Hud),
    lunar_mod("hypixeltps", "TPS Hud", "Estimates the server side ticks per second on Hypixel only.", Category::Hud),
    lunar_mod("inventorymod", "Inventory", "A collection of quality of life tweaks for the inventory.", Category::Gameplay),
    lunar_mod("inventorysearch", "Inventory Search", "Adds a search bar to inventories", Category::Hud),
    lunar_mod("itemcustomizer", "Item Customizer", "Allows you to customize the rendering/animation of held and dropped items.", Category::Gameplay),
    lunar_mod("itemdropprotection", "Item Drop Protection", "Prevents specific items from being dropped from the inventory.", Category::Gameplay),
    lunar_mod("itemphysics", "Item Physics", "Replaces ground items with ones that have physics.", Category::Gameplay),
    lunar_mod("itemtracker", "Item Tracker", "Shows you when and how much items you pick up or drop.", Category::Hud),
    lunar_mod("killsounds", "Kill Sounds", "Allows you to change kill sounds for players.", Category::Gameplay),
    lunar_mod("knockbackgroundgraph", "Ground Distance Graph", "Graph your height off the ground.", Category::Gameplay),
    lunar_mod("knockbackjumptiming", "Jump Timing Feedback", "Title feedback for how far your jump was from the hit (early / perfect / late).", Category::Hud),
    lunar_mod("knockbackstats", "Knockback Stats", "Session knockback training stats.", Category::Gameplay),
    lunar_mod("knockbacktrainer", "Knockback Trainer", "Train jump resets: how close your jump press lands to the tick you were hit.", Category::Gameplay),
    lunar_mod("lighting", "Lighting", "Allows you to configure or disable lighting effects, which can increase FPS.", Category::Gameplay),
    lunar_mod("lightoverlay", "Light Overlay", "Shows the light levels of blocks where mobs can spawn", Category::Hud),
    lunar_mod("locatorbar", "Locator Bar", "Customize the locator bar's position, size, and displayed information.", Category::Hud),
    lunar_mod("markers", "Markers", "Allows you and your team to mark things in the world, like in various FPS games.", Category::Hud),
    lunar_mod("menublur", "Menu Blur", "Blurs the background behind menus.", Category::Gameplay),
    lunar_mod("minimap", "Minimap", "Display a miniature map of the world on your HUD.", Category::Hud),
    lunar_mod("mobsize", "Mob Size", "Changes the size of mobs.", Category::Gameplay),
    lunar_mod("momentum", "Momentum", "Shows your current velocity", Category::Gameplay),
    lunar_mod("motionblur", "Motion Blur", "Blur your surroundings when moving.", Category::Gameplay),
    lunar_mod("mumblelink", "Mumble Link", "Uses mumble to create positional audio in the Minecraft world.", Category::Gameplay),
    lunar_mod("nametag", "Nametags", "A mod that allows you to modify nametags.", Category::Hud),
    lunar_mod("nickhider", "Nick Hider", "Allows you to hide skins and usernames for yourself or others.", Category::Gameplay),
    lunar_mod("onesevenvisuals", "1.7 Visuals", "Revert certain visuals and animations to how they behaved on 1.7. Note: the settings of this...", Category::Gameplay),
    lunar_mod("overlaymod", "Overlay", "Configure various texture overlays, tweaks, and modifiers.", Category::Hud),
    lunar_mod("packdisplay", "Pack Display", "Shows the currently active Resource Pack on the HUD.", Category::Hud),
    lunar_mod("packorganizer", "Pack Organizer", "Allows you to organize your resource packs into folders", Category::Gameplay),
    lunar_mod("particlechanger", "Particle Changer", "Change how particles look and work.", Category::Gameplay),
    lunar_mod("pvpinfo", "PvP Info", "Displays various PvP statistics", Category::Hud),
    lunar_mod("quickplay", "Hypixel Quickplay", "Quickly join games on the Hypixel network", Category::Gameplay),
    lunar_mod("radio", "Radio", "Enjoy some of your favorite songs provided by Styngr.", Category::Gameplay),
    lunar_mod("reachdisplay", "Reach Display", "Display how far away you attacked another player from.", Category::Hud),
    lunar_mod("replaymod", "ReplayMod", "Record your game sessions and replay them from any perspective.", Category::Gameplay),
    lunar_mod("rewind", "Rewind", "Record your game sessions and rewind them from any perspective.", Category::Gameplay),
    lunar_mod("screenshot", "Screenshot Uploader", "Updates the screenshot behaviour allowing you to instantly open, upload or tweet the image.", Category::Hud),
    lunar_mod("scrollabletooltips", "Scrollable Tooltips", "Use your scroll wheel to read overly long item descriptions.", Category::Hud),
    lunar_mod("servercommandconfig", "Server Command Config", "Allow the player to set a default allow/disallow preference for unrecognized chat commands.", Category::Hud),
    lunar_mod("shaderpackdisplay", "Shader Pack Display", "Shows the currently active Shader Pack on the HUD.", Category::Hud),
    lunar_mod("shields", "Shields", "Some QoL features for Minecraft shields", Category::Gameplay),
    lunar_mod("shinypots", "Shiny Pots", "Gives potions the full box shiny enchantment effect.", Category::Gameplay),
    lunar_mod("shulkerpreview", "Shulker Preview", "Display a preview of the shulker box directly from your inventory.", Category::Hud),
    lunar_mod("skyblock", "Hypixel Skyblock", "Various features to help in Hypixel Skyblock.", Category::Gameplay),
    lunar_mod("slotbinding", "Slot Binding", "Helps the user quickly manage their hotbar.", Category::Gameplay),
    lunar_mod("slotlocking", "Slot Locking", "Keeps your precious items safe.", Category::Gameplay),
    lunar_mod("snaplook", "Snaplook", "When activated, allows you to change your camera perspective while a button is pressed.", Category::Gameplay),
    lunar_mod("soundchanger", "Better Sounds", "Modify the volume of any sound in the game", Category::Gameplay),
    lunar_mod("staffxray", "XRAY", "Lets you see through blocks.", Category::Gameplay),
    lunar_mod("stopwatch", "Stopwatch", "Adds stopwatches and timers to the HUD.", Category::Hud),
    lunar_mod("tab", "Tab Editor", "Allows you to customize the in-game tab.", Category::Hud),
    lunar_mod("teamview", "Team View", "Shows you where your teammates are on the HUD.", Category::Hud),
    lunar_mod("tiertagger", "Tier Tagger", "Show player's PvP tier on their Name Tag. Also has a /lctiers command to look up player tiers", Category::Gameplay),
    lunar_mod("timechanger", "Time Changer", "Customize the current time of day to a fixed position.", Category::Gameplay),
    lunar_mod("titles", "Titles", "Adjust the minecraft title and subtitle scale and location.", Category::Hud),
    lunar_mod("tntcountdown", "TNT Countdown", "Displays the fuse countdown above TNT.", Category::Hud),
    lunar_mod("togglesneak", "Toggle Sneak/Sprint", "Make the sprinting and sneaking keys toggleable instead of needing to be held down.", Category::Gameplay),
    lunar_mod("totemcounter", "Totem Counter", "Keep track of players' totem usages. Totem pops aren't tracked when the mod is disabled, so t...", Category::Hud),
    lunar_mod("viewangles", "View Angles", "Display your yaw and pitch, with optional flight targets, speed, and altitude.", Category::Hud),
    lunar_mod("waila", "WAILA", "What am I looking at?", Category::Gameplay),
    lunar_mod("waypoints", "Waypoints", "Create a waypoint anywhere in the world that will show how for away from a location you are a...", Category::Hud),
    lunar_mod("weatherchanger", "Weather Changer", "Customize the current weather.", Category::Gameplay),
    lunar_mod("worldeditcui", "WorldEdit CUI", "A client-side user interface for the WorldEdit plugin allowing you to see your selected regio...", Category::Gameplay),
    lunar_mod("zoom", "Zoom", "Allows you to smoothly zoom in and out.", Category::Gameplay),
];

/// Looks up a module by its registry id, falling back to its Lunar catalog id
/// (`lunar_id`) so catalog spellings like `armorstatus` resolve to the HUD row
/// declared as `armor-status`.
pub fn find(id: &str) -> Option<&'static ModuleDef> {
    REGISTRY
        .iter()
        .find(|d| d.id == id)
        .or_else(|| REGISTRY.iter().find(|d| !d.lunar_id.is_empty() && d.lunar_id == id))
}

/// Roll-up of the registry against one catalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Coverage {
    /// Total rows in [`REGISTRY`].
    pub declared: usize,
    /// Rows whose `implemented` flag is set.
    pub implemented: usize,
    /// Catalog ids that no row points at through `lunar_id`.
    pub missing: Vec<String>,
}

/// Measures how much of `catalog` the registry declares and implements.
pub fn registry_coverage(catalog: &ModCatalog) -> Coverage {
    let lunar_ids: HashSet<&str> = REGISTRY
        .iter()
        .map(|def| def.lunar_id)
        .filter(|id| !id.is_empty())
        .collect();
    Coverage {
        declared: REGISTRY.len(),
        implemented: REGISTRY.iter().filter(|def| def.implemented).count(),
        missing: catalog
            .mods
            .iter()
            .filter(|spec| !lunar_ids.contains(spec.id.as_str()))
            .map(|spec| spec.id.clone())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use serde_json::Value;

    /// HUD modules with a draw/update path. Every count assertion is derived from
    /// this list, so adding a HUD module means one row here plus its `ModuleDef`.
    const IMPLEMENTED_IDS: &[&str] = &[
        "watermark",
        "clock",
        "cps",
        "keystrokes",
        "coordinates",
        "direction",
        "fps",
        "ping",
        "armor-status",
        "potion-effects",
        "saturation",
        "potion-counter",
        "day-counter",
        "server-address",
        "memory",
        "playtime",
        "velocity",
        "reach",
        "scoreboard",
        "staff_list",
        "item_counter",
        "xp_bar",
        "food_bar",
    ];

    /// Reversal classes that are child HUD elements, handlers or option rows owned
    /// by a module above them, not entries in Lunar's mod menu. Debug/dev classes
    /// and repeated ids are filtered separately by [`reversal_is_player_facing`].
    const REVERSAL_INTERNAL_CLASSES: &[&str] = &[
        // HUD entries/elements of a module that is already listed.
        "CoordinatesHudEntry",
        "ItemCounterElement",
        "F3DisplayModule",
        "TotemCounterHud",
        "StopwatchCounter",
        "StopwatchTimer",
        "PingHud",
        "PingNametag",
        "InventoryHud",
        "ArmorstatusBars",
        "ArmorstatusProtection",
        "SaturationHud",
        "OverlayTotemAnimation",
        "ToggleSneakHud",
        "TurboGroupRebuilds",
        // Option rows, profiles and sub-settings of another module.
        "ChatCommandAliases",
        "KillSoundEntry",
        "CrosshairStyle",
        "HeightLimitProfile",
        "ParticleStyle",
        "HypixelBedwarsResourceCounter",
        "HypixelBedwarsStats",
        "HypixelBedwarsTeamDisplay",
        "HypixelBedwarsTimers",
        "HypixelBedwarsUpgradeDisplay",
        "ReplayModRecordingIndicator",
        "RewindRecordingIndicator",
        "OneSevenAnimationsLegacy",
        "OneSevenAnimationsModern",
        "OneSevenItemsLegacy",
        "OneSevenItemsModern",
        // Rewind's recording/rendering handlers.
        "RewindAudioManager",
        "RewindHandlers",
        "RewindHandlers2",
        "RewindHandlers4",
        "RewindHandlers5",
        "RewindRecorder",
        "RewindRenderQueue",
        // Server-pushed render helpers with no menu entry.
        "ServerBorders",
        "ServerCustomNameplate",
        "ServerHolograms",
    ];

    /// Path to a research artifact, relative to the workspace root.
    fn research_path(relative: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative)
    }

    /// Loads a catalog, or returns `None` with a skip note when the file is absent.
    fn catalog_at(relative: &str) -> Option<ModCatalog> {
        let path = research_path(relative);
        if !path.exists() {
            eprintln!("skip: {} is not present", path.display());
            return None;
        }
        Some(ModCatalog::load(&path).expect("the catalog parses"))
    }

    fn real_catalog() -> Option<ModCatalog> {
        catalog_at("research/apollo/mod-options-full.json")
    }

    fn reversal_catalog() -> Option<ModCatalog> {
        catalog_at("research/apollo/mod-options-reversal.json")
    }

    /// Raw Reversal harvest (`research/data/lunar-reversal-modules.json`).
    fn reversal_harvest() -> Option<Value> {
        let path = research_path("research/data/lunar-reversal-modules.json");
        if !path.exists() {
            eprintln!("skip: {} is not present", path.display());
            return None;
        }
        let text = std::fs::read_to_string(&path).expect("the harvest reads");
        Some(serde_json::from_str(&text).expect("the harvest parses"))
    }

    /// Registry spelling of a Reversal id: lowercase, separators removed
    /// (`ATTACK_INDICATOR` -> `attackindicator`).
    fn reversal_id(raw: &str) -> String {
        raw.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase()
    }

    /// Whether a harvest entry belongs to the player-facing mod surface, marking
    /// its id as seen so a later entry with the same id is dropped as a duplicate.
    fn reversal_is_player_facing(entry: &Value, seen: &mut HashSet<String>) -> bool {
        let class = entry["class"].as_str().unwrap_or_default();
        let dev = entry["modCategories"]
            .as_array()
            .map(|cats| cats.iter().any(|c| c == "dev"))
            .unwrap_or(false);
        if dev || class.to_ascii_lowercase().contains("debug") {
            return false;
        }
        if REVERSAL_INTERNAL_CLASSES.contains(&class) {
            return false;
        }
        seen.insert(reversal_id(entry["id"].as_str().unwrap_or_default()))
    }

    /// Player-facing ids the harvest declares, mapped to registry spelling.
    fn reversal_player_facing_ids(harvest: &Value) -> HashSet<String> {
        let mut seen = HashSet::new();
        let mut ids = HashSet::new();
        for entry in harvest["modules"].as_array().expect("modules is an array") {
            if reversal_is_player_facing(entry, &mut seen) {
                ids.insert(reversal_id(entry["id"].as_str().unwrap_or_default()));
            }
        }
        ids
    }

    /// One catalog is fully declared, with no id missing from `lunar_id`.
    fn assert_catalog_coverage(catalog: &ModCatalog) {
        let coverage = registry_coverage(catalog);
        assert!(coverage.missing.is_empty(), "missing: {:?}", coverage.missing);
        assert_eq!(coverage.declared, REGISTRY.len());
        assert_eq!(
            coverage.implemented,
            REGISTRY.iter().filter(|d| d.implemented).count()
        );
    }

    #[test]
    fn registry_ids_are_unique_and_clean() {
        let mut seen = HashSet::new();
        let mut lunar_seen = HashSet::new();
        for d in REGISTRY {
            assert!(seen.insert(d.id), "duplicate module id {}", d.id);
            assert!(!d.id.is_empty());
            assert!(d.id.bytes().all(|b| b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || b == b'-'
                || b == b'_'));
            assert!(!d.name.is_empty());
            assert!(!d.description.is_empty());
            assert!(
                d.description.chars().count() <= 96,
                "{} description exceeds 96 chars",
                d.id
            );
            if !d.lunar_id.is_empty() {
                assert!(
                    lunar_seen.insert(d.lunar_id),
                    "duplicate lunar id {}",
                    d.lunar_id
                );
            }
        }
    }

    #[test]
    fn find_resolves_each_registry_entry() {
        for d in REGISTRY {
            assert_eq!(find(d.id).map(|x| x.id), Some(d.id));
        }
        assert!(find("nope").is_none());
    }

    #[test]
    fn anchor_serializes_kebab_case() {
        let json = serde_json::to_string(&Anchor::BottomRight).unwrap();
        assert_eq!(json, "\"bottom-right\"");
        let back: Anchor = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Anchor::BottomRight);
    }

    #[test]
    fn anchor_variants_round_trip() {
        // ModuleDef itself has no serde derives; Anchor is the only serializable
        // part of a registry row, so its wire form is what has to stay stable.
        for anchor in [
            Anchor::TopLeft,
            Anchor::TopRight,
            Anchor::BottomLeft,
            Anchor::BottomRight,
            Anchor::Center,
        ] {
            let json = serde_json::to_string(&anchor).unwrap();
            let back: Anchor = serde_json::from_str(&json).unwrap();
            assert_eq!(back, anchor);
        }
    }

    #[test]
    fn parity_modules_are_registered() {
        for id in [
            "velocity",
            "reach",
            "scoreboard",
            "staff_list",
            "item_counter",
            "xp_bar",
            "food_bar",
        ] {
            assert!(IMPLEMENTED_IDS.contains(&id), "{id} is not in IMPLEMENTED_IDS");
            let def = find(id).unwrap_or_else(|| panic!("missing module {id}"));
            assert_eq!(def.category, Category::Hud);
            assert!(!def.name.is_empty());
            assert!(!def.default_options.is_empty() || def.default_keybind.is_empty());
        }
        assert_eq!(
            REGISTRY.iter().filter(|d| d.implemented).count(),
            IMPLEMENTED_IDS.len()
        );
    }

    #[test]
    fn implemented_flags_mark_the_hud_modules() {
        let mut implemented: Vec<&str> = REGISTRY
            .iter()
            .filter(|d| d.implemented)
            .map(|d| d.id)
            .collect();
        implemented.sort_unstable();
        let mut expected = IMPLEMENTED_IDS.to_vec();
        expected.sort_unstable();
        assert_eq!(implemented, expected);
        // Inert catalog rows carry the documented off defaults.
        for d in REGISTRY.iter().filter(|d| !d.implemented) {
            assert!(!d.lunar_id.is_empty(), "{} has no lunar id", d.id);
            assert_eq!(d.id, d.lunar_id, "catalog ids are already canonical");
            assert!(!d.default_enabled);
            assert!(d.default_keybind.is_empty());
            assert_eq!(d.default_anchor, Anchor::TopLeft);
            assert_eq!((d.default_dx, d.default_dy), (0, 0));
            assert!(d.default_options.is_empty());
        }
    }

    #[test]
    fn category_mapping_follows_the_documented_heuristic() {
        let spec = |name: &str, description: Option<&str>| ModSpec {
            id: "x".into(),
            name: name.into(),
            description: description.map(str::to_string),
            category: None,
            options: Vec::new(),
        };
        assert_eq!(
            catalog_category(&spec("Coordinates", Some("Displays your position on the HUD."))),
            Category::Hud
        );
        assert_eq!(
            catalog_category(&spec("Markers", None)),
            Category::Hud
        );
        assert_eq!(
            catalog_category(&spec("Zoom", Some("Allows you to smoothly zoom in and out."))),
            Category::Gameplay
        );
        assert_eq!(catalog_category(&spec("Hurt Cam", None)), Category::Gameplay);

        for catalog in [real_catalog(), reversal_catalog()].into_iter().flatten() {
            for spec in &catalog.mods {
                let def = REGISTRY
                    .iter()
                    .find(|d| d.lunar_id == spec.id)
                    .unwrap_or_else(|| panic!("no registry row for catalog mod {}", spec.id));
                assert_eq!(def.category, catalog_category(spec), "category for {}", spec.id);
            }
        }
    }

    #[test]
    fn registry_count_is_hud_plus_catalog_union() {
        let (Some(real), Some(reversal)) = (real_catalog(), reversal_catalog()) else {
            return;
        };
        let union: HashSet<&str> = real
            .mods
            .iter()
            .chain(&reversal.mods)
            .map(|m| m.id.as_str())
            .collect();
        let implemented = REGISTRY.iter().filter(|d| d.implemented).count();
        let bridged = REGISTRY
            .iter()
            .filter(|d| d.implemented && !d.lunar_id.is_empty())
            .count();
        assert_eq!(implemented, IMPLEMENTED_IDS.len());
        assert_eq!(REGISTRY.len(), implemented + union.len() - bridged);
        let lunar: HashSet<&str> = REGISTRY
            .iter()
            .map(|d| d.lunar_id)
            .filter(|id| !id.is_empty())
            .collect();
        assert_eq!(lunar, union, "one registry row per catalog id");
    }

    #[test]
    fn registry_coverage_is_complete_against_the_real_catalog() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        assert_catalog_coverage(&catalog);
    }

    #[test]
    fn registry_coverage_is_complete_against_the_reversal_catalog() {
        let Some(catalog) = reversal_catalog() else {
            return;
        };
        assert_catalog_coverage(&catalog);
    }

    #[test]
    fn reversal_harvest_player_facing_modules_resolve() {
        let (Some(harvest), Some(catalog)) = (reversal_harvest(), reversal_catalog()) else {
            return;
        };
        let expected = reversal_player_facing_ids(&harvest);
        // The internal-class list is a hand-kept skip list; fail when it rots.
        let classes: HashSet<&str> = harvest["modules"]
            .as_array()
            .expect("modules is an array")
            .iter()
            .filter_map(|entry| entry["class"].as_str())
            .collect();
        for class in REVERSAL_INTERNAL_CLASSES {
            assert!(classes.contains(class), "stale internal class {class}");
        }
        let declared: HashSet<&str> = catalog.mods.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            declared,
            expected.iter().map(String::as_str).collect(),
            "the reversal catalog is out of sync with the harvest"
        );
        for id in &expected {
            assert!(find(id).is_some(), "no registry row for player-facing module {id}");
        }
        let mut lunar_seen = HashSet::new();
        for d in REGISTRY.iter().filter(|d| !d.lunar_id.is_empty()) {
            assert!(lunar_seen.insert(d.lunar_id), "duplicate lunar id {}", d.lunar_id);
        }
    }

    #[test]
    fn registry_coverage_reports_missing_catalog_ids() {
        let catalog = ModCatalog::from_str(r#"{"mods":{"fps":{},"not-ours":{}}}"#).unwrap();
        let coverage = registry_coverage(&catalog);
        assert_eq!(coverage.declared, REGISTRY.len());
        assert_eq!(
            coverage.implemented,
            REGISTRY.iter().filter(|d| d.implemented).count()
        );
        assert_eq!(coverage.missing, vec!["not-ours".to_string()]);
        assert!(registry_coverage(&ModCatalog::default()).missing.is_empty());
    }

    /// Registry HUD id -> the Lunar HUD element row it ports.
    ///
    /// Rows without a twin (watermark, velocity, staff list, xp/food bar) keep their
    /// current geometry; only their enabled flag follows the sparse profile.
    const LUNAR_HUD_ROWS: &[(&str, &str)] = &[
        ("clock", "CLOCK"),
        ("cps", "CPS"),
        ("keystrokes", "KEYSTROKES"),
        ("coordinates", "COORDINATES"),
        ("direction", "DIRECTION_HUD"),
        ("fps", "FPS"),
        ("ping", "PING_HUD"),
        ("armor-status", "class:ArmorStatusHud"),
        ("potion-effects", "class:Potioneffects4"),
        ("saturation", "SATURATION_HUD_CHILD"),
        ("potion-counter", "POTION_COUNTER"),
        ("day-counter", "DAY_COUNTER"),
        ("server-address", "SERVER_ADDRESS"),
        ("memory", "MEMORY"),
        ("playtime", "PLAYTIME"),
        ("reach", "REACH_DISPLAY"),
        ("scoreboard", "SCOREBOARD"),
        ("item_counter", "ITEM_COUNTER"),
    ];

    /// The sparse HUD port profile: Lunar's default HUD is mostly off. Same set as
    /// `OjbsHelper`'s `lunarEnabled` block; bossbar and titles are catalog rows here,
    /// not implemented HUD rows.
    const SPARSE_PROFILE_ON: &[&str] = &[
        "coordinates",
        "direction",
        "armor-status",
        "potion-effects",
        "saturation",
        "scoreboard",
    ];

    /// Where the port deliberately keeps a module on/off against its child element's
    /// own constructor default. Named so the divergence stays visible.
    const SPARSE_PROFILE_OVERRIDES: &[(&str, bool)] = &[("ping", false), ("saturation", true)];

    fn lunar_hud_defaults() -> Option<Value> {
        let path = research_path("research/data/lunar-hud-defaults.json");
        if !path.exists() {
            eprintln!("skip: {} is not present", path.display());
            return None;
        }
        let text = std::fs::read_to_string(&path).expect("the HUD defaults read");
        Some(serde_json::from_str(&text).expect("the HUD defaults parse"))
    }

    /// The registry's HUD rows against `research/data/lunar-hud-defaults.json`, the
    /// single source shared with the Java helper. Missing fields are skipped and
    /// counted, never guessed. Anchors compare through
    /// [`crate::lunar_import::translate_anchor`] because [`Anchor`] names five of
    /// Lunar's ten positions.
    #[test]
    fn hud_defaults_match_lunar_json() {
        use crate::lunar_import::translate_anchor;

        let Some(json) = lunar_hud_defaults() else {
            return;
        };
        let elements = json["elements"].as_array().expect("elements is an array");
        let mut checked = 0usize;
        let mut skipped = 0usize;
        for def in REGISTRY.iter().filter(|d| d.implemented) {
            assert_eq!(
                def.default_enabled,
                SPARSE_PROFILE_ON.contains(&def.id),
                "{} enabled default is not in the sparse profile",
                def.id
            );

            let Some((_, key)) = LUNAR_HUD_ROWS.iter().find(|(id, _)| *id == def.id) else {
                eprintln!("skip: {} has no Lunar element row", def.id);
                skipped += 3; // anchor, dx, dy; enabled still follows the sparse profile
                continue;
            };
            let element = elements
                .iter()
                .find(|e| e["id"].as_str() == Some(*key))
                .unwrap_or_else(|| panic!("Lunar HUD row {key} for {} is missing", def.id));
            let default = &element["default"];

            if let Some(anchor) = default["anchor"].as_str() {
                assert_eq!(
                    def.default_anchor,
                    translate_anchor(anchor),
                    "{} anchor for {key}",
                    def.id
                );
                checked += 1;
            } else {
                eprintln!("skip: {key}.anchor is null");
                skipped += 1;
            }
            for (field, actual) in [("dx", def.default_dx), ("dy", def.default_dy)] {
                let Some(value) = default[field].as_f64() else {
                    eprintln!("skip: {key}.{field} is null");
                    skipped += 1;
                    continue;
                };
                assert_eq!(value.fract(), 0.0, "{key}.{field} is not integral");
                assert_eq!(actual, value as i32, "{} {field} for {key}", def.id);
                checked += 1;
            }
            if let Some(enabled) = default["enabled"].as_bool() {
                let ported = SPARSE_PROFILE_OVERRIDES
                    .iter()
                    .find(|(id, _)| *id == def.id)
                    .map(|(_, value)| *value)
                    .unwrap_or(enabled);
                assert_eq!(def.default_enabled, ported, "{} enabled for {key}", def.id);
                checked += 1;
            } else {
                eprintln!("note: {key}.enabled is null; sparse profile used for {}", def.id);
                skipped += 1;
            }
        }
        assert!(checked > 0, "no Lunar HUD defaults were checked");
        eprintln!("lunar HUD defaults: {checked} fields checked, {skipped} skipped");
    }
}
