//! Lunar emote index: `emotes.json` parsing, lookup helpers and asset resolution.
//!
//! The index lives at `<lunar_root>/textures/assets/lunar/emotes/emotes.json`
//! (44,375 B on the install this was written against) with four top-level keys:
//!
//! - `props`: 54 `lunar:` model paths,
//! - `actions`: 188 `lunar:` model paths,
//! - `meshes`: name -> `{visible, normals, texture}` (54 entries; some carry extra
//!   keys such as `modern_texture` or `animated_texture`),
//! - `emotes`: 184 `{id, name, duration, looping, author}` objects (some also
//!   carry `morph`, `meshes`, `stopOnMove`, `renderCloak` or `particleEffect`).
//!
//! Parsing is tolerant: unknown keys are ignored and missing fields take
//! defaults. There is no cap on emote entries, mesh entries or text length;
//! malformed JSON is still a typed [`EmoteError::Json`]. `duration` stays in the
//! file's units (ticks, 1/20 s in game); negative or non-finite values are
//! normalised to `0.0`.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ojbs_core::cosmetics::asset_candidates;
use serde::{Deserialize, Serialize};

use crate::wheel::{LoadoutError, LoadoutOutcome, WheelLoadout};

/// Why an emote index could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmoteError {
    /// The index file could not be read.
    Io { path: PathBuf, error: String },
    /// The index file is not valid JSON of the expected (tolerant) shape.
    Json { path: PathBuf, error: String },
    /// A container or text field exceeded its cap. Retained for API
    /// compatibility; parsing no longer enforces a cap.
    Limit {
        what: &'static str,
        count: usize,
        max: usize,
    },
}

impl fmt::Display for EmoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => {
                write!(f, "cannot read emote catalogue {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid emote catalogue {}: {error}", path.display())
            }
            Self::Limit { what, count, max } => write!(f, "{what} over cap: {count} > {max}"),
        }
    }
}

impl std::error::Error for EmoteError {}

/// One emote entry from `emotes`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteSpec {
    pub id: i32,
    pub name: String,
    /// Length in the file's units (ticks, 1/20 s in game).
    pub duration: f32,
    pub looping: bool,
    pub author: String,
}

/// One entry from `meshes`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeshSpec {
    pub visible: bool,
    pub normals: bool,
    pub texture: String,
}

/// Parsed `emotes.json`: the emote list, the prop/action model lists and the
/// named mesh table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteCatalog {
    pub emotes: Vec<EmoteSpec>,
    pub props: Vec<String>,
    pub actions: Vec<String>,
    pub meshes: BTreeMap<String, MeshSpec>,
}

/// `<lunar_root>/textures/assets/lunar/emotes/emotes.json`.
pub fn emotes_path(lunar_root: &Path) -> PathBuf {
    lunar_root
        .join("textures")
        .join("assets")
        .join("lunar")
        .join("emotes")
        .join("emotes.json")
}

/// Load the emote index from a Lunar install root.
pub fn load(lunar_root: &Path) -> Result<EmoteCatalog, EmoteError> {
    EmoteCatalog::load(lunar_root)
}

impl EmoteCatalog {
    /// Load and validate `<root>/textures/assets/lunar/emotes/emotes.json`.
    pub fn load(lunar_root: &Path) -> Result<Self, EmoteError> {
        let path = emotes_path(lunar_root);
        let text = fs::read_to_string(&path).map_err(|error| EmoteError::Io {
            path: path.clone(),
            error: error.to_string(),
        })?;
        Self::from_json_str(&path, &text)
    }

