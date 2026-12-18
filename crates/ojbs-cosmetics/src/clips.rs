//! Emote clip index: joins the `emotes.json` catalogue to the action, prop and
//! texture files a renderer needs to play one emote by id.
//!
//! What the real install shows (44,375 B `emotes.json`, 184 emotes, 188 actions,
//! 54 props, 54 mesh states):
//!
//! - An emote's action model is `lunar:emotes/models/actions/<name>.bobj`: the
//!   emote `name` equals the file stem of exactly one entry in `actions` for all
//!   184 emotes. Emote ids are sparse (7..=706 here) and play no part in the
//!   mapping. Four actions are shared and referenced by no emote (`base`,
//!   `get_funky_ik`, `shimmer_ik`, `star_power`).
//! - `morph` is a player-model morph name (often the emote name), not an action
//!   file, so it is not used for the mapping.
//! - An emote's optional `meshes` list names props (`name` matched against a
//!   prop file stem in `props`) and mesh states (`meshes[name].texture`). One
//!   real mesh name (`popcorn`) matches neither table; it is an entity model
//!   slot, so it is skipped.
//! - Four mesh textures use the `minecraft:` namespace and cannot resolve
//!   inside a Lunar install; a clip records only resources that
//!   [`EmoteCatalog::resolve_asset`] finds on disk.
//!
//! [`EmoteCatalog`] keeps only emote-level fields (id, name, duration, looping),
//! so the per-emote `meshes` list is re-read from the same `emotes.json`; the
//! catalogue in hand supplies the `props`/`actions`/`meshes` tables and the
//! asset resolver. Durations stay in the file's units (ticks, 1/20 s).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::emotes::{emotes_path, EmoteCatalog};

/// Hard cap on emote entries turned into clips.
pub const MAX_CLIPS: usize = 1024;
/// Hard cap on prop resources stored for one clip.
pub const MAX_PROPS: usize = 54;
/// Hard cap on texture resources stored for one clip.
pub const MAX_TEX: usize = 64;

/// Why an emote clip index could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipError {
    /// The emote index file could not be read.
    Io { path: PathBuf, error: String },
    /// The emote index file is not valid JSON of the expected (tolerant) shape.
    Json { path: PathBuf, error: String },
    /// A container exceeded its cap.
    Limit {
        what: &'static str,
        count: usize,
        max: usize,
    },
}

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => {
                write!(f, "cannot read emote index {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid emote index {}: {error}", path.display())
            }
            Self::Limit { what, count, max } => write!(f, "{what} over cap: {count} > {max}"),
        }
    }
}

impl std::error::Error for ClipError {}

/// One playable emote: its action model, attached props and textures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteClip {
    pub id: i32,
    pub name: String,
    /// Length in the file's units (ticks, 1/20 s), copied from the catalogue.
    pub duration_ticks: f32,
    pub looping: bool,
    /// `lunar:emotes/models/actions/<name>.bobj`; empty when no action matched.
    pub action_resource: String,
    /// Resolved action file; `None` when the resource is empty or not on disk.
    pub action_path: Option<PathBuf>,
    /// Prop model resources referenced by the emote's `meshes`, resolved on disk.
    pub prop_resources: Vec<String>,
    /// Mesh texture resources referenced by the emote's `meshes`, resolved on disk.
    pub texture_resources: Vec<String>,
}

/// Every emote clip, keyed by emote id (a `BTreeMap` keeps deterministic id order).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteClipIndex {
    pub clips: BTreeMap<i32, EmoteClip>,
}

impl EmoteClipIndex {
    /// The clip for one emote id.
    pub fn get(&self, id: i32) -> Option<&EmoteClip> {
        self.clips.get(&id)
    }

    /// First clip (in id order) whose name matches case-insensitively.
    pub fn by_name(&self, name: &str) -> Option<&EmoteClip> {
        self.clips
            .values()
            .find(|clip| clip.name.eq_ignore_ascii_case(name))
    }

    /// Every looping clip, in id order.
    pub fn looping(&self) -> impl Iterator<Item = &EmoteClip> {
        self.clips.values().filter(|clip| clip.looping)
    }

    /// Sum of every clip duration, in ticks.
    pub fn total_duration_ticks(&self) -> f32 {
        self.clips.values().map(|clip| clip.duration_ticks).sum()
    }

    /// Clips whose action model was found on disk.
    pub fn resolved_count(&self) -> usize {
        self.clips
            .values()
            .filter(|clip| clip.action_path.is_some())
            .count()
    }

