//! Lunar sprays and badges: local catalogue parsing, lookup helpers, asset resolution
//! and the block-face quad geometry a spray renderer needs.
//!
//! Both indexes live under `<lunar_root>/textures/assets/lunar/`:
//!
//! - `sprays.json`: a JSON **array** of spray objects. On the install this was written
//!   against there are 7 entries (`id`, `name`, `resource`, `canCover`, `animated`,
//!   `glowing`, `particleColor`, `width`, `height`, `offsetX`, `offsetY`, `durationTicks`,
//!   `durationMilliseconds`); every entry has `width`/`height` 1 and null offsets and
//!   durations. The array may also be wrapped as `{"sprays": [...]}`; both shapes load.
//! - `badges.json`: a JSON **array** of badge objects (`id`, `name`, `description`,
//!   `resource`, `releasedAt`, `animated`); 46 entries here, latest id 357. Also accepted
//!   wrapped as `{"badges": [...]}`.
//!
//! Parsing is tolerant (unknown keys ignored, missing fields defaulted, `particleColor`
//! accepted as a hex string or a number) and bounded ([`MAX_SPRAYS`], [`MAX_BADGES`],
//! [`MAX_TEXT_CHARS`] turn a hostile file into a typed [`CatalogError::Limit`]).
//!
//! Geometry follows Lunar's placement (`vlkwwbzvzhmsee.zspatfptjawjvu`,
//! `ctkcwonrpxcuve.giueeghnvtkste`, per `research/22-lunar-emotes-sprays-re.md` §4): a spray
//! sits on a block face, pushed `0.5` along the two axes that are not the face normal
//! (`0.1` in the alternate branch), and is sized from the catalogue `width`/`height`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ojbs_core::cosmetics::asset_candidates;
use serde::Deserialize;

/// Hard cap on parsed spray entries.
pub const MAX_SPRAYS: usize = 256;
/// Hard cap on parsed badge entries.
pub const MAX_BADGES: usize = 512;
/// Hard cap on one text field (name, description, resource path, released date).
pub const MAX_TEXT_CHARS: usize = 256;

/// One Minecraft block in model units. Spray `width`/`height` in `sprays.json` are in
/// blocks (all 1 on the real install), so a quad spans `width` blocks.
pub const BLOCK_UNITS: f32 = 1.0;
/// In-face centre offset: the quad is centred half a block across the face.
pub const FACE_OFFSET: f32 = 0.5;
/// Lift along the face normal so the quad sits just outside the block surface.
pub const FACE_OFFSET_ALT: f32 = 0.1;

/// Why a spray or badge catalogue could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    /// The index file could not be read.
    Io { path: PathBuf, error: String },
    /// The index file is not valid JSON of the expected (tolerant) shape.
    Json { path: PathBuf, error: String },
    /// A container or text field exceeded its cap.
    Limit {
        what: &'static str,
        count: usize,
        max: usize,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => {
                write!(f, "cannot read cosmetic index {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid cosmetic index {}: {error}", path.display())
            }
            Self::Limit { what, count, max } => write!(f, "{what} over cap: {count} > {max}"),
        }
    }
}

impl std::error::Error for CatalogError {}

/// One spray entry from `sprays.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpraySpec {
    pub id: i32,
    pub name: String,
    /// `lunar:sprays/<file>.webp` resource path.
    pub resource: String,
    pub can_cover: bool,
    pub animated: bool,
    pub glowing: bool,
    /// `particleColor` as `0xRRGGBB` when present (the file stores a hex string).
    pub particle_color: Option<u32>,
    /// Quad width in blocks.
    pub width: u32,
    /// Quad height in blocks.
    pub height: u32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub duration_ticks: i32,
    pub duration_ms: i32,
}

/// One badge entry from `badges.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BadgeSpec {
    pub id: i32,
    pub name: String,
    pub description: String,
    /// `lunar:badges/<file>.webp` resource path.
    pub resource: String,
    /// ISO-8601 release date as stored in the file.
    pub released_at: Option<String>,
    pub animated: bool,
}

/// Parsed `sprays.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SprayCatalog {
    pub sprays: Vec<SpraySpec>,
}

/// Parsed `badges.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BadgeCatalog {
    pub badges: Vec<BadgeSpec>,
}

/// `<lunar_root>/textures/assets/lunar/sprays.json`.
pub fn sprays_path(lunar_root: &Path) -> PathBuf {
    lunar_root
        .join("textures")
        .join("assets")
        .join("lunar")
        .join("sprays.json")
}

/// `<lunar_root>/textures/assets/lunar/badges.json`.
pub fn badges_path(lunar_root: &Path) -> PathBuf {
    lunar_root
        .join("textures")
        .join("assets")
        .join("lunar")
        .join("badges.json")
}