    fn from_json_str(path: &Path, text: &str) -> Result<Self, EmoteError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let json = |error: serde_json::Error| EmoteError::Json {
            path: path.to_path_buf(),
            error: error.to_string(),
        };
        let value: serde_json::Value = serde_json::from_str(text).map_err(json)?;
        // serde would happily read a struct from a JSON array; the index is an object.
        if !value.is_object() {
            return Err(EmoteError::Json {
                path: path.to_path_buf(),
                error: "expected a JSON object".to_string(),
            });
        }
        let raw: RawCatalog = serde_json::from_value(value).map_err(json)?;
        Self::from_raw(raw)
    }

    fn from_raw(raw: RawCatalog) -> Result<Self, EmoteError> {
        let props = raw.props.unwrap_or_default();
        let actions = raw.actions.unwrap_or_default();
        let raw_meshes = raw.meshes.unwrap_or_default();
        let raw_emotes = raw.emotes.unwrap_or_default();

        let mut meshes = BTreeMap::new();
        for (name, mesh) in raw_meshes {
            let texture = mesh.texture.unwrap_or_default();
            meshes.insert(
                name,
                MeshSpec {
                    visible: mesh.visible.unwrap_or(false),
                    normals: mesh.normals.unwrap_or(false),
                    texture,
                },
            );
        }

        let mut emotes = Vec::with_capacity(raw_emotes.len());
        for raw in raw_emotes {
            let name = raw.name.unwrap_or_default();
            let author = raw.author.unwrap_or_default();
            let duration = raw.duration.unwrap_or(0.0);
            emotes.push(EmoteSpec {
                id: raw.id.unwrap_or(0),
                name,
                duration: if duration.is_finite() && duration >= 0.0 {
                    duration
                } else {
                    0.0
                },
                looping: raw.looping.unwrap_or(false),
                author,
            });
        }

        Ok(Self {
            emotes,
            props,
            actions,
            meshes,
        })
    }

    /// First emote with `id` (catalogue order).
    pub fn find(&self, id: i32) -> Option<&EmoteSpec> {
        self.emotes.iter().find(|emote| emote.id == id)
    }

    /// First emote whose name matches `name` case-insensitively.
    pub fn find_by_name(&self, name: &str) -> Option<&EmoteSpec> {
        self.emotes
            .iter()
            .find(|emote| emote.name.eq_ignore_ascii_case(name))
    }

    /// Every looping emote, in catalogue order.
    pub fn looping(&self) -> impl Iterator<Item = &EmoteSpec> {
        self.emotes.iter().filter(|emote| emote.looping)
    }

    /// Longest emote by duration; the first one wins a tie.
    pub fn longest(&self) -> Option<&EmoteSpec> {
        let mut best: Option<&EmoteSpec> = None;
        for emote in &self.emotes {
            if best.map_or(true, |current| emote.duration > current.duration) {
                best = Some(emote);
            }
        }
        best
    }

    /// Shortest emote by duration; the first one wins a tie.
    pub fn shortest(&self) -> Option<&EmoteSpec> {
        let mut best: Option<&EmoteSpec> = None;
        for emote in &self.emotes {
            if best.map_or(true, |current| emote.duration < current.duration) {
                best = Some(emote);
            }
        }
        best
    }

    /// Resolve a `lunar:` resource inside the install, with the same namespace and
    /// traversal rules as the cosmetic catalogue resolver (JIT cache first, then
    /// the base textures tree). Returns `None` for other namespaces, absolute or
    /// backslashed paths and `..` components.
    pub fn resolve_asset(&self, lunar_root: &Path, resource: &str) -> Option<PathBuf> {
        asset_candidates(lunar_root, resource)
            .into_iter()
            .find(|candidate| candidate.is_file())
    }

    /// One-line counts: emotes, props, actions, meshes, looping emotes and the
    /// duration range in the file's units.
    pub fn summary(&self) -> String {
        let duration = match (self.shortest(), self.longest()) {
            (Some(shortest), Some(longest)) => {
                format!("{}..{}", shortest.duration, longest.duration)
            }
            _ => "none".to_string(),
        };
        format!(
            "emotes={} props={} actions={} meshes={} looping={} duration={duration}",
            self.emotes.len(),
            self.props.len(),
            self.actions.len(),
            self.meshes.len(),
            self.looping().count(),
        )
    }
}

/// Tolerant wire shape: every field optional, unknown keys ignored by serde.
#[derive(Debug, Default, Deserialize)]
struct RawCatalog {
    #[serde(default)]
    props: Option<Vec<String>>,
    #[serde(default)]
    actions: Option<Vec<String>>,
    #[serde(default)]
    meshes: Option<BTreeMap<String, RawMesh>>,
    #[serde(default)]
    emotes: Option<Vec<RawEmote>>,
}

