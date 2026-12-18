//! Minecraft/Lunar item display models: `.display.json` parsing and transform math.
//!
//! A display model mirrors the `display` section of a vanilla item model: a texture size, a
//! map of texture variables to asset paths, and per-slot display transforms
//! (`firstperson_righthand`, `firstperson_lefthand`, `gui`, `head`, ...). Held-item and
//! cosmetic rendering uses the composed matrix to place the model in the hand.
//!
//! Transforms compose in vanilla order: translation, then XYZ rotation in degrees, then
//! scale. Parsing is bounded ([`MAX_TEXTURES`], [`MAX_DISPLAY_ENTRIES`], [`MAX_TEXT_CHARS`],
//! [`MAX_SCALE`]) and fail-closed: bad JSON or non-finite transform components return a typed
//! error, never a panic. Unknown keys are ignored so newer schema revisions stay loadable.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

/// Maximum entries in the `textures` map.
pub const MAX_TEXTURES: usize = 64;
/// Maximum entries in the `display` map.
pub const MAX_DISPLAY_ENTRIES: usize = 64;
/// Maximum characters in a texture key, texture path or display slot name.
pub const MAX_TEXT_CHARS: usize = 512;
/// Maximum absolute value of one display scale component.
pub const MAX_SCALE: f32 = 64.0;
/// Texture size assumed when `texture_size` is absent (vanilla's 16x16 default).
pub const DEFAULT_TEXTURE_SIZE: [u32; 2] = [16, 16];

/// Canonical display slot names: every slot vanilla item models use, plus Lunar's `block`.
pub const DISPLAY_SLOTS: [&str; 9] = [
    "thirdperson_lefthand",
    "thirdperson_righthand",
    "firstperson_lefthand",
    "firstperson_righthand",
    "gui",
    "head",
    "ground",
    "fixed",
    "block",
];

/// Why a `.display.json` could not be loaded.
#[derive(Debug)]
pub enum DisplayModelError {
    /// File could not be read.
    Io { path: PathBuf, source: std::io::Error },
    /// JSON was malformed or had the wrong shape.
    Json(String),
    /// A bound ([`MAX_TEXTURES`], [`MAX_DISPLAY_ENTRIES`], [`MAX_TEXT_CHARS`]) was exceeded.
    Limit(String),
    /// A value was structurally valid JSON but unusable (zero texture size, non-finite
    /// transform component, duplicate slot after normalization).
    Invalid(String),
}

impl std::fmt::Display for DisplayModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "io error on {}: {source}", path.display()),
            Self::Json(reason) => write!(f, "json: {reason}"),
            Self::Limit(reason) => write!(f, "limit: {reason}"),
            Self::Invalid(reason) => write!(f, "invalid display model: {reason}"),
        }
    }
}

impl std::error::Error for DisplayModelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// One slot's display transform: degrees for rotation, item units for translation, and a
/// per-axis scale factor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayTransform {
    #[serde(deserialize_with = "deserialize_vec3_zero")]
    pub rotation: [f32; 3],
    #[serde(deserialize_with = "deserialize_vec3_zero")]
    pub translation: [f32; 3],
    #[serde(deserialize_with = "deserialize_vec3_one")]
    pub scale: [f32; 3],
}

impl Default for DisplayTransform {
    /// Identity transform: no rotation, no translation, unit scale.
    fn default() -> Self {
        Self {
            rotation: [0.0; 3],
            translation: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

impl DisplayTransform {
    /// The transform's 4x4 matrix, in vanilla composition order.
    pub fn matrix(&self) -> [[f32; 4]; 4] {
        transform_matrix(self)
    }

    /// Transform one point: scale, then rotate X/Y/Z degrees, then translate.
    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let m = transform_matrix(self);
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    }
}

/// A parsed `.display.json`: texture size, texture variables and per-slot transforms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayModel {
    pub texture_size: [u32; 2],
    pub textures: BTreeMap<String, String>,
    /// Keyed by normalized slot name (see [`normalize_slot`]).
    pub display: BTreeMap<String, DisplayTransform>,
}

impl Default for DisplayModel {
    fn default() -> Self {
        Self {
            texture_size: DEFAULT_TEXTURE_SIZE,
            textures: BTreeMap::new(),
            display: BTreeMap::new(),
        }
    }
}

impl DisplayModel {
    /// Transform for `slot`, or the identity transform when the slot is absent or unknown.
    pub fn transform(&self, slot: &str) -> DisplayTransform {
        self.display
            .get(&normalize_slot(slot))
            .cloned()
            .unwrap_or_default()
    }