/// Read `<path>` as UTF-8 text with a BOM stripped.
fn read_text(path: &Path) -> Result<String, CatalogError> {
    let text = fs::read_to_string(path).map_err(|error| CatalogError::Io {
        path: path.to_path_buf(),
        error: error.to_string(),
    })?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_string)
        .unwrap_or(text))
}

fn json_error(path: &Path, error: impl ToString) -> CatalogError {
    CatalogError::Json {
        path: path.to_path_buf(),
        error: error.to_string(),
    }
}

/// One raw entry may be `null` inside the array; treat it as an empty object.
fn entry_object(value: serde_json::Value) -> serde_json::Value {
    if value.is_null() {
        serde_json::Value::Object(serde_json::Map::new())
    } else {
        value
    }
}

/// Accept either a bare array or `{"<key>": [...]}`.
fn entries_from(value: serde_json::Value, key: &str, path: &Path) -> Result<Vec<serde_json::Value>, CatalogError> {
    match value {
        serde_json::Value::Array(items) => Ok(items),
        serde_json::Value::Object(mut map) => match map.remove(key) {
            None | Some(serde_json::Value::Null) => Ok(Vec::new()),
            Some(serde_json::Value::Array(items)) => Ok(items),
            Some(_) => Err(json_error(path, format!("'{key}' must be an array"))),
        },
        _ => Err(json_error(path, "expected an array or an object")),
    }
}

fn check_text(what: &'static str, text: &str) -> Result<(), CatalogError> {
    let count = text.chars().count();
    if count > MAX_TEXT_CHARS {
        return Err(CatalogError::Limit {
            what,
            count,
            max: MAX_TEXT_CHARS,
        });
    }
    Ok(())
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// `"B11E31"` / `"#B11E31"` / `170_000` -> `0x00B11E31`.
fn parse_particle_color(value: serde_json::Value) -> Option<u32> {
    match value {
        serde_json::Value::String(raw) => {
            let hex = raw.trim().trim_start_matches('#');
            if hex.is_empty() || hex.len() > 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            u32::from_str_radix(hex, 16).ok()
        }
        serde_json::Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()),
        _ => None,
    }
}

impl SprayCatalog {
    /// Load and validate `<root>/textures/assets/lunar/sprays.json`.
    pub fn load(lunar_root: &Path) -> Result<Self, CatalogError> {
        let path = sprays_path(lunar_root);
        let text = read_text(&path)?;
        Self::from_json_str(&path, &text)
    }

    fn from_json_str(path: &Path, text: &str) -> Result<Self, CatalogError> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| json_error(path, e))?;
        let raw_entries = entries_from(value, "sprays", path)?;
        if raw_entries.len() > MAX_SPRAYS {
            return Err(CatalogError::Limit {
                what: "sprays",
                count: raw_entries.len(),
                max: MAX_SPRAYS,
            });
        }
        let mut sprays = Vec::with_capacity(raw_entries.len());
        for entry in raw_entries {
            let raw: RawSpray = serde_json::from_value(entry_object(entry))
                .map_err(|e| json_error(path, e))?;
            let name = raw.name.unwrap_or_default();
            let resource = raw.resource.unwrap_or_default();
            check_text("spray name", &name)?;
            check_text("spray resource", &resource)?;
            sprays.push(SpraySpec {
                id: raw.id.unwrap_or(0),
                name,
                resource,
                can_cover: raw.can_cover.unwrap_or(false),
                animated: raw.animated.unwrap_or(false),
                glowing: raw.glowing.unwrap_or(false),
                particle_color: raw.particle_color.and_then(parse_particle_color),
                width: raw.width.unwrap_or(1).max(1),
                height: raw.height.unwrap_or(1).max(1),
                offset_x: finite_or_zero(raw.offset_x.unwrap_or(0.0)),
                offset_y: finite_or_zero(raw.offset_y.unwrap_or(0.0)),
                duration_ticks: raw.duration_ticks.unwrap_or(0).max(0),
                duration_ms: raw.duration_ms.unwrap_or(0).max(0),
            });
        }
        Ok(Self { sprays })
    }

    /// First spray with `id` (catalogue order).
    pub fn find(&self, id: i32) -> Option<&SpraySpec> {
        self.sprays.iter().find(|spray| spray.id == id)
    }

    /// First spray whose name matches `name` case-insensitively.
    pub fn by_name(&self, name: &str) -> Option<&SpraySpec> {
        self.sprays
            .iter()
            .find(|spray| spray.name.eq_ignore_ascii_case(name))
    }

    /// Every animated spray, in catalogue order.
    pub fn animated(&self) -> impl Iterator<Item = &SpraySpec> {
        self.sprays.iter().filter(|spray| spray.animated)
    }

    /// One-line counts: sprays, animated, glowing, coverable and particle colours.
    pub fn summary(&self) -> String {
        format!(
            "sprays={} animated={} glowing={} can_cover={} particle_color={}",
            self.sprays.len(),
            self.animated().count(),
            self.sprays.iter().filter(|s| s.glowing).count(),
            self.sprays.iter().filter(|s| s.can_cover).count(),
            self.sprays.iter().filter(|s| s.particle_color.is_some()).count(),
        )
    }

    /// Resolve every spray's resource inside the install (JIT cache first, then the
    /// base textures tree). Returns `(resolved, unresolved)` counts; foreign
    /// namespaces and traversal paths are unresolved by construction.
    pub fn resolve_assets(&self, lunar_root: &Path) -> (usize, usize) {
        resolve_counted(lunar_root, self.sprays.iter().map(|spray| spray.resource.as_str()))
    }
}

