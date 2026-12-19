//! Lunar Client HUD import: load a Lunar settings root, merge its HUD layout into
//! our config, and save it back atomically with a `.bak` of the previous file.
//!
//! The importer itself lives in `ojbs_core::lunar_import`; this module owns the
//! merge rules that are specific to the HUD binary:
//!
//! - a Lunar module that maps to a registry id copies `anchor`, `dx`, `dy`,
//!   `enabled` and the per-element `scale` option into the current config;
//! - a Lunar module with no registry twin is reported (capped at
//!   [`MAX_REPORTED_SKIPPED`] names) and skipped;
//! - a registry module that Lunar does not mention keeps its current values;
//! - the global [`HudConfig`] block is not touched: Lunar keeps scale per
//!   element, so its global multiplier is neutral and would clobber the user's.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ojbs_core::lunar_import::{
    load_with_report, match_registry_module, ImportError, LunarHud, LunarSettings, MAX_HUD_SCALE,
    MIN_HUD_SCALE,
};
use ojbs_core::modules::{Anchor, ModuleDef};
use ojbs_core::{Config, HudConfig, ModuleConfig};

use crate::hud::{set_lunar_anchor, LunarAnchor, LUNAR_ANCHOR_OPTION};

/// Lunar module names listed in one report. A real install has hundreds of mod
/// records; twenty names is enough to see what was skipped without a wall.
pub const MAX_REPORTED_SKIPPED: usize = 20;

/// What [`merge_lunar_hud`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeReport {
    /// Lunar modules copied into the current config.
    pub applied: usize,
    /// Lunar module ids that had no registry or config entry, capped at
    /// [`MAX_REPORTED_SKIPPED`].
    pub skipped: Vec<String>,
    /// Registry modules absent from the Lunar import, left as they were.
    pub kept: usize,
}

/// One module's layout at a point in time, for the dry-run diff.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleState {
    pub anchor: Anchor,
    /// Exact ten-value Lunar anchor; the core `anchor` only names five of them.
    pub lunar: LunarAnchor,
    pub dx: i32,
    pub dy: i32,
    pub scale: Option<f32>,
    pub enabled: bool,
}

impl ModuleState {
    fn from_config(m: &ModuleConfig) -> Self {
        Self {
            anchor: m.anchor,
            lunar: crate::hud::lunar_anchor(m),
            dx: m.dx,
            dy: m.dy,
            scale: m.option_f32("scale"),
            enabled: m.enabled,
        }
    }
}

impl fmt::Display for ModuleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scale = match self.scale {
            Some(s) => format!("x{s}"),
            None => "x-".to_string(),
        };
        write!(
            f,
            "{:?} ({}, {}) {}",
            self.anchor, self.dx, self.dy, scale
        )
    }
}

/// One module whose layout the import changed.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleChange {
    pub id: String,
    pub old: ModuleState,
    pub new: ModuleState,
}

impl fmt::Display for ModuleChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} -> {}", self.id, self.old, self.new)?;
        if self.old.enabled != self.new.enabled {
            write!(
                f,
                " enabled {} -> {}",
                self.old.enabled, self.new.enabled
            )?;
        }
        Ok(())
    }
}

/// Result of one import run.
#[derive(Debug, Clone, Default)]
pub struct ImportOutcome {
    pub merge: MergeReport,
    /// Unmapped Lunar ids, capped at [`MAX_REPORTED_SKIPPED`].
    pub skipped_lunar: Vec<String>,
    /// Modules whose anchor/offsets/scale/enabled changed.
    pub changes: Vec<ModuleChange>,
    /// Non-fatal problems from the Lunar files.
    pub warnings: Vec<String>,
    /// True only when the config was actually saved.
    pub wrote: bool,
    /// Where the previous config was copied, when it existed.
    pub backup: Option<PathBuf>,
}

