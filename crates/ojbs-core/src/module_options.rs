//! Generated per-module option specs for the whole registry.
//!
//! Source catalogs, deduplicated by module id (the installed jar wins when a
//! module appears in both):
//!
//! - `research/data/lunar-modules-options.json` - installed Lunar jar 2.23.41,
//!   **102 modules / 1,553 options**. 99 of the modules map onto a registry row
//!   (**1,456 options**); `neu` (1), `sba` (90) and `uhc-overlay` (6) have no row.
//! - `research/data/lunar-reversal-modules.json` - Lunar-Client-Reversal 2.22.35,
//!   **176 modules / 1,484 options**. The 15 registry rows without an installed
//!   twin take **69 options** from it (14 carry options; `servercommandconfig`
//!   declares none).
//! - The **25** hand-written `ModuleDef.default_options` pairs fill the rest:
//!   13 fold onto a catalog key (case/separators ignored) and **12** are new.
//!
//! So the table is **1,537 specs over 120 module ids** = 1,456 + 69 catalog
//! options + 12 legacy pairs. `servercommandconfig` has no options in either
//! catalog and no legacy pair, so it has no entry; a missing id means "none".
//!
//! The registry starts at 25 option pairs; after this table every registry row
//! is described by the full Lunar option surface it has a twin for.
//!
//! ## Type mapping
//!
//! Installed jar `boolean` -> [`FactoryMethod::Method7`]; `number` by Java type
//! (`Integer` -> method4, `Float` -> method2, `Double` -> method1, `Long` ->
//! method3, `Short` -> method5, `Byte` -> method6); `color` -> method8.
//! Reversal `toggle` -> method7, `float` -> method2, `double` -> method1,
//! `int` -> method4, `long` -> method3, `enum` -> method9, `color` -> method8,
//! `text` -> method12, `keybind` -> method17, `modifierKeybind` -> method18,
//! `triState` -> method11, `dropdown` -> method23, `multiSelect` -> method27,
//! `itemSelect` -> method28, `list` -> method29, `dynamicDropdown` -> method19,
//! `button` -> method14, `label` -> method15.
//!
//! Defaults are JSON text. Colours are `#AARRGGBB`; chroma children are not in
//! either catalog, so [`crate::options::ColorValue`]'s default supplies them
//! (`chroma` false, speed 40, `wave`) and the wire encoder emits them as flags.
//! `enum_values` is empty: the reversal catalog records an `enumClass`, never
//! the members, and the installed catalog has no enum options.
//!
//! Defaults and bounds come from decompiled source and are cleaned
//! mechanically: the first number/bool/colour token wins (`"true)"`, `"0,25"`,
//! `"0.5F))"`). A pair with `min > max` after parsing is dropped rather than
//! kept inverted. Options whose default cannot be read get the type default.

use crate::options::wire::encode_batch;
use crate::options::{
    ConstOptionSpec, ExpansionState, FactoryMethod, OptionTree, TreeError, UiRow, WireError,
    WireOption,
};

/// Option specs per registry module id, in `REGISTRY` order.
///
/// An id that is absent has no options; [`module_options()`] returns an empty slice.
pub static MODULE_OPTIONS: &[(&str, &[ConstOptionSpec])] = &[
    (
        "watermark",
        &[
            ConstOptionSpec::new("text", FactoryMethod::Method12).with_default("ojbs"),
        ],
    ),
    (
        "clock",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("military-time", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-am-pm", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(46.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("use24h", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "cps",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("right-click", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("line-color", FactoryMethod::Method8).with_default("#FF202020"),
            ConstOptionSpec::new("show-c-p-s-text", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("reverse-text", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("ignore-cancelled-clicks", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(40.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "keystrokes",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("key-strokes-clicks", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("left-c-p-s", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("right-c-p-s", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-arrows", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("key-strokes-movement", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("key-strokes-spacebar", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("inner-border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("animate", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("duration", FactoryMethod::Method2).with_default("0.5").with_range(0.1, 1.0),
            ConstOptionSpec::new("animate-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("animation-start-color", FactoryMethod::Method8).with_default("#C0FFFFFF"),
            ConstOptionSpec::new("animation-center-color", FactoryMethod::Method8).with_default("#6FFFFFFF"),
            ConstOptionSpec::new("animation-end-color", FactoryMethod::Method8).with_default("#6FFFFFFF"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 3.0),
            ConstOptionSpec::new("box-size", FactoryMethod::Method2).with_default("18.0").with_range(10.0, 32.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("text-pressed-color", FactoryMethod::Method8).with_default("#FF000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("background-pressed-color", FactoryMethod::Method8).with_default("#6FFFFFFF"),
            ConstOptionSpec::new("key-fade-delay", FactoryMethod::Method3).with_default("75").with_range(0.0, 500.0),
            ConstOptionSpec::new("spacebar-thickness", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 4.25),
        ],
    ),
    (
        "coordinates",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-while-typing", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("decimal-coordinates", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("decimal-places", FactoryMethod::Method4).with_default("2").with_range(0.0, 10.0),
            ConstOptionSpec::new("move-children-individually", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("labels", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "direction",
        &[
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "fps",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("reverse-order", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(50.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "ping",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("update-interval-sec", FactoryMethod::Method4).with_default("5").with_range(1.0, 120.0),
            ConstOptionSpec::new("average-samples", FactoryMethod::Method4).with_default("3").with_range(2.0, 20.0),
            ConstOptionSpec::new("ping-spike-detection", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("medium-spike-threshold", FactoryMethod::Method4).with_default("20").with_range(1.0, 200.0),
            ConstOptionSpec::new("medium-spike-color", FactoryMethod::Method8).with_default("#FFFF9100"),
            ConstOptionSpec::new("large-spike-threshold", FactoryMethod::Method4).with_default("50").with_range(1.0, 200.0),
            ConstOptionSpec::new("large-spike-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("ping-show-ms", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-ping-prefix", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ping-prefix-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("dynamic-ping-color", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ping-number-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("low-ping-number-color", FactoryMethod::Method8).with_default("#FF55FF55"),
            ConstOptionSpec::new("medium-ping-number-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("high-ping-number-color", FactoryMethod::Method8).with_default("#FFFF5555"),
            ConstOptionSpec::new("extreme-ping-number-color", FactoryMethod::Method8).with_default("#FFAA0000"),
            ConstOptionSpec::new("enable-ping-nametag", FactoryMethod::Method7),
            ConstOptionSpec::new("ping-above", FactoryMethod::Method7),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_range(0.5, 1.5),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7),
            ConstOptionSpec::new("background", FactoryMethod::Method7),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_range(40.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_range(10.0, 22.0),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7),
            ConstOptionSpec::new("border", FactoryMethod::Method7),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_range(0.5, 3.0),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8),
        ],
    ),
    (
        "armor-status",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("move-armor-individually", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("vanilla-mode", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hotbar-anchor", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("rounded-corners", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-empty-slots", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("item-name", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("item-count", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-while-typing", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("damage-overlay", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("low-durability-indicator", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("low-durability-threshold", FactoryMethod::Method4).with_default("10").with_range(1.0, 100.0),
            ConstOptionSpec::new("item-damage", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("armor-damage", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("max-damage", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-unbreakable-durability", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("name-text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("highest-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("high-color", FactoryMethod::Method8).with_default("#FF55FF55"),
            ConstOptionSpec::new("medium-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("medium-low-color", FactoryMethod::Method8).with_default("#FFFFAA00"),
            ConstOptionSpec::new("low-color", FactoryMethod::Method8).with_default("#FFFF5555"),
            ConstOptionSpec::new("lowest-color", FactoryMethod::Method8).with_default("#FFAA0000"),
            ConstOptionSpec::new("static-damage-colors", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "potion-effects",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-ambient-duration", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("vanilla-group-effects", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("vanilla-mode-horizontal", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("vanilla-mode-tiles-per-line", FactoryMethod::Method4).with_default("10").with_range(1.0, 10.0),
            ConstOptionSpec::new("vanilla-spacing", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("minimal-mode-horizontal", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("minimal-mode-tiles-per-line", FactoryMethod::Method4).with_default("4").with_range(1.0, 10.0),
            ConstOptionSpec::new("effect-name", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("effect-duration", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("effect-amplifier", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("formatted-durations", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("uppercase-potion-names", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("reversed-text", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-while-typing", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("potion-blink", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("potion-blink-icon", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("blink-duration", FactoryMethod::Method4).with_default("10").with_range(2.0, 20.0),
            ConstOptionSpec::new("vanilla-blink-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("show-in-inventory", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-modern-icons", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-potion-status", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("effect-bars", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("effect-bar-vanilla-hud", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("effect-bar-inventory", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("effect-bar-lunar-hud", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("effect-bar-hide-ambient", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("effect-bar-gradient", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("effect-bar-custom-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("effect-bar-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("color-name-based-on-effect", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color-info-based-on-effect", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-effect-background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("info-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("vanilla-icon-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.25),
            ConstOptionSpec::new("vanilla-text-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 2.0),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-minecraft-g-u-i-scale", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-perm", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-absorption", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-blindness", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-fire-res", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-haste", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-health-boost", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-hunger", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-instant-damage", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-instant-health", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-invis", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-jump-boost", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-mining-fatigue", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-nausea", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-night-vision", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-poison", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-regen", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-resistance", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-saturation", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-slowness", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-speed", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-strength", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-water-breathing", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-weakness", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("exclude-wither", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("minimal-mode", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("duration-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "saturation",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-saturation-overlay", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-held-item-hunger", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-held-item-saturation", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-appleskin-tooltip", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("use-inverse-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("saturation-color", FactoryMethod::Method8).with_default("#FFFFC600"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "potion-counter",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(40.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "day-counter",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("use-world-type", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(46.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "server-address",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("server-icon", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(40.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "memory",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("color-based-on-usage", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("low-mem-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("med-mem-color", FactoryMethod::Method8).with_default("#FFFFFF00"),
            ConstOptionSpec::new("high-mem-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(46.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
        ],
    ),
    (
        "playtime",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("80").with_range(60.0, 120.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "velocity",
        &[
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "reach",
        &[
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "scoreboard",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("numbers", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-scoreboard", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("display-toggle-message", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#50000000"),
            ConstOptionSpec::new("header-color", FactoryMethod::Method8).with_default("#50000000"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "staff_list",
        &[
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("title", FactoryMethod::Method12).with_default("Staff List"),
        ],
    ),
    (
        "item_counter",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("child-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.5),
            ConstOptionSpec::new("item-counter-grouped", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
        ],
    ),
    (
        "xp_bar",
        &[
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "food_bar",
        &[
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "2ditems",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "3dskins",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("render-distance-lod", FactoryMethod::Method4).with_default("14").with_range(5.0, 40.0),
            ConstOptionSpec::new("show-others", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-hat", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-jacket", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-left-sleeve", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-right-sleeve", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-left-pants", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-right-pants", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("base-voxel-size", FactoryMethod::Method2).with_default("1.15").with_range(1.001, 1.4),
            ConstOptionSpec::new("body-voxel-width-size", FactoryMethod::Method2).with_default("1.05").with_range(1.001, 1.4),
            ConstOptionSpec::new("head-voxel-size", FactoryMethod::Method2).with_default("1.18").with_range(1.001, 1.25),
            ConstOptionSpec::new("first-person-voxel-size", FactoryMethod::Method2).with_default("1.1").with_range(1.001, 1.3),
            ConstOptionSpec::new("enable-skulls", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-skulls-items", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skull-voxel-size", FactoryMethod::Method2).with_default("1.1").with_range(1.001, 1.2),
        ],
    ),
    (
        "actionbar",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "attackindicator",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("horizontal", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-in-hud-editor", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("always-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("render-icon", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("vanilla-blending", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("dynamic-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color-low", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("color-high", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("swords", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("axes", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("pickaxes", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("shovel", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("non-weapons", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sleep", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-breaking", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("ender-pearl", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chorus-fruit", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bows", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("shields", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("consumables", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("storage", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("attack-indicator-play-sound-vanilla", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("attack-indicator-play-sound-custom", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "audiosubtitles",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#CC000000"),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "autotextactions",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "autotexthotkey",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("notify-on-blocked-input", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "blockoutline",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("block-outline-width", FactoryMethod::Method2).with_default("2.0").with_range(1.0, 10.0),
            ConstOptionSpec::new("block-outline-color", FactoryMethod::Method8).with_default("#66000000"),
            ConstOptionSpec::new("block-outline-color-end", FactoryMethod::Method8).with_default("#66000000"),
            ConstOptionSpec::new("block-outline-interpolate-alpha", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-outline-accurate", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("block-outline-traversal", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-outline-traversal-speed", FactoryMethod::Method2).with_default("1.0").with_range(0.15, 5.0),
            ConstOptionSpec::new("block-overlay", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-overlay-color", FactoryMethod::Method8).with_default("#1A000000"),
            ConstOptionSpec::new("block-overlay-color-end", FactoryMethod::Method8).with_default("#1A000000"),
            ConstOptionSpec::new("block-overlay-interpolate-alpha", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-overlay-accurate", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("block-overlay-traversal", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-overlay-traversal-speed", FactoryMethod::Method2).with_default("1.0").with_range(0.15, 5.0),
            ConstOptionSpec::new("block-outline-side", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("block-outline-show-hidden-foliage", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("block-outline-multi-block", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-in-spectator", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "bossbar",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.5),
            ConstOptionSpec::new("render-bar", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("render-boss-text", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("custom-boss-bar", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bar-color", FactoryMethod::Method8).with_default("#FFF249F2"),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-minecraft-g-u-i-scale", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "chat",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("unlimited-chat", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("modern-chat-length-hypixel", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("long-chat-singleplayer", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("stack-messages", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("stack-messages-time-based", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("time-based-stack-messages-timeframe", FactoryMethod::Method4).with_default("10").with_range(1.0, 60.0),
            ConstOptionSpec::new("chat-stack-ignore-blank", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-stack-ignore-break", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-height", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("disable-chat", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("no-close-my-chat", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("chat-ping-exact-match", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-heads", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-heads-fetch-unknown", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-emoji", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("chat-emoji-unicode-only", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-emoji-convert-shortcodes", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("copy-chat", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("copy-chat-right-click", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hover-image-preview", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("min-image-size", FactoryMethod::Method1).with_default("0.0").with_range(0.0, 100.0),
            ConstOptionSpec::new("max-image-size", FactoryMethod::Method1).with_default("30.0").with_range(0.0, 100.0),
            ConstOptionSpec::new("fullscreen-image", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("smooth-chat", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("smooth-chat-speed", FactoryMethod::Method4).with_default("3").with_range(1.0, 10.0),
            ConstOptionSpec::new("chat-name-bold", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-name-italic", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-name-underline", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-name-strikethrough", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-name-obfuscated", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-background-opacity", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("input-field-opacity", FactoryMethod::Method2).with_default("5.0").with_range(0.0, 10.0),
            ConstOptionSpec::new("stop-profane-messages", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("chat-timestamps", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("timestamp-italics", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("timestamp-bold", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("twelve-hour-clock", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-am-pm", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-seconds", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("chat-ping-sound", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "chunkborders",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("grid", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("grid-size", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("grid-line-thickness", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("grid-color", FactoryMethod::Method8).with_default("#FFFFFF00"),
            ConstOptionSpec::new("inner-corners", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("inner-corner-thickness", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("inner-chunk-corner-color", FactoryMethod::Method8).with_default("#FF0000FF"),
            ConstOptionSpec::new("outer-corners", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("outer-corner-thickness", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("outer-chunk-corner-color", FactoryMethod::Method8).with_default("#FFFF0000"),
        ],
    ),
    (
        "colorsaturation",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color-saturation-hue", FactoryMethod::Method2).with_default("0.0").with_range(0.0, 10.0),
            ConstOptionSpec::new("color-saturation-saturation", FactoryMethod::Method2).with_default("5.0").with_range(0.0, 10.0),
            ConstOptionSpec::new("color-saturation-brightness", FactoryMethod::Method2).with_default("5.0").with_range(0.0, 10.0),
            ConstOptionSpec::new("color-saturation-contrast", FactoryMethod::Method2).with_default("5.0").with_range(0.0, 10.0),
            ConstOptionSpec::new("grayscale", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "combo",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(46.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "cooldowns",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("cooldown-circle-start-color", FactoryMethod::Method8).with_default("#99595959"),
            ConstOptionSpec::new("cooldown-circle-end-color", FactoryMethod::Method8).with_default("#FFE5E5E5"),
            ConstOptionSpec::new("cooldown-edge-color", FactoryMethod::Method8).with_default("#FF404040"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "crosshair",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-in-f5", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("crosshair-thickness", FactoryMethod::Method4).with_default("1").with_range(1.0, 5.0),
            ConstOptionSpec::new("crosshair-size", FactoryMethod::Method4).with_default("4").with_range(0.0, 8.0),
            ConstOptionSpec::new("crosshair-gap", FactoryMethod::Method4).with_default("0").with_range(0.0, 8.0),
            ConstOptionSpec::new("crosshair-dot", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("crosshair-outline", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("outline-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.0, 1.0),
            ConstOptionSpec::new("outline-color", FactoryMethod::Method8).with_default("#88000000"),
            ConstOptionSpec::new("custom-scale", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("friendly-color", FactoryMethod::Method8).with_default("#FF33FF33"),
            ConstOptionSpec::new("enemy-color", FactoryMethod::Method8).with_default("#FFFF3333"),
        ],
    ),
    (
        "customdroppeditems",
        &[
            ConstOptionSpec::new("selectedItems", FactoryMethod::Method28),
            ConstOptionSpec::new("Scale", FactoryMethod::Method2).with_default("2.0").with_range(1.0, 5.0),
        ],
    ),
    (
        "customhelditems",
        &[
            ConstOptionSpec::new("selectedItems", FactoryMethod::Method28),
            ConstOptionSpec::new("addHeldItem", FactoryMethod::Method14),
        ],
    ),
    (
        "damagetint",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("vignette-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("vignette-intensity", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("show-vignette-below", FactoryMethod::Method4).with_default("100").with_range(0.0, 100.0),
            ConstOptionSpec::new("heartbeat-audio", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("heartbeat-audio-volume", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
        ],
    ),
    (
        "directionhud",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("width", FactoryMethod::Method2).with_default("280.0").with_range(168.0, 448.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bold-directions", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("show-with-tab", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-marker", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-marker-value", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-waypoints", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-teammates", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-external-markers", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("marker-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("direction-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("use-legacy-style", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "f3display",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("enter-animation-duration", FactoryMethod::Method1).with_default("0.25").with_range(0.0, 1.0),
            ConstOptionSpec::new("exit-animation-duration", FactoryMethod::Method1).with_default("0.05").with_range(0.0, 1.0),
            ConstOptionSpec::new("only-movers-in-f3", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#55000000"),
            ConstOptionSpec::new("label-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("value-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "fog",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("water-fog-density", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.8),
            ConstOptionSpec::new("render-distance-fog-density", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.95),
            ConstOptionSpec::new("atmospheric-fog-density", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.95),
            ConstOptionSpec::new("dimension-fog-density", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.95),
            ConstOptionSpec::new("render-distance-fog-color-toggle", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("render-distance-fog-color", FactoryMethod::Method8).with_default("#00C0D8FF"),
            ConstOptionSpec::new("atmospheric-fog-color-toggle", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("atmospheric-fog-color", FactoryMethod::Method8).with_default("#00C0D0FF"),
            ConstOptionSpec::new("dimension-fog-color-toggle", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("dimension-fog-color", FactoryMethod::Method8).with_default("#00C0D0FF"),
        ],
    ),
    (
        "fov",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("static-f-o-v", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("default-fov", FactoryMethod::Method4).with_default("70").with_range(30.0, 110.0),
            ConstOptionSpec::new("smooth-fov", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("dynamic-bow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("aiming-modifier", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 5.0),
            ConstOptionSpec::new("aiming-min", FactoryMethod::Method2).with_default("-10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("aiming-max", FactoryMethod::Method2).with_default("10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("dynamic-effects", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("speed-f-o-v", FactoryMethod::Method4).with_default("70").with_range(30.0, 110.0),
            ConstOptionSpec::new("speed-two-f-o-v", FactoryMethod::Method4).with_default("70").with_range(30.0, 110.0),
            ConstOptionSpec::new("slowness-f-o-v", FactoryMethod::Method4).with_default("70").with_range(30.0, 110.0),
            ConstOptionSpec::new("movement-modifier", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 5.0),
            ConstOptionSpec::new("movement-min", FactoryMethod::Method2).with_default("-10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("movement-max", FactoryMethod::Method2).with_default("10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("dynamic-sprint", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("sprinting-f-o-v", FactoryMethod::Method4).with_default("70").with_range(30.0, 110.0),
            ConstOptionSpec::new("sprint-modifier", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 5.0),
            ConstOptionSpec::new("sprint-min", FactoryMethod::Method2).with_default("-10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("sprint-max", FactoryMethod::Method2).with_default("10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("dynamic-flying", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("flying-fov", FactoryMethod::Method4).with_default("70").with_range(30.0, 110.0),
            ConstOptionSpec::new("flying-modifier", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 5.0),
            ConstOptionSpec::new("flying-min", FactoryMethod::Method2).with_default("-10.0").with_range(-200.0, 200.0),
            ConstOptionSpec::new("flying-max", FactoryMethod::Method2).with_default("10.0").with_range(-200.0, 200.0),
        ],
    ),
    (
        "freelook",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("invert-pitch", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("invert-yaw", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("toggle-key-freelook", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("smooth-camera", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "glintcolorizer",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-glint", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("use-lunar-equation", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("override-item-glint", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("item-glint-lunar-color", FactoryMethod::Method8).with_default("#CC6419FF"),
            ConstOptionSpec::new("item-glint-vanilla-color", FactoryMethod::Method8).with_default("#FF8040CC"),
            ConstOptionSpec::new("override-armor-glint", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("armor-glint-lunar", FactoryMethod::Method8).with_default("#CC6419FF"),
            ConstOptionSpec::new("armor-glint-vanilla", FactoryMethod::Method8).with_default("#FF8040CC"),
            ConstOptionSpec::new("glint-color", FactoryMethod::Method8).with_default("#FF8040CC"),
        ],
    ),
    (
        "guiscale",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hotbar-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 2.0),
            ConstOptionSpec::new("inventory-scale", FactoryMethod::Method4).with_default("0").with_range(0.0, 5.0),
        ],
    ),
    (
        "heightlimit",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("render-range", FactoryMethod::Method4).with_default("4").with_range(1.0, 8.0),
            ConstOptionSpec::new("height-limit-overlay", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("auto-align", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("auto-color-distance", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("title-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("number-color", FactoryMethod::Method8).with_default("#FF55FF55"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
        ],
    ),
    (
        "helditemanimations",
        &[
            ConstOptionSpec::new("heldItemScaleSwing", FactoryMethod::Method7),
            ConstOptionSpec::new("customHeldItemSwingSpeed", FactoryMethod::Method7),
            ConstOptionSpec::new("heldItemSwingSpeed", FactoryMethod::Method2).with_range(0.0, 2.0),
            ConstOptionSpec::new("heldItemIgnoreHaste", FactoryMethod::Method7),
            ConstOptionSpec::new("heldItemIgnoreMiningFatigue", FactoryMethod::Method7),
            ConstOptionSpec::new("heldItemRotationlessDrink", FactoryMethod::Method7),
            ConstOptionSpec::new("cancelReEquip", FactoryMethod::Method7),
        ],
    ),
    (
        "hitbox",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("max-distance-toggle", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("max-distance", FactoryMethod::Method4).with_default("64").with_range(1.0, 128.0),
            ConstOptionSpec::new("hitbox-player-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-player-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-player-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-player-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-player-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-player-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-player-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-player-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-player-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-item-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-item-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-item-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-item-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-item-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-exp-orb-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-exp-orb-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-exp-orb-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-exp-orb-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-exp-orb-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-exp-orb-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-exp-orb-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-exp-orb-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-exp-orb-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-frame-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-item-frame-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-item-frame-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-item-frame-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-frame-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-item-frame-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-frame-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-item-frame-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-item-frame-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-firework-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-firework-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-firework-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-firework-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-firework-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-firework-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-firework-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-firework-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-firework-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-wither-skull-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-wither-skull-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-wither-skull-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-wither-skull-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-wither-skull-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-wither-skull-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-wither-skull-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-wither-skull-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-wither-skull-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-snowball-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-snowball-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-snowball-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-snowball-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-snowball-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-snowball-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-snowball-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-snowball-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-snowball-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-fireball-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-fireball-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-fireball-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-fireball-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-fireball-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-fireball-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-fireball-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-fireball-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-fireball-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-arrow-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-arrow-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-arrow-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-arrow-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-arrow-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-arrow-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-arrow-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-arrow-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-arrow-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-projectile-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-projectile-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-projectile-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-projectile-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-projectile-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-projectile-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-projectile-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-projectile-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-projectile-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-monster-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-monster-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-monster-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-monster-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-monster-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-monster-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-monster-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-monster-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-monster-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-passive-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-passive-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-passive-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-passive-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-passive-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-passive-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-passive-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-passive-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-passive-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-other-show", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hitbox-other-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-other-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-other-show-hittable-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-other-hittable-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("hitbox-other-only-show-hittable", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-other-show-damaged-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-other-damaged-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("hitbox-other-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-mob-line-width", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("hitbox-mob-line-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("hitbox-mob-look-vector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hitbox-mob-show", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "hitcolor",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hit-armor-color", FactoryMethod::Method8).with_default("#66990000"),
            ConstOptionSpec::new("should-color-armor", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "horsestats",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FF404040"),
            ConstOptionSpec::new("speed-color", FactoryMethod::Method8).with_default("#FF2D68CF"),
            ConstOptionSpec::new("jump-color", FactoryMethod::Method8).with_default("#FF12AF0D"),
            ConstOptionSpec::new("health-color", FactoryMethod::Method8).with_default("#FFCF2D2D"),
        ],
    ),
    (
        "hotbarkeyoverlay",
        &[
            ConstOptionSpec::new("position", FactoryMethod::Method9).with_default("TOP_LEFT"),
            ConstOptionSpec::new("color", FactoryMethod::Method8),
            ConstOptionSpec::new("small", FactoryMethod::Method7),
            ConstOptionSpec::new("lowercase", FactoryMethod::Method7),
            ConstOptionSpec::new("textShadow", FactoryMethod::Method7),
            ConstOptionSpec::new("padding", FactoryMethod::Method7),
            ConstOptionSpec::new("hideWhenSelected", FactoryMethod::Method7),
            ConstOptionSpec::new("hideWhenEmpty", FactoryMethod::Method7),
            ConstOptionSpec::new("hideWhenNotEmpty", FactoryMethod::Method7),
            ConstOptionSpec::new("fadeWhenEmpty", FactoryMethod::Method7),
            ConstOptionSpec::new("fadeWhenNotEmpty", FactoryMethod::Method7),
        ],
    ),
    (
        "hurtcam",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("disable-hurt-cam", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hurt-shaking-intensity", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 2.0),
            ConstOptionSpec::new("old-camera-tilt", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "hypixelbedwars",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("colored-beds", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-practice-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bw-hardcore-hearts", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bw-hide-food-bar", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bw-hide-armor-bar", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("custom-trap-alert", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("mute-alert-sound", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("alert-primary-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("alert-sub-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "hypixelmod",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("remove-guild-on-tab", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("remove-guild-motd", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("short-channel-names", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("auto-friend", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("auto-tip", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("auto-g-g", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("anti-g-g", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("auto-who", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("level-head", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hypixel-autocomplete", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("level-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("level-head-number-color", FactoryMethod::Method8).with_default("#FF55FFFF"),
            ConstOptionSpec::new("level-above", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-bedwars-levels-format", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-private-messages", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-team-chat", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-party-chat", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-guild-chat", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-shout", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-spectator-chat", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("remove-lobby-statuses", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-join-messages", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-leave-messages", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-soul-well-announcements", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-mystery-box-announcements", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "hypixelstats",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "hypixeltps",
        &[
            ConstOptionSpec::new("rollingAverageWindow", FactoryMethod::Method4).with_default("10"),
        ],
    ),
    (
        "inventorymod",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("dont-reset-cursor", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("reset-cursor-timeout", FactoryMethod::Method2).with_default("0.3").with_range(0.1, 5.0),
            ConstOptionSpec::new("cursor-reset-chest-screens-only", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "inventorysearch",
        &[
            ConstOptionSpec::new("inventorySearchTheme", FactoryMethod::Method9).with_default("LIGHT"),
            ConstOptionSpec::new("invSearchOnlyOnSkyblock", FactoryMethod::Method7),
            ConstOptionSpec::new("invSearchSearchLore", FactoryMethod::Method7),
            ConstOptionSpec::new("storageOverlayScale", FactoryMethod::Method9).with_default("DEFAULT"),
            ConstOptionSpec::new("invSearchPosition", FactoryMethod::Method9).with_default("BOTTOM_MIDDLE"),
            ConstOptionSpec::new("invSearchHighlightMatching", FactoryMethod::Method7),
            ConstOptionSpec::new("invSearchHighlightMatchingColor", FactoryMethod::Method8),
            ConstOptionSpec::new("invSearchOpenWithKeybind", FactoryMethod::Method7),
            ConstOptionSpec::new("invSearchOpenKeybind", FactoryMethod::Method18),
            ConstOptionSpec::new("invSearchResetOnClose", FactoryMethod::Method7),
        ],
    ),
    (
        "itemcustomizer",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "itemdropprotection",
        &[
            ConstOptionSpec::new("itemDropProtectionProtectedItems", FactoryMethod::Method28),
            ConstOptionSpec::new("itemDropProtectionIconColor", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("itemDropProtectionNonInventory", FactoryMethod::Method7),
            ConstOptionSpec::new("itemDropProtectCreativeInventory", FactoryMethod::Method7),
        ],
    ),
    (
        "itemphysics",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("rotation-speed", FactoryMethod::Method2).with_default("0.5").with_range(0.1, 4.0),
        ],
    ),
    (
        "itemtracker",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-only", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("popup-duration-sec", FactoryMethod::Method2).with_default("5.0").with_range(0.1, 30.0),
        ],
    ),
    (
        "killsounds",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "knockbackgroundgraph",
        &[
            ConstOptionSpec::new("groundScanCap", FactoryMethod::Method1).with_range(1.0, 5.0),
            ConstOptionSpec::new("graphColor", FactoryMethod::Method8),
            ConstOptionSpec::new("graphHitColor", FactoryMethod::Method8),
            ConstOptionSpec::new("graphBackgroundColor", FactoryMethod::Method8),
            ConstOptionSpec::new("graphBorderColor", FactoryMethod::Method8),
            ConstOptionSpec::new("graphShowHits", FactoryMethod::Method7),
            ConstOptionSpec::new("graphWidth", FactoryMethod::Method4),
            ConstOptionSpec::new("graphHeight", FactoryMethod::Method4),
        ],
    ),
    (
        "knockbackjumptiming",
        &[
            ConstOptionSpec::new("perfectColor", FactoryMethod::Method8),
            ConstOptionSpec::new("earlyColor", FactoryMethod::Method8),
            ConstOptionSpec::new("lateColor", FactoryMethod::Method8),
            ConstOptionSpec::new("titleStayTicks", FactoryMethod::Method4),
        ],
    ),
    (
        "knockbackstats",
        &[
            ConstOptionSpec::new("showFallingPercent", FactoryMethod::Method7),
            ConstOptionSpec::new("showStreak", FactoryMethod::Method7),
            ConstOptionSpec::new("showAvgError", FactoryMethod::Method7),
            ConstOptionSpec::new("statSubjectColor", FactoryMethod::Method8),
            ConstOptionSpec::new("statValueColor", FactoryMethod::Method8),
            ConstOptionSpec::new("resetKnockbackStats", FactoryMethod::Method18),
            ConstOptionSpec::new("reset", FactoryMethod::Method14),
        ],
    ),
    (
        "knockbacktrainer",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("target-ticks", FactoryMethod::Method4).with_default("0").with_range(0.0, 6.0),
            ConstOptionSpec::new("window-ticks", FactoryMethod::Method4).with_default("5").with_range(0.0, 10.0),
            ConstOptionSpec::new("falling-hit-sound", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("falling-hit-sound-volume", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
        ],
    ),
    (
        "lighting",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("full-bright", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brightness-boost", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 10.0),
        ],
    ),
    (
        "lightoverlay",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("render-range-limit", FactoryMethod::Method4).with_default("2").with_range(1.0, 12.0),
            ConstOptionSpec::new("fast-updates", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("culling", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("include-sky-light", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-unspawnable-light", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("custom-light-threshold", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("threshold", FactoryMethod::Method4).with_default("15").with_range(0.0, 15.0),
            ConstOptionSpec::new("show-light-value", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("cross-thickness", FactoryMethod::Method2).with_default("2.0").with_range(0.5, 10.0),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("bright-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("dark-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("light-overlay-dynamic-color", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "locatorbar",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-locator-bar", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("detached", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.5),
            ConstOptionSpec::new("use-player-heads", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("player-head-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 2.0),
            ConstOptionSpec::new("player-head-highlight", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("limit-head-range", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("player-head-display-range", FactoryMethod::Method4).with_default("100").with_range(16.0, 332.0),
            ConstOptionSpec::new("show-player-name", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("player-name-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.0),
            ConstOptionSpec::new("only-show-name-when-looking-near", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("limit-name-range", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("player-name-display-range", FactoryMethod::Method4).with_default("100").with_range(16.0, 332.0),
            ConstOptionSpec::new("colored-player-name", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-overlapping-names", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("cut-long-names", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-direction", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-coordinate-directions", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-bar-icons", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("use-xp-bar", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("locator-bar-peek", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("only-show-while-peeking", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "markers",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ding-volume-self", FactoryMethod::Method2).with_default("0.5").with_range(0.0, 1.0),
            ConstOptionSpec::new("ding-volume-others", FactoryMethod::Method2).with_default("0.5").with_range(0.0, 1.0),
            ConstOptionSpec::new("middle-click-remove", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("chat-notify", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("lunar-notify", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("team-members", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scoreboard-teams", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("apollo-teams", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("color-teams", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hypixel-party", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("lunar-friends", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 2.0),
            ConstOptionSpec::new("visible-duration", FactoryMethod::Method4).with_default("20").with_range(5.0, 120.0),
            ConstOptionSpec::new("animate-marker", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("compact-mode", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#40000000"),
            ConstOptionSpec::new("marker-color", FactoryMethod::Method8).with_default("#BEAEE1FC"),
            ConstOptionSpec::new("danger-marker-color", FactoryMethod::Method8).with_default("#BEFF4200"),
            ConstOptionSpec::new("info-marker-color", FactoryMethod::Method8).with_default("#FF349EEB"),
            ConstOptionSpec::new("interest-marker-color", FactoryMethod::Method8).with_default("#FFFFAA00"),
        ],
    ),
    (
        "menublur",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("blur-strength", FactoryMethod::Method4).with_default("4").with_range(0.0, 20.0),
            ConstOptionSpec::new("blur-lunar-toggle", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("blur-lunar-background", FactoryMethod::Method8).with_default("#00000000"),
            ConstOptionSpec::new("blur-inventory-toggle", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("blur-inventory-background", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("blur-pause-toggle", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("blur-pause-background", FactoryMethod::Method8).with_default("#6F000000"),
        ],
    ),
    (
        "minimap",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("minimap-save-as-picture-file", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("map-width", FactoryMethod::Method4).with_default("8").with_range(1.0, 16.0),
            ConstOptionSpec::new("map-height", FactoryMethod::Method4).with_default("8").with_range(1.0, 16.0),
            ConstOptionSpec::new("map-zoom", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 2.0),
            ConstOptionSpec::new("rotate-with-player", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("fit-text-to-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 5.0),
            ConstOptionSpec::new("compass", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("compass-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("compass-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("player-marker-color", FactoryMethod::Method8).with_default("#FF0000FF"),
            ConstOptionSpec::new("player-marker-size", FactoryMethod::Method2).with_default("5.0").with_range(1.0, 10.0),
            ConstOptionSpec::new("entity-marker-opacity", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("entity-marker-size", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 10.0),
            ConstOptionSpec::new("entity-marker-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-coordinates", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-biome", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("preset-biome-color", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-clock", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-am-pm", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("military-time", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-distant-waypoints", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "mobsize",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("player-size-skyblock-only", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("player-size", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.0),
            ConstOptionSpec::new("other-player-size", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.0),
            ConstOptionSpec::new("change-npc-size", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "momentum",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("use-ground-speed", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-average-velocity", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("averaging-period", FactoryMethod::Method4).with_default("8").with_range(1.0, 50.0),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(50.0, 62.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "motionblur",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("value", FactoryMethod::Method4).with_default("5").with_range(1.0, 10.0),
            ConstOptionSpec::new("old-blur", FactoryMethod::Method7),
        ],
    ),
    (
        "mumblelink",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "nametag",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("nametag-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("nametag", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("toggle-nametags", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-nametags-in-f1", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("nametag-background-opacity", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("hide-nametag-f5-passengers", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("replace-own-nametag-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("own-nametag-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("nametag-logo", FactoryMethod::Method7),
        ],
    ),
    (
        "nickhider",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-name", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-real-name", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-others-names", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("custom-suffix", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-lobby-i-d", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-own-skin", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-real-skin", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-others-skin", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "onesevenvisuals",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("use-item-while-digging", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("always-swing", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "overlaymod",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("minimal-view-bobbing", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("no-map-bobbing", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("fire-height", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 2.0),
            ConstOptionSpec::new("fire-block-height", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 2.0),
            ConstOptionSpec::new("shield-height", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 2.0),
            ConstOptionSpec::new("pumpkin-overlay", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("spyglass-overlay", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("frost-overlay", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("fishing-bobber-overlay", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("hide-foliage", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("entity-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ground-arrows", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("stuck-arrows", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hide-skulls", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("clear-glass", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("clear-glass-transparency", FactoryMethod::Method2).with_default("0.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("clear-colored-glass", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("clear-glass-outline", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("clear-glass-outline-thickness", FactoryMethod::Method4).with_default("1").with_range(1.0, 3.0),
            ConstOptionSpec::new("clear-glass-outline-transparency", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("ore-outlines", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("smart-outline-colors", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("shiny-ore-outlines", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ore-outline-thickness", FactoryMethod::Method4).with_default("1").with_range(1.0, 3.0),
            ConstOptionSpec::new("diamond-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("gold-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("iron-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("lapis-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("redstone-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("emerald-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("coal-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("nether-quartz-ore-outline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("barrier-outlines", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("barrier-outline-thickness", FactoryMethod::Method4).with_default("1").with_range(1.0, 3.0),
            ConstOptionSpec::new("barrier-outline-color", FactoryMethod::Method8).with_default("#BFFF0000"),
            ConstOptionSpec::new("colored-string", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bold-string", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("string-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("override-xp-orb-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("xp-orb-color", FactoryMethod::Method8).with_default("#8080FF20"),
            ConstOptionSpec::new("xp-hotbar-text-color", FactoryMethod::Method8).with_default("#FF80FF20"),
            ConstOptionSpec::new("custom-fishing-line", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("fishing-line-thickness", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 3.0),
            ConstOptionSpec::new("fishing-line-color", FactoryMethod::Method8).with_default("#FF000000"),
            ConstOptionSpec::new("custom-gui-colors", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("container-tint", FactoryMethod::Method8).with_default("#FF4B4B4B"),
            ConstOptionSpec::new("hotbar-tint", FactoryMethod::Method8).with_default("#FF4B4B4B"),
            ConstOptionSpec::new("menu-tint", FactoryMethod::Method8).with_default("#FF4B4B4B"),
            ConstOptionSpec::new("gui-text-color", FactoryMethod::Method8).with_default("#FFD7D7D7"),
            ConstOptionSpec::new("menu-text-color", FactoryMethod::Method8).with_default("#FFD7D7D7"),
            ConstOptionSpec::new("headless-horses", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("headless-l-lamas", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("headless-camels", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("disable-death-animation", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("disable-damage-overlay", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("disable-fire-overlay", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-helmet", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-chest", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-leggings", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-boots", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("self-only", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("totem-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 1.5),
            ConstOptionSpec::new("held-item-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 1.5),
        ],
    ),
    (
        "packdisplay",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("pack-icon", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("pack-description", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("pack-extension", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("move-title-down", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ignore-server-pack", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("24").with_range(12.0, 64.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("description-replacement-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("keep-bold", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("keep-italic", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("keep-underline", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("keep-strikethrough", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("keep-obfuscated", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_range(60.0, 300.0),
        ],
    ),
    (
        "packorganizer",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-incompatible", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "particlechanger",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("always-enchant-strikes", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-first-person-particles", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-block-break-particles", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-all-particles", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 2.0),
            ConstOptionSpec::new("particle-multiplier", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 10.0),
            ConstOptionSpec::new("hide-particle", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("overlay-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("show-blood-particles", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("blood-multiplier", FactoryMethod::Method4).with_default("1").with_range(1.0, 10.0),
            ConstOptionSpec::new("player-blood-particles", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("entity-blood-particles", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("play-blood-sound", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("affect-enchanted-weapons", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "pvpinfo",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("reset-on-world-change", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "quickplay",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "radio",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("volume", FactoryMethod::Method4).with_default("50").with_range(0.0, 100.0),
            ConstOptionSpec::new("mute-radio", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-cover-art", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-progress", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("song-scroll-animation", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-when-nothing-playing", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bold-arist-name", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("bold-song-name", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-duration", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-play-button", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("140").with_range(60.0, 300.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("24").with_range(22.0, 64.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("song-name-text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("artist-name-text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("radio-progress-bar-color", FactoryMethod::Method8).with_default("#FF4F94FC"),
        ],
    ),
    (
        "reachdisplay",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("reverse-order", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-zero", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("highlight-attackable-players", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("highlight-color", FactoryMethod::Method8).with_default("#4D00FF00"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("65").with_range(40.0, 72.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "replaymod",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("indicator", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("auto-post-process", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-server-ip", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("auto-sync", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("timeline-length", FactoryMethod::Method4).with_default("1800").with_range(1500.0, 2100.0),
            ConstOptionSpec::new("ask-for-open-eye", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skip-post-render-gui", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skip-post-screenshot-gui", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("path-preview", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("lunar-u-i", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("notifications", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("record-singleplayer", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("record-server", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("auto-start-recording", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("rename-dialog", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-chat", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "rewind",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "screenshot",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("copy-automatically", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("upload-option", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("tweet-option", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("copy-option", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("delete-option", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("world-details", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "scrollabletooltips",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("start-at-top", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("vertical-keybind", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("tooltip-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 2.5),
            ConstOptionSpec::new("tooltip-free-scroll", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("line-shift-mode", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7),
            ConstOptionSpec::new("wrap-text", FactoryMethod::Method7),
        ],
    ),
    (
        "shaderpackdisplay",
        &[
            ConstOptionSpec::new("displayPrefix", FactoryMethod::Method7),
            ConstOptionSpec::new("showIfNoShaders", FactoryMethod::Method7),
        ],
    ),
    (
        "shields",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("enable-shield-colors", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("shield-active-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("shield-inactive-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("animate-color-transition", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("shield-inactive-sound", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("shield-use-sound", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ignore5-ticks", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("better-blocking", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "shinypots",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("colored-potions", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("render-glint-behind-potion", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("render-entire-slot", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "shulkerpreview",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("always-preview", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("colored-shulker-preview", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "skyblock",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-alert-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.2, 2.5),
            ConstOptionSpec::new("middle-click-armor-fix", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-autocomplete-warps", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-hide-hearts", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-hide-absorb", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("only-movers-on-skyblock", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-subject-color", FactoryMethod::Method8).with_default("#FFFFAA00"),
            ConstOptionSpec::new("skyblock-separator-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("skyblock-value-color", FactoryMethod::Method8).with_default("#FFAAAAAA"),
            ConstOptionSpec::new("fix-lava-bobber", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-use-tick-timers", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-line-thickness", FactoryMethod::Method2).with_default("4.0").with_range(1.0, 10.0),
            ConstOptionSpec::new("custom-chime-volume-enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("custom-chime-volume", FactoryMethod::Method2).with_default("0.5").with_range(0.0, 1.0),
            ConstOptionSpec::new("auto-copy-rare-drops", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-middle-click-items", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-creation-date", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-item-id", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-hide-ex-coops", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-hide-magic-soup-messages", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-hide-players-near-n-p-cs", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-hide-others-gifts", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-adblock", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-hide-hunger", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-hide-armor", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("griffin-burrow-estimates", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("burrow-estimate-color", FactoryMethod::Method8).with_default("#FFFFFF00"),
            ConstOptionSpec::new("burrow-estimate-line", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("burrow-estimate-beam", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("burrow-estimates-prioritize-player-waypoints", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("burrow-warp-to-nearest-alert", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("burrow-mob-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("burrow-treasure-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("burrow-start-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("burrow-unknown-color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("burrow-beam", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("highlight-glowing-mushrooms", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-wishing-compass", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-finished-commissions", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-metal-detector", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sky-block-metal-detector-line", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("replace-lava-with-water-crimson", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("replace-lava-with-water-everywhere", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-fishing-hide-players", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-fishing-hotspot-locator", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("slayer-boss-timer", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("slayer-mini-boss-alert", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("inactive-effigy-waypoints", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("vampire-steak-display", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("vampire-ichor-display", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("gravity-well-waypoints", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-kuudra-health", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("highlight-end-nodes", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-giant-h-p-at-feet", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-professor-guardian-h-p", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-dungeon-quality", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("skyblock-secrets-collected", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-hide-non-starred", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-terminal-split-timers", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("enable-dungeon-routes", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("default-secret-routes-enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("secret-routes-names-at-start", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-name-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("secret-routes-disable-help-text", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-allow-pearling", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-superboom", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-block", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-lever", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-etherwarp", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-secret", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-misc", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("secret-routes-disable-pearls", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-midas-staff", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-falling-blocks", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sb-menu-click-to-command", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-bow-reequip", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("skyblock-hide-random-bossbars", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("taller-crops", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("dungeon-secrets-collected", FactoryMethod::Method7),
        ],
    ),
    (
        "slotbinding",
        &[
            ConstOptionSpec::new("slotBindingKeybind", FactoryMethod::Method18),
            ConstOptionSpec::new("slotBindingSkyBlockOnly", FactoryMethod::Method7),
            ConstOptionSpec::new("slotBindingLockBound", FactoryMethod::Method7),
            ConstOptionSpec::new("slotBindingIcons", FactoryMethod::Method7),
            ConstOptionSpec::new("slotBindingIconColor", FactoryMethod::Method8),
        ],
    ),
    (
        "slotlocking",
        &[
            ConstOptionSpec::new("slotLockingKeyBind", FactoryMethod::Method18),
            ConstOptionSpec::new("slotLockingSkyblockOnly", FactoryMethod::Method7),
            ConstOptionSpec::new("slotLockingColorOption", FactoryMethod::Method8).with_default("#FF303030"),
        ],
    ),
    (
        "snaplook",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("smooth-camera", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("snaplook-toggle-mode", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "soundchanger",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "staffxray",
        &[
            ConstOptionSpec::new("xrayToggle", FactoryMethod::Method18),
            ConstOptionSpec::new("opacity", FactoryMethod::Method4).with_default("120"),
            ConstOptionSpec::new("xrayBlockList", FactoryMethod::Method27),
        ],
    ),
    (
        "stopwatch",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("reset-every-start", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("56").with_range(44.0, 120.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("18").with_range(10.0, 22.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "tab",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("toggle-key-tab", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("disable-header", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("display-player-head", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("disable-footer", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-n-p-c", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-lunar-icons-on-right", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("header-color", FactoryMethod::Method8).with_default("#80000000"),
            ConstOptionSpec::new("footer-color", FactoryMethod::Method8).with_default("#80000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#80000000"),
            ConstOptionSpec::new("ping-row", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("rows-color", FactoryMethod::Method8).with_default("#20000000"),
            ConstOptionSpec::new("highlight-own-name", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("name-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("name-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("move-self-to-top", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-ping", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("hide-ping-if-over500", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("display-ping-as-number", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("ping-number-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("dynamic-ping-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("low-ping-number-color", FactoryMethod::Method8).with_default("#FF55FF55"),
            ConstOptionSpec::new("medium-ping-number-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("high-ping-number-color", FactoryMethod::Method8).with_default("#FFFF5555"),
            ConstOptionSpec::new("extreme-ping-number-color", FactoryMethod::Method8).with_default("#FFAA0000"),
            ConstOptionSpec::new("ping-number-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
            ConstOptionSpec::new("tab-logo", FactoryMethod::Method7),
        ],
    ),
    (
        "teamview",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("apollo-teams", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("teamview-hypixel", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("hypixel-team-color", FactoryMethod::Method8).with_default("#FF2BFF41"),
            ConstOptionSpec::new("hypixel-party-color", FactoryMethod::Method8).with_default("#FFF6C634"),
        ],
    ),
    (
        "tiertagger",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("switch-order", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("combine-separate-nametags", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color-h-t1", FactoryMethod::Method8).with_default("#FFFFCF4A"),
            ConstOptionSpec::new("color-m-t1", FactoryMethod::Method8).with_default("#FFEAC14F"),
            ConstOptionSpec::new("color-l-t1", FactoryMethod::Method8).with_default("#FFD5B355"),
            ConstOptionSpec::new("color-h-t2", FactoryMethod::Method8).with_default("#FFA4B3C7"),
            ConstOptionSpec::new("color-m-t2", FactoryMethod::Method8).with_default("#FF96A0AE"),
            ConstOptionSpec::new("color-l-t2", FactoryMethod::Method8).with_default("#FF888D95"),
            ConstOptionSpec::new("color-h-t3", FactoryMethod::Method8).with_default("#FFDD8849"),
            ConstOptionSpec::new("color-m-t3", FactoryMethod::Method8).with_default("#FFC8783C"),
            ConstOptionSpec::new("color-l-t3", FactoryMethod::Method8).with_default("#FFB36830"),
            ConstOptionSpec::new("color-h-t4", FactoryMethod::Method8).with_default("#FF655B79"),
            ConstOptionSpec::new("color-m-t4", FactoryMethod::Method8).with_default("#FF655B79"),
            ConstOptionSpec::new("color-l-t4", FactoryMethod::Method8).with_default("#FF655B79"),
            ConstOptionSpec::new("color-h-t5", FactoryMethod::Method8).with_default("#FF655B79"),
            ConstOptionSpec::new("color-m-t5", FactoryMethod::Method8).with_default("#FF655B79"),
            ConstOptionSpec::new("color-l-t5", FactoryMethod::Method8).with_default("#FF655B79"),
            ConstOptionSpec::new("mc-tiers-format", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("suffix", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("separate-nametag", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-gm-icons", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-region", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-retired", FactoryMethod::Method7).with_default("false"),
        ],
    ),
    (
        "timechanger",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("time-changer-time", FactoryMethod::Method4).with_default("12000").with_range(0.0, 24000.0),
            ConstOptionSpec::new("horizon-y-level", FactoryMethod::Method4).with_default("63").with_range(0.0, 63.0),
            ConstOptionSpec::new("use-real-time", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("time-passage", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("speed", FactoryMethod::Method4).with_default("1").with_range(0.0, 20.0),
        ],
    ),
    (
        "titles",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.5, 1.5),
            ConstOptionSpec::new("show-in-hud-editor", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("title-color", FactoryMethod::Method8).with_default("#FFFF5555"),
            ConstOptionSpec::new("subtitle-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("keep-title-centered", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-title", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-subtitle", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("lock-to-vanilla-position", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("use-minecraft-g-u-i-scale", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "tntcountdown",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("adjust-fuse-time", FactoryMethod::Method4).with_default("0").with_range(-80.0, 80.0),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("static-countdown-color", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("color", FactoryMethod::Method8).with_default("#FF00FF00"),
            ConstOptionSpec::new("prefix-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "togglesneak",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("toggle-sprint", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("always-sprint", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sprint-keybind-override", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("toggle-sneak", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("sneak-keybind-override", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("toggle-sneak-container", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("double-tap", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("fly-boost", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("fly-boost-amount", FactoryMethod::Method4).with_default("4").with_range(2.0, 8.0),
            ConstOptionSpec::new("restrict-fly-boost", FactoryMethod::Method7).with_default("true"),
        ],
    ),
    (
        "totemcounter",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-for-self", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-tab-list", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("flip", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("count-color", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-nametag", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-prefix", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("separate-nametag", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("render-first", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("prefix-color", FactoryMethod::Method8).with_default("#FFFFFF55"),
        ],
    ),
    (
        "viewangles",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("decimal-places", FactoryMethod::Method4).with_default("2").with_range(0.0, 10.0),
            ConstOptionSpec::new("show-yaw", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-pitch", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("optimal-pitch-indicator", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("ascend-target", FactoryMethod::Method2).with_default("-40.0").with_range(-90.0, 0.0),
            ConstOptionSpec::new("descend-target", FactoryMethod::Method2).with_default("40.0").with_range(0.0, 90.0),
            ConstOptionSpec::new("show-speed", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-altitude", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-in-first-person", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-in-third-person", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-while-elytra-flying-only", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("reverse-order", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("brackets", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("bracket-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("static-background-width", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("static-background-height", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("background-width", FactoryMethod::Method4).with_default("80").with_range(20.0, 200.0),
            ConstOptionSpec::new("background-height", FactoryMethod::Method4).with_default("30").with_range(20.0, 60.0),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#6F000000"),
            ConstOptionSpec::new("label-color", FactoryMethod::Method8).with_default("#FFFFAA00"),
            ConstOptionSpec::new("value-color", FactoryMethod::Method8).with_default("#FFAAAAAA"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
        ],
    ),
    (
        "waila",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("always-show", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("show-entities", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-cosmetics", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-sprays", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("show-companions", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("border", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("border-thickness", FactoryMethod::Method2).with_default("0.5").with_range(0.5, 3.0),
            ConstOptionSpec::new("show-block-coords", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("block-coords-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("show-correct-tool", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("correct-tool-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("show-break-time", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("break-time-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("show-light-level", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("light-level-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("text-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("background-color", FactoryMethod::Method8).with_default("#80000000"),
            ConstOptionSpec::new("border-color", FactoryMethod::Method8).with_default("#9F000000"),
            ConstOptionSpec::new("vertical-spacing", FactoryMethod::Method4).with_default("3").with_range(1.0, 10.0),
            ConstOptionSpec::new("horizontal-spacing", FactoryMethod::Method4).with_default("3").with_range(1.0, 10.0),
        ],
    ),
    (
        "waypoints",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("add-waypoints-from-chat", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("confirm-delete", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("death-waypoint", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("limit-death-waypoints", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("max-death-waypoints", FactoryMethod::Method4).with_default("3").with_range(1.0, 20.0),
            ConstOptionSpec::new("waypoint-beams", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("box-border", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("text-shadow", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("box-padding", FactoryMethod::Method2).with_default("4.0").with_range(1.0, 8.0),
            ConstOptionSpec::new("show-icons", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("label-scale", FactoryMethod::Method2).with_default("1.0").with_range(0.1, 2.0),
            ConstOptionSpec::new("icon-scale", FactoryMethod::Method2).with_default("1.5").with_range(0.1, 3.0),
            ConstOptionSpec::new("highlight-waypoint-block", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("highlight-waypoint-block-line-width", FactoryMethod::Method2).with_default("4.0").with_range(1.5, 7.5),
            ConstOptionSpec::new("waypoint-show-distance", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("only-show-when-looking-near", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("add-from-chat", FactoryMethod::Method7),
        ],
    ),
    (
        "weatherchanger",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("rain-strength", FactoryMethod::Method2).with_default("1.0").with_range(0.0, 1.0),
            ConstOptionSpec::new("rain-color", FactoryMethod::Method8).with_default("#FFFFFFFF"),
            ConstOptionSpec::new("thunder-storm", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("play-thunder-sound", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("lightning-freq", FactoryMethod::Method2).with_default("1.0").with_range(1.0, 20.0),
            ConstOptionSpec::new("lightning-radius-x-z", FactoryMethod::Method2).with_default("128.0").with_range(8.0, 512.0),
            ConstOptionSpec::new("lightning-offset-y", FactoryMethod::Method2).with_default("0.0").with_range(-64.0, 64.0),
        ],
    ),
    (
        "worldeditcui",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("position-one-color", FactoryMethod::Method8).with_default("#FF0000FF"),
            ConstOptionSpec::new("position-two-color", FactoryMethod::Method8).with_default("#FFFF0000"),
            ConstOptionSpec::new("outline-color", FactoryMethod::Method8).with_default("#FF00FF00"),
        ],
    ),
    (
        "zoom",
        &[
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("toggle-key-zoom", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("smooth-camera", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("smooth-zoom", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("variable-zoom", FactoryMethod::Method7).with_default("false"),
            ConstOptionSpec::new("zoom-scroll-speed", FactoryMethod::Method2).with_default("1.0").with_range(0.25, 5.0),
            ConstOptionSpec::new("zoom-divisor", FactoryMethod::Method4).with_default("4").with_range(2.0, 10.0),
            ConstOptionSpec::new("camera-sensitivity", FactoryMethod::Method2).with_default("1.0").with_range(0.1, 2.0),
        ],
    ),
];

/// Option specs for one registry module id, or an empty slice when it has none.
///
/// The lookup is `const` so a `ModuleDef` can resolve its table in a static
/// context ([`crate::modules::ModuleDef::options`]). It matches the registry id
/// exactly; [`crate::modules::find`] resolves catalog spellings first.
pub const fn module_options(id: &str) -> &'static [ConstOptionSpec] {
    let mut index = 0;
    while index < MODULE_OPTIONS.len() {
        let (key, specs) = MODULE_OPTIONS[index];
        if str_eq(key, id) {
            return specs;
        }
        index += 1;
    }
    &[]
}

/// Compares two strings byte for byte in a `const` context.
const fn str_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// Total number of option specs in [`MODULE_OPTIONS`].
pub fn option_count() -> usize {
    MODULE_OPTIONS.iter().map(|(_, specs)| specs.len()).sum()
}

/// Every option spec with its module id, in `REGISTRY` order.
pub fn all_registry_options() -> Vec<(&'static str, ConstOptionSpec)> {
    MODULE_OPTIONS
        .iter()
        .flat_map(|(id, specs)| specs.iter().map(move |spec| (*id, *spec)))
        .collect()
}

/// One option tree over the whole module registry.
///
/// Every [`REGISTRY`](crate::modules::REGISTRY) row is a root, in registry
/// order, and its [`ConstOptionSpec`] rows hang below it
/// (`"zoom" -> "zoom-divisor"`). Dotted keys nest inside a module; a module
/// without options keeps an empty root.
///
/// Fallible because the tree is bounded
/// ([`MAX_NODES`](crate::options::tree::MAX_NODES),
/// [`MAX_DEPTH`](crate::options::tree::MAX_DEPTH)) and rejects duplicate,
/// empty-segment or over-long ids.
pub fn registry_option_tree() -> Result<OptionTree, TreeError> {
    OptionTree::from_registry()
}

/// The subtree of one module, ids exactly as the module declares them (no
/// module prefix). Unknown module ids yield an empty tree.
pub fn module_option_tree(id: &str) -> Result<OptionTree, TreeError> {
    OptionTree::from_module(id)
}

/// Visible UI rows of the whole registry under a serialized expansion state.
///
/// The state is applied to a fresh [`registry_option_tree`], so an id that no
/// longer exists is skipped and a state written by a newer version is refused
/// with [`TreeError::ExpansionVersion`].
pub fn flatten_registry_for_ui(state: &ExpansionState) -> Result<Vec<UiRow>, TreeError> {
    let mut tree = registry_option_tree()?;
    tree.apply_expansion_state(state)?;
    Ok(tree.flatten_expanded())
}

/// Encodes one module's options as an `options::wire` batch document.
///
/// `Ok(None)` when the module has no options. The rows carry the spec default
/// and the spec's range, step and enum choices.
pub fn module_wire_batch(id: &str) -> Result<Option<String>, WireError> {
    let specs = module_options(id);
    if specs.is_empty() {
        return Ok(None);
    }
    let options = specs
        .iter()
        .map(|spec| WireOption::from_spec(spec, None))
        .collect::<Result<Vec<_>, _>>()?;
    encode_batch(&options).map(Some)
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::PathBuf;

    use serde_json::Value;

    use crate::modules::REGISTRY;
    use crate::options::{decode_batch, OptionType, OptionValue, WIRE_VERSION};

    /// Folds an id or key the way the catalogs differ: case and separators ignored.
    fn fold(text: &str) -> String {
        text.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase()
    }

    /// Path to a research artifact, relative to the workspace root.
    fn research_path(relative: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative)
    }

    /// `modules` array of a catalog, or `None` when the artifact is absent.
    fn catalog(relative: &str) -> Option<Vec<Value>> {
        let path = research_path(relative);
        if !path.exists() {
            eprintln!("skip: {} is not present", path.display());
            return None;
        }
        let text = std::fs::read_to_string(&path).expect("the catalog reads");
        let root: Value = serde_json::from_str(&text).expect("the catalog parses");
        Some(root["modules"].as_array().expect("modules is an array").clone())
    }

    fn option_count_of(module: &Value) -> usize {
        module["options"].as_array().map_or(0, Vec::len)
    }

    fn first_module<'a>(modules: &'a [Value], id: &str) -> Option<&'a Value> {
        let wanted = fold(id);
        modules
            .iter()
            .find(|module| fold(module["id"].as_str().unwrap_or_default()) == wanted)
    }

    /// Catalog module for a registry row, by registry id then Lunar id.
    fn row_module<'a>(modules: &'a [Value], def: &crate::modules::ModuleDef) -> Option<&'a Value> {
        let mut keys = vec![def.id];
        if !def.lunar_id.is_empty() {
            keys.push(def.lunar_id);
        }
        keys.into_iter().find_map(|key| first_module(modules, key))
    }

    #[test]
    fn table_keys_are_registry_ids_and_lookup_works() {
        let mut seen = HashSet::new();
        for (id, specs) in MODULE_OPTIONS {
            assert!(seen.insert(*id), "duplicate table entry {id}");
            assert!(
                REGISTRY.iter().any(|def| def.id == *id),
                "{id} is not a registry id"
            );
            assert!(!specs.is_empty(), "{id} has an empty table entry");
            assert_eq!(module_options(id), *specs);
        }
        for def in REGISTRY {
            assert_eq!(def.options(), module_options(def.id), "{}", def.id);
        }
        assert!(module_options("nope").is_empty());
        assert!(module_options("servercommandconfig").is_empty());
    }

    #[test]
    fn catalog_counts_match_the_generated_table() {
        let (Some(installed), Some(reversal)) = (
            catalog("research/data/lunar-modules-options.json"),
            catalog("research/data/lunar-reversal-modules.json"),
        ) else {
            return;
        };
        // Source totals: installed jar 102/1553, reversal 176/1484.
        assert_eq!(installed.len(), 102);
        assert_eq!(installed.iter().map(option_count_of).sum::<usize>(), 1553);
        assert_eq!(reversal.len(), 176);
        assert_eq!(reversal.iter().map(option_count_of).sum::<usize>(), 1484);

        // Mapped per registry row, installed jar preferred.
        let mut installed_rows = 0;
        let mut installed_options = 0;
        let mut reversal_rows = 0;
        let mut reversal_options = 0;
        for def in REGISTRY {
            if let Some(module) = row_module(&installed, def) {
                installed_rows += 1;
                installed_options += option_count_of(module);
            } else if let Some(module) = row_module(&reversal, def) {
                if option_count_of(module) > 0 {
                    reversal_rows += 1;
                    reversal_options += option_count_of(module);
                }
            }
        }
        assert_eq!((installed_rows, installed_options), (99, 1456));
        // 15 registry rows map to reversal; servercommandconfig carries none.
        assert_eq!((reversal_rows, reversal_options), (14, 69));

        // 25 legacy pairs: 13 fold onto a catalog key, 12 are new.
        assert_eq!(option_count(), installed_options + reversal_options + 12);
        assert_eq!(option_count(), 1537);
        assert_eq!(MODULE_OPTIONS.len(), 120);
    }

    #[test]
    fn every_catalog_module_with_options_has_a_table() {
        for relative in [
            "research/data/lunar-modules-options.json",
            "research/data/lunar-reversal-modules.json",
        ] {
            let Some(modules) = catalog(relative) else {
                continue;
            };
            for module in &modules {
                if option_count_of(module) == 0 {
                    continue;
                }
                let id = module["id"].as_str().unwrap_or_default();
                let Some(def) = REGISTRY.iter().find(|def| {
                    fold(def.id) == fold(id)
                        || (!def.lunar_id.is_empty() && fold(def.lunar_id) == fold(id))
                }) else {
                    continue; // no registry row (internal class or absent mod)
                };
                assert!(
                    !module_options(def.id).is_empty(),
                    "{} ({id}) has catalog options but no table entry",
                    def.id
                );
            }
        }
    }

    #[test]
    fn spot_checks_the_known_modules() {
        let zoom = module_options("zoom");
        assert_eq!(zoom.len(), 8, "zoom options");
        let scroll = zoom
            .iter()
            .find(|spec| spec.key == "zoom-scroll-speed")
            .expect("zoom-scroll-speed");
        assert_eq!(scroll.factory, FactoryMethod::Method2);
        assert_eq!(scroll.option_type(), OptionType::Float);
        assert_eq!((scroll.min, scroll.max), (Some(0.25), Some(5.0)));
        let divisor = zoom
            .iter()
            .find(|spec| spec.key == "zoom-divisor")
            .expect("zoom-divisor");
        assert_eq!(divisor.factory, FactoryMethod::Method4);
        assert_eq!((divisor.min, divisor.max), (Some(2.0), Some(10.0)));
        let sensitivity = zoom
            .iter()
            .find(|spec| spec.key == "camera-sensitivity")
            .expect("camera-sensitivity");
        assert_eq!((sensitivity.min, sensitivity.max), (Some(0.1), Some(2.0)));

        let chat = module_options("chat");
        assert_eq!(chat.len(), 43, "chat options");
        for key in ["chat-timestamps", "chat-background-opacity", "chat-ping-sound"] {
            assert!(chat.iter().any(|spec| spec.key == key), "chat.{key}");
        }

        let armor = module_options("armor-status");
        let color = armor
            .iter()
            .find(|spec| spec.key == "background-color")
            .expect("armor-status.background-color");
        assert_eq!(color.option_type(), OptionType::Color);
        assert_ne!(color.option_type(), OptionType::Toggle);
        assert!(matches!(
            color.default_value().expect("colour default"),
            OptionValue::Color(_)
        ));

        // 300 colours are colours, never booleans; 952 rows are toggles.
        let all = all_registry_options();
        assert_eq!(
            all.iter().filter(|(_, spec)| spec.option_type() == OptionType::Color).count(),
            300
        );
        assert_eq!(
            all.iter().filter(|(_, spec)| spec.option_type() == OptionType::Toggle).count(),
            952
        );
        for (id, spec) in &all {
            if spec.option_type() == OptionType::Color {
                assert!(
                    matches!(spec.default_value(), Ok(OptionValue::Color(_))),
                    "{id}:{} colour default",
                    spec.key
                );
            }
        }
    }

    #[test]
    fn wire_batch_round_trips_one_module() {
        let document = module_wire_batch("zoom")
            .expect("zoom encodes")
            .expect("zoom has options");
        let batch = decode_batch(&document).expect("the batch decodes");
        assert_eq!(batch.version, WIRE_VERSION);
        assert!(batch.errors.is_empty(), "{:?}", batch.errors);
        let specs = module_options("zoom");
        assert_eq!(batch.options.len(), specs.len());
        for (spec, option) in specs.iter().zip(&batch.options) {
            assert_eq!(option.key, spec.key);
            assert_eq!(&WireOption::from_spec(spec, None).unwrap(), option);
        }
        assert!(module_wire_batch("servercommandconfig").unwrap().is_none());
        assert!(module_wire_batch("nope").unwrap().is_none());
    }

    #[test]
    fn every_spec_builds_and_every_batch_decodes() {
        for (id, specs) in MODULE_OPTIONS {
            for spec in *specs {
                spec.default_value()
                    .unwrap_or_else(|err| panic!("{id}:{} default: {err}", spec.key));
                WireOption::from_spec(spec, None)
                    .unwrap_or_else(|err| panic!("{id}:{} wire: {err}", spec.key));
            }
            let document = module_wire_batch(id).unwrap().unwrap();
            let batch = decode_batch(&document).unwrap();
            assert_eq!(batch.options.len(), specs.len(), "{id}");
            assert!(batch.errors.is_empty(), "{id}: {:?}", batch.errors);
        }
    }

    #[test]
    fn no_duplicate_option_keys_per_module() {
        for (id, specs) in MODULE_OPTIONS {
            let mut seen = HashSet::new();
            for spec in *specs {
                assert!(seen.insert(fold(spec.key)), "{id} repeats {}", spec.key);
            }
        }
    }

    #[test]
    fn legacy_pairs_are_covered() {
        for def in REGISTRY {
            let specs = def.options();
            for (key, _) in def.default_options {
                assert!(
                    specs.iter().any(|spec| fold(spec.key) == fold(key)),
                    "{}:{key} is not in the table",
                    def.id
                );
            }
        }
    }

    #[test]
    fn all_registry_options_flattens_the_table() {
        let all = all_registry_options();
        assert_eq!(all.len(), option_count());
        assert_eq!(
            all.len(),
            MODULE_OPTIONS
                .iter()
                .map(|(_, specs)| specs.len())
                .sum::<usize>()
        );
        for (id, spec) in &all {
            assert!(module_options(id).contains(spec), "{id}:{}", spec.key);
        }
    }

    #[test]
    fn registry_option_tree_has_one_root_per_module() {
        let tree = registry_option_tree().expect("the registry tree builds");
        assert_eq!(tree.root_nodes().len(), REGISTRY.len());
        let roots: Vec<&str> = tree
            .root_nodes()
            .iter()
            .map(|&index| tree.node_at(index).expect("root exists").id.as_str())
            .collect();
        let modules: Vec<&str> = REGISTRY.iter().map(|def| def.id).collect();
        assert_eq!(roots, modules);
    }

    #[test]
    fn every_registry_spec_appears_exactly_once() {
        let tree = registry_option_tree().expect("the registry tree builds");
        let all = all_registry_options();
        assert_eq!(all.len(), option_count());

        // Every spec owns one node, under its module root, carrying its spec.
        for &(module, spec) in &all {
            let id = format!("{module}.{}", spec.key);
            let index = tree.index_of(id.as_str()).unwrap_or_else(|_| panic!("missing {id}"));
            assert_eq!(&tree.node_at(index).expect("node exists").spec, &spec, "{id}");
        }

        // Node total: one root per module, one node per spec, plus the synthetic
        // prefix nodes a dotted key needs (none today, but the count must stay
        // exact when the generated keys grow).
        let mut synthetic = HashSet::new();
        for &(module, spec) in &all {
            let segments: Vec<&str> = spec.key.split('.').collect();
            for end in 1..segments.len() {
                let prefix = segments[..end].join(".");
                if !module_options(module).iter().any(|candidate| candidate.key == prefix) {
                    synthetic.insert(format!("{module}.{prefix}"));
                }
            }
        }
        assert_eq!(tree.len(), REGISTRY.len() + all.len() + synthetic.len());
    }

    #[test]
    fn registry_tree_depth_is_bounded() {
        let tree = registry_option_tree().expect("the registry tree builds");
        let order = tree.walk_dfs(usize::MAX);
        let mut max_depth = 0usize;
        for index in order {
            let node = tree.node_at(index).expect("node exists");
            max_depth = max_depth.max(node.depth);
            match node.parent {
                Some(parent) => assert_eq!(
                    node.depth,
                    tree.node_at(parent).expect("parent exists").depth + 1,
                    "{}",
                    node.id
                ),
                None => assert_eq!(node.depth, 0, "{}", node.id),
            }
        }
        assert!(
            max_depth < crate::options::tree::MAX_DEPTH,
            "depth {max_depth} hits the cap {}",
            crate::options::tree::MAX_DEPTH
        );
    }

    #[test]
    fn search_finds_zoom_divisor_with_ancestors() {
        let tree = registry_option_tree().expect("the registry tree builds");
        let hits = tree.search("zoom-divisor");
        let ids: Vec<&str> = hits
            .iter()
            .map(|&index| tree.node_at(index).expect("node exists").id.as_str())
            .collect();
        // The module root is kept as an ancestor even though it does not match.
        assert_eq!(ids, ["zoom", "zoom.zoom-divisor"]);
        let zoom_hits: Vec<&str> = tree
            .search("zoom")
            .into_iter()
            .map(|index| tree.node_at(index).expect("node exists").id.as_str())
            .collect();
        assert!(zoom_hits.contains(&"zoom.zoom-divisor"), "{zoom_hits:?}");
    }

    #[test]
    fn flatten_registry_for_ui_follows_expansion_state() {
        let mut state = ExpansionState::new();
        let collapsed = flatten_registry_for_ui(&state).expect("the registry flattens");
        assert_eq!(collapsed.len(), REGISTRY.len());
        assert!(collapsed.iter().all(|row| row.depth == 0 && row.indent.is_empty()));

        state.expanded.push("zoom".to_string());
        let rows = flatten_registry_for_ui(&state).expect("the registry flattens");
        assert_eq!(rows.len(), REGISTRY.len() + module_options("zoom").len());
        let zoom_row = rows.iter().position(|row| row.id == "zoom").expect("zoom row");
        let divisor = rows
            .iter()
            .position(|row| row.id == "zoom.zoom-divisor")
            .expect("zoom-divisor row");
        assert!(zoom_row < divisor);
        assert_eq!(rows[divisor].depth, 1);
        assert_eq!(rows[divisor].indent, crate::options::tree::INDENT);

        // A child expanded under a collapsed parent stays hidden.
        state.expanded.push("zoom.zoom-divisor".to_string());
        state.expanded.retain(|id| id != "zoom");
        let rows = flatten_registry_for_ui(&state).expect("the registry flattens");
        assert_eq!(rows.len(), REGISTRY.len());
        assert!(!rows.iter().any(|row| row.id == "zoom.zoom-divisor"));

        // A state written by a newer version is refused, not silently ignored.
        let future = ExpansionState {
            version: crate::options::tree::EXPANSION_STATE_VERSION + 1,
            expanded: Vec::new(),
        };
        assert!(matches!(
            flatten_registry_for_ui(&future),
            Err(TreeError::ExpansionVersion { .. })
        ));
    }

    #[test]
    fn module_subtrees_match_the_registry_tree() {
        let registry = registry_option_tree().expect("the registry tree builds");
        for def in REGISTRY {
            let subtree = module_option_tree(def.id).expect("module subtree builds");
            for &root in subtree.root_nodes() {
                let id = format!("{}.{}", def.id, subtree.node_at(root).expect("node exists").id);
                assert!(registry.node(id.as_str()).is_some(), "{id}");
            }
            for spec in module_options(def.id) {
                assert!(subtree.find(spec.key).is_some(), "{}:{}", def.id, spec.key);
            }
        }
        assert!(module_option_tree("servercommandconfig").expect("empty subtree builds").is_empty());
        assert!(module_option_tree("no-such-module").expect("empty subtree builds").is_empty());
    }

    // The lookup must stay const for `ModuleDef::options` in a static context.
    const ZOOM: &[ConstOptionSpec] = module_options("zoom");

    #[test]
    fn lookup_is_const() {
        assert_eq!(ZOOM.len(), 8);
        assert_eq!(ZOOM, module_options("zoom"));
    }
}