impl BadgeCatalog {
    /// Load and validate `<root>/textures/assets/lunar/badges.json`.
    pub fn load(lunar_root: &Path) -> Result<Self, CatalogError> {
        let path = badges_path(lunar_root);
        let text = read_text(&path)?;
        Self::from_json_str(&path, &text)
    }

    fn from_json_str(path: &Path, text: &str) -> Result<Self, CatalogError> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| json_error(path, e))?;
        let raw_entries = entries_from(value, "badges", path)?;
        if raw_entries.len() > MAX_BADGES {
            return Err(CatalogError::Limit {
                what: "badges",
                count: raw_entries.len(),
                max: MAX_BADGES,
            });
        }
        let mut badges = Vec::with_capacity(raw_entries.len());
        for entry in raw_entries {
            let raw: RawBadge = serde_json::from_value(entry_object(entry))
                .map_err(|e| json_error(path, e))?;
            let name = raw.name.unwrap_or_default();
            let description = raw.description.unwrap_or_default();
            let resource = raw.resource.unwrap_or_default();
            check_text("badge name", &name)?;
            check_text("badge description", &description)?;
            check_text("badge resource", &resource)?;
            if let Some(released) = &raw.released_at {
                check_text("badge releasedAt", released)?;
            }
            badges.push(BadgeSpec {
                id: raw.id.unwrap_or(0),
                name,
                description,
                resource,
                released_at: raw.released_at,
                animated: raw.animated.unwrap_or(false),
            });
        }
        Ok(Self { badges })
    }

    /// First badge with `id` (catalogue order).
    pub fn find(&self, id: i32) -> Option<&BadgeSpec> {
        self.badges.iter().find(|badge| badge.id == id)
    }

    /// First badge whose name matches `name` case-insensitively.
    pub fn by_name(&self, name: &str) -> Option<&BadgeSpec> {
        self.badges
            .iter()
            .find(|badge| badge.name.eq_ignore_ascii_case(name))
    }

    /// Every animated badge, in catalogue order.
    pub fn animated(&self) -> impl Iterator<Item = &BadgeSpec> {
        self.badges.iter().filter(|badge| badge.animated)
    }

    /// Highest badge id (ids are assigned in release order on the real install).
    pub fn latest(&self) -> Option<&BadgeSpec> {
        self.badges.iter().max_by_key(|badge| badge.id)
    }

    /// One-line counts: badges, animated, with a description.
    pub fn summary(&self) -> String {
        format!(
            "badges={} animated={} described={} latest={}",
            self.badges.len(),
            self.animated().count(),
            self.badges.iter().filter(|b| !b.description.is_empty()).count(),
            self.latest().map_or(0, |badge| badge.id),
        )
    }

    /// Resolve every badge's resource inside the install. Returns `(resolved, unresolved)`.
    pub fn resolve_assets(&self, lunar_root: &Path) -> (usize, usize) {
        resolve_counted(lunar_root, self.badges.iter().map(|badge| badge.resource.as_str()))
    }
}

/// Count how many `lunar:` resources resolve to a file on disk.
fn resolve_counted<'a>(lunar_root: &Path, resources: impl Iterator<Item = &'a str>) -> (usize, usize) {
    let mut resolved = 0usize;
    let mut unresolved = 0usize;
    for resource in resources {
        if asset_candidates(lunar_root, resource)
            .into_iter()
            .any(|candidate| candidate.is_file())
        {
            resolved += 1;
        } else {
            unresolved += 1;
        }
    }
    (resolved, unresolved)
}

/// Unit normal of a named block face, in Minecraft's coordinate space (`+y` up,
/// `north` is `-z`).
pub fn facing_normal(facing: &str) -> Option<[f32; 3]> {
    match facing.trim().to_ascii_lowercase().as_str() {
        "north" => Some([0.0, 0.0, -1.0]),
        "south" => Some([0.0, 0.0, 1.0]),
        "east" => Some([1.0, 0.0, 0.0]),
        "west" => Some([-1.0, 0.0, 0.0]),
        "up" => Some([0.0, 1.0, 0.0]),
        "down" => Some([0.0, -1.0, 0.0]),
        _ => None,
    }
}

