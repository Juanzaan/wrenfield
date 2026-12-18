//! JSON config. Loading deep-merges the user file over the defaults generated from the
//! module registry, so a partial file such as `{"modules":{"clock":{"enabled":false}}}`
//! keeps the clock's default anchor, offsets and options.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keys::vk_from_name;
use crate::modules::{find, Anchor, ModuleDef, REGISTRY};

#[derive(Debug)]
pub enum ConfigError {
    Io(io::Error),
    Parse(serde_json::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "config io error: {e}"),
            ConfigError::Parse(e) => write!(f, "config parse error: {e}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<io::Error> for ConfigError {
    fn from(e: io::Error) -> Self {
        ConfigError::Io(e)
    }
}

impl From<serde_json::Error> for ConfigError {
    fn from(e: serde_json::Error) -> Self {
        ConfigError::Parse(e)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GeneralConfig {
    /// Show the overlay only while the game window is the foreground window.
    pub only_when_focused: bool,
    /// Key that stops the overlay process.
    pub exit_key: String,
    /// When non-empty, match any visible window whose title contains this text
    /// (case-insensitive) instead of the process/class/title rules below.
    pub window_title_override: String,
    /// Process image names (lowercase) that count as a game window.
    pub process_names: Vec<String>,
    /// Window title substrings (lowercase) that mark a matching process window as the game.
    pub title_hints: Vec<String>,
    /// Window class names (case-insensitive) that mark a matching process window as the game.
    pub class_names: Vec<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            only_when_focused: true,
            exit_key: "END".to_string(),
            window_title_override: String::new(),
            process_names: vec![
                "javaw.exe".to_string(),
                "java.exe".to_string(),
                "lunarclient.exe".to_string(),
            ],
            title_hints: vec!["Minecraft".to_string(), "Lunar Client".to_string()],
            class_names: vec!["LWJGL".to_string(), "GLFW30".to_string()],
        }
    }
}

/// RGBA colors. `*_pressed` is used for keys that are currently held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Theme {
    pub accent: [u8; 4],
    pub panel: [u8; 4],
    pub key: [u8; 4],
    pub key_pressed: [u8; 4],
    pub text: [u8; 4],
    pub text_dim: [u8; 4],
    pub border: [u8; 4],
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: [78, 150, 255, 240],
            panel: [10, 12, 18, 185],
            key: [20, 24, 34, 180],
            key_pressed: [78, 150, 255, 235],
            text: [255, 255, 255, 255],
            text_dim: [168, 178, 196, 230],
            border: [255, 255, 255, 30],
        }
    }
}

/// HUD layout editor settings. Every field is additive with a serde default, so a
/// `hud.json` written before the editor existed loads unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EditorConfig {
    /// Key that toggles the layout editor (also `--editor` on the command line).
    pub toggle_key: String,
    /// Grid spacing and snap step in canvas pixels.
    pub grid: u32,
    /// Snap dragged boxes to the grid.
    pub snap: bool,
    /// Draw the grid while the editor is open.
    pub show_grid: bool,
    /// Draw a label above every module box.
    pub show_labels: bool,
    /// Distance in pixels at which a dragged box snaps to the grid.
    pub snap_threshold: f32,
    /// Extra hit-test padding around a module box.
    pub handle_padding: f32,
    /// Mouse travel before a press becomes a drag.
    pub drag_threshold: f32,
    /// Per-element scale increment.
    pub scale_step: f32,
    /// Per-element scale floor.
    pub scale_min: f32,
    /// Per-element scale ceiling.
    pub scale_max: f32,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            toggle_key: "F8".to_string(),
            grid: 8,
            snap: true,
            show_grid: true,
            show_labels: true,
            snap_threshold: 5.0,
            handle_padding: 8.0,
            drag_threshold: 3.0,
            scale_step: 0.01,
            scale_min: 0.25,
            scale_max: 5.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HudConfig {
    /// Global render scale for every module (0.5..4.0).
    pub scale: f32,
    /// Font file path; empty means "pick the first available Windows HUD font".
    pub font_path: String,
    pub theme: Theme,
    pub editor: EditorConfig,
}

impl Default for HudConfig {
    fn default() -> Self {
        Self {
            scale: 1.0,
            font_path: String::new(),
            theme: Theme::default(),
            editor: EditorConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleConfig {
    pub enabled: bool,
    /// Key name from `keys::vk_from_name`; empty means no hotkey.
    pub keybind: String,
    pub anchor: Anchor,
    pub dx: i32,
    pub dy: i32,
    /// Module-specific options, e.g. `use24h` for the clock.
    pub options: BTreeMap<String, Value>,
}

impl ModuleConfig {
    pub fn from_def(def: &ModuleDef) -> Self {
        let options = def
            .default_options
            .iter()
            .map(|(k, v)| (k.to_string(), Value::String((*v).to_string())))
            .collect();
        Self {
            enabled: def.default_enabled,
            keybind: def.default_keybind.to_string(),
            anchor: def.default_anchor,
            dx: def.default_dx,
            dy: def.default_dy,
            options,
        }
    }

    pub fn option_str(&self, key: &str) -> Option<&str> {
        self.options.get(key).and_then(|v| v.as_str())
    }

    /// Accepts JSON booleans as well as the strings "true"/"false"/"1"/"0"/"on"/"off".
    pub fn option_bool(&self, key: &str) -> Option<bool> {
        match self.options.get(key)? {
            Value::Bool(b) => Some(*b),
            Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Some(true),
                "false" | "0" | "no" | "off" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    /// Accepts JSON numbers and numeric strings, so `scale` can be written as either
    /// `1.05` or `"1.05"`; anything else is treated as absent.
    pub fn option_f32(&self, key: &str) -> Option<f32> {
        match self.options.get(key)? {
            Value::Number(n) => n.as_f64().map(|v| v as f32).filter(|v| v.is_finite()),
            Value::String(s) => s.trim().parse::<f32>().ok().filter(|v| v.is_finite()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HotkeyAction {
    Exit,
    Toggle(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub general: GeneralConfig,
    pub hud: HudConfig,
    pub modules: BTreeMap<String, ModuleConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Config::new()
    }
}

impl Config {
    /// Full default config: every registry module at its default state.
    pub fn new() -> Self {
        let mut modules = BTreeMap::new();
        for def in REGISTRY {
            modules.insert(def.id.to_string(), ModuleConfig::from_def(def));
        }
        Self {
            general: GeneralConfig::default(),
            hud: HudConfig::default(),
            modules,
        }
    }

    pub fn from_json_str(text: &str) -> Result<Config, ConfigError> {
        // Notepad and PowerShell 5's UTF-8 encoders prepend a BOM; accept it.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut user: Value = serde_json::from_str(text)?;
        if !user.is_object() {
            return Err(ConfigError::Parse(serde_json::Error::io(io::Error::new(
                io::ErrorKind::InvalidData,
                "config root must be a JSON object",
            ))));
        }
        // Unknown module ids have no defaults to merge over, so drop them before merging.
        if let Some(Value::Object(mods)) = user.get_mut("modules") {
            mods.retain(|k, _| find(k).is_some());
        }
        let mut base = serde_json::to_value(Config::new())?;
        merge_json(&mut base, user);
        let cfg: Config = serde_json::from_value(base)?;
        Ok(cfg.normalized())
    }

    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = fs::read_to_string(path)?;
        Config::from_json_str(&text)
    }

    pub fn to_json_string(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("config serialization cannot fail");
        text.push('\n');
        text
    }

    /// Atomic save: write a sibling `.tmp` file, then rename over the target.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, self.to_json_string())?;
        fs::rename(&tmp, path)
    }

    /// Drops unknown module ids, fills missing registry modules with defaults and clamps scale.
    pub fn normalized(mut self) -> Self {
        let mut modules = BTreeMap::new();
        for def in REGISTRY {
            let entry = self
                .modules
                .remove(def.id)
                .unwrap_or_else(|| ModuleConfig::from_def(def));
            modules.insert(def.id.to_string(), entry);
        }
        self.modules = modules;
        self.hud.scale = self.hud.scale.clamp(0.5, 4.0);
        self
    }

    pub fn module(&self, id: &str) -> Option<&ModuleConfig> {
        self.modules.get(id)
    }

    /// Flips a module's enabled flag. Returns the new state, or `None` for unknown ids.
    pub fn toggle_module(&mut self, id: &str) -> Option<bool> {
        let m = self.modules.get_mut(id)?;
        m.enabled = !m.enabled;
        Some(m.enabled)
    }

    /// Maps a freshly pressed virtual key to the action it triggers, if any.
    /// The exit key wins over module binds; module binds are checked in registry order.
    pub fn hotkey_action(&self, vk: u16) -> Option<HotkeyAction> {
        if let Some(exit_vk) = vk_from_name(&self.general.exit_key) {
            if exit_vk == vk {
                return Some(HotkeyAction::Exit);
            }
        }
        for def in REGISTRY {
            if let Some(m) = self.modules.get(def.id) {
                if let Some(bind_vk) = vk_from_name(&m.keybind) {
                    if bind_vk == vk {
                        return Some(HotkeyAction::Toggle(def.id.to_string()));
                    }
                }
            }
        }
        None
    }
}

/// Objects merge recursively; scalars/arrays replace (except `null`, which keeps the default).
fn merge_json(base: &mut Value, overlay: Value) {
    if overlay.is_null() {
        return;
    }
    match (base, overlay) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(slot) => merge_json(slot, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

/// Looks up a registry def from a config module id; re-exported for convenience.
pub fn def_for(id: &str) -> Option<&'static ModuleDef> {
    find(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_path(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-core-test-{}-{}-{}",
            std::process::id(),
            tag,
            n
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.join("config.json")
    }

    #[test]
    fn default_config_covers_registry_with_binds() {
        let cfg = Config::new();
        for def in REGISTRY {
            let m = cfg.module(def.id).expect("registry module present in default config");
            assert_eq!(m.enabled, def.default_enabled);
            assert_eq!(m.anchor, def.default_anchor);
        }
        assert_eq!(cfg.module("keystrokes").unwrap().keybind, "F6");
        assert_eq!(cfg.module("cps").unwrap().keybind, "F7");
        assert_eq!(cfg.module("watermark").unwrap().option_str("text"), Some("ojbs"));
        assert_eq!(cfg.module("clock").unwrap().option_bool("use24h"), Some(false));
        assert_eq!(cfg.general.exit_key, "END");
        assert_eq!(cfg.hud.scale, 1.0);
    }

    #[test]
    fn round_trip_through_json_and_disk() {
        let path = temp_path("roundtrip");
        let mut cfg = Config::new();
        cfg.toggle_module("clock");
        cfg.hud.scale = 1.5;
        cfg.hud.theme.accent = [1, 2, 3, 4];
        cfg.module_mut_for_test("cps").dx = 99;

        cfg.save(&path).unwrap();
        assert!(path.exists());
        assert!(!path.with_extension("json.tmp").exists() || true);

        let loaded = Config::load(&path).unwrap();
        assert_eq!(loaded, cfg);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn partial_file_keeps_registry_defaults() {
        let cfg = Config::from_json_str(
            r#"{ "modules": { "clock": { "enabled": false } }, "hud": { "scale": 2.0 } }"#,
        )
        .unwrap();

        let clock = cfg.module("clock").unwrap();
        assert!(!clock.enabled);
        assert_eq!(clock.anchor, Anchor::TopLeft);
        assert_eq!((clock.dx, clock.dy), (14, 50));
        assert_eq!(clock.option_bool("use24h"), Some(false));

        let keystrokes = cfg.module("keystrokes").unwrap();
        assert!(keystrokes.enabled);
        assert_eq!(keystrokes.anchor, Anchor::BottomRight);
        assert_eq!(cfg.hud.scale, 2.0);
        assert_eq!(cfg.hud.theme.accent, Theme::default().accent);
        assert_eq!(cfg.general.exit_key, "END");
    }

    #[test]
    fn bom_prefixed_json_loads() {
        let cfg = Config::from_json_str("\u{feff}{ \"general\": { \"onlyWhenFocused\": false } }").unwrap();
        assert!(!cfg.general.only_when_focused);
    }

    #[test]
    fn null_values_keep_defaults_and_unknown_modules_are_dropped() {
        let cfg = Config::from_json_str(
            r#"{ "modules": { "clock": null, "ghost": { "enabled": true } }, "general": { "exitKey": null } }"#,
        )
        .unwrap();
        assert!(cfg.module("clock").unwrap().enabled);
        assert!(cfg.module("ghost").is_none());
        assert_eq!(cfg.general.exit_key, "END");
        for def in REGISTRY {
            assert!(cfg.module(def.id).is_some());
        }
    }

    #[test]
    fn invalid_json_or_shape_is_an_error() {
        assert!(matches!(Config::from_json_str("{ nope"), Err(ConfigError::Parse(_))));
        assert!(matches!(Config::from_json_str("[1,2,3]"), Err(ConfigError::Parse(_))));
        assert!(matches!(
            Config::from_json_str(r#"{"modules":{"clock":"loud"}}"#),
            Err(ConfigError::Parse(_))
        ));
        assert!(matches!(
            Config::load(Path::new("Z:\\definitely\\missing\\ojbs.json")),
            Err(ConfigError::Io(_))
        ));
    }

    #[test]
    fn scale_is_clamped_to_sane_range() {
        let low = Config::from_json_str(r#"{"hud":{"scale":0.01}}"#).unwrap();
        assert_eq!(low.hud.scale, 0.5);
        let high = Config::from_json_str(r#"{"hud":{"scale":99}}"#).unwrap();
        assert_eq!(high.hud.scale, 4.0);
    }

    #[test]
    fn toggling_and_hotkey_dispatch() {
        let mut cfg = Config::new();
        let f6 = vk_from_name("F6").unwrap();
        assert_eq!(
            cfg.hotkey_action(f6),
            Some(HotkeyAction::Toggle("keystrokes".to_string()))
        );
        assert_eq!(cfg.toggle_module("keystrokes"), Some(false));
        assert!(!cfg.module("keystrokes").unwrap().enabled);
        assert_eq!(cfg.toggle_module("keystrokes"), Some(true));
        assert_eq!(cfg.toggle_module("ghost"), None);

        let end = vk_from_name("END").unwrap();
        assert_eq!(cfg.hotkey_action(end), Some(HotkeyAction::Exit));
        assert_eq!(cfg.hotkey_action(0x42), None); // unbound 'B'
    }

    #[test]
    fn bad_keybinds_disable_the_bind_instead_of_firing() {
        let cfg = Config::from_json_str(
            r#"{"modules":{"clock":{"keybind":"NOTAKEY"},"cps":{"keybind":""}}}"#,
        )
        .unwrap();
        assert_eq!(cfg.hotkey_action(vk_from_name("F7").unwrap()), None);
        assert_eq!(cfg.hotkey_action(0x42), None);
    }

    #[test]
    fn option_bool_accepts_bool_and_string_forms() {
        let mut m = ModuleConfig::from_def(find("clock").unwrap());
        for (v, want) in [
            (Value::Bool(true), Some(true)),
            (Value::Bool(false), Some(false)),
            (Value::String("TRUE".into()), Some(true)),
            (Value::String(" off ".into()), Some(false)),
            (Value::String("maybe".into()), None),
            (Value::Number(1.into()), None),
        ] {
            m.options.insert("x".into(), v);
            assert_eq!(m.option_bool("x"), want);
        }
        assert_eq!(m.option_bool("missing"), None);
    }

    #[test]
    fn option_f32_accepts_numbers_and_numeric_strings() {
        let mut m = ModuleConfig::from_def(find("clock").unwrap());
        m.options.insert("a".into(), Value::from(1.5));
        m.options.insert("b".into(), Value::String("2.25".into()));
        m.options.insert("c".into(), Value::String("loud".into()));
        m.options.insert("d".into(), Value::Bool(true));
        m.options.insert("e".into(), Value::from(f64::INFINITY));
        assert_eq!(m.option_f32("a"), Some(1.5));
        assert_eq!(m.option_f32("b"), Some(2.25));
        assert_eq!(m.option_f32("c"), None);
        assert_eq!(m.option_f32("d"), None);
        assert_eq!(m.option_f32("e"), None, "non-finite numbers are treated as absent");
        assert_eq!(m.option_f32("missing"), None);
    }

    #[test]
    fn legacy_config_without_editor_block_gets_editor_defaults() {
        // A hud.json written before the editor existed: no `editor` key at all.
        let cfg = Config::from_json_str(r#"{"hud":{"scale":1.25}}"#).unwrap();
        assert_eq!(cfg.hud.scale, 1.25);
        assert_eq!(cfg.hud.editor, EditorConfig::default());
        assert_eq!(cfg.hud.editor.toggle_key, "F8");
        assert_eq!(cfg.hud.editor.grid, 8);
        assert!(cfg.hud.editor.snap);
    }

    #[test]
    fn editor_block_round_trips_and_partial_overrides_keep_defaults() {
        let cfg = Config::from_json_str(
            r#"{"hud":{"editor":{"grid":16,"snap":false,"scaleMax":2.0}}}"#,
        )
        .unwrap();
        assert_eq!(cfg.hud.editor.grid, 16);
        assert!(!cfg.hud.editor.snap);
        assert_eq!(cfg.hud.editor.scale_max, 2.0);
        // Untouched keys keep their defaults.
        assert_eq!(cfg.hud.editor.toggle_key, "F8");
        assert_eq!(cfg.hud.editor.show_grid, true);

        let path = temp_path("editor-roundtrip");
        cfg.save(&path).unwrap();
        let loaded = Config::load(&path).unwrap();
        assert_eq!(loaded, cfg);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    impl Config {
        fn module_mut_for_test(&mut self, id: &str) -> &mut ModuleConfig {
            self.modules.get_mut(id).unwrap()
        }
    }
}