#[derive(Debug, Default, Deserialize)]
struct RawMesh {
    #[serde(default)]
    visible: Option<bool>,
    #[serde(default)]
    normals: Option<bool>,
    #[serde(default)]
    texture: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawEmote {
    #[serde(default)]
    id: Option<i32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    duration: Option<f32>,
    #[serde(default)]
    looping: Option<bool>,
    #[serde(default)]
    author: Option<String>,
}

/// Emote wheel slots (`emote1..8Keybind`).
pub const EMOTE_SLOTS: usize = 8;

/// One emote bound to a wheel slot (`equippedEmotes[]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedEmote {
    pub emote_id: i32,
    pub slot_id: u8,
    pub jam_id: Option<i32>,
}

/// The 8-slot equipped emote set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmoteLoadout {
    slots: WheelLoadout<EquippedEmote>,
}

impl EmoteLoadout {
    pub fn get(&self, slot: usize) -> Option<&EquippedEmote> {
        self.slots.get(slot)
    }

    /// Every equipped emote with a correct `slotId`, in slot order.
    pub fn equipped(&self) -> Vec<EquippedEmote> {
        self.slots.iter().map(|(_, emote)| emote.clone()).collect()
    }

    /// Equipped emote ids in slot order.
    pub fn equipped_ids(&self) -> Vec<i32> {
        self.slots.iter().map(|(_, emote)| emote.emote_id).collect()
    }

    pub fn used_slots(&self) -> Vec<usize> {
        self.slots.used_slots()
    }

    pub fn first_free(&self) -> Option<usize> {
        self.slots.first_free()
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// `add(slot, newSlot, emoteId)` from `EmoteManager`: place `emote_id` in
    /// `slot`; `current` is the emote's existing slot (`None` = first free),
    /// and an occupied destination swaps its emote into `current`.
    pub fn add(
        &mut self,
        slot: usize,
        current: Option<usize>,
        emote_id: i32,
        jam_id: Option<i32>,
    ) -> Result<LoadoutOutcome<EquippedEmote>, LoadoutError> {
        let value = EquippedEmote {
            emote_id,
            slot_id: slot as u8,
            jam_id,
        };
        let outcome = self.slots.add(slot, current, value)?;
        self.reindex();
        Ok(outcome)
    }

    pub fn remove(&mut self, slot: usize) -> Option<EquippedEmote> {
        self.slots.remove(slot)
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }

    /// Keep each item's `slotId` equal to its position.
    fn reindex(&mut self) {
        for (slot, emote) in self.slots.iter_mut() {
            emote.slot_id = slot as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNTHETIC: &str = r#"{
        "props": [
            "lunar:emotes/models/props/bench.bobj",
            "minecraft:not/a/prop.bobj"
        ],
        "actions": ["lunar:emotes/models/actions/base.bobj"],
        "meshes": {
            "rocket": {"texture": "lunar:emotes/textures/rocket.webp"},
            "bubble_bottle": {
                "visible": false,
                "normals": true,
                "texture": "lunar:emotes/textures/bubbles.webp",
                "animated_texture": true
            },
            "plain": {}
        },
        "emotes": [
            {"id": 7, "name": "fresh", "duration": 101, "looping": true,
             "author": "McHorse", "morph": "fresh", "meshes": [{"name": "x", "show_at": 1.0}]},
            {"id": 8, "name": "Hype", "duration": 68, "looping": true, "author": "Acacia"},
            {"id": 9, "name": "salute", "duration": 50, "looping": false, "author": "McHorse"},
            {"id": 10, "name": "plain"},
            {"id": 11, "name": "negative", "duration": -3, "looping": false, "author": ""}
        ],
        "unknown_top_level": {"ignored": true}
    }"#;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-cosmetics-emotes-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_index(root: &Path, json: &str) {
        let path = emotes_path(root);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json).unwrap();
    }

    fn root_with(dir: &Path, json: &str) -> PathBuf {
        let root = dir.join("lunar");
        write_index(&root, json);
        root
    }

    fn load_str(dir: &Path, json: &str) -> Result<EmoteCatalog, EmoteError> {
        let root = root_with(dir, json);
        EmoteCatalog::load(&root)
    }