/// The two in-face axes for a normal: `(right, up)` as seen looking at the face from
/// outside the block, wound so `right × up` points along the normal.
fn face_axes(normal: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    if normal[1] != 0.0 {
        // up / down: the quad lies in the XZ plane.
        ([1.0, 0.0, 0.0], [0.0, 0.0, if normal[1] > 0.0 { -1.0 } else { 1.0 }])
    } else if normal[2] != 0.0 {
        // north / south: the quad lies in the XY plane.
        ([if normal[2] > 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0], [0.0, 1.0, 0.0])
    } else {
        // east / west: the quad lies in the ZY plane.
        ([0.0, 0.0, if normal[0] > 0.0 { -1.0 } else { 1.0 }], [0.0, 1.0, 0.0])
    }
}

/// Four corners (bottom-left, bottom-right, top-right, top-left as seen from outside
/// the face) of a spray quad on a block face.
///
/// **Unit assumption:** the returned coordinates are in Minecraft model units, where
/// one block is [`BLOCK_UNITS`] (1.0) and the block occupies `[0, 1]` per axis. The quad
/// is centred [`FACE_OFFSET`] (0.5) across the face on the two axes that are not the
/// normal, lifted [`FACE_OFFSET_ALT`] (0.1) along the normal so it sits just outside the
/// block, then shifted inside the face by [`SpraySpec::offset_x`] / [`SpraySpec::offset_y`].
/// It spans `width × BLOCK_UNITS` by `height × BLOCK_UNITS`. An unknown face name falls
/// back to `north`.
pub fn spray_quad(spec: &SpraySpec, block_face: &str) -> [[f32; 3]; 4] {
    let normal = facing_normal(block_face).unwrap_or([0.0, 0.0, -1.0]);
    let (right, up) = face_axes(normal);
    let normal_axis = FACE_OFFSET + FACE_OFFSET_ALT;
    let centre = [
        FACE_OFFSET + normal[0] * normal_axis + right[0] * spec.offset_x + up[0] * spec.offset_y,
        FACE_OFFSET + normal[1] * normal_axis + right[1] * spec.offset_x + up[1] * spec.offset_y,
        FACE_OFFSET + normal[2] * normal_axis + right[2] * spec.offset_x + up[2] * spec.offset_y,
    ];
    let half_w = spec.width.max(1) as f32 * BLOCK_UNITS * 0.5;
    let half_h = spec.height.max(1) as f32 * BLOCK_UNITS * 0.5;
    let corner = |sx: f32, sy: f32| {
        [
            centre[0] + right[0] * half_w * sx + up[0] * half_h * sy,
            centre[1] + right[1] * half_w * sx + up[1] * half_h * sy,
            centre[2] + right[2] * half_w * sx + up[2] * half_h * sy,
        ]
    };
    [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]
}

/// Tolerant wire shape: every field optional, unknown keys ignored by serde.
#[derive(Debug, Default, Deserialize)]
struct RawSpray {
    #[serde(default)]
    id: Option<i32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    resource: Option<String>,
    #[serde(default, rename = "canCover")]
    can_cover: Option<bool>,
    #[serde(default)]
    animated: Option<bool>,
    #[serde(default)]
    glowing: Option<bool>,
    #[serde(default, rename = "particleColor")]
    particle_color: Option<serde_json::Value>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default, rename = "offsetX")]
    offset_x: Option<f32>,
    #[serde(default, rename = "offsetY")]
    offset_y: Option<f32>,
    #[serde(default, rename = "durationTicks")]
    duration_ticks: Option<i32>,
    #[serde(default, rename = "durationMilliseconds")]
    duration_ms: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
