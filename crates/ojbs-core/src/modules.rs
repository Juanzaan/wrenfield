//! Module registry. One entry per HUD module; config defaults are generated from these,
//! so adding a module here is enough for it to appear in `default_config()` and hotkey scans.

use serde::{Deserialize, Serialize};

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
}

pub const REGISTRY: &[ModuleDef] = &[
    ModuleDef {
        id: "watermark",
        name: "Watermark",
        description: "Client name badge in the corner.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 14,
        default_options: &[("text", "ojbs")],
    },
    ModuleDef {
        id: "clock",
        name: "Clock",
        description: "Local time display.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 50,
        default_options: &[("use24h", "false")],
    },
    ModuleDef {
        id: "cps",
        name: "CPS",
        description: "Left and right clicks per second.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "F7",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 20,
        default_options: &[],
    },
    ModuleDef {
        id: "keystrokes",
        name: "Keystrokes",
        description: "WASD, space, LMB/RMB boxes with live CPS.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "F6",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 24,
        default_options: &[],
    },
    ModuleDef {
        id: "coordinates",
        name: "Coordinates",
        description: "Player XYZ and chunk coordinates from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 86,
        default_options: &[("background", "true"), ("labels", "true")],
    },
    ModuleDef {
        id: "direction",
        name: "Direction",
        description: "Facing compass direction and yaw/pitch from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 122,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "fps",
        name: "FPS",
        description: "Frames per second reported by the game client.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 14,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "ping",
        name: "Ping",
        description: "Latency to the connected server, in milliseconds.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 50,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "armor-status",
        name: "Armor Status",
        description: "Percentage of armor slots filled from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 158,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "potion-effects",
        name: "Potion Effects",
        description: "Active potion effects with amplifier and remaining time.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 194,
        default_options: &[("background", "true"), ("textShadow", "true")],
    },
    ModuleDef {
        id: "saturation",
        name: "Saturation",
        description: "Saturation and food level from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 250,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "potion-counter",
        name: "Potion Counter",
        description: "Number of active potion effects.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 286,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "day-counter",
        name: "Day Counter",
        description: "Current in-game day number.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 322,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "server-address",
        name: "Server Address",
        description: "Address of the connected multiplayer server.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 86,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "memory",
        name: "Memory",
        description: "JVM heap usage reported by the game process.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 122,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "playtime",
        name: "Playtime",
        description: "Time spent in a world this HUD session.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 158,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "velocity",
        name: "Velocity",
        description: "Horizontal speed in blocks per second from the player's motion.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 56,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "reach",
        name: "Reach",
        description: "Last attack reach in blocks, or -- when no hit was recorded.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 88,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "scoreboard",
        name: "Scoreboard",
        description: "Server scoreboard sidebar title and lines.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 194,
        default_options: &[("background", "true"), ("textShadow", "true")],
    },
    ModuleDef {
        id: "staff_list",
        name: "Staff List",
        description: "Visible tab-list players with a configurable panel title.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 160,
        default_options: &[("background", "true"), ("title", "Staff List")],
    },
    ModuleDef {
        id: "item_counter",
        name: "Item Counter",
        description: "Held item display name and stack size.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 120,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "xp_bar",
        name: "XP Bar",
        description: "Experience progress bar with the current level.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 152,
        default_options: &[("background", "true")],
    },
    ModuleDef {
        id: "food_bar",
        name: "Food Bar",
        description: "Food level bar from the live game state.",
        category: Category::Hud,
        default_enabled: true,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 184,
        default_options: &[("background", "true")],
    },
];

pub fn find(id: &str) -> Option<&'static ModuleDef> {
    REGISTRY.iter().find(|d| d.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_ids_are_unique_and_clean() {
        let mut seen = HashSet::new();
        for d in REGISTRY {
            assert!(seen.insert(d.id), "duplicate module id {}", d.id);
            assert!(!d.id.is_empty());
            assert!(d
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'_'));
            assert!(!d.name.is_empty());
            assert!(!d.description.is_empty());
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
            let def = find(id).unwrap_or_else(|| panic!("missing module {id}"));
            assert_eq!(def.category, Category::Hud);
            assert!(!def.name.is_empty());
            assert!(!def.default_options.is_empty() || def.default_keybind.is_empty());
        }
        // 16 original modules plus the seven parity additions.
        assert_eq!(REGISTRY.len(), 23);
        let hud_modules = REGISTRY.iter().filter(|d| d.category == Category::Hud).count();
        assert_eq!(hud_modules, 23);
    }
}