    /// Enforce the caps, normalize slot names and sanitize transform components.
    ///
    /// [`parse_display_model`] calls this after deserialization; callers that build a
    /// [`DisplayModel`] by hand should call it before rendering.
    pub fn validate(mut self) -> Result<Self, DisplayModelError> {
        if self.texture_size[0] == 0 || self.texture_size[1] == 0 {
            return Err(DisplayModelError::Invalid(format!(
                "texture_size {:?} must be non-zero on both axes",
                self.texture_size
            )));
        }
        if self.textures.len() > MAX_TEXTURES {
            return Err(DisplayModelError::Limit(format!(
                "{} textures over the {MAX_TEXTURES} cap",
                self.textures.len()
            )));
        }
        if self.display.len() > MAX_DISPLAY_ENTRIES {
            return Err(DisplayModelError::Limit(format!(
                "{} display entries over the {MAX_DISPLAY_ENTRIES} cap",
                self.display.len()
            )));
        }

        let mut textures = BTreeMap::new();
        for (key, value) in std::mem::take(&mut self.textures) {
            check_text(&key, "texture key")?;
            check_text(&value, "texture path")?;
            textures.insert(key, value);
        }
        self.textures = textures;

        let mut display = BTreeMap::new();
        for (slot, transform) in std::mem::take(&mut self.display) {
            check_text(&slot, "display slot")?;
            let key = normalize_slot(&slot);
            if display.contains_key(&key) {
                return Err(DisplayModelError::Invalid(format!(
                    "display slot {slot:?} collides with another entry as {key:?}"
                )));
            }
            display.insert(key, sanitize_transform(&slot, transform)?);
        }
        self.display = display;
        Ok(self)
    }
}

fn check_text(value: &str, what: &str) -> Result<(), DisplayModelError> {
    let chars = value.chars().count();
    if chars > MAX_TEXT_CHARS {
        return Err(DisplayModelError::Limit(format!(
            "{what} is {chars} chars, over the {MAX_TEXT_CHARS}-char cap"
        )));
    }
    Ok(())
}

fn sanitize_transform(
    slot: &str,
    mut transform: DisplayTransform,
) -> Result<DisplayTransform, DisplayModelError> {
    sanitize_vec3(slot, "rotation", &mut transform.rotation, None)?;
    sanitize_vec3(slot, "translation", &mut transform.translation, None)?;
    sanitize_vec3(slot, "scale", &mut transform.scale, Some(MAX_SCALE))?;
    Ok(transform)
}

fn sanitize_vec3(
    slot: &str,
    name: &str,
    values: &mut [f32; 3],
    clamp: Option<f32>,
) -> Result<(), DisplayModelError> {
    for value in values.iter_mut() {
        if !value.is_finite() {
            return Err(DisplayModelError::Invalid(format!(
                "display slot {slot:?} {name} has a non-finite component"
            )));
        }
        if let Some(limit) = clamp {
            *value = value.clamp(-limit, limit);
        }
    }
    Ok(())
}

/// Parse a `.display.json` string, applying caps and normalization.
pub fn parse_display_model(json: &str) -> Result<DisplayModel, DisplayModelError> {
    // serde would accept a bare `[]` as an all-default struct; a display model must be an
    // object, so reject every other JSON shape at the door.
    if !json.trim_start().starts_with('{') {
        return Err(DisplayModelError::Json("expected a JSON object".into()));
    }
    let model: DisplayModel =
        serde_json::from_str(json).map_err(|err| DisplayModelError::Json(err.to_string()))?;
    model.validate()
}

/// Load and parse a `.display.json` from disk.
pub fn load(path: &Path) -> Result<DisplayModel, DisplayModelError> {
    let text = std::fs::read_to_string(path).map_err(|source| DisplayModelError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_display_model(&text)
}

/// Normalize a display slot name to its canonical snake_case form.
///
/// Known slots (`firstperson_righthand`, `thirdperson_lefthand`, ...) are matched ignoring
/// case and separators, so `firstperson_right_hand`, `firstPersonRightHand` and
/// `FIRSTPERSON-RIGHTHAND` all resolve to `firstperson_righthand`. Unknown names fall back to
/// a lower-case snake_case rendering.
pub fn normalize_slot(slot: &str) -> String {
    let compact: String = slot
        .chars()
        .filter(|ch| !matches!(ch, '_' | '-' | ' ' | '.' | ':'))
        .flat_map(char::to_lowercase)
        .collect();
    for known in DISPLAY_SLOTS {
        if compact == known.replace('_', "") {
            return known.to_string();
        }
    }
    snake_case(slot)
}

fn snake_case(slot: &str) -> String {
    let mut out = String::with_capacity(slot.len());
    let mut after_separator = true; // trims leading separators
    for ch in slot.chars() {
        if matches!(ch, '_' | '-' | ' ' | '.' | ':') {
            if !after_separator {
                out.push('_');
                after_separator = true;
            }
            continue;
        }
        if ch.is_uppercase() && !after_separator {
            out.push('_');
        }
        out.extend(ch.to_lowercase());
        after_separator = false;
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (col, cell) in out_row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

fn translate(v: [f32; 3]) -> [[f32; 4]; 4] {
    let mut m = IDENTITY;
    m[0][3] = v[0];
    m[1][3] = v[1];
    m[2][3] = v[2];
    m
}

fn scale_matrix(v: [f32; 3]) -> [[f32; 4]; 4] {
    let mut m = IDENTITY;
    m[0][0] = v[0];
    m[1][1] = v[1];
    m[2][2] = v[2];
    m
}

fn rotate_x_degrees(angle: f32) -> [[f32; 4]; 4] {
    let (sin, cos) = angle.to_radians().sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos, -sin, 0.0],
        [0.0, sin, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotate_y_degrees(angle: f32) -> [[f32; 4]; 4] {
    let (sin, cos) = angle.to_radians().sin_cos();
    [
        [cos, 0.0, sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn rotate_z_degrees(angle: f32) -> [[f32; 4]; 4] {
    let (sin, cos) = angle.to_radians().sin_cos();
    [
        [cos, -sin, 0.0, 0.0],
        [sin, cos, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Compose a display transform into a 4x4 matrix in vanilla order:
/// `translate * rotateX * rotateY * rotateZ * scale`.
pub fn transform_matrix(transform: &DisplayTransform) -> [[f32; 4]; 4] {
    let rotation = mul(
        &mul(
            &rotate_x_degrees(transform.rotation[0]),
            &rotate_y_degrees(transform.rotation[1]),
        ),
        &rotate_z_degrees(transform.rotation[2]),
    );
    mul(
        &mul(&translate(transform.translation), &rotation),
        &scale_matrix(transform.scale),
    )
}

fn deserialize_vec3<'de, D>(deserializer: D, fill: f32) -> Result<[f32; 3], D::Error>
where
    D: Deserializer<'de>,
{
    // Tolerate short, long and null arrays: missing components take `fill`.
    let values = Option::<Vec<f64>>::deserialize(deserializer)?;
    let mut out = [fill; 3];
    if let Some(values) = values {
        for (slot, value) in out.iter_mut().zip(values.iter().take(3)) {
            *slot = *value as f32;
        }
    }
    Ok(out)
}

fn deserialize_vec3_zero<'de, D>(deserializer: D) -> Result<[f32; 3], D::Error>
where
    D: Deserializer<'de>,
{
    deserialize_vec3(deserializer, 0.0)
}

fn deserialize_vec3_one<'de, D>(deserializer: D) -> Result<[f32; 3], D::Error>
where
    D: Deserializer<'de>,
{
    deserialize_vec3(deserializer, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "texture_size": [64, 64],
        "textures": {
            "particle": ".lunarclient:item/lava_shield",
            "layer0": "lunar:item/lava_shield"
        },
        "display": {
            "firstperson_righthand": {
                "rotation": [90, 4, -90],
                "translation": [-14.75, -1.225, 9.5],
                "scale": [0.66, 0.66, 0.66]
            },
            "firstperson_lefthand": {
                "rotation": [90, 4, 90],
                "translation": [5.5, 0.5, 9.5],
                "scale": [0.66, 0.66, 0.66]
            },
            "gui": {
                "rotation": [30, 225, 0],
                "translation": [0, 0, 0],
                "scale": [0.625, 0.625, 0.625]
            }
        }
    }"#;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-5
    }

    fn assert_vec3(actual: [f32; 3], expected: [f32; 3]) {
        for (a, e) in actual.iter().zip(expected.iter()) {
            assert!(close(*a, *e), "{actual:?} != {expected:?}");
        }
    }

    #[test]
    fn full_json_round_trip() {
        let model = parse_display_model(SAMPLE).unwrap();
        assert_eq!(model.texture_size, [64, 64]);
        assert_eq!(model.textures.len(), 2);
        assert_eq!(
            model.textures.get("particle").map(String::as_str),
            Some(".lunarclient:item/lava_shield")
        );
        assert_eq!(model.display.len(), 3);
        let held = model.transform("firstperson_righthand");
        assert_vec3(held.rotation, [90.0, 4.0, -90.0]);
        assert_vec3(held.translation, [-14.75, -1.225, 9.5]);
        assert_vec3(held.scale, [0.66, 0.66, 0.66]);

        let text = serde_json::to_string(&model).unwrap();
        let again = parse_display_model(&text).unwrap();
        assert_eq!(model, again);
    }

    #[test]
    fn missing_fields_default() {
        let model = parse_display_model("{}").unwrap();
        assert_eq!(model.texture_size, DEFAULT_TEXTURE_SIZE);
        assert!(model.textures.is_empty());
        assert!(model.display.is_empty());
        assert_eq!(model.transform("firstperson_righthand"), DisplayTransform::default());

        let model = parse_display_model(r#"{"display": {"gui": {}}}"#).unwrap();
        assert_eq!(model.transform("gui"), DisplayTransform::default());

        let partial = parse_display_model(
            r#"{"display": {"gui": {"rotation": [45], "scale": []}}}"#,
        )
        .unwrap();
        let gui = partial.transform("gui");
        assert_vec3(gui.rotation, [45.0, 0.0, 0.0]);
        assert_vec3(gui.translation, [0.0, 0.0, 0.0]);
        assert_vec3(gui.scale, [1.0, 1.0, 1.0]);
    }

    #[test]
    fn unknown_keys_ignored() {
        let json = r#"{
            "parent": "item/generated",
            "credit": "nobody",
            "texture_size": [32, 16],
            "textures": {"particle": "a"},
            "display": {"gui": {"rotation": [0, 0, 0], "translation": [0, 0, 0],
                                "scale": [1, 1, 1], "extra": true}},
            "overrides": []
        }"#;
        let model = parse_display_model(json).unwrap();
        assert_eq!(model.texture_size, [32, 16]);
        assert_eq!(model.textures.len(), 1);
        assert_eq!(model.display.len(), 1);
    }

    #[test]
    fn texture_and_display_caps() {
        let mut textures = serde_json::Map::new();
        for i in 0..=MAX_TEXTURES {
            textures.insert(format!("t{i}"), serde_json::json!("x"));
        }
        let json = serde_json::json!({"textures": textures}).to_string();
        assert!(matches!(
            parse_display_model(&json),
            Err(DisplayModelError::Limit(_))
        ));

        let mut display = serde_json::Map::new();
        for i in 0..=MAX_DISPLAY_ENTRIES {
            display.insert(format!("slot{i}"), serde_json::json!({}));
        }
        let json = serde_json::json!({"display": display}).to_string();
        assert!(matches!(
            parse_display_model(&json),
            Err(DisplayModelError::Limit(_))
        ));

        // Exactly at the caps is accepted.
        let mut textures = serde_json::Map::new();
        for i in 0..MAX_TEXTURES {
            textures.insert(format!("t{i}"), serde_json::json!("x"));
        }
        assert!(parse_display_model(&serde_json::json!({"textures": textures}).to_string()).is_ok());
    }

    #[test]
    fn text_cap() {
        let long = "a".repeat(MAX_TEXT_CHARS + 1);
        let json = serde_json::json!({"textures": {"particle": long}}).to_string();
        assert!(matches!(
            parse_display_model(&json),
            Err(DisplayModelError::Limit(_))
        ));

        let long_key = "s".repeat(MAX_TEXT_CHARS + 1);
        let json = serde_json::json!({"display": {long_key: {}}}).to_string();
        assert!(matches!(
            parse_display_model(&json),
            Err(DisplayModelError::Limit(_))
        ));

        let exact = "a".repeat(MAX_TEXT_CHARS);
        let json = serde_json::json!({"textures": {"particle": exact}}).to_string();
        assert!(parse_display_model(&json).is_ok());
    }

    #[test]
    fn scale_clamped_and_non_finite_rejected() {
        let model = parse_display_model(
            r#"{"display": {"gui": {"scale": [1000, -1000, 2]}}}"#,
        )
        .unwrap();
        assert_vec3(model.transform("gui").scale, [MAX_SCALE, -MAX_SCALE, 2.0]);

        let mut model = DisplayModel::default();
        model.display.insert(
            "gui".to_string(),
            DisplayTransform {
                scale: [f32::NAN, 1.0, 1.0],
                ..Default::default()
            },
        );
        assert!(matches!(model.validate(), Err(DisplayModelError::Invalid(_))));

        let mut model = DisplayModel::default();
        model.display.insert(
            "gui".to_string(),
            DisplayTransform {
                translation: [0.0, f32::INFINITY, 0.0],
                ..Default::default()
            },
        );
        assert!(matches!(model.validate(), Err(DisplayModelError::Invalid(_))));

        // An overflowing JSON literal is rejected (either unparsable or non-finite).
        assert!(parse_display_model(r#"{"display": {"gui": {"scale": [1e400, 1, 1]}}}"#).is_err());

        let zero = parse_display_model(r#"{"texture_size": [0, 16]}"#);
        assert!(matches!(zero, Err(DisplayModelError::Invalid(_))));
    }

    #[test]
    fn matrix_composition_matches_hand_computation() {
        let transform = DisplayTransform {
            rotation: [0.0, 90.0, 0.0],
            translation: [1.0, 2.0, 3.0],
            scale: [2.0, 2.0, 2.0],
        };
        // translate(1,2,3) * rotateY(90) * scale(2):
        //   [0, 0, 2, 1]
        //   [0, 2, 0, 2]
        //   [-2, 0, 0, 3]
        //   [0, 0, 0, 1]
        let expected = [
            [0.0, 0.0, 2.0, 1.0],
            [0.0, 2.0, 0.0, 2.0],
            [-2.0, 0.0, 0.0, 3.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let matrix = transform_matrix(&transform);
        for row in 0..4 {
            for col in 0..4 {
                assert!(
                    close(matrix[row][col], expected[row][col]),
                    "m[{row}][{col}] = {} != {}",
                    matrix[row][col],
                    expected[row][col]
                );
            }
        }
        // (1,0,0) -> scale -> (2,0,0) -> rotateY 90 -> (0,0,-2) -> translate -> (1,2,1).
        assert_vec3(transform.apply([1.0, 0.0, 0.0]), [1.0, 2.0, 1.0]);
        assert_eq!(transform.matrix(), matrix);

        // Identity composes to the identity matrix.
        assert_eq!(transform_matrix(&DisplayTransform::default()), IDENTITY);
        // Rotation order: X applies before Y before Z.
        let only_x = DisplayTransform {
            rotation: [90.0, 0.0, 0.0],
            ..Default::default()
        };
        assert_vec3(only_x.apply([0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn slot_normalization() {
        let model = parse_display_model(
            r#"{"display": {"firstPersonRightHand": {"translation": [1, 2, 3]}}}"#,
        )
        .unwrap();
        assert!(model.display.contains_key("firstperson_righthand"));
        for slot in [
            "firstperson_righthand",
            "firstperson_right_hand",
            "firstPersonRightHand",
            "FIRSTPERSON-RIGHTHAND",
            "first person right hand",
        ] {
            assert_eq!(model.transform(slot).translation, [1.0, 2.0, 3.0], "{slot}");
        }
        assert_eq!(
            model.transform("thirdperson_righthand"),
            DisplayTransform::default()
        );
        assert_eq!(normalize_slot("thirdPersonLeftHand"), "thirdperson_lefthand");
        assert_eq!(normalize_slot("GUI"), "gui");
        assert_eq!(normalize_slot("Some New Slot"), "some_new_slot");

        // Two raw names normalizing to one slot is rejected, not silently overwritten.
        let duplicate = r#"{"display": {"firstperson_righthand": {},
                                         "firstPersonRightHand": {}}}"#;
        assert!(matches!(
            parse_display_model(duplicate),
            Err(DisplayModelError::Invalid(_))
        ));
    }

    #[test]
    fn malformed_json() {
        assert!(matches!(
            parse_display_model("{"),
            Err(DisplayModelError::Json(_))
        ));
        assert!(matches!(
            parse_display_model("[]"),
            Err(DisplayModelError::Json(_))
        ));
        assert!(matches!(
            parse_display_model(r#"{"texture_size": "big"}"#),
            Err(DisplayModelError::Json(_))
        ));
        assert!(matches!(
            parse_display_model(r#"{"display": []}"#),
            Err(DisplayModelError::Json(_))
        ));
    }

    #[test]
    fn loads_from_disk() {
        let path = std::env::temp_dir().join(format!(
            "ojbs-display-model-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, SAMPLE).unwrap();
        let model = load(&path);
        let _ = std::fs::remove_file(&path);
        let model = model.unwrap();
        assert_eq!(model.texture_size, [64, 64]);
        assert_eq!(model.display.len(), 3);

        let missing = std::env::temp_dir().join("ojbs-display-model-does-not-exist.json");
        assert!(matches!(load(&missing), Err(DisplayModelError::Io { .. })));
    }

    #[test]
    fn local_lunar_display_models_parse_when_present() {
        let Some(home) = std::env::var_os("USERPROFILE") else {
            return;
        };
        let root = Path::new(&home).join(".lunarclient");
        if !root.is_dir() {
            return;
        }
        let (mut found, mut failures) = (0usize, 0usize);
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&current) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.ends_with(".display.json") {
                    continue;
                }
                found += 1;
                if let Err(err) = load(&path) {
                    failures += 1;
                    if failures <= 5 {
                        eprintln!("display scan: {} failed: {err}", path.display());
                    }
                }
            }
        }
        if found == 0 {
            return;
        }
        eprintln!("display scan: found={found} failures={failures}");
        assert_eq!(failures, 0, "all cached display models must parse");
    }
}