struct RawBadge {
    #[serde(default)]
    id: Option<i32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    resource: Option<String>,
    #[serde(default, rename = "releasedAt")]
    released_at: Option<String>,
    #[serde(default)]
    animated: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNTHETIC: &str = r##"[
        {"id": 103, "name": "Happy Holidays!", "resource": "lunar:sprays/happy_holiday.webp",
         "canCover": true, "animated": false, "glowing": false, "particleColor": "B11E31",
         "width": 1, "height": 1, "offsetX": null, "offsetY": null,
         "durationTicks": null, "durationMilliseconds": null},
        {"id": 34, "name": "Rocket", "resource": "lunar:sprays/rocket.webp",
         "canCover": false, "animated": true, "glowing": true, "particleColor": "#E18D43",
         "width": 2, "height": 3, "offsetX": 0.25, "offsetY": -0.5,
         "durationTicks": 200, "durationMilliseconds": 10000},
        {"id": 1, "name": "FX's Logo", "resource": "lunar:sprays/fx.webp",
         "particleColor": 170000, "extra": [1, 2, 3]},
        {}
    ]"##;

    const BADGES: &str = r#"[
        {"id": 357, "name": "Translator", "description": "", "resource": "lunar:badges/translators.webp",
         "releasedAt": "2026-11-25T20:16:58.537Z", "animated": false},
        {"id": 1, "name": "Trophy", "description": "OG badge", "resource": "lunar:badges/trophy.webp",
         "releasedAt": "2025-09-01T04:00:00.000Z", "animated": true},
        {"id": 9, "name": "Plain", "unknown": {"ignored": true}}
    ]"#;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-cosmetics-sprays-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, path: PathBuf, json: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json).unwrap();
        let _ = root;
    }

    fn root_with(dir: &Path, sprays: &str, badges: &str) -> PathBuf {
        let root = dir.join("lunar");
        write_file(&root, sprays_path(&root), sprays);
        write_file(&root, badges_path(&root), badges);
        root
    }

    fn load_sprays(dir: &Path, json: &str) -> Result<SprayCatalog, CatalogError> {
        let root = dir.join("lunar");
        write_file(&root, sprays_path(&root), json);
        SprayCatalog::load(&root)
    }

    fn load_badges(dir: &Path, json: &str) -> Result<BadgeCatalog, CatalogError> {
        let root = dir.join("lunar");
        write_file(&root, badges_path(&root), json);
        BadgeCatalog::load(&root)
    }

    #[test]
    fn parses_synthetic_sprays_and_every_helper() {
        let dir = temp_dir("spray-helpers");
        let catalog = load_sprays(&dir, SYNTHETIC).unwrap();
        assert_eq!(catalog.sprays.len(), 4);

        let holiday = catalog.find(103).unwrap();
        assert_eq!(holiday.name, "Happy Holidays!");
        assert_eq!(holiday.resource, "lunar:sprays/happy_holiday.webp");
        assert!(holiday.can_cover);
        assert!(!holiday.animated);
        assert!(!holiday.glowing);
        assert_eq!(holiday.particle_color, Some(0xB11E31));
        assert_eq!((holiday.width, holiday.height), (1, 1));
        assert_eq!((holiday.offset_x, holiday.offset_y), (0.0, 0.0));
        assert_eq!((holiday.duration_ticks, holiday.duration_ms), (0, 0));

        let rocket = catalog.find(34).unwrap();
        assert_eq!(rocket.particle_color, Some(0xE18D43), "leading # accepted");
        assert_eq!((rocket.width, rocket.height), (2, 3));
        assert_eq!((rocket.offset_x, rocket.offset_y), (0.25, -0.5));
        assert_eq!((rocket.duration_ticks, rocket.duration_ms), (200, 10_000));

        assert_eq!(catalog.find(1).unwrap().particle_color, Some(170_000), "numeric colour accepted");
        let empty = catalog.find(0).unwrap();
        assert!(empty.name.is_empty());
        assert_eq!((empty.width, empty.height), (1, 1), "missing size defaults to one block");

        let animated: Vec<i32> = catalog.animated().map(|spray| spray.id).collect();
        assert_eq!(animated, vec![34]);
        assert_eq!(catalog.by_name("HAPPY holidays!").unwrap().id, 103);
        assert!(catalog.by_name("nope").is_none());
        assert!(catalog.find(999).is_none());
        assert_eq!(
            catalog.summary(),
            "sprays=4 animated=1 glowing=1 can_cover=1 particle_color=3"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_synthetic_badges_and_every_helper() {
        let dir = temp_dir("badge-helpers");
        let catalog = load_badges(&dir, BADGES).unwrap();
        assert_eq!(catalog.badges.len(), 3);

        let translator = catalog.find(357).unwrap();
        assert_eq!(translator.name, "Translator");
        assert_eq!(translator.resource, "lunar:badges/translators.webp");
        assert_eq!(translator.released_at.as_deref(), Some("2026-11-25T20:16:58.537Z"));
        assert!(!translator.animated);

        assert!(catalog.find(1).unwrap().animated);
        assert_eq!(catalog.by_name("trophy").unwrap().id, 1);
        assert!(catalog.by_name("nope").is_none());
        assert!(catalog.find(999).is_none());
        assert_eq!(catalog.animated().map(|b| b.id).collect::<Vec<_>>(), vec![1]);
        assert_eq!(catalog.latest().unwrap().id, 357);

        let plain = catalog.find(9).unwrap();
        assert!(plain.description.is_empty());
        assert!(plain.released_at.is_none());
        assert_eq!(
            catalog.summary(),
            "badges=3 animated=1 described=1 latest=357"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrapped_object_shape_and_empty_files_load() {
        let dir = temp_dir("wrapped");
        let sprays = load_sprays(&dir, r#"{"sprays": [{"id": 5, "name": "w"}]}"#).unwrap();
        assert_eq!(sprays.find(5).unwrap().name, "w");
        let badges = load_badges(&dir, r#"{"badges": [{"id": 6}]}"#).unwrap();
        assert_eq!(badges.find(6).unwrap().id, 6);

        assert!(load_sprays(&dir, "[]").unwrap().sprays.is_empty());
        assert!(load_badges(&dir, "{}").unwrap().badges.is_empty());
        assert_eq!(SprayCatalog::default().summary(), "sprays=0 animated=0 glowing=0 can_cover=0 particle_color=0");
        assert_eq!(BadgeCatalog::default().summary(), "badges=0 animated=0 described=0 latest=0");
        assert!(BadgeCatalog::default().latest().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_files_are_io_errors() {
        let dir = temp_dir("missing");
        let root = dir.join("lunar");
        match SprayCatalog::load(&root).unwrap_err() {
            CatalogError::Io { path, .. } => assert_eq!(path, sprays_path(&root)),
            other => panic!("expected Io, got {other:?}"),
        }
        match BadgeCatalog::load(&root).unwrap_err() {
            CatalogError::Io { path, .. } => assert_eq!(path, badges_path(&root)),
            other => panic!("expected Io, got {other:?}"),
        }
        assert!(CatalogError::Io { path: PathBuf::from("x"), error: "denied".into() }
            .to_string()
            .contains("cannot read"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_json_is_a_json_error() {
        let dir = temp_dir("malformed");
        for (tag, text) in [
            ("empty", ""),
            ("truncated", "[{\"id\": 1"),
            ("number", "42"),
            ("string", "\"nope\""),
            ("entries-not-array", "{\"sprays\": \"nope\"}"),
            ("bad-id", "[{\"id\": \"seven\"}]"),
            ("bad-width", "[{\"width\": -1}]"),
        ] {
            match load_sprays(&dir, text) {
                Err(CatalogError::Json { path, .. }) => {
                    assert_eq!(path, sprays_path(&dir.join("lunar")), "{tag}")
                }
                other => panic!("{tag}: expected Json error, got {other:?}"),
            }
        }
        for (tag, text) in [
            ("empty", ""),
            ("top-level-object-of-wrong-type", "{\"badges\": 4}"),
            ("bad-id", "[{\"id\": \"x\"}]"),
        ] {
            match load_badges(&dir, text) {
                Err(CatalogError::Json { path, .. }) => {
                    assert_eq!(path, badges_path(&dir.join("lunar")), "{tag}")
                }
                other => panic!("{tag}: expected Json error, got {other:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn sprays_json(count: usize) -> String {
        let entries: Vec<String> = (0..count)
            .map(|i| format!(r#"{{"id":{i},"name":"s{i}","resource":"lunar:sprays/{i}.webp"}}"#))
            .collect();
        format!("[{}]", entries.join(","))
    }

    fn badges_json(count: usize) -> String {
        let entries: Vec<String> = (0..count)
            .map(|i| format!(r#"{{"id":{i},"name":"b{i}"}}"#))
            .collect();
        format!("[{}]", entries.join(","))
    }

    #[test]
    fn enforces_caps_and_accepts_the_boundary() {
        let dir = temp_dir("caps");

        assert!(matches!(
            load_sprays(&dir, &sprays_json(MAX_SPRAYS)),
            Ok(catalog) if catalog.sprays.len() == MAX_SPRAYS
        ));
        assert_eq!(
            load_sprays(&dir, &sprays_json(MAX_SPRAYS + 1)).unwrap_err(),
            CatalogError::Limit { what: "sprays", count: MAX_SPRAYS + 1, max: MAX_SPRAYS }
        );

        assert!(matches!(
            load_badges(&dir, &badges_json(MAX_BADGES)),
            Ok(catalog) if catalog.badges.len() == MAX_BADGES
        ));
        assert_eq!(
            load_badges(&dir, &badges_json(MAX_BADGES + 1)).unwrap_err(),
            CatalogError::Limit { what: "badges", count: MAX_BADGES + 1, max: MAX_BADGES }
        );

        // MAX_TEXT_CHARS counts characters, not bytes: 256 'e' pass.
        let exact = "e".repeat(MAX_TEXT_CHARS);
        let catalog = load_sprays(&dir, &format!(r#"[{{"id":1,"name":"{exact}"}}]"#)).unwrap();
        assert_eq!(catalog.sprays[0].name.chars().count(), MAX_TEXT_CHARS);

        let long = "x".repeat(MAX_TEXT_CHARS + 1);
        for (json, what) in [
            (format!(r#"[{{"name":"{long}"}}]"#), "spray name"),
            (format!(r#"[{{"resource":"{long}"}}]"#), "spray resource"),
        ] {
            assert_eq!(
                load_sprays(&dir, &json).unwrap_err(),
                CatalogError::Limit { what, count: MAX_TEXT_CHARS + 1, max: MAX_TEXT_CHARS }
            );
        }
        for (json, what) in [
            (format!(r#"[{{"name":"{long}"}}]"#), "badge name"),
            (format!(r#"[{{"description":"{long}"}}]"#), "badge description"),
            (format!(r#"[{{"resource":"{long}"}}]"#), "badge resource"),
            (format!(r#"[{{"releasedAt":"{long}"}}]"#), "badge releasedAt"),
        ] {
            assert_eq!(
                load_badges(&dir, &json).unwrap_err(),
                CatalogError::Limit { what, count: MAX_TEXT_CHARS + 1, max: MAX_TEXT_CHARS }
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_lunar_assets_and_rejects_unsafe_paths() {
        let dir = temp_dir("assets");
        let root = root_with(&dir, SYNTHETIC, BADGES);
        let catalog = SprayCatalog::load(&root).unwrap();

        // Base textures tree: two of four sprays exist (one via JIT only).
        let base = root.join("textures/assets/lunar/sprays");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("happy_holiday.webp"), b"webp").unwrap();
        std::fs::write(base.join("fx.webp"), b"webp").unwrap();
        assert_eq!(catalog.resolve_assets(&root), (2, 2));

        // JIT cache wins for the rocket spray.
        let jit = root.join("jit/assets/lunar-jit/sprays");
        std::fs::create_dir_all(&jit).unwrap();
        std::fs::write(jit.join("rocket.webp"), b"jit").unwrap();
        assert_eq!(catalog.resolve_assets(&root), (3, 1));

        // Badges: trophy exists, translators does not.
        let badge_base = root.join("textures/assets/lunar/badges");
        std::fs::create_dir_all(&badge_base).unwrap();
        std::fs::write(badge_base.join("trophy.webp"), b"webp").unwrap();
        let badges = BadgeCatalog::load(&root).unwrap();
        assert_eq!(badges.resolve_assets(&root), (1, 2));

        // Unsafe resources never resolve, even if a same-named file exists.
        let hostile = SprayCatalog {
            sprays: vec![
                SpraySpec { id: 1, resource: "minecraft:sprays/fx.webp".into(), ..Default::default() },
                SpraySpec { id: 2, resource: "lunar:../fx.webp".into(), ..Default::default() },
                SpraySpec { id: 3, resource: "lunar:sprays\\fx.webp".into(), ..Default::default() },
                SpraySpec { id: 4, resource: "lunar:C:/Windows/win.ini".into(), ..Default::default() },
                SpraySpec { id: 5, resource: String::new(), ..Default::default() },
            ],
        };
        assert_eq!(hostile.resolve_assets(&root), (0, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn facing_normals_for_all_six_faces() {
        assert_eq!(facing_normal("north"), Some([0.0, 0.0, -1.0]));
        assert_eq!(facing_normal("south"), Some([0.0, 0.0, 1.0]));
        assert_eq!(facing_normal("east"), Some([1.0, 0.0, 0.0]));
        assert_eq!(facing_normal("west"), Some([-1.0, 0.0, 0.0]));
        assert_eq!(facing_normal("up"), Some([0.0, 1.0, 0.0]));
        assert_eq!(facing_normal("down"), Some([0.0, -1.0, 0.0]));
        assert_eq!(facing_normal(" NORTH "), Some([0.0, 0.0, -1.0]));
        assert_eq!(facing_normal("sideways"), None);
        assert_eq!(facing_normal(""), None);
    }

    fn assert_quad(actual: [[f32; 3]; 4], expected: [[f32; 3]; 4]) {
        for (index, (got, want)) in actual.iter().zip(expected.iter()).enumerate() {
            for axis in 0..3 {
                assert!(
                    (got[axis] - want[axis]).abs() < 1e-5,
                    "corner {index} axis {axis}: got {got:?}, want {want:?}"
                );
            }
        }
    }

    /// 1x1 spray at the block-face centre, offsets zero, hand-computed corners.
    #[test]
    fn quad_math_all_six_faces() {
        let spec = SpraySpec { width: 1, height: 1, ..Default::default() };

        // north (-z): right = -x, up = +y, quad lifted to z = -0.1.
        assert_quad(
            spray_quad(&spec, "north"),
            [
                [1.0, 0.0, -0.1],
                [0.0, 0.0, -0.1],
                [0.0, 1.0, -0.1],
                [1.0, 1.0, -0.1]
            ]
        );
        // south (+z): right = +x, up = +y.
        assert_quad(
            spray_quad(&spec, "south"),
            [
                [0.0, 0.0, 1.1],
                [1.0, 0.0, 1.1],
                [1.0, 1.0, 1.1],
                [0.0, 1.0, 1.1]
            ]
        );
        // east (+x): right = -z, up = +y.
        assert_quad(
            spray_quad(&spec, "east"),
            [
                [1.1, 0.0, 1.0],
                [1.1, 0.0, 0.0],
                [1.1, 1.0, 0.0],
                [1.1, 1.0, 1.0]
            ]
        );
        // west (-x): right = +z, up = +y.
        assert_quad(
            spray_quad(&spec, "west"),
            [
                [-0.1, 0.0, 0.0],
                [-0.1, 0.0, 1.0],
                [-0.1, 1.0, 1.0],
                [-0.1, 1.0, 0.0]
            ]
        );
        // up (+y): right = +x, up = -z.
        assert_quad(
            spray_quad(&spec, "up"),
            [
                [0.0, 1.1, 1.0],
                [1.0, 1.1, 1.0],
                [1.0, 1.1, 0.0],
                [0.0, 1.1, 0.0]
            ]
        );
        // down (-y): right = +x, up = +z.
        assert_quad(
            spray_quad(&spec, "down"),
            [
                [0.0, -0.1, 0.0],
                [1.0, -0.1, 0.0],
                [1.0, -0.1, 1.0],
                [0.0, -0.1, 1.0]
            ]
        );
        // Unknown face falls back to north.
        assert_eq!(spray_quad(&spec, "sideways"), spray_quad(&spec, "north"));
    }

    #[test]
    fn quad_math_sizes_and_offsets() {
        let spec = SpraySpec { width: 2, height: 4, offset_x: 0.25, offset_y: -0.5, ..Default::default() };
        // north: centre = (0.5 - 0.25, 0.5 - 0.5, -0.1) = (0.25, 0.0, -0.1), half = (1, 2),
        // right = -x so the first corner is the +x edge.
        assert_quad(
            spray_quad(&spec, "north"),
            [
                [1.25, -2.0, -0.1],
                [-0.75, -2.0, -0.1],
                [-0.75, 2.0, -0.1],
                [1.25, 2.0, -0.1]
            ]
        );
        // Winding: (b - a) x (c - a) points along the face normal for every face.
        for face in ["north", "south", "east", "west", "up", "down"] {
            let q = spray_quad(&SpraySpec::default(), face);
            let edge1 = [q[1][0] - q[0][0], q[1][1] - q[0][1], q[1][2] - q[0][2]];
            let edge2 = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
            let cross = [
                edge1[1] * edge2[2] - edge1[2] * edge2[1],
                edge1[2] * edge2[0] - edge1[0] * edge2[2],
                edge1[0] * edge2[1] - edge1[1] * edge2[0],
            ];
            let normal = facing_normal(face).unwrap();
            let dot = cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2];
            assert!(dot > 0.0, "{face}: winding faces the normal, dot={dot}");
        }
    }

    /// Reads the real Lunar indexes when this machine has them; skips otherwise.
    /// Counts are printed, not pinned: a Lunar update may change them.
    #[test]
    fn real_lunar_sprays_and_badges_when_present() {
        let Some(root) = ojbs_core::cosmetics::default_lunar_root() else {
            eprintln!("skipping real spray test: no home directory");
            return;
        };

        let spray_file = sprays_path(&root);
        if !spray_file.is_file() {
            eprintln!("skipping real spray test: {} not present", spray_file.display());
        } else {
            let catalog = SprayCatalog::load(&root).expect("real spray catalogue loads");
            assert!(!catalog.sprays.is_empty(), "real spray catalogue is not empty");
            for spray in &catalog.sprays {
                assert!(catalog.find(spray.id).is_some());
                assert!(spray.width >= 1 && spray.height >= 1);
            }
            let (resolved, unresolved) = catalog.resolve_assets(&root);
            eprintln!(
                "spray scan: summary={:?} resolved={resolved} unresolved={unresolved}",
                catalog.summary()
            );
        }

        let badge_file = badges_path(&root);
        if !badge_file.is_file() {
            eprintln!("skipping real badge test: {} not present", badge_file.display());
            return;
        }
        let catalog = BadgeCatalog::load(&root).expect("real badge catalogue loads");
        assert!(!catalog.badges.is_empty(), "real badge catalogue is not empty");
        let first = &catalog.badges[0];
        assert!(catalog.find(first.id).is_some());
        assert!(catalog.by_name(&first.name).is_some());
        let latest = catalog.latest().expect("real badge catalogue has ids");
        assert!(latest.id >= 357, "latest real badge id moved backwards: {}", latest.id);
        let (resolved, unresolved) = catalog.resolve_assets(&root);
        eprintln!(
            "badge scan: summary={:?} resolved={resolved} unresolved={unresolved}",
            catalog.summary()
        );
        assert!(resolved > 0, "real badge resources resolve on disk");
    }
}