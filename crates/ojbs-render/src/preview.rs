//! Renderer-agnostic 3D preview builder for the cosmetics Locker
//! (`research/78` §3.6).
//!
//! Given one cosmetic asset - a GeckoLib model (`.geo.json` + optional
//! `.anim.json` / `.gek.json`) or a flat cloak/wings texture - this module poses
//! it at a time and pushes every quad through the Lunar hologram camera. The
//! result is plain data: camera-space positions, per-corner UVs and a stable
//! painter's order. Nothing here touches GL, so the same
//! [`PreviewScene`] feeds a GL renderer (Java helper) and the software
//! rasterizer in the Rust HUD.
//!
//! # Camera math (`HologramCameraPresetLegacy` + `Holograms2`)
//!
//! - 14 presets, each a list of `(angle, axis)` rotations applied by
//!   post-multiplying the matrix in list order, plus `xOffset`/`yOffset`/`zoom`.
//!   Because each rotation is post-multiplied, the **last** listed rotation is
//!   the first applied to a point.
//! - A global scale factor of [`PRESET_SCALE_FACTOR`] (3.8333333) maps model
//!   block units into preview units; the Locker widget zoom is
//!   [`LOCKER_PREVIEW_ZOOM`] (0.65).
//! - `cameraScale = preset.zoom * (zoom + zoomOffset)`, and the view is
//!   `T(offset + pan) * S(-s, s, s) * Rz(180) * preset rotations * Rx(pitch) *
//!   Ry(yaw) * S(3.8333333) * T(-target)`.
//! - Drag math matches the source: `yaw/pitch = wrapDegrees(-(start - current))`
//!   and `pan = start - current`; a middle click resets pan, yaw, pitch and the
//!   zoom offset.
//!
//! # Depth ordering
//!
//! Output positions are camera space with the camera at the origin looking
//! down `-Z` (GL convention). [`PreviewQuad::depth`] is the mean camera-space
//! `Z`, so more negative is farther away. [`painter_sort`] orders ascending
//! (farthest first) with Rust's stable sort: equal depths keep their input
//! order, which keeps coplanar faces from flickering between frames.

use std::path::PathBuf;

use crate::gecko::{self, AnimFile, GeoModel, GeckoError};
use crate::model_parts::{self, BodyPart, Mat3, Mat4, PartError, PartRig, MODEL_SCALE};
use crate::molang::MolangContext;

pub use crate::model_parts::{
    ArmorLayer, ArmorSlot, ModelBox, ModelError, ModelQuad, ModelVariant,
};

/// Lunar's hologram preset scale factor (`HologramCameraPresetLegacy`).
pub const PRESET_SCALE_FACTOR: f32 = 3.833_333_3;
/// The Locker's 3D preview widget zoom (`zoom:.65` on the dummy instances).
pub const LOCKER_PREVIEW_ZOOM: f32 = 0.65;
/// Zoom offset applied per wheel notch (UI guard; the source only says the
/// wheel adjusts `zoomOffset`).
pub const ZOOM_WHEEL_STEP: f32 = 0.05;
/// Lowest effective zoom the widget accepts (UI guard).
pub const ZOOM_MIN: f32 = 0.25;
/// Highest effective zoom the widget accepts (UI guard).
pub const ZOOM_MAX: f32 = 3.0;
/// Pan clamp in preview units (UI guard, keeps the model reachable).
pub const PAN_LIMIT: f32 = 2.0;

/// One rotation of a camera preset: degrees about an axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresetRotation {
    pub angle: f32,
    pub axis: [f32; 3],
}

const ROT_20X: PresetRotation = PresetRotation {
    angle: 20.0,
    axis: [1.0, 0.0, 0.0],
};
const ROT_70_5X: PresetRotation = PresetRotation {
    angle: 70.5,
    axis: [1.0, 0.0, 0.0],
};
const ROT_180Y: PresetRotation = PresetRotation {
    angle: 180.0,
    axis: [0.0, 1.0, 0.0],
};
const ROT_MINUS_90Y: PresetRotation = PresetRotation {
    angle: -90.0,
    axis: [0.0, 1.0, 0.0],
};
const ROT_MINUS_180Y: PresetRotation = PresetRotation {
    angle: -180.0,
    axis: [0.0, 1.0, 0.0],
};
const ROT_115Y: PresetRotation = PresetRotation {
    angle: 115.0,
    axis: [0.0, 1.0, 0.0],
};
const ROT_135Y: PresetRotation = PresetRotation {
    angle: 135.0,
    axis: [0.0, 1.0, 0.0],
};
const ROT_145Y: PresetRotation = PresetRotation {
    angle: 145.0,
    axis: [0.0, 1.0, 0.0],
};

static ROTATIONS_NONE: [PresetRotation; 0] = [];
static ROTATIONS_BACK: [PresetRotation; 1] = [ROT_180Y];
static ROTATIONS_FRONT_ITEM: [PresetRotation; 3] = [ROT_20X, ROT_MINUS_90Y, ROT_135Y];
static ROTATIONS_CLOAK: [PresetRotation; 2] = [ROT_20X, ROT_135Y];
static ROTATIONS_LOWER_BODY: [PresetRotation; 3] = [ROT_20X, ROT_MINUS_90Y, ROT_115Y];
static ROTATIONS_DUMMY: [PresetRotation; 3] = [ROT_20X, ROT_MINUS_180Y, ROT_145Y];
static ROTATIONS_WRIST: [PresetRotation; 1] = [ROT_70_5X];

/// One row of the preset table.
#[derive(Debug, Clone, Copy)]
struct PresetSpec {
    rotations: &'static [PresetRotation],
    x_offset: f32,
    y_offset: f32,
    zoom: f32,
}

/// The 14 Lunar camera presets, in enum order.
static PRESET_SPECS: [PresetSpec; 14] = [
    // FRONT
    PresetSpec { rotations: &ROTATIONS_NONE, x_offset: 0.5, y_offset: 0.0, zoom: 1.0 },
    // BACK
    PresetSpec { rotations: &ROTATIONS_BACK, x_offset: 0.5, y_offset: 0.0, zoom: 1.0 },
    // DEFAULT
    PresetSpec { rotations: &ROTATIONS_FRONT_ITEM, x_offset: 0.5, y_offset: 0.0, zoom: 0.9 },
    // SUITS
    PresetSpec { rotations: &ROTATIONS_FRONT_ITEM, x_offset: 0.5, y_offset: 0.0, zoom: 0.75 },
    // HAT
    PresetSpec { rotations: &ROTATIONS_FRONT_ITEM, x_offset: 0.5, y_offset: 0.4, zoom: 1.35 },
    // CLOAK
    PresetSpec { rotations: &ROTATIONS_CLOAK, x_offset: 0.55, y_offset: -0.15, zoom: 1.35 },
    // WING
    PresetSpec { rotations: &ROTATIONS_CLOAK, x_offset: 0.6, y_offset: 0.0, zoom: 0.8 },
    // SHOES
    PresetSpec { rotations: &ROTATIONS_LOWER_BODY, x_offset: 0.5, y_offset: -0.75, zoom: 1.6 },
    // BELT
    PresetSpec { rotations: &ROTATIONS_LOWER_BODY, x_offset: 0.5, y_offset: -0.275, zoom: 1.75 },
    // NECK
    PresetSpec { rotations: &ROTATIONS_NONE, x_offset: 0.5, y_offset: 0.0, zoom: 1.0 },
    // BUST
    PresetSpec { rotations: &ROTATIONS_LOWER_BODY, x_offset: 0.5, y_offset: 0.2, zoom: 1.65 },
    // DUMMY
    PresetSpec { rotations: &ROTATIONS_DUMMY, x_offset: 0.5, y_offset: 0.0, zoom: 0.9 },
    // WRIST
    PresetSpec { rotations: &ROTATIONS_WRIST, x_offset: 0.65, y_offset: -0.25, zoom: 2.0 },
    // ITEM
    PresetSpec { rotations: &ROTATIONS_WRIST, x_offset: 0.35, y_offset: 0.0, zoom: 0.9 },
];

/// The 14 Lunar hologram camera presets (`HologramCameraPresetLegacy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraPreset {
    Front,
    Back,
    Default,
    Suits,
    Hat,
    Cloak,
    Wing,
    Shoes,
    Belt,
    Neck,
    Bust,
    Dummy,
    Wrist,
    Item,
}

/// Every preset, in enum/table order.
pub const ALL_CAMERA_PRESETS: [CameraPreset; 14] = [
    CameraPreset::Front,
    CameraPreset::Back,
    CameraPreset::Default,
    CameraPreset::Suits,
    CameraPreset::Hat,
    CameraPreset::Cloak,
    CameraPreset::Wing,
    CameraPreset::Shoes,
    CameraPreset::Belt,
    CameraPreset::Neck,
    CameraPreset::Bust,
    CameraPreset::Dummy,
    CameraPreset::Wrist,
    CameraPreset::Item,
];

impl CameraPreset {
    /// Index into [`ALL_CAMERA_PRESETS`] and the preset table.
    pub fn index(self) -> usize {
        ALL_CAMERA_PRESETS
            .iter()
            .position(|preset| *preset == self)
            .unwrap_or(0)
    }

    fn spec(self) -> &'static PresetSpec {
        &PRESET_SPECS[self.index()]
    }

    /// Rotations in list order (post-multiplied, so the last applies first).
    pub fn rotations(self) -> &'static [PresetRotation] {
        self.spec().rotations
    }

    /// Horizontal widget offset.
    pub fn x_offset(self) -> f32 {
        self.spec().x_offset
    }

    /// Vertical widget offset.
    pub fn y_offset(self) -> f32 {
        self.spec().y_offset
    }

    /// Preset zoom multiplier, before the widget zoom.
    pub fn zoom(self) -> f32 {
        self.spec().zoom
    }
}

/// Java `MathUtils.wrapDegrees`: fold into `[-180, 180]`, keeping `180` and
/// `-180` where they land.
pub fn wrap_degrees(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let mut wrapped = value % 360.0;
    if wrapped >= 180.0 {
        wrapped -= 360.0;
    }
    if wrapped < -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

/// Rotation of `angle` degrees about `axis` (Rodrigues). A zero axis or a
/// non-finite input is the identity, matching a zeroed `Vector4f`.
fn axis_angle_degrees(angle: f32, axis: [f32; 3]) -> Mat4 {
    let length =
        (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if !length.is_finite() || length <= 1e-8 || !angle.is_finite() {
        return model_parts::IDENTITY;
    }
    let (x, y, z) = (axis[0] / length, axis[1] / length, axis[2] / length);
    let (sin, cos) = angle.to_radians().sin_cos();
    let t = 1.0 - cos;
    [
        [cos + x * x * t, x * y * t - z * sin, x * z * t + y * sin, 0.0],
        [y * x * t + z * sin, cos + y * y * t, y * z * t - x * sin, 0.0],
        [z * x * t - y * sin, z * y * t + x * sin, cos + z * z * t, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Camera state: the preset plus the user interaction fields
/// (`Holograms2` `yaw`/`pitch`/`zoomOffset`/`panX`/`panY`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewCamera {
    pub preset: CameraPreset,
    /// Horizontal drag rotation in degrees, wrapped.
    pub yaw: f32,
    /// Vertical drag rotation in degrees, wrapped.
    pub pitch: f32,
    /// Widget zoom (0.65 in the Locker).
    pub zoom: f32,
    /// Wheel zoom offset, added to [`Self::zoom`].
    pub zoom_offset: f32,
    /// Screen-space pan applied with the preset offsets.
    pub pan: [f32; 2],
    /// Orbit target in model (block) units.
    pub target: [f32; 3],
}

impl PreviewCamera {
    /// A camera on `preset` with the Locker zoom and no interaction applied.
    pub fn new(preset: CameraPreset) -> Self {
        Self {
            preset,
            yaw: 0.0,
            pitch: 0.0,
            zoom: LOCKER_PREVIEW_ZOOM,
            zoom_offset: 0.0,
            pan: [0.0; 2],
            target: [0.0; 3],
        }
    }

    /// Switch preset, keeping the interaction state (the caller resets it if
    /// the category change should snap back).
    pub fn set_preset(&mut self, preset: CameraPreset) -> &mut Self {
        self.preset = preset;
        self
    }

    /// `getZoom()`: base widget zoom plus the wheel offset, clamped to the
    /// widget bounds.
    pub fn effective_zoom(&self) -> f32 {
        let base = if self.zoom.is_finite() {
            self.zoom
        } else {
            LOCKER_PREVIEW_ZOOM
        };
        let offset = if self.zoom_offset.is_finite() {
            self.zoom_offset
        } else {
            0.0
        };
        (base + offset).clamp(ZOOM_MIN, ZOOM_MAX)
    }

    /// `cameraScale = preset.zoom * widget.zoom`.
    pub fn camera_scale(&self) -> f32 {
        self.preset.zoom() * self.effective_zoom()
    }

    /// Left-drag rotation: `yaw/pitch = wrapDegrees(-(start - current))`.
    /// Non-finite input leaves the camera untouched.
    pub fn rotate_drag(&mut self, start: [f32; 2], current: [f32; 2]) {
        if !start.iter().chain(current.iter()).all(|value| value.is_finite()) {
            return;
        }
        self.yaw = wrap_degrees(-(start[0] - current[0]));
        self.pitch = wrap_degrees(-(start[1] - current[1]));
    }

    /// Right-drag pan: `pan = start - current`, clamped to [`PAN_LIMIT`].
    /// Non-finite input leaves the camera untouched.
    pub fn pan_drag(&mut self, start: [f32; 2], current: [f32; 2]) {
        if !start.iter().chain(current.iter()).all(|value| value.is_finite()) {
            return;
        }
        self.pan = [
            (start[0] - current[0]).clamp(-PAN_LIMIT, PAN_LIMIT),
            (start[1] - current[1]).clamp(-PAN_LIMIT, PAN_LIMIT),
        ];
    }

    /// Wheel zoom: adjusts the offset only, clamped so the effective zoom
    /// stays inside `[ZOOM_MIN, ZOOM_MAX]`. Returns the new offset.
    pub fn zoom_wheel(&mut self, notches: f32) -> f32 {
        if !notches.is_finite() {
            return self.zoom_offset;
        }
        let base = if self.zoom.is_finite() {
            self.zoom
        } else {
            LOCKER_PREVIEW_ZOOM
        };
        let proposed = self.zoom_offset + notches * ZOOM_WHEEL_STEP;
        self.zoom_offset = proposed.clamp(ZOOM_MIN - base, ZOOM_MAX - base);
        self.zoom_offset
    }

    /// Middle click: pan, yaw, pitch and the zoom offset all snap to zero.
    pub fn reset_interaction(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.zoom_offset = 0.0;
        self.pan = [0.0; 2];
    }

    /// Model-space (block units) to camera-space matrix, in Lunar's order:
    /// `T(offset + pan) * S(-s, s, s) * Rz(180) * preset rotations *
    /// Rx(pitch) * Ry(yaw) * S(3.8333333) * T(-target)`.
    pub fn view_matrix(&self) -> Mat4 {
        let scale = self.camera_scale();
        let pan = [
            if self.pan[0].is_finite() { self.pan[0] } else { 0.0 },
            if self.pan[1].is_finite() { self.pan[1] } else { 0.0 },
        ];
        let yaw = if self.yaw.is_finite() { wrap_degrees(self.yaw) } else { 0.0 };
        let pitch = if self.pitch.is_finite() { wrap_degrees(self.pitch) } else { 0.0 };
        let target = [
            if self.target[0].is_finite() { self.target[0] } else { 0.0 },
            if self.target[1].is_finite() { self.target[1] } else { 0.0 },
            if self.target[2].is_finite() { self.target[2] } else { 0.0 },
        ];

        let mut matrix = model_parts::translate(
            self.preset.x_offset() + pan[0],
            self.preset.y_offset() + pan[1],
            0.0,
        );
        matrix = model_parts::mul_mat4(&matrix, &model_parts::scale_matrix(-scale, scale, scale));
        matrix = model_parts::mul_mat4(&matrix, &model_parts::rotate_z(std::f32::consts::PI));
        for rotation in self.preset.rotations() {
            matrix = model_parts::mul_mat4(
                &matrix,
                &axis_angle_degrees(rotation.angle, rotation.axis),
            );
        }
        matrix = model_parts::mul_mat4(&matrix, &model_parts::rotate_x(pitch.to_radians()));
        matrix = model_parts::mul_mat4(&matrix, &model_parts::rotate_y(yaw.to_radians()));
        matrix = model_parts::mul_mat4(
            &matrix,
            &model_parts::scale_matrix(
                PRESET_SCALE_FACTOR,
                PRESET_SCALE_FACTOR,
                PRESET_SCALE_FACTOR,
            ),
        );
        model_parts::mul_mat4(&matrix, &model_parts::translate(-target[0], -target[1], -target[2]))
    }
}

/// Where a preview quad came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuadKind {
    /// A face of a posed GeckoLib model.
    Model,
    /// A flat billboard quad (cloak/wings).
    Flat,
}

/// One quad ready for either renderer: camera-space corners in the same order
/// as the UVs, per-corner normalized texture coordinates, and its painter slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewQuad {
    /// Four corners in camera space (preview units, camera at the origin
    /// looking down `-Z`).
    pub positions: [[f32; 3]; 4],
    /// Per-corner UVs in `0..1` texture space, same order as `positions`.
    pub uvs: [[f32; 2]; 4],
    /// Unit normal, transformed by the inverse-transpose of the view.
    pub normal: [f32; 3],
    /// Mean camera-space Z; with the camera looking down `-Z`, more negative
    /// is farther away.
    pub depth: f32,
    /// Painter index after [`painter_sort`]: `0` draws first (farthest).
    pub order: usize,
    /// Body part the quad belongs to.
    pub part: BodyPart,
    /// Model face or flat billboard.
    pub kind: QuadKind,
}

/// Sort quads farthest-first (ascending camera-space Z) with a stable sort and
/// stamp the painter order. Equal depths keep their input order.
pub fn painter_sort(quads: &mut [PreviewQuad]) {
    quads.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (order, quad) in quads.iter_mut().enumerate() {
        quad.order = order;
    }
}

/// The preview at one time and camera: sorted quads plus the transforms and
/// texture identity the renderers need.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewScene {
    /// Quads in painter order (farthest first).
    pub quads: Vec<PreviewQuad>,
    /// Model-space to camera-space matrix used for every quad.
    pub view: Mat4,
    /// `preset.zoom * effective widget zoom`.
    pub camera_scale: f32,
    /// Global model-to-preview scale ([`PRESET_SCALE_FACTOR`]).
    pub scale_factor: f32,
    pub preset: CameraPreset,
    /// Texture path the UVs refer to.
    pub texture: String,
    /// Texture dimensions the UVs were normalized against.
    pub texture_size: [f32; 2],
}

impl PreviewScene {
    /// The sorted quads; same as the `quads` field.
    pub fn quads(&self) -> &[PreviewQuad] {
        &self.quads
    }
}

/// Why a preview could not be built.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewError {
    /// GeckoLib parsing/posing failed.
    Gecko(GeckoError),
    /// The part hierarchy failed to compose.
    Part(PartError),
    /// The requested animation is not in the animation file.
    MissingAnimation(String),
    /// Model-variant geometry failed (for example an invalid texture size).
    Model(ModelError),
}

impl std::fmt::Display for PreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gecko(err) => write!(f, "gecko: {err}"),
            Self::Part(err) => write!(f, "part: {err}"),
            Self::MissingAnimation(name) => write!(f, "missing animation {name:?}"),
            Self::Model(err) => write!(f, "model: {err}"),
        }
    }
}

impl std::error::Error for PreviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Gecko(err) => Some(err),
            Self::Part(err) => Some(err),
            Self::MissingAnimation(_) => None,
            Self::Model(err) => Some(err),
        }
    }
}

impl From<GeckoError> for PreviewError {
    fn from(err: GeckoError) -> Self {
        Self::Gecko(err)
    }
}

impl From<PartError> for PreviewError {
    fn from(err: PartError) -> Self {
        Self::Part(err)
    }
}

impl From<ModelError> for PreviewError {
    fn from(err: ModelError) -> Self {
        Self::Model(err)
    }
}

/// A GeckoLib cosmetic: parsed geometry, animations and the animation to pose.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeckolibAsset {
    pub model: GeoModel,
    pub animations: AnimFile,
    /// Animation name; `None` uses the rest pose.
    pub animation: Option<String>,
    /// Fallback part for bones the player part map does not recognise
    /// (a cosmetic's `.gek.json` `attached_bone`).
    pub attached_part: Option<BodyPart>,
}

/// What kind of flat cosmetic a texture draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatKind {
    Cloak,
    Wings,
}

/// A flat textured cosmetic drawn as one quad (cloak) or a mirrored pair
/// (wings), anchored on a body part.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatAsset {
    pub kind: FlatKind,
    /// Part whose matrix and visibility apply.
    pub part: BodyPart,
    /// Quad size in model units (width, height).
    pub size: [f32; 2],
    /// Offset from the part pivot in model units.
    pub offset: [f32; 3],
    /// Emit the mirrored left half as well (wings).
    pub mirrored_pair: bool,
}

impl FlatAsset {
    /// A cloak: 10x16 model units centred on the body pivot, one unit behind.
    pub fn cloak() -> Self {
        Self {
            kind: FlatKind::Cloak,
            part: BodyPart::Body,
            size: [10.0, 16.0],
            offset: [0.0, 0.0, 1.0],
            mirrored_pair: false,
        }
    }

    /// Wings: two 10x16 mirrored halves centred on the body pivot.
    pub fn wings() -> Self {
        Self {
            kind: FlatKind::Wings,
            part: BodyPart::Body,
            size: [10.0, 16.0],
            offset: [0.0, 0.0, 1.0],
            mirrored_pair: true,
        }
    }

    /// Quads in model units: corners and full-texture UVs.
    pub fn quads(&self) -> Vec<FlatQuad> {
        let width = if self.size[0].is_finite() { self.size[0].max(0.0) } else { 0.0 };
        let height = if self.size[1].is_finite() { self.size[1].max(0.0) } else { 0.0 };
        let offset = [
            if self.offset[0].is_finite() { self.offset[0] } else { 0.0 },
            if self.offset[1].is_finite() { self.offset[1] } else { 0.0 },
            if self.offset[2].is_finite() { self.offset[2] } else { 0.0 },
        ];
        let y0 = offset[1] - height * 0.5;
        let y1 = offset[1] + height * 0.5;
        let mut out = Vec::with_capacity(2);
        if self.mirrored_pair {
            // Right half, then the mirrored left half.
            out.push(FlatQuad::new(
                [offset[0], offset[0] + width],
                [y0, y1],
                offset[2],
                FULL_UV,
            ));
            out.push(FlatQuad::new(
                [offset[0] - width, offset[0]],
                [y0, y1],
                offset[2],
                MIRRORED_UV,
            ));
        } else {
            out.push(FlatQuad::new(
                [offset[0] - width * 0.5, offset[0] + width * 0.5],
                [y0, y1],
                offset[2],
                FULL_UV,
            ));
        }
        out
    }
}

/// Full-texture UV corners in quad order (top-left, top-right, bottom-right,
/// bottom-left).
pub const FULL_UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
/// U-mirrored UV corners, used for the second wing quad.
pub const MIRRORED_UV: [[f32; 2]; 4] = [[1.0, 0.0], [0.0, 0.0], [0.0, 1.0], [1.0, 1.0]];

/// One flat quad before the part and camera matrices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatQuad {
    /// Model-unit corners in `TL, TR, BR, BL` order.
    pub corners: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
}

impl FlatQuad {
    fn new(x: [f32; 2], y: [f32; 2], z: f32, uv: [[f32; 2]; 4]) -> Self {
        Self {
            corners: [
                [x[0], y[1], z],
                [x[1], y[1], z],
                [x[1], y[0], z],
                [x[0], y[0], z],
            ],
            uv,
        }
    }
}

/// One cosmetic ready for preview: its texture, the part rig, and the source
/// model or flat texture.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewAsset {
    /// Texture path the UVs refer to.
    pub texture: String,
    /// Texture dimensions in pixels, used to normalize UVs.
    pub texture_size: [f32; 2],
    /// Body part wrapper: pivots, rotations and per-part visibility.
    pub rig: PartRig,
    pub source: PreviewSource,
}

/// The preview sources.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewSource {
    /// A GeckoLib `.geo/.anim/.gek` model.
    Geckolib(Box<GeckolibAsset>),
    /// A flat cloak/wings texture.
    Flat(FlatAsset),
    /// A 1.8.9 player/entity model variant with vanilla box geometry.
    Model(ModelVariant),
}

/// Paths for one GeckoLib cosmetic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeckolibPaths {
    pub geo: PathBuf,
    /// Optional `.anim.json`.
    pub anim: Option<PathBuf>,
    /// Optional `.gek.json` (attached bone, default animation).
    pub gek: Option<PathBuf>,
    /// Texture path recorded on the asset.
    pub texture: PathBuf,
}

impl GeckolibPaths {
    /// Paths for a model and its texture.
    pub fn new(geo: impl Into<PathBuf>, texture: impl Into<PathBuf>) -> Self {
        Self {
            geo: geo.into(),
            anim: None,
            gek: None,
            texture: texture.into(),
        }
    }

    pub fn with_anim(mut self, anim: impl Into<PathBuf>) -> Self {
        self.anim = Some(anim.into());
        self
    }

    pub fn with_gek(mut self, gek: impl Into<PathBuf>) -> Self {
        self.gek = Some(gek.into());
        self
    }
}

/// Load a GeckoLib cosmetic from disk. `animation` overrides the `.gek.json`
/// default; the first animation in the file is the final fallback.
pub fn load_geckolib_preview(
    paths: &GeckolibPaths,
    animation: Option<&str>,
) -> Result<PreviewAsset, PreviewError> {
    let model = gecko::load_geo(&paths.geo)?;
    let animations = match &paths.anim {
        Some(path) => gecko::load_anim(path)?,
        None => AnimFile::default(),
    };
    let gek = match &paths.gek {
        Some(path) => gecko::load_gek(path)?,
        None => Default::default(),
    };
    let chosen = animation
        .map(str::to_string)
        .or_else(|| (!gek.default_anim.is_empty()).then(|| gek.default_anim.clone()))
        .or_else(|| {
            (!gek.animation.is_empty() && animations.animations.contains_key(&gek.animation))
                .then(|| gek.animation.clone())
        })
        .or_else(|| animations.animations.keys().next().cloned());
    Ok(PreviewAsset {
        texture: paths.texture.to_string_lossy().into_owned(),
        texture_size: [model.texture_width, model.texture_height],
        rig: PartRig::new(),
        source: PreviewSource::Geckolib(Box::new(GeckolibAsset {
            model,
            animations,
            animation: chosen,
            attached_part: BodyPart::from_attached_bone(&gek.attached_bone),
        })),
    })
}

/// Assemble a flat cosmetic preview (the texture is not decoded here).
pub fn flat_preview(
    texture: impl Into<String>,
    texture_size: [f32; 2],
    flat: FlatAsset,
) -> PreviewAsset {
    PreviewAsset {
        texture: texture.into(),
        texture_size,
        rig: PartRig::new(),
        source: PreviewSource::Flat(flat),
    }
}

/// Assemble a 1.8.9 model-variant preview with the variant's vanilla rig.
///
/// Texture dimensions are validated when [`build_preview`] runs; invalid sizes
/// fail closed with [`PreviewError::Model`].
pub fn model_preview(
    variant: ModelVariant,
    texture: impl Into<String>,
    texture_size: [f32; 2],
) -> PreviewAsset {
    PreviewAsset {
        texture: texture.into(),
        texture_size,
        rig: variant.rig(),
        source: PreviewSource::Model(variant),
    }
}

/// Build the preview, returning only the sorted quads.
pub fn build_preview_quads(
    asset: &PreviewAsset,
    time_seconds: f32,
    camera: &PreviewCamera,
) -> Result<Vec<PreviewQuad>, PreviewError> {
    Ok(build_preview(asset, time_seconds, camera)?.quads)
}

/// Build a static posed preview at `time_seconds` through `camera`.
///
/// GeckoLib models are posed with [`gecko::evaluate_pose`] and mapped through
/// the part rig with [`model_parts::transform_posed_model_with_default`], so
/// part visibility and the attached-bone fallback both apply. Flat cosmetics
/// are one quad (cloak) or a mirrored pair (wings) through their anchor part.
/// Quads with non-finite transformed corners are dropped; the rest are sorted
/// farthest-first.
pub fn build_preview(
    asset: &PreviewAsset,
    time_seconds: f32,
    camera: &PreviewCamera,
) -> Result<PreviewScene, PreviewError> {
    let view = camera.view_matrix();
    let normal_transform =
        model_parts::normal_matrix(&view).unwrap_or(model_parts::IDENTITY_3);
    let texture_size = sanitize_texture_size(asset.texture_size);
    let time = if time_seconds.is_finite() {
        time_seconds.max(0.0)
    } else {
        0.0
    };
    let mut quads: Vec<PreviewQuad> = Vec::new();

    match &asset.source {
        PreviewSource::Geckolib(gecko_asset) => {
            let animation = match &gecko_asset.animation {
                Some(name) => Some(
                    gecko_asset
                        .animations
                        .animations
                        .get(name)
                        .ok_or_else(|| PreviewError::MissingAnimation(name.clone()))?,
                ),
                None => None,
            };
            let mut ctx = MolangContext::new();
            let posed = gecko::evaluate_pose(&gecko_asset.model, animation, time, &mut ctx)?;
            let part_quads = model_parts::transform_posed_model_with_default(
                &posed,
                &gecko_asset.model,
                &asset.rig,
                gecko_asset.attached_part,
            )?;
            for quad in part_quads {
                let uvs = uv_corners(quad.uv, texture_size);
                if let Some(preview) = make_quad(
                    quad.corners,
                    uvs,
                    &view,
                    &normal_transform,
                    quad.part,
                    QuadKind::Model,
                ) {
                    quads.push(preview);
                }
            }
        }
        PreviewSource::Flat(flat) => {
            if asset.rig.is_visible(flat.part) {
                let matrix = asset.rig.matrix(flat.part)?;
                for quad in flat.quads() {
                    let mut corners = [[0.0f32; 3]; 4];
                    for (slot, corner) in corners.iter_mut().zip(quad.corners.iter()) {
                        *slot = model_parts::transform_point(
                            &matrix,
                            [
                                corner[0] * MODEL_SCALE,
                                corner[1] * MODEL_SCALE,
                                corner[2] * MODEL_SCALE,
                            ],
                        );
                    }
                    if let Some(preview) = make_quad(
                        corners,
                        quad.uv,
                        &view,
                        &normal_transform,
                        flat.part,
                        QuadKind::Flat,
                    ) {
                        quads.push(preview);
                    }
                }
            }
        }
        PreviewSource::Model(variant) => {
            let texture_size = variant.validate_texture_size(asset.texture_size)?;
            let geometry = variant.geometry(texture_size)?;
            let matrices = asset.rig.matrices()?;
            for quad in geometry {
                if !asset.rig.is_visible(quad.part) {
                    continue;
                }
                let matrix = &matrices[quad.part.index()];
                let mut corners = [[0.0f32; 3]; 4];
                for (slot, corner) in corners.iter_mut().zip(quad.corners.iter()) {
                    *slot = model_parts::transform_point(
                        matrix,
                        [
                            corner[0] * MODEL_SCALE,
                            corner[1] * MODEL_SCALE,
                            corner[2] * MODEL_SCALE,
                        ],
                    );
                }
                let uvs = uv_corners(quad.uv, texture_size);
                if let Some(preview) = make_quad(
                    corners,
                    uvs,
                    &view,
                    &normal_transform,
                    quad.part,
                    QuadKind::Model,
                ) {
                    quads.push(preview);
                }
            }
        }
    }

    painter_sort(&mut quads);
    Ok(PreviewScene {
        quads,
        view,
        camera_scale: camera.camera_scale(),
        scale_factor: PRESET_SCALE_FACTOR,
        preset: camera.preset,
        texture: asset.texture.clone(),
        texture_size,
    })
}

fn sanitize_texture_size(size: [f32; 2]) -> [f32; 2] {
    let axis = |value: f32| {
        if value.is_finite() && value > 0.0 {
            value
        } else {
            1.0
        }
    };
    [axis(size[0]), axis(size[1])]
}

/// Per-corner UVs for a signed pixel rect `[u, v, w, h]`: corner order is
/// `(u, v), (u + w, v), (u + w, v + h), (u, v + h)`, matching [`GeoQuad`]
/// corner order. Signed `w`/`h` carry Lunar's U/V reversal.
///
/// [`GeoQuad`]: crate::gecko::GeoQuad
fn uv_corners(rect: [f32; 4], texture_size: [f32; 2]) -> [[f32; 2]; 4] {
    let [u, v, w, h] = rect;
    let to_u = |x: f32| x / texture_size[0];
    let to_v = |y: f32| y / texture_size[1];
    [
        [to_u(u), to_v(v)],
        [to_u(u + w), to_v(v)],
        [to_u(u + w), to_v(v + h)],
        [to_u(u), to_v(v + h)],
    ]
}

fn normalize3(vector: [f32; 3]) -> [f32; 3] {
    let length =
        (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if length.is_finite() && length > 1e-12 {
        [
            vector[0] / length,
            vector[1] / length,
            vector[2] / length,
        ]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn make_quad(
    corners: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    view: &Mat4,
    normals: &Mat3,
    part: BodyPart,
    kind: QuadKind,
) -> Option<PreviewQuad> {
    let mut positions = [[0.0f32; 3]; 4];
    for (slot, corner) in positions.iter_mut().zip(corners.iter()) {
        let transformed = model_parts::transform_point(view, *corner);
        if !transformed.iter().all(|value| value.is_finite()) {
            return None;
        }
        *slot = transformed;
    }
    let normal = normalize3(model_parts::transform_normal(
        normals,
        model_parts::quad_normal(&corners),
    ));
    let depth = positions.iter().map(|position| position[2]).sum::<f32>() / 4.0;
    if !depth.is_finite() {
        return None;
    }
    Some(PreviewQuad {
        positions,
        uvs,
        normal,
        depth,
        order: 0,
        part,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_parts::{
        mul_mat4, rotate_y, rotate_z, scale_matrix, transform_point, translate, Mat4, PartRig,
    };

    const GEO: &str = r#"{
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {"identifier": "geometry.preview", "texture_width": 32, "texture_height": 16},
            "bones": [
                {"name": "head", "cubes": [
                    {"origin": [-2, 0, -2], "size": [4, 4, 4], "uv": [0, 0]}
                ]},
                {"name": "body", "cubes": [
                    {"origin": [-2, -6, -1], "size": [4, 4, 2], "uv": [0, 0]}
                ]}
            ]
        }]
    }"#;

    const ANIM: &str = r#"{"animations": {"wave": {"loop": true, "animation_length": 1.0, "bones": {
        "head": {"rotation": {"vector": [0, "q.anim_time * 90", 0]}}
    }}}}"#;

    fn assert_close(a: f32, b: f32, eps: f32) {
        assert!((a - b).abs() <= eps, "{a} != {b}");
    }

    fn assert_matrix_close(a: &Mat4, b: &Mat4, eps: f32) {
        for row in 0..4 {
            for col in 0..4 {
                assert!(
                    (a[row][col] - b[row][col]).abs() <= eps,
                    "row {row} col {col}: {} != {}",
                    a[row][col],
                    b[row][col]
                );
            }
        }
    }

    fn assert_point_close(a: [f32; 3], b: [f32; 3], eps: f32) {
        for axis in 0..3 {
            assert!((a[axis] - b[axis]).abs() <= eps, "{a:?} != {b:?}");
        }
    }

    fn model_asset(animation: Option<&str>) -> PreviewAsset {
        let model = gecko::parse_geo(GEO).unwrap();
        let animations = gecko::parse_anim(ANIM).unwrap();
        PreviewAsset {
            texture: "test/cosmetic.webp".to_string(),
            texture_size: [model.texture_width, model.texture_height],
            rig: PartRig::new(),
            source: PreviewSource::Geckolib(Box::new(GeckolibAsset {
                model,
                animations,
                animation: animation.map(str::to_string),
                attached_part: Some(BodyPart::Head),
            })),
        }
    }

    fn flat_asset(flat: FlatAsset) -> PreviewAsset {
        flat_preview("test/cape.webp", [64.0, 32.0], flat)
    }

    fn tagged_quad(depth: f32, tag: f32) -> PreviewQuad {
        PreviewQuad {
            positions: [[0.0; 3]; 4],
            uvs: [[tag, 0.0]; 4],
            normal: [0.0, 0.0, 1.0],
            depth,
            order: usize::MAX,
            part: BodyPart::Body,
            kind: QuadKind::Model,
        }
    }

    #[test]
    fn preset_table_matches_research_78() {
        assert_eq!(ALL_CAMERA_PRESETS.len(), 14);
        for (index, preset) in ALL_CAMERA_PRESETS.iter().enumerate() {
            assert_eq!(preset.index(), index, "{preset:?}");
            assert!(preset.zoom().is_finite() && preset.zoom() > 0.0);
            assert!(preset.x_offset().is_finite() && preset.y_offset().is_finite());
        }

        let front = CameraPreset::Front;
        assert!(front.rotations().is_empty());
        assert_eq!((front.x_offset(), front.y_offset(), front.zoom()), (0.5, 0.0, 1.0));

        let back = CameraPreset::Back;
        assert_eq!(back.rotations(), &[ROT_180Y]);
        assert_eq!((back.x_offset(), back.y_offset(), back.zoom()), (0.5, 0.0, 1.0));

        let hat = CameraPreset::Hat;
        assert_eq!(hat.rotations().len(), 3);
        assert_eq!(hat.rotations()[0], PresetRotation { angle: 20.0, axis: [1.0, 0.0, 0.0] });
        assert_eq!(hat.rotations()[1], PresetRotation { angle: -90.0, axis: [0.0, 1.0, 0.0] });
        assert_eq!(hat.rotations()[2], PresetRotation { angle: 135.0, axis: [0.0, 1.0, 0.0] });
        assert_eq!((hat.x_offset(), hat.y_offset(), hat.zoom()), (0.5, 0.4, 1.35));

        let cloak = CameraPreset::Cloak;
        assert_eq!(
            cloak.rotations(),
            &[
                PresetRotation { angle: 20.0, axis: [1.0, 0.0, 0.0] },
                PresetRotation { angle: 135.0, axis: [0.0, 1.0, 0.0] },
            ]
        );
        assert_eq!((cloak.x_offset(), cloak.y_offset(), cloak.zoom()), (0.55, -0.15, 1.35));
        // WING shares CLOAK's rotations but not its offsets.
        assert_eq!(CameraPreset::Wing.rotations(), cloak.rotations());
        assert_eq!((CameraPreset::Wing.x_offset(), CameraPreset::Wing.y_offset()), (0.6, 0.0));

        let dummy = CameraPreset::Dummy;
        assert_eq!(dummy.rotations().len(), 3);
        assert_eq!(dummy.rotations()[1].angle, -180.0);
        assert_eq!(dummy.rotations()[2].angle, 145.0);
        assert_eq!(dummy.zoom(), 0.9);

        let wrist = CameraPreset::Wrist;
        assert_eq!(wrist.rotations(), &[ROT_70_5X]);
        assert_eq!((wrist.x_offset(), wrist.y_offset(), wrist.zoom()), (0.65, -0.25, 2.0));
        assert_eq!(CameraPreset::Item.rotations(), wrist.rotations());
        assert_eq!((CameraPreset::Item.x_offset(), CameraPreset::Item.zoom()), (0.35, 0.9));

        // Every preset is unique.
        for (index, preset) in ALL_CAMERA_PRESETS.iter().enumerate() {
            assert!(!ALL_CAMERA_PRESETS[..index].contains(preset));
        }
    }

    #[test]
    fn front_view_matrix_matches_hand_computation() {
        let camera = PreviewCamera::new(CameraPreset::Front);
        let view = camera.view_matrix();
        let scale = camera.camera_scale();
        assert_close(scale, 0.65, 1e-6);

        // No preset rotation, no yaw/pitch, target at the origin.
        let mut expected = translate(0.5, 0.0, 0.0);
        expected = mul_mat4(&expected, &scale_matrix(-scale, scale, scale));
        expected = mul_mat4(&expected, &rotate_z(std::f32::consts::PI));
        expected = mul_mat4(
            &expected,
            &scale_matrix(PRESET_SCALE_FACTOR, PRESET_SCALE_FACTOR, PRESET_SCALE_FACTOR),
        );
        assert_matrix_close(&view, &expected, 1e-5);

        // One block-space point through the chain by hand.
        let point = [0.25f32, 0.5, 0.125];
        let scaled = [
            point[0] * PRESET_SCALE_FACTOR,
            point[1] * PRESET_SCALE_FACTOR,
            point[2] * PRESET_SCALE_FACTOR,
        ];
        let flipped = [-scaled[0], -scaled[1], scaled[2]]; // Rz(180)
        let widget = [-flipped[0] * scale, flipped[1] * scale, flipped[2] * scale];
        let expected_point = [widget[0] + 0.5, widget[1], widget[2]];
        assert_point_close(transform_point(&view, point), expected_point, 1e-5);
    }

    #[test]
    fn preset_rotation_order_is_post_multiplied() {
        let camera = PreviewCamera::new(CameraPreset::Default);
        let view = camera.view_matrix();
        let scale = camera.camera_scale();
        let mut expected = translate(0.5, 0.0, 0.0);
        expected = mul_mat4(&expected, &scale_matrix(-scale, scale, scale));
        expected = mul_mat4(&expected, &rotate_z(std::f32::consts::PI));
        for rotation in camera.preset.rotations() {
            expected = mul_mat4(
                &expected,
                &axis_angle_degrees(rotation.angle, rotation.axis),
            );
        }
        expected = mul_mat4(&expected, &model_parts::rotate_x(0.0));
        expected = mul_mat4(&expected, &rotate_y(0.0));
        expected = mul_mat4(
            &expected,
            &scale_matrix(PRESET_SCALE_FACTOR, PRESET_SCALE_FACTOR, PRESET_SCALE_FACTOR),
        );
        assert_matrix_close(&view, &expected, 1e-5);

        // Listed order is applied to the matrix in sequence, so the LAST listed
        // rotation is the FIRST applied to a point.
        let point = [0.3f32, 0.7, -0.2];
        let last_first = transform_point(
            &axis_angle_degrees(20.0, [1.0, 0.0, 0.0]),
            transform_point(
                &axis_angle_degrees(-90.0, [0.0, 1.0, 0.0]),
                transform_point(
                    &axis_angle_degrees(135.0, [0.0, 1.0, 0.0]),
                    point,
                ),
            ),
        );
        let composed = mul_mat4(
            &mul_mat4(
                &axis_angle_degrees(20.0, [1.0, 0.0, 0.0]),
                &axis_angle_degrees(-90.0, [0.0, 1.0, 0.0]),
            ),
            &axis_angle_degrees(135.0, [0.0, 1.0, 0.0]),
        );
        assert_point_close(transform_point(&composed, point), last_first, 1e-5);
    }

    #[test]
    fn rotate_and_pan_drag_math() {
        let mut camera = PreviewCamera::new(CameraPreset::Front);
        camera.rotate_drag([10.0, 20.0], [15.0, 15.0]);
        assert_close(camera.yaw, 5.0, 1e-6);
        assert_close(camera.pitch, -5.0, 1e-6);

        // Dragging back to the start zeroes both.
        camera.rotate_drag([10.0, 20.0], [10.0, 20.0]);
        assert_eq!((camera.yaw, camera.pitch), (0.0, 0.0));

        // Wrapped exactly like MathUtils.wrapDegrees.
        camera.rotate_drag([0.0, 0.0], [270.0, -190.0]);
        assert_eq!(camera.yaw, -90.0);
        assert_eq!(camera.pitch, 170.0);
        // Java's wrapDegrees subtracts 360 at >= 180, so the upper edge folds down.
        assert_eq!(wrap_degrees(180.0), -180.0);
        assert_eq!(wrap_degrees(-180.0), -180.0);
        assert_eq!(wrap_degrees(540.0), -180.0);
        assert_eq!(wrap_degrees(179.0), 179.0);

        camera.pan_drag([10.0, 20.0], [8.0, 24.0]);
        assert_eq!(camera.pan, [2.0, -2.0]);
        // Beyond the UI guard the pan clamps instead of drifting away.
        camera.pan_drag([10.0, 20.0], [4.0, 26.0]);
        assert_eq!(camera.pan, [PAN_LIMIT, -PAN_LIMIT]);

        // Non-finite input is ignored, not folded in.
        let before = camera;
        camera.rotate_drag([f32::NAN, 0.0], [1.0, 1.0]);
        camera.pan_drag([0.0, 0.0], [f32::INFINITY, 0.0]);
        assert_eq!(camera, before);
    }

    #[test]
    fn zoom_and_pan_bounds() {
        let mut camera = PreviewCamera::new(CameraPreset::Default);
        assert_eq!(camera.zoom, LOCKER_PREVIEW_ZOOM);
        assert_close(camera.effective_zoom(), 0.65, 1e-6);

        let offset = camera.zoom_wheel(1.0);
        assert_close(offset, ZOOM_WHEEL_STEP, 1e-6);
        assert_close(camera.effective_zoom(), 0.7, 1e-6);

        camera.zoom_wheel(10_000.0);
        assert_close(camera.effective_zoom(), ZOOM_MAX, 1e-6);
        camera.zoom_wheel(-10_000.0);
        assert_close(camera.effective_zoom(), ZOOM_MIN, 1e-6);

        let before = camera.zoom_offset;
        assert_eq!(camera.zoom_wheel(f32::NAN), before);

        camera.pan_drag([0.0, 0.0], [10_000.0, -10_000.0]);
        assert_eq!(camera.pan, [-PAN_LIMIT, PAN_LIMIT]);

        camera.reset_interaction();
        assert_eq!(camera.pan, [0.0, 0.0]);
        assert_eq!(camera.zoom_offset, 0.0);
        assert_eq!((camera.yaw, camera.pitch), (0.0, 0.0));
        // Base zoom survives the reset.
        assert_close(camera.effective_zoom(), 0.65, 1e-6);
    }

    #[test]
    fn painter_sort_is_far_to_near_and_stable() {
        let mut quads = vec![
            tagged_quad(2.0, 20.0),
            tagged_quad(1.0, 10.0),
            tagged_quad(1.0, 11.0),
            tagged_quad(3.0, 30.0),
        ];
        painter_sort(&mut quads);
        let depths: Vec<f32> = quads.iter().map(|quad| quad.depth).collect();
        assert_eq!(depths, vec![1.0, 1.0, 2.0, 3.0]);
        // Equal depths keep their input order.
        let tags: Vec<f32> = quads.iter().map(|quad| quad.uvs[0][0]).collect();
        assert_eq!(tags, vec![10.0, 11.0, 20.0, 30.0]);
        let orders: Vec<usize> = quads.iter().map(|quad| quad.order).collect();
        assert_eq!(orders, vec![0, 1, 2, 3]);

        // NaN depths sort as equal instead of panicking.
        let mut with_nan = vec![tagged_quad(1.0, 1.0), tagged_quad(f32::NAN, 2.0)];
        painter_sort(&mut with_nan);
        assert_eq!(with_nan[0].depth, 1.0);
        assert_eq!(with_nan[1].order, 1);
    }

    #[test]
    fn geckolib_quad_counts_follow_visibility() {
        let camera = PreviewCamera::new(CameraPreset::Dummy);
        let asset = model_asset(None);
        let scene = build_preview(&asset, 0.0, &camera).unwrap();
        // Two 1x1x1 cubes: six faces each.
        assert_eq!(scene.quads.len(), 12);
        assert_eq!(scene.quads.iter().filter(|quad| quad.part == BodyPart::Head).count(), 6);
        assert_eq!(scene.quads.iter().filter(|quad| quad.part == BodyPart::Body).count(), 6);
        assert!(scene.quads.iter().all(|quad| quad.kind == QuadKind::Model));
        assert_eq!(scene.texture, "test/cosmetic.webp");
        assert_eq!(scene.texture_size, [32.0, 16.0]);
        assert_eq!(scene.preset, CameraPreset::Dummy);
        assert_close(scene.camera_scale, 0.9 * 0.65, 1e-6);

        let mut asset = model_asset(None);
        asset.rig.head.set_visible(false);
        assert_eq!(build_preview(&asset, 0.0, &camera).unwrap().quads.len(), 6);
        asset.rig.body.set_visible(false);
        assert!(build_preview(&asset, 0.0, &camera).unwrap().quads.is_empty());

        // The attached-bone fallback picks up unrecognised bones.
        let json = r#"{"minecraft:geometry": [{"description": {"texture_width": 16, "texture_height": 16},
            "bones": [{"name": "mystery", "cubes": [{"origin": [0, 0, 0], "size": [1, 1, 1], "uv": [0, 0]}]}]}]}"#;
        let model = gecko::parse_geo(json).unwrap();
        let mut asset = model_asset(None);
        if let PreviewSource::Geckolib(gecko_asset) = &mut asset.source {
            gecko_asset.model = model;
        }
        asset.rig = PartRig::new();
        assert_eq!(build_preview(&asset, 0.0, &camera).unwrap().quads.len(), 6);
    }

    #[test]
    fn posed_preview_moves_with_time_and_sorts() {
        let camera = PreviewCamera::new(CameraPreset::Dummy);
        let asset = model_asset(Some("wave"));
        let start = build_preview(&asset, 0.0, &camera).unwrap();
        let middle = build_preview(&asset, 0.5, &camera).unwrap();
        assert_eq!(start.quads.len(), middle.quads.len());
        assert_ne!(
            start.quads.iter().map(|quad| quad.positions).collect::<Vec<_>>(),
            middle.quads.iter().map(|quad| quad.positions).collect::<Vec<_>>()
        );

        // Painter order is monotone in depth and stamped 0..n.
        assert!(middle.quads.windows(2).all(|pair| pair[0].depth <= pair[1].depth));
        assert_eq!(
            middle.quads.iter().map(|quad| quad.order).collect::<Vec<_>>(),
            (0..middle.quads.len()).collect::<Vec<_>>()
        );
        // UVs are normalized against the model's texture.
        assert!(middle
            .quads
            .iter()
            .flat_map(|quad| quad.uvs.iter())
            .all(|uv| (-1.0..=1.0).contains(&uv[0]) && (-1.0..=1.0).contains(&uv[1])));
        // Normals stay unit length.
        assert!(middle
            .quads
            .iter()
            .all(|quad| (quad.normal.iter().map(|v| v * v).sum::<f32>().sqrt() - 1.0).abs() < 1e-4));
    }

    #[test]
    fn missing_animation_fails_closed() {
        let asset = model_asset(Some("nope"));
        let camera = PreviewCamera::new(CameraPreset::Hat);
        assert!(matches!(
            build_preview(&asset, 0.0, &camera),
            Err(PreviewError::MissingAnimation(name)) if name == "nope"
        ));
    }

    #[test]
    fn flat_cloak_and_wings_quads() {
        let camera = PreviewCamera::new(CameraPreset::Cloak);

        let cloak = build_preview(&flat_asset(FlatAsset::cloak()), 0.0, &camera).unwrap();
        assert_eq!(cloak.quads.len(), 1);
        let quad = cloak.quads[0];
        assert_eq!(quad.kind, QuadKind::Flat);
        assert_eq!(quad.part, BodyPart::Body);
        assert_eq!(quad.uvs, FULL_UV);

        let wings = build_preview(&flat_asset(FlatAsset::wings()), 0.0, &camera).unwrap();
        assert_eq!(wings.quads.len(), 2);
        // Equal depths keep the source order: right half, then mirrored left.
        assert_eq!(wings.quads[0].uvs, FULL_UV);
        assert_eq!(wings.quads[1].uvs, MIRRORED_UV);
        assert!(wings.quads.iter().all(|quad| quad.kind == QuadKind::Flat));

        // Hiding the anchor part drops flat quads too.
        let mut asset = flat_asset(FlatAsset::wings());
        asset.rig.body.set_visible(false);
        assert!(build_preview(&asset, 0.0, &camera).unwrap().quads.is_empty());

        // Flat geometry is independent of time.
        let later = build_preview(&flat_asset(FlatAsset::cloak()), 30.0, &camera).unwrap();
        assert_eq!(cloak.quads, later.quads);
    }

    #[test]
    fn uv_corners_follow_the_signed_rect() {
        // Non-mirrored Lunar rects run U backwards and the down face runs V backwards.
        let rect = [10.0, 4.0, -6.0, -2.0];
        let uvs = uv_corners(rect, [32.0, 16.0]);
        assert_eq!(
            uvs,
            [
                [10.0 / 32.0, 4.0 / 16.0],
                [4.0 / 32.0, 4.0 / 16.0],
                [4.0 / 32.0, 2.0 / 16.0],
                [10.0 / 32.0, 2.0 / 16.0],
            ]
        );
    }

    #[test]
    fn load_geckolib_preview_reads_paths_and_gek() {
        let dir = std::env::temp_dir().join(format!("ojbs-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let geo = dir.join("model.geo.json");
        let anim = dir.join("model.anim.json");
        let gek = dir.join("model.gek.json");
        std::fs::write(&geo, GEO).unwrap();
        std::fs::write(&anim, ANIM).unwrap();
        std::fs::write(
            &gek,
            r#"{"attached_bone": "HEAD", "default_anim": "wave", "animation": "wave"}"#,
        )
        .unwrap();

        let paths = GeckolibPaths::new(&geo, "textures/model.webp")
            .with_anim(&anim)
            .with_gek(&gek);
        let asset = load_geckolib_preview(&paths, None).unwrap();
        assert_eq!(asset.texture, "textures/model.webp");
        assert_eq!(asset.texture_size, [32.0, 16.0]);
        match &asset.source {
            PreviewSource::Geckolib(model) => {
                assert_eq!(model.animation.as_deref(), Some("wave"));
                assert_eq!(model.attached_part, Some(BodyPart::Head));
            }
            other => panic!("expected a GeckoLib source, got {other:?}"),
        }

        // An explicit animation wins; an absent one fails closed.
        let explicit = load_geckolib_preview(&paths, Some("wave")).unwrap();
        match &explicit.source {
            PreviewSource::Geckolib(model) => assert_eq!(model.animation.as_deref(), Some("wave")),
            other => panic!("expected a GeckoLib source, got {other:?}"),
        }
        let missing = load_geckolib_preview(&paths, Some("ghost"));
        assert!(missing.is_ok(), "loading does not validate the name");
        let camera = PreviewCamera::new(CameraPreset::Hat);
        assert!(matches!(
            build_preview(&missing.unwrap(), 0.0, &camera),
            Err(PreviewError::MissingAnimation(_))
        ));

        // A paths-only load (no anim/gek) has no animation and the rest pose.
        let plain = load_geckolib_preview(&GeckolibPaths::new(&geo, "t.webp"), None).unwrap();
        match &plain.source {
            PreviewSource::Geckolib(model) => assert_eq!(model.animation, None),
            other => panic!("expected a GeckoLib source, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_finite_asset_values_fail_closed() {
        let mut asset = flat_asset(FlatAsset {
            size: [f32::NAN, f32::INFINITY],
            offset: [f32::NAN, 0.0, f32::INFINITY],
            ..FlatAsset::cloak()
        });
        asset.texture_size = [0.0, f32::NAN];
        let camera = PreviewCamera::new(CameraPreset::Front);
        let scene = build_preview(&asset, f32::NAN, &camera).unwrap();
        // Zero-size quad still produces finite geometry and sanitized texture dims.
        assert_eq!(scene.texture_size, [1.0, 1.0]);
        assert_eq!(scene.quads.len(), 1);
        assert!(scene
            .quads
            .iter()
            .flat_map(|quad| quad.positions.iter())
            .flatten()
            .all(|value| value.is_finite()));
        assert!(scene
            .quads
            .iter()
            .flat_map(|quad| quad.uvs.iter())
            .flatten()
            .all(|value| value.is_finite()));
    }

    #[test]
    fn model_variants_build_preview_scenes() {
        let camera = PreviewCamera::new(CameraPreset::Dummy);
        let asset = model_preview(ModelVariant::PlayerClassic, "test/skin.png", [64.0, 64.0]);
        let scene = build_preview(&asset, 0.0, &camera).unwrap();
        assert_eq!(scene.quads.len(), 72);
        assert_eq!(scene.texture, "test/skin.png");
        assert_eq!(scene.texture_size, [64.0, 64.0]);
        assert_eq!(scene.preset, CameraPreset::Dummy);
        assert!(scene.quads.windows(2).all(|pair| pair[0].depth <= pair[1].depth));
        assert_eq!(
            scene.quads.iter().map(|quad| quad.order).collect::<Vec<_>>(),
            (0..scene.quads.len()).collect::<Vec<_>>()
        );
        assert!(scene.quads.iter().all(|quad| quad.kind == QuadKind::Model));
        assert!(scene
            .quads
            .iter()
            .all(|quad| (quad.normal.iter().map(|v| v * v).sum::<f32>().sqrt() - 1.0).abs() < 1e-4));
        assert!(scene
            .quads
            .iter()
            .flat_map(|quad| quad.uvs.iter())
            .all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1])));
        for part in crate::model_parts::ALL_PARTS {
            assert!(scene.quads.iter().any(|quad| quad.part == part), "{part:?}");
        }

        // Visibility on the variant rig filters geometry.
        let mut hidden = model_preview(ModelVariant::PlayerClassic, "test/skin.png", [64.0, 64.0]);
        hidden.rig.right_arm.set_visible(false);
        assert_eq!(build_preview(&hidden, 0.0, &camera).unwrap().quads.len(), 60);

        let slim = model_preview(ModelVariant::PlayerSlim, "test/skin.png", [64.0, 64.0]);
        assert_eq!(build_preview(&slim, 0.0, &camera).unwrap().quads.len(), 72);
    }

    #[test]
    fn model_preview_legacy_64x32_and_invalid_sizes() {
        let camera = PreviewCamera::new(CameraPreset::Front);
        let legacy = model_preview(ModelVariant::PlayerClassic, "test/legacy.png", [64.0, 32.0]);
        let scene = build_preview(&legacy, 0.0, &camera).unwrap();
        assert_eq!(scene.texture_size, [64.0, 32.0]);
        assert_eq!(scene.quads.len(), 42);
        assert!(scene
            .quads
            .iter()
            .flat_map(|quad| quad.uvs.iter())
            .all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1])));

        // Invalid dimensions fail closed instead of sanitizing to 1x1.
        for (variant, size) in [
            (ModelVariant::PlayerClassic, [32.0, 32.0]),
            (ModelVariant::Skeleton, [64.0, 64.0]),
            (ModelVariant::IronGolem, [64.0, 64.0]),
            (ModelVariant::PlayerSlim, [64.0, f32::NAN]),
        ] {
            let asset = model_preview(variant, "test/bad.png", size);
            assert!(
                matches!(
                    build_preview(&asset, 0.0, &camera),
                    Err(PreviewError::Model(ModelError::InvalidTextureSize { .. }))
                ),
                "{variant:?} {size:?}"
            );
        }
    }

    #[test]
    fn every_model_variant_builds_through_preset_camera() {
        let camera = PreviewCamera::new(CameraPreset::Front);
        let variants = [
            ModelVariant::Zombie,
            ModelVariant::Skeleton,
            ModelVariant::Villager,
            ModelVariant::Enderman,
            ModelVariant::IronGolem,
            ModelVariant::Sheep,
            ModelVariant::SheepWool,
            ModelVariant::Armor(ArmorLayer::Helmet),
            ModelVariant::Armor(ArmorLayer::Chestplate),
            ModelVariant::Armor(ArmorLayer::Leggings),
            ModelVariant::Armor(ArmorLayer::Boots),
        ];
        for variant in variants {
            let asset = model_preview(variant, "test/model.png", variant.texture_size());
            let scene = build_preview(&asset, 0.0, &camera).unwrap();
            assert!(!scene.quads.is_empty(), "{variant:?}");
            assert_eq!(scene.texture_size, variant.texture_size());
            assert!(scene
                .quads
                .iter()
                .flat_map(|quad| quad.positions.iter())
                .flatten()
                .all(|value| value.is_finite()));
            assert!(scene
                .quads
                .iter()
                .flat_map(|quad| quad.uvs.iter())
                .all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1])));
        }
    }
}