    #[test]
    fn parses_synthetic_catalog_and_every_helper() {
        let dir = temp_dir("helpers");
        let root = root_with(&dir, SYNTHETIC);
        let catalog = load(&root).unwrap();

        assert_eq!(catalog.emotes.len(), 5);
        assert_eq!(catalog.props.len(), 2);
        assert_eq!(catalog.actions.len(), 1);
        assert_eq!(catalog.meshes.len(), 3);

        // find / find_by_name (case-insensitive) / misses.
        assert_eq!(catalog.find(7).unwrap().name, "fresh");
        assert_eq!(catalog.find(8).unwrap().duration, 68.0);
        assert!(catalog.find(999).is_none());
        assert_eq!(catalog.find_by_name("FRESH").unwrap().id, 7);
        assert_eq!(catalog.find_by_name("hype").unwrap().id, 8);
        assert!(catalog.find_by_name("nope").is_none());

        // looping iterator.
        let looping: Vec<i32> = catalog.looping().map(|emote| emote.id).collect();
        assert_eq!(looping, vec![7, 8]);

        // longest / shortest: first wins a duration tie (plain is the first 0).
        assert_eq!(catalog.longest().unwrap().name, "fresh");
        assert_eq!(catalog.shortest().unwrap().name, "plain");

        // Missing fields default; negative duration normalises to 0.
        let plain = catalog.find(10).unwrap();
        assert_eq!(plain.duration, 0.0);
        assert!(!plain.looping);
        assert!(plain.author.is_empty());
        assert_eq!(catalog.find(11).unwrap().duration, 0.0);

        // Mesh defaults and sorted keys.
        let names: Vec<&str> = catalog.meshes.keys().map(String::as_str).collect();
        assert_eq!(names, vec!["bubble_bottle", "plain", "rocket"]);
        let bottle = &catalog.meshes["bubble_bottle"];
        assert!(!bottle.visible);
        assert!(bottle.normals);
        assert_eq!(bottle.texture, "lunar:emotes/textures/bubbles.webp");
        let plain_mesh = &catalog.meshes["plain"];
        assert!(!plain_mesh.visible);
        assert!(!plain_mesh.normals);
        assert!(plain_mesh.texture.is_empty());

        assert_eq!(
            catalog.summary(),
            "emotes=5 props=2 actions=1 meshes=3 looping=2 duration=0..101"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_catalog_helpers_are_safe() {
        let catalog = EmoteCatalog::default();
        assert!(catalog.find(1).is_none());
        assert!(catalog.find_by_name("x").is_none());
        assert_eq!(catalog.looping().count(), 0);
        assert!(catalog.longest().is_none());
        assert!(catalog.shortest().is_none());
        assert_eq!(
            catalog.summary(),
            "emotes=0 props=0 actions=0 meshes=0 looping=0 duration=none"
        );
    }

    #[test]
    fn tolerant_json_ignores_unknown_keys_and_defaults_nulls() {
        let dir = temp_dir("tolerant");
        let catalog = load_str(
            &dir,
            r#"{
                "props": null,
                "emotes": [
                    {"id": 1, "duration": null, "extra": [1, 2, 3]},
                    {}
                ],
                "mystery": "ignored"
            }"#,
        )
        .unwrap();
        assert!(catalog.props.is_empty());
        assert_eq!(catalog.emotes.len(), 2);
        assert_eq!(catalog.emotes[0].id, 1);
        assert_eq!(catalog.emotes[0].duration, 0.0);
        assert_eq!(catalog.emotes[1].id, 0);
        assert!(catalog.meshes.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_lunar_assets_and_rejects_unsafe_paths() {
        let dir = temp_dir("assets");
        let root = root_with(&dir, SYNTHETIC);
        let catalog = load(&root).unwrap();

        // Base textures tree.
        let base = root
            .join("textures")
            .join("assets")
            .join("lunar")
            .join("emotes")
            .join("models")
            .join("props");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("bench.bobj"), b"bobj").unwrap();
        let resolved = catalog
            .resolve_asset(&root, "lunar:emotes/models/props/bench.bobj")
            .unwrap();
        assert!(resolved.ends_with("models/props/bench.bobj"));

        // JIT cache is preferred over the base tree, exactly like cosmetics.
        let jit = root
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("emotes")
            .join("textures");
        std::fs::create_dir_all(&jit).unwrap();
        std::fs::write(jit.join("both.webp"), b"jit").unwrap();
        let base_textures = root
            .join("textures")
            .join("assets")
            .join("lunar")
            .join("emotes")
            .join("textures");
        std::fs::create_dir_all(&base_textures).unwrap();
        std::fs::write(base_textures.join("both.webp"), b"base").unwrap();
        let resolved = catalog
            .resolve_asset(&root, "lunar:emotes/textures/both.webp")
            .unwrap();
        assert!(
            resolved.starts_with(root.join("jit")),
            "jit cache wins: {}",
            resolved.display()
        );

        // Missing file, wrong namespace, traversal, backslashes, drive letters.
        for bad in [
            "",
            "emotes/models/props/bench.bobj",
            "minecraft:textures/entity/wolf/wolf.png",
            "lunar:",
            "lunar:../escape.bobj",
            "lunar:emotes/../../escape.bobj",
            "lunar:emotes\\models\\props\\bench.bobj",
            "lunar:C:/Windows/win.ini",
            "C:\\Windows\\win.ini",
            "lunar:emotes/./props.bobj",
            "lunar:emotes//props.bobj",
            "lunar:emotes/models/props/absent.bobj",
        ] {
            assert_eq!(
                catalog.resolve_asset(&root, bad),
                None,
                "must reject or miss {bad:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_index_is_an_io_error() {
        let dir = temp_dir("missing");
        let root = dir.join("lunar");
        let error = EmoteCatalog::load(&root).unwrap_err();
        match error {
            EmoteError::Io { path, .. } => assert_eq!(path, emotes_path(&root)),
            other => panic!("expected Io, got {other:?}"),
        }
        assert!(EmoteError::Io {
            path: PathBuf::from("x"),
            error: "denied".into()
        }
        .to_string()
        .contains("cannot read"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_json_is_a_json_error() {
        let dir = temp_dir("malformed");
        for (tag, text) in [
            ("empty", ""),
            ("truncated", "{\"emotes\": ["),
            ("top-level-array", "[]"),
            ("wrong-type", "{\"emotes\": \"nope\"}"),
            ("bad-id", "{\"emotes\": [{\"id\": \"seven\"}]}"),
            ("mesh-not-object", "{\"meshes\": {\"m\": 4}}"),
        ] {
            match load_str(&dir, text) {
                Err(EmoteError::Json { path, .. }) => {
                    assert_eq!(path, emotes_path(&dir.join("lunar")), "{tag}")
                }
                other => panic!("{tag}: expected Json error, got {other:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn emotes_json(count: usize) -> String {
        let entries: Vec<String> = (0..count)
            .map(|i| format!(r#"{{"id":{i},"name":"e{i}","duration":1}}"#))
            .collect();
        format!(r#"{{"emotes":[{}]}}"#, entries.join(","))
    }

    fn meshes_json(count: usize) -> String {
        let entries: Vec<String> = (0..count)
            .map(|i| format!(r#""m{i}":{{"texture":"lunar:emotes/textures/{i}.webp"}}"#))
            .collect();
        format!(r#"{{"meshes":{{{}}}}}"#, entries.join(","))
    }

    #[test]
    fn no_caps_on_entries_or_text() {
        let dir = temp_dir("caps");

        // Far past the old 1024-entry ceilings: everything parses.
        let catalog = load_str(&dir, &emotes_json(2000)).unwrap();
        assert_eq!(catalog.emotes.len(), 2000);
        let catalog = load_str(&dir, &meshes_json(2000)).unwrap();
        assert_eq!(catalog.meshes.len(), 2000);

        // Text is not capped: multi-byte and long fields round-trip whole.
        let exact = "é".repeat(5000);
        let catalog = load_str(
            &dir,
            &format!(r#"{{"emotes":[{{"id":1,"name":"{exact}"}}]}}"#),
        )
        .unwrap();
        assert_eq!(catalog.emotes[0].name.chars().count(), 5000);

        let long = "x".repeat(5000);
        let catalog = load_str(
            &dir,
            &format!(
                r#"{{"props":["{long}"],"actions":["{long}"],"meshes":{{"{long}":{{"texture":"{long}"}}}},"emotes":[{{"id":1,"author":"{long}"}}]}}"#
            ),
        )
        .unwrap();
        assert_eq!(catalog.props[0].chars().count(), 5000);
        assert_eq!(catalog.actions[0].chars().count(), 5000);
        assert_eq!(catalog.meshes.keys().next().unwrap().chars().count(), 5000);
        assert_eq!(catalog.emotes[0].author.chars().count(), 5000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reads the real Lunar index when this machine has one; skips otherwise.
    /// Counts are not pinned: a Lunar update may change them, which is not a failure.
    #[test]
    fn real_lunar_emotes_when_present() {
        let Some(root) = ojbs_core::cosmetics::default_lunar_root() else {
            eprintln!("skipping real emote test: no home directory");
            return;
        };
        let path = emotes_path(&root);
        if !path.is_file() {
            eprintln!("skipping real emote test: {} not present", path.display());
            return;
        }
        let catalog = EmoteCatalog::load(&root).expect("real emote catalogue loads");
        assert!(
            catalog.emotes.len() >= 150,
            "real emote catalogue unexpectedly small: {}",
            catalog.emotes.len()
        );
        assert!(!catalog.meshes.is_empty(), "real catalogue has meshes");
        let first = &catalog.emotes[0];
        assert!(catalog.find(first.id).is_some());
        assert!(catalog.find_by_name(&first.name).is_some());
        assert!(catalog.longest().is_some());
        assert!(catalog.shortest().is_some());
        assert!(catalog.looping().count() <= catalog.emotes.len());
        assert!(catalog.summary().starts_with("emotes="));

        let mut checked = 0usize;
        let mut missing = 0usize;
        let mut examples: Vec<&str> = Vec::new();
        for resource in catalog.props.iter().chain(catalog.actions.iter()) {
            if !resource.starts_with("lunar:") {
                continue;
            }
            checked += 1;
            if catalog.resolve_asset(&root, resource).is_none() {
                missing += 1;
                if examples.len() < 5 {
                    examples.push(resource);
                }
            }
        }
        eprintln!(
            "emote scan: emotes={} props={} actions={} meshes={} looping={} \
             checked={checked} missing={missing} examples={examples:?} summary={:?}",
            catalog.emotes.len(),
            catalog.props.len(),
            catalog.actions.len(),
            catalog.meshes.len(),
            catalog.looping().count(),
            catalog.summary(),
        );
        assert!(checked > 0, "real catalogue has lunar: props/actions");
    }

    #[test]
    fn emote_loadout_has_eight_slots_and_swaps() {
        assert_eq!(EMOTE_SLOTS, 8);
        let mut loadout = EmoteLoadout::default();
        assert!(loadout.is_empty());
        loadout.add(0, None, 10, Some(100)).unwrap();
        loadout.add(1, None, 20, None).unwrap();
        assert_eq!(loadout.equipped_ids(), vec![10, 20]);
        assert_eq!(loadout.used_slots(), vec![0, 1]);
        assert_eq!(loadout.get(1).unwrap().slot_id, 1);
        assert_eq!(loadout.get(0).unwrap().jam_id, Some(100));

        // Moving the slot-1 emote into slot 0 swaps the two.
        loadout.add(0, Some(1), 30, None).unwrap();
        assert_eq!(loadout.get(0).unwrap().emote_id, 30);
        assert_eq!(loadout.get(1).unwrap().emote_id, 10);
        assert_eq!(loadout.equipped()[1].slot_id, 1);

        assert_eq!(
            loadout.add(EMOTE_SLOTS, None, 1, None),
            Err(LoadoutError::SlotOutOfRange { slot: EMOTE_SLOTS })
        );

        // All eight slots fill; a ninth new emote is refused, not dropped.
        let mut full = EmoteLoadout::default();
        for slot in 0..EMOTE_SLOTS {
            full.add(slot, None, slot as i32, None).unwrap();
        }
        assert_eq!(full.first_free(), None);
        assert_eq!(full.add(0, None, 99, None), Err(LoadoutError::NoFreeSlot));
        full.remove(3);
        assert_eq!(full.first_free(), Some(3));
        assert_eq!(full.len(), 7);
        full.clear();
        assert!(full.is_empty());

        let emote = EquippedEmote {
            emote_id: 5,
            slot_id: 2,
            jam_id: Some(9),
        };
        let text = serde_json::to_string(&emote).unwrap();
        assert_eq!(text, r#"{"emoteId":5,"slotId":2,"jamId":9}"#);
        assert_eq!(serde_json::from_str::<EquippedEmote>(&text).unwrap(), emote);
        assert_eq!(
            serde_json::from_str::<EquippedEmote>(r#"{"emoteId":5}"#).unwrap(),
            EquippedEmote {
                emote_id: 5,
                ..EquippedEmote::default()
            }
        );
    }
}