/// Copies a Lunar HUD layout into `current`.
///
/// `module_configs` is the output of
/// [`LunarSettings::to_module_configs`](ojbs_core::lunar_import::LunarSettings::to_module_configs),
/// so its ids are already registry ids. `imported` is accepted for symmetry with
/// the rest of the importer and is deliberately not applied: Lunar has no global
/// HUD scale or font, and overwriting ours with its neutral defaults would reset
/// the user's settings.
///
/// Pure: reads its arguments, mutates only `current`.
pub fn merge_lunar_hud(
    current: &mut Config,
    imported: &HudConfig,
    module_configs: &BTreeMap<String, ModuleConfig>,
    registry: &[ModuleDef],
) -> MergeReport {
    let _ = imported;

    let mut report = MergeReport::default();
    for def in registry {
        match module_configs.get(def.id) {
            Some(src) => {
                let Some(dst) = current.modules.get_mut(def.id) else {
                    push_skipped(&mut report.skipped, def.id);
                    continue;
                };
                dst.anchor = src.anchor;
                dst.dx = src.dx;
                dst.dy = src.dy;
                dst.enabled = src.enabled;
                // The core anchor only names five positions. When Lunar's exact id is
                // known, store it too (or clear a stale one) so the shared anchor model
                // does not silently round bottom-centre/top-centre to a corner.
                match src.option_str("lunarPosition").and_then(exact_lunar_anchor) {
                    Some(a) => set_lunar_anchor(dst, a),
                    None => {
                        dst.options.remove(LUNAR_ANCHOR_OPTION);
                    }
                }
                if let Some(scale) = src.option_f32("scale") {
                    let scale = scale.clamp(MIN_HUD_SCALE, MAX_HUD_SCALE);
                    dst.options.insert("scale".into(), serde_json::Value::from(scale as f64));
                }
                report.applied += 1;
            }
            None => report.kept += 1,
        }
    }
    // An id the registry does not know is not ours to place; report it, keep going.
    for id in module_configs.keys() {
        if !registry.iter().any(|def| def.id == id) {
            push_skipped(&mut report.skipped, id);
        }
    }
    report
}

fn push_skipped(skipped: &mut Vec<String>, id: &str) {
    if skipped.len() < MAX_REPORTED_SKIPPED {
        skipped.push(id.to_string());
    }
}

/// Exact Lunar anchor for a persisted `position` name, accepting the loose
/// JVM spellings the core parser already understands.
fn exact_lunar_anchor(name: &str) -> Option<LunarAnchor> {
    LunarAnchor::from_id(name.trim()).or_else(|| {
        let hud = ojbs_core::hud_model::HudAnchor::from_lunar_name(name)?;
        LunarAnchor::ALL.into_iter().find(|a| a.hud_anchor() == hud)
    })
}

/// Lunar HUD ids with no registry twin, in key order, capped at
/// [`MAX_REPORTED_SKIPPED`].
pub fn unmapped_lunar_ids(hud: &LunarHud, registry: &[ModuleDef]) -> Vec<String> {
    hud.entries
        .keys()
        .filter(|id| match_registry_module(id, registry).is_none())
        .take(MAX_REPORTED_SKIPPED)
        .cloned()
        .collect()
}

/// Every module whose layout differs between `before` and `after`, in config order.
pub fn changed_modules(before: &Config, after: &Config) -> Vec<ModuleChange> {
    let mut changes = Vec::new();
    for (id, old) in &before.modules {
        let Some(new) = after.modules.get(id) else {
            continue;
        };
        let old_state = ModuleState::from_config(old);
        let new_state = ModuleState::from_config(new);
        if old_state != new_state {
            changes.push(ModuleChange {
                id: id.clone(),
                old: old_state,
                new: new_state,
            });
        }
    }
    changes
}

/// `%USERPROFILE%\.lunarclient`, descended into `settings\game` when it exists.
pub fn default_lunar_root() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".lunarclient");
    resolve_lunar_root(base)
}

/// Accepts either the `.lunarclient` directory or its `settings\game` child.
pub fn resolve_lunar_root(path: PathBuf) -> PathBuf {
    let game = path.join("settings").join("game");
    if game.is_dir() {
        game
    } else {
        path
    }
}

/// Loads `lunar_root`, merges it into the config at `config_path` and, unless
/// `dry_run`, writes the result back atomically after copying the old file to
/// `<config>.bak`.
///
/// Writes only when at least one module changed, so a malformed Lunar file
/// (which the importer reports as a warning and leaves empty) can never touch
/// the config. A root that does not exist or is not a directory is a clean
/// error before anything is read.
pub fn import_lunar(
    config_path: &Path,
    lunar_root: &Path,
    registry: &[ModuleDef],
    dry_run: bool,
) -> Result<ImportOutcome, String> {
    let mut current = if config_path.exists() {
        // Keep the HUD-only OneClient rows across a Lunar layout import.
        crate::hud_extras::load_config(config_path).map_err(|e| e.to_string())?
    } else {
        Config::new()
    };

    let (settings, import_report) =
        load_with_report(lunar_root).map_err(clean_import_error)?;
    if is_empty_install(&settings) {
        return Err(format!(
            "no Lunar settings found under {}",
            lunar_root.display()
        ));
    }

    let imported = settings.to_hud_config(registry);
    let module_configs = settings.to_module_configs(registry);
    let skipped_lunar = unmapped_lunar_ids(&settings.hud, registry);

    let before = current.clone();
    let merge = merge_lunar_hud(&mut current, &imported, &module_configs, registry);
    let changes = changed_modules(&before, &current);

    let mut outcome = ImportOutcome {
        merge,
        skipped_lunar,
        changes,
        warnings: import_report.warnings,
        wrote: false,
        backup: None,
    };

    if !dry_run && !outcome.changes.is_empty() {
        if config_path.exists() {
            outcome.backup = Some(backup_config(config_path).map_err(|e| e.to_string())?);
        }
        current.save(config_path).map_err(|e| e.to_string())?;
        outcome.wrote = true;
    }
    Ok(outcome)
}

fn clean_import_error(e: ImportError) -> String {
    e.to_string()
}

fn is_empty_install(settings: &LunarSettings) -> bool {
    settings.hud.entries.is_empty()
        && settings.profiles.is_empty()
        && settings.controls.is_empty()
        && settings.skins.is_empty()
        && settings.waypoints.total_waypoints() == 0
}

/// Copies `config_path` to `config.json.bak`, replacing an older backup.
pub fn backup_config(config_path: &Path) -> io::Result<PathBuf> {
    let mut name = config_path.as_os_str().to_owned();
    name.push(".bak");
    let backup = PathBuf::from(name);
    fs::copy(config_path, &backup)?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{lunar_anchor, set_lunar_anchor, LunarAnchor};
    use ojbs_core::lunar_import::load;
    use ojbs_core::modules::REGISTRY;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-hud-lunar-{tag}-{}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn lunar_root_with_mods(mods: serde_json::Value) -> PathBuf {
        let root = temp_dir("root");
        write_file(&root, "profile_manager.json", r#"[{"name":"Default"}]"#);
        write_file(&root, "Default/mods.json", &mods.to_string());
        root
    }

    fn module_configs(root: &Path) -> BTreeMap<String, ModuleConfig> {
        load(root).unwrap().to_module_configs(REGISTRY)
    }

    #[test]
    fn mapped_modules_copy_anchor_offsets_scale_and_enabled() {
        let root = lunar_root_with_mods(json!({
            "FPS": {"enabled": false, "position": "bottomRight", "x": 12.0, "y": 34.0,
                    "options": {"scale": 1.5}}
        }));
        let configs = module_configs(&root);

        let mut current = Config::new();
        let report = merge_lunar_hud(&mut current, &HudConfig::default(), &configs, REGISTRY);

        assert_eq!(report.applied, 1);
        assert!(report.skipped.is_empty());
        assert_eq!(report.kept, REGISTRY.len() - 1);
        let fps = current.module("fps").unwrap();
        assert_eq!(fps.anchor, Anchor::BottomRight);
        assert_eq!((fps.dx, fps.dy), (12, -34));
        assert!(!fps.enabled);
        assert_eq!(fps.option_f32("scale"), Some(1.5));
    }

    #[test]
    fn exact_lunar_anchor_survives_the_merge_and_shows_in_the_diff() {
        let root = lunar_root_with_mods(json!({
            "FPS": {"enabled": true, "position": "topLeft", "x": 0.0, "y": 0.0}
        }));
        let configs = module_configs(&root);

        let mut current = Config::new();
        {
            let fps = current.modules.get_mut("fps").unwrap();
            set_lunar_anchor(fps, LunarAnchor::TopCenter);
            fps.dx = 0;
            fps.dy = 0;
            fps.enabled = true;
        }
        let before = current.clone();

        merge_lunar_hud(&mut current, &HudConfig::default(), &configs, REGISTRY);

        assert_eq!(
            lunar_anchor(current.module("fps").unwrap()),
            LunarAnchor::TopLeft,
            "the imported position replaces the extended anchor option"
        );
        let changes = changed_modules(&before, &current);
        assert!(
            changes.iter().any(|c| c.id == "fps"),
            "an exact-anchor-only change must be reported so it gets saved: {changes:?}"
        );
    }

    #[test]
    fn unmapped_ids_are_skipped_and_kept_modules_keep_their_values() {
        let mut configs = BTreeMap::new();
        let mut fps = ModuleConfig::from_def(ojbs_core::config::def_for("fps").unwrap());
        fps.dx = 5;
        configs.insert("fps".to_string(), fps);

        let mut clock = ModuleConfig::from_def(ojbs_core::config::def_for("clock").unwrap());
        clock.dx = 321;
        clock.dy = 654;
        clock.enabled = false;
        let mut current = Config::new();
        current.modules.insert("clock".to_string(), clock.clone());

        let report = merge_lunar_hud(&mut current, &HudConfig::default(), &configs, REGISTRY);

        assert_eq!(report.applied, 1);
        assert_eq!(report.kept, REGISTRY.len() - 1);
        assert_eq!(current.module("fps").unwrap().dx, 5);
        assert_eq!(current.module("clock").unwrap(), &clock);
    }

    #[test]
    fn unknown_ids_in_module_configs_are_reported_capped_at_twenty() {
        let mut configs = BTreeMap::new();
        for i in 0..25 {
            configs.insert(
                format!("not-a-module-{i}"),
                ModuleConfig::from_def(ojbs_core::config::def_for("fps").unwrap()),
            );
        }
        let mut current = Config::new();
        let report = merge_lunar_hud(&mut current, &HudConfig::default(), &configs, REGISTRY);

        assert_eq!(report.applied, 0);
        assert_eq!(report.skipped.len(), MAX_REPORTED_SKIPPED);
        assert_eq!(report.skipped[0], "not-a-module-0");
        assert_eq!(report.kept, REGISTRY.len());
    }

    #[test]
    fn scale_is_clamped_to_the_lunar_editor_range() {
        let root = lunar_root_with_mods(json!({
            "CPS": {"position": "topRight", "x": 1.0, "y": 2.0,
                    "options": {"scale": 9.0}},
            "FPS": {"position": "topRight", "x": 1.0, "y": 2.0,
                    "options": {"scale": 0.1}}
        }));
        let configs = module_configs(&root);
        let mut current = Config::new();
        merge_lunar_hud(&mut current, &HudConfig::default(), &configs, REGISTRY);

        assert_eq!(current.module("cps").unwrap().option_f32("scale"), Some(MAX_HUD_SCALE));
        assert_eq!(current.module("fps").unwrap().option_f32("scale"), Some(MIN_HUD_SCALE));
    }

    #[test]
    fn legacy_absolute_entries_land_top_left_with_positive_offsets() {
        let root = lunar_root_with_mods(json!({
            "FPS": {"x": 12.0, "y": 34.0},
            "CPS": {"x": -50.0, "y": -60.0}
        }));
        let configs = module_configs(&root);
        let mut current = Config::new();
        merge_lunar_hud(&mut current, &HudConfig::default(), &configs, REGISTRY);

        let fps = current.module("fps").unwrap();
        assert_eq!(fps.anchor, Anchor::TopLeft);
        assert_eq!((fps.dx, fps.dy), (12, 34));
        // Negative absolute coordinates are Lunar's "default corner" sentinel.
        let cps = current.module("cps").unwrap();
        assert_eq!((cps.dx, cps.dy), (0, 0));
    }

    #[test]
    fn unknown_lunar_ids_are_reported_not_merged() {
        let root = lunar_root_with_mods(json!({
            "FPS": {"position": "topLeft", "x": 1.0, "y": 2.0},
            "TOTALLY_UNKNOWN_MOD": {"position": "topLeft", "x": 3.0, "y": 4.0}
        }));
        let settings = load(&root).unwrap();
        let configs = settings.to_module_configs(REGISTRY);

        assert!(!configs.contains_key("TOTALLY_UNKNOWN_MOD"));
        assert_eq!(
            unmapped_lunar_ids(&settings.hud, REGISTRY),
            vec!["TOTALLY_UNKNOWN_MOD".to_string()]
        );
    }

    #[test]
    fn dry_run_reports_changes_and_writes_nothing() {
        let root = lunar_root_with_mods(json!({
            "FPS": {"enabled": true, "position": "bottomLeft", "x": 7.0, "y": 8.0}
        }));
        let dir = temp_dir("dry");
        let config_path = dir.join("config.json");
        let mut config = Config::new();
        config.modules.get_mut("clock").unwrap().dx = 99;
        config.save(&config_path).unwrap();
        let before = fs::read(&config_path).unwrap();

        let outcome = import_lunar(&config_path, &root, REGISTRY, true).unwrap();

        assert!(!outcome.wrote);
        assert!(outcome.backup.is_none());
        assert!(!outcome.changes.is_empty());
        assert_eq!(fs::read(&config_path).unwrap(), before);
    }

    #[test]
    fn import_saves_and_keeps_a_backup_of_the_previous_config() {
        let root = lunar_root_with_mods(json!({
            "FPS": {"position": "topLeft", "x": 4.0, "y": 5.0}
        }));
        let dir = temp_dir("save");
        let config_path = dir.join("config.json");
        let mut config = Config::new();
        config.modules.get_mut("clock").unwrap().dx = 123;
        config.save(&config_path).unwrap();
        let previous = fs::read(&config_path).unwrap();

        let outcome = import_lunar(&config_path, &root, REGISTRY, false).unwrap();

        assert!(outcome.wrote);
        let backup = outcome.backup.expect("existing config gets a .bak");
        assert_eq!(fs::read(&backup).unwrap(), previous);
        let saved = Config::load(&config_path).unwrap();
        assert_eq!((saved.module("fps").unwrap().dx, saved.module("fps").unwrap().dy), (4, 5));
        assert_eq!(saved.module("clock").unwrap().dx, 123);
    }

    #[test]
    fn malformed_root_is_a_clean_error_and_leaves_the_config_alone() {
        let dir = temp_dir("bad");
        let config_path = dir.join("config.json");
        Config::new().save(&config_path).unwrap();
        let before = fs::read(&config_path).unwrap();
        let not_a_dir = dir.join("lunar-root-file");
        fs::write(&not_a_dir, "not a directory").unwrap();

        let err = import_lunar(&config_path, &not_a_dir, REGISTRY, false).unwrap_err();

        assert!(err.contains("lunar settings"), "unexpected error: {err}");
        assert_eq!(fs::read(&config_path).unwrap(), before);
        assert!(!config_path.with_extension("json.bak").exists());
    }

    #[test]
    fn empty_root_is_a_clean_error_and_leaves_the_config_alone() {
        let dir = temp_dir("empty-root");
        let config_path = dir.join("config.json");
        Config::new().save(&config_path).unwrap();
        let before = fs::read(&config_path).unwrap();

        let err = import_lunar(&config_path, &dir, REGISTRY, false).unwrap_err();

        assert!(err.contains("no Lunar settings found"), "unexpected error: {err}");
        assert_eq!(fs::read(&config_path).unwrap(), before);
    }

    #[test]
    fn changes_list_only_modules_that_moved() {
        let mut before = Config::new();
        let mut after = before.clone();
        after.modules.get_mut("fps").unwrap().dx += 1;

        let changes = changed_modules(&before, &after);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].id, "fps");
        assert_eq!(changes[0].new.dx, changes[0].old.dx + 1);

        before.modules.get_mut("fps").unwrap().dx += 1;
        assert!(changed_modules(&before, &after).is_empty());
    }

    #[test]
    fn real_lunar_install_imports_into_a_temp_config_when_present() {
        let root = default_lunar_root();
        if !root.is_dir() {
            eprintln!("skip: no Lunar install at {}", root.display());
            return;
        }
        let dir = temp_dir("real");
        let config_path = dir.join("config.json");

        let outcome = import_lunar(&config_path, &root, REGISTRY, false).unwrap();

        println!(
            "lunar import from {}: applied {}, kept {}, skipped {}",
            root.display(),
            outcome.merge.applied,
            outcome.merge.kept,
            outcome.merge.skipped.len()
        );
        if !outcome.skipped_lunar.is_empty() {
            println!("  unmapped lunar ids: {}", outcome.skipped_lunar.join(", "));
        }
        for warning in &outcome.warnings {
            println!("  warning: {warning}");
        }
        for change in outcome.changes.iter().take(20) {
            println!("  {change}");
        }
        assert!(outcome.merge.applied > 0, "a real install maps at least one HUD module");
        if outcome.wrote {
            let saved = Config::load(&config_path).unwrap();
            assert_eq!(saved.modules.len(), REGISTRY.len());
        }
    }
}