    /// Clips whose action model is missing (no matching action or no file).
    pub fn unresolved_count(&self) -> usize {
        self.clips
            .values()
            .filter(|clip| clip.action_path.is_none())
            .count()
    }

    /// One-line counts: clips, resolved/unresolved actions, looping clips, prop
    /// and texture references, total duration in ticks.
    pub fn summary(&self) -> String {
        let mut props = 0usize;
        let mut textures = 0usize;
        let mut duration = 0.0f32;
        for clip in self.clips.values() {
            props += clip.prop_resources.len();
            textures += clip.texture_resources.len();
            duration += clip.duration_ticks;
        }
        format!(
            "clips={} resolved={} unresolved={} looping={} props={props} textures={textures} duration={duration:.1}",
            self.clips.len(),
            self.resolved_count(),
            self.unresolved_count(),
            self.looping().count(),
        )
    }
}

/// Build the clip index for `catalog`, resolving assets under `lunar_root`.
///
/// Every emote becomes one clip. The action model is matched by emote name
/// against the file stem of the catalogue's `actions` list; a clip without a
/// match keeps an empty `action_resource` and `action_path: None`, and the
/// index stays usable (count them with [`EmoteClipIndex::unresolved_count`]).
/// Prop and texture resources come from the emote's `meshes` entries and are
/// only kept when they resolve on disk.
///
/// The first catalogue entry for a duplicate id wins. Caps are checked before
/// any asset resolution so a hostile file cannot make the resolver do the work:
/// [`MAX_CLIPS`] on the catalogue, then [`MAX_PROPS`] / [`MAX_TEX`] per clip.
pub fn build(catalog: &EmoteCatalog, lunar_root: &Path) -> Result<EmoteClipIndex, ClipError> {
    if catalog.emotes.len() > MAX_CLIPS {
        return Err(ClipError::Limit {
            what: "clips",
            count: catalog.emotes.len(),
            max: MAX_CLIPS,
        });
    }
    let path = emotes_path(lunar_root);
    let text = fs::read_to_string(&path).map_err(|error| ClipError::Io {
        path: path.clone(),
        error: error.to_string(),
    })?;
    let mesh_refs = mesh_refs(&path, &text)?;

    let mut clips = BTreeMap::new();
    for emote in &catalog.emotes {
        if clips.contains_key(&emote.id) {
            continue;
        }
        let action_resource = catalog
            .actions
            .iter()
            .find(|action| resource_stem(action).eq_ignore_ascii_case(&emote.name))
            .cloned()
            .unwrap_or_default();
        let action_path = if action_resource.is_empty() {
            None
        } else {
            catalog.resolve_asset(lunar_root, &action_resource)
        };

        let names = mesh_refs.get(&emote.id).map(Vec::as_slice).unwrap_or(&[]);
        let mut prop_resources: Vec<String> = Vec::new();
        let mut texture_resources: Vec<String> = Vec::new();
        for name in names {
            if let Some(prop) = catalog
                .props
                .iter()
                .find(|prop| resource_stem(prop) == name.as_str())
            {
                if !prop_resources.contains(prop) {
                    prop_resources.push(prop.clone());
                }
            }
            if let Some(mesh) = catalog.meshes.get(name) {
                if !mesh.texture.is_empty() && !texture_resources.contains(&mesh.texture) {
                    texture_resources.push(mesh.texture.clone());
                }
            }
        }
        if prop_resources.len() > MAX_PROPS {
            return Err(ClipError::Limit {
                what: "props",
                count: prop_resources.len(),
                max: MAX_PROPS,
            });
        }
        if texture_resources.len() > MAX_TEX {
            return Err(ClipError::Limit {
                what: "textures",
                count: texture_resources.len(),
                max: MAX_TEX,
            });
        }
        prop_resources.retain(|resource| catalog.resolve_asset(lunar_root, resource).is_some());
        texture_resources.retain(|resource| catalog.resolve_asset(lunar_root, resource).is_some());

        clips.insert(
            emote.id,
            EmoteClip {
                id: emote.id,
                name: emote.name.clone(),
                duration_ticks: emote.duration,
                looping: emote.looping,
                action_resource,
                action_path,
                prop_resources,
                texture_resources,
            },
        );
    }
    Ok(EmoteClipIndex { clips })
}

/// File stem of a `lunar:` resource path, `.bobj` stripped (`hype` from
/// `lunar:emotes/models/actions/hype.bobj`).
fn resource_stem(resource: &str) -> &str {
    let file = resource.rsplit('/').next().unwrap_or(resource);
    match file.rsplit_once('.') {
        Some((stem, extension)) if extension.eq_ignore_ascii_case("bobj") => stem,
        _ => file,
    }
}

/// Per-emote mesh names (`emotes[].meshes[].name`), keyed by emote id and
/// de-duplicated in file order.
fn mesh_refs(path: &Path, text: &str) -> Result<BTreeMap<i32, Vec<String>>, ClipError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let json = |error: serde_json::Error| ClipError::Json {
        path: path.to_path_buf(),
        error: error.to_string(),
    };
    let value: serde_json::Value = serde_json::from_str(text).map_err(json)?;
    // serde would happily read a struct from a JSON array; the index is an object.
    if !value.is_object() {
        return Err(ClipError::Json {
            path: path.to_path_buf(),
            error: "expected a JSON object".to_string(),
        });
    }
    let raw: RawClipIndex = serde_json::from_value(value).map_err(json)?;
    let raw_emotes = raw.emotes.unwrap_or_default();
    if raw_emotes.len() > MAX_CLIPS {
        return Err(ClipError::Limit {
            what: "clips",
            count: raw_emotes.len(),
            max: MAX_CLIPS,
        });
    }
    let mut refs: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for emote in raw_emotes {
        let names = refs.entry(emote.id.unwrap_or(0)).or_default();
        for mesh in emote.meshes.unwrap_or_default() {
            if let Some(name) = mesh.name {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    Ok(refs)
}

/// Tolerant wire shape: only the fields the clip index needs, everything optional.
#[derive(Debug, Default, Deserialize)]
struct RawClipIndex {
    #[serde(default)]
    emotes: Option<Vec<RawClipEmote>>,
}

#[derive(Debug, Default, Deserialize)]
struct RawClipEmote {
    #[serde(default)]
    id: Option<i32>,
    #[serde(default)]
    meshes: Option<Vec<RawMeshRef>>,
}

#[derive(Debug, Default, Deserialize)]
struct RawMeshRef {
    #[serde(default)]
    name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emotes::{EmoteSpec, MeshSpec};

    const SYNTHETIC: &str = r#"{
        "props": [
            "lunar:emotes/models/props/rocket.bobj",
            "lunar:emotes/models/props/bench.bobj",
            "lunar:emotes/models/props/absent.bobj"
        ],
        "actions": [
            "lunar:emotes/models/actions/hype.bobj",
            "lunar:emotes/models/actions/salute.bobj",
            "lunar:emotes/models/actions/base.bobj"
        ],
        "meshes": {
            "rocket": {"texture": "lunar:emotes/textures/rocket.webp"},
            "bench": {"texture": "lunar:emotes/textures/bench.webp"},
            "bubble": {"texture": "minecraft:textures/entity/bubble.png"}
        },
        "emotes": [
            {"id": 7, "name": "hype", "duration": 68, "looping": true,
             "meshes": [{"name": "rocket", "show_at": 0.0},
                        {"name": "bubble", "show_at": 1.0}]},
            {"id": 8, "name": "salute", "duration": 50, "looping": false,
             "meshes": [{"name": "bench", "show_at": 0.0}]},
            {"id": 9, "name": "mystery", "duration": 12, "looping": false}
        ]
    }"#;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-cosmetics-clips-{tag}-{}",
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

    /// Create the file a `lunar:` resource resolves to under the base tree.
    fn write_asset(root: &Path, resource: &str) {
        let relative = resource.strip_prefix("lunar:").expect("lunar: resource");
        let path = root
            .join("textures")
            .join("assets")
            .join("lunar")
            .join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"asset").unwrap();
    }

    fn emote_with_meshes(id: i32, names: &[String]) -> String {
        let meshes: Vec<String> = names
            .iter()
            .map(|name| format!(r#"{{"name":"{name}","show_at":0.0}}"#))
            .collect();
        format!(
            r#"{{"emotes":[{{"id":{id},"name":"e{id}","meshes":[{}]}}]}}"#,
            meshes.join(",")
        )
    }

    #[test]
    fn builds_clips_and_every_helper() {
        let dir = temp_dir("synthetic");
        let root = dir.join("lunar");
        write_index(&root, SYNTHETIC);
        for resource in [
            "lunar:emotes/models/actions/hype.bobj",
            "lunar:emotes/models/actions/salute.bobj",
            "lunar:emotes/models/props/rocket.bobj",
            "lunar:emotes/models/props/bench.bobj",
            "lunar:emotes/textures/rocket.webp",
            "lunar:emotes/textures/bench.webp",
        ] {
            write_asset(&root, resource);
        }

        let catalog = EmoteCatalog::load(&root).unwrap();
        let index = build(&catalog, &root).unwrap();
        assert_eq!(index.clips.len(), 3);

        let hype = index.get(7).unwrap();
        assert_eq!(hype.name, "hype");
        assert_eq!(hype.duration_ticks, 68.0);
        assert!(hype.looping);
        assert_eq!(
            hype.action_resource,
            "lunar:emotes/models/actions/hype.bobj"
        );
        assert!(hype.action_path.as_ref().unwrap().ends_with("hype.bobj"));
        assert_eq!(
            hype.prop_resources,
            vec!["lunar:emotes/models/props/rocket.bobj"]
        );
        // The bubble mesh's texture is minecraft: and cannot resolve.
        assert_eq!(
            hype.texture_resources,
            vec!["lunar:emotes/textures/rocket.webp"]
        );

        let salute = index.get(8).unwrap();
        assert!(!salute.looping);
        assert_eq!(
            salute.prop_resources,
            vec!["lunar:emotes/models/props/bench.bobj"]
        );

        // No action named "mystery": the clip is kept, unresolved.
        let mystery = index.get(9).unwrap();
        assert_eq!(mystery.action_resource, "");
        assert!(mystery.action_path.is_none());
        assert!(index.get(999).is_none());

        assert_eq!(index.resolved_count(), 2);
        assert_eq!(index.unresolved_count(), 1);
        assert_eq!(index.by_name("HYPE").unwrap().id, 7);
        assert!(index.by_name("nope").is_none());
        assert_eq!(index.looping().count(), 1);
        assert_eq!(index.total_duration_ticks(), 130.0);
        assert_eq!(
            index.summary(),
            "clips=3 resolved=2 unresolved=1 looping=1 props=2 textures=2 duration=130.0"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_assets_leave_clips_partially_resolved() {
        let dir = temp_dir("missing");
        let root = dir.join("lunar");
        write_index(
            &root,
            r#"{
                "props": ["lunar:emotes/models/props/gone.bobj"],
                "actions": ["lunar:emotes/models/actions/gone.bobj"],
                "meshes": {"gone": {"texture": "lunar:emotes/textures/gone.webp"}},
                "emotes": [{"id": 3, "name": "gone",
                            "meshes": [{"name": "gone", "show_at": 0.0}]}]
            }"#,
        );
        let catalog = EmoteCatalog::load(&root).unwrap();
        let index = build(&catalog, &root).unwrap();
        let clip = index.get(3).unwrap();
        assert_eq!(
            clip.action_resource,
            "lunar:emotes/models/actions/gone.bobj"
        );
        assert!(clip.action_path.is_none());
        assert!(clip.prop_resources.is_empty());
        assert!(clip.texture_resources.is_empty());
        assert_eq!(index.resolved_count(), 0);
        assert_eq!(index.unresolved_count(), 1);

        // One file on disk promotes the action while props/textures stay missing.
        write_asset(&root, "lunar:emotes/models/actions/gone.bobj");
        let index = build(&catalog, &root).unwrap();
        assert_eq!(index.resolved_count(), 1);
        assert!(index.get(3).unwrap().prop_resources.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn enforces_caps_and_accepts_the_boundary() {
        let dir = temp_dir("caps");
        let root = dir.join("lunar");

        // MAX_CLIPS fails before any file I/O.
        let mut catalog = EmoteCatalog::default();
        catalog.emotes = (0..=MAX_CLIPS as i32)
            .map(|id| EmoteSpec {
                id,
                ..Default::default()
            })
            .collect();
        assert_eq!(
            build(&catalog, &root).unwrap_err(),
            ClipError::Limit {
                what: "clips",
                count: MAX_CLIPS + 1,
                max: MAX_CLIPS
            }
        );

        // Exactly MAX_CLIPS is accepted.
        write_index(&root, r#"{"emotes": []}"#);
        let mut catalog = EmoteCatalog::default();
        catalog.emotes = (0..MAX_CLIPS as i32)
            .map(|id| EmoteSpec {
                id,
                ..Default::default()
            })
            .collect();
        assert_eq!(build(&catalog, &root).unwrap().clips.len(), MAX_CLIPS);

        // MAX_PROPS: 55 referenced props on one emote.
        let names: Vec<String> = (0..=MAX_PROPS).map(|i| format!("p{i}")).collect();
        write_index(&root, &emote_with_meshes(1, &names));
        let mut catalog = EmoteCatalog::default();
        catalog.emotes = vec![EmoteSpec {
            id: 1,
            ..Default::default()
        }];
        catalog.props = (0..=MAX_PROPS)
            .map(|i| format!("lunar:emotes/models/props/p{i}.bobj"))
            .collect();
        assert_eq!(
            build(&catalog, &root).unwrap_err(),
            ClipError::Limit {
                what: "props",
                count: MAX_PROPS + 1,
                max: MAX_PROPS
            }
        );

        // Exactly MAX_PROPS is accepted (assets are missing, so the list empties).
        catalog.props.truncate(MAX_PROPS);
        let names: Vec<String> = (0..MAX_PROPS).map(|i| format!("p{i}")).collect();
        write_index(&root, &emote_with_meshes(1, &names));
        assert!(build(&catalog, &root).is_ok());

        // MAX_TEX: 65 mesh textures, no props.
        let names: Vec<String> = (0..=MAX_TEX).map(|i| format!("t{i}")).collect();
        write_index(&root, &emote_with_meshes(1, &names));
        let mut catalog = EmoteCatalog::default();
        catalog.emotes = vec![EmoteSpec {
            id: 1,
            ..Default::default()
        }];
        for i in 0..=MAX_TEX {
            catalog.meshes.insert(
                format!("t{i}"),
                MeshSpec {
                    texture: format!("lunar:emotes/textures/t{i}.webp"),
                    ..Default::default()
                },
            );
        }
        assert_eq!(
            build(&catalog, &root).unwrap_err(),
            ClipError::Limit {
                what: "textures",
                count: MAX_TEX + 1,
                max: MAX_TEX
            }
        );

        // Exactly MAX_TEX is accepted.
        catalog.meshes.remove(&format!("t{MAX_TEX}"));
        let names: Vec<String> = (0..MAX_TEX).map(|i| format!("t{i}")).collect();
        write_index(&root, &emote_with_meshes(1, &names));
        assert!(build(&catalog, &root).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_malformed_index_is_typed() {
        let dir = temp_dir("malformed");
        let root = dir.join("lunar");
        let catalog = EmoteCatalog::default();

        match build(&catalog, &root).unwrap_err() {
            ClipError::Io { path, .. } => assert_eq!(path, emotes_path(&root)),
            other => panic!("expected Io, got {other:?}"),
        }

        for (tag, text) in [
            ("empty", ""),
            ("truncated", r#"{"emotes": ["#),
            ("top-level-array", "[]"),
            ("wrong-type", r#"{"emotes": "nope"}"#),
            ("bad-mesh", r#"{"emotes":[{"meshes":[{"name": 4}]}]}"#),
        ] {
            write_index(&root, text);
            match build(&catalog, &root).unwrap_err() {
                ClipError::Json { path, .. } => assert_eq!(path, emotes_path(&root), "{tag}"),
                other => panic!("{tag}: expected Json, got {other:?}"),
            }
        }
        assert!(ClipError::Limit {
            what: "x",
            count: 2,
            max: 1
        }
        .to_string()
        .contains("over cap"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reads the real Lunar index when this machine has one; skips otherwise.
    /// Counts are not pinned: a Lunar update may change them, which is not a failure.
    #[test]
    fn real_lunar_clips_when_present() {
        let Some(root) = ojbs_core::cosmetics::default_lunar_root() else {
            eprintln!("skipping real clip test: no home directory");
            return;
        };
        let path = emotes_path(&root);
        if !path.is_file() {
            eprintln!("skipping real clip test: {} not present", path.display());
            return;
        }
        let catalog = EmoteCatalog::load(&root).expect("real emote catalogue loads");
        let index = build(&catalog, &root).expect("real clip index builds");
        eprintln!(
            "clip scan: clips={} resolved={} unresolved={} summary={:?}",
            index.clips.len(),
            index.resolved_count(),
            index.unresolved_count(),
            index.summary(),
        );
        assert!(
            index.clips.len() >= 150,
            "real clip index unexpectedly small: {}",
            index.clips.len()
        );
        assert_eq!(
            index.resolved_count() + index.unresolved_count(),
            index.clips.len()
        );
        assert!(index.total_duration_ticks() > 0.0);
        assert!(index.summary().starts_with("clips="));
    }
}
