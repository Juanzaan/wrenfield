//! Lunar's model-space bone transform layer: the `yoppwxfbekiprb` part wrapper,
//! humanoid part hierarchy, GeckoLib bone composition, pose-to-part mapping and
//! bone-space anchors (`research/38` §6, `research/50` §11, `research/62` §7).
//!
//! - [`ModelPart`] mirrors Lunar's `ModelRendererBridge` wrapper: pivot
//!   (`rotatePoint`), rotation angles (`rotateAngle`, radians), visibility and
//!   `applyTransformationsAndScale`: `T(pivot / 16) * Rz * Ry * Rx`.
//! - [`PartRig`] owns the seven vanilla parts (`head`, `headwear`, `body`,
//!   `right_arm`, `left_arm`, `right_leg`, `left_leg`) with their parent chain;
//!   [`PartRig::matrices`] composes one 4x4 matrix per part.
//! - [`transform_posed_model`] takes a [`PosedModel`] from
//!   [`crate::gecko::evaluate_pose`] and maps each posed cube through the matrix
//!   of the body part named by its bone, returning positions and normals.
//! - [`resolve_anchor`] turns a model-unit offset relative to a part into a
//!   block-space offset through that part's live matrix; [`bone_space_offset`]
//!   is its inverse.
//!
//! Rotation and translation math is row-major with column vectors (`m * p`),
//! matching [`crate::gecko`]. Angles stored on [`ModelPart`] are radians like
//! vanilla `ModelRenderer.rotateAngle*`; Bedrock degree helpers apply Lunar's
//! `(-x, -y, +z)` convention.

use std::fmt;

use crate::gecko::{lunar_pivot, lunar_rotation, GeoModel, GeoQuad, PosedModel, UNITS_PER_BLOCK};

/// Row-major 4x4 matrix with column vectors, translation in column 3.
pub type Mat4 = [[f32; 4]; 4];
/// Row-major 3x3 matrix, used for normal transforms.
pub type Mat3 = [[f32; 3]; 3];

/// One model unit in blocks (`0.0625`).
pub const MODEL_SCALE: f32 = 1.0 / UNITS_PER_BLOCK;

/// Identity 4x4.
pub const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Identity 3x3.
pub const IDENTITY_3: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Why a part hierarchy or lookup failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartError {
    /// A part name did not resolve to a [`BodyPart`].
    UnknownPart(String),
    /// The parent chain is missing a node, has a self-parent, or cycles.
    Hierarchy(String),
}

impl fmt::Display for PartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPart(name) => write!(f, "unknown body part {name:?}"),
            Self::Hierarchy(reason) => write!(f, "part hierarchy: {reason}"),
        }
    }
}

impl std::error::Error for PartError {}

/// Body part (`ModelBiped` / Lunar `AttachedBone` target).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyPart {
    Head,
    Headwear,
    Body,
    RightArm,
    LeftArm,
    RightLeg,
    LeftLeg,
}

/// All seven parts in matrix order.
pub const ALL_PARTS: [BodyPart; 7] = [
    BodyPart::Head,
    BodyPart::Headwear,
    BodyPart::Body,
    BodyPart::RightArm,
    BodyPart::LeftArm,
    BodyPart::RightLeg,
    BodyPart::LeftLeg,
];

impl BodyPart {
    /// Index into [`ALL_PARTS`] / [`PartRig::matrices`].
    pub const fn index(self) -> usize {
        match self {
            Self::Head => 0,
            Self::Headwear => 1,
            Self::Body => 2,
            Self::RightArm => 3,
            Self::LeftArm => 4,
            Self::RightLeg => 5,
            Self::LeftLeg => 6,
        }
    }

    /// Canonical snake-case name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Headwear => "headwear",
            Self::Body => "body",
            Self::RightArm => "right_arm",
            Self::LeftArm => "left_arm",
            Self::RightLeg => "right_leg",
            Self::LeftLeg => "left_leg",
        }
    }

    /// GeckoLib bone name used by Lunar's player part map.
    pub const fn gecko_bone_name(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Headwear => "headwear",
            Self::Body => "body",
            Self::RightArm => "right_arm",
            Self::LeftArm => "left_arm",
            Self::RightLeg => "right_leg",
            Self::LeftLeg => "left_leg",
        }
    }

    /// 1.8.9 `ModelBiped` rotation point in model units (`research/38` §6).
    pub const fn default_pivot(self) -> [f32; 3] {
        match self {
            Self::Head | Self::Headwear | Self::Body => [0.0, 0.0, 0.0],
            Self::RightArm => [-5.0, 2.0, 0.0],
            Self::LeftArm => [5.0, 2.0, 0.0],
            Self::RightLeg => [-1.9, 12.0, 0.0],
            Self::LeftLeg => [1.9, 12.0, 0.0],
        }
    }

    /// Default humanoid parent (Bedrock player rig shape): the torso is the
    /// root, head/arms hang off it, headwear follows the head, legs are roots.
    pub const fn default_parent(self) -> Option<BodyPart> {
        match self {
            Self::Body | Self::RightLeg | Self::LeftLeg => None,
            Self::Head | Self::RightArm | Self::LeftArm => Some(BodyPart::Body),
            Self::Headwear => Some(BodyPart::Head),
        }
    }

    /// Resolve a bone or part name case-insensitively, accepting vanilla
    /// `biped*`, Bedrock/Lunar bone names and armor-part names.
    pub fn from_name(name: &str) -> Option<Self> {
        let mut key = String::new();
        for ch in name.chars() {
            if ch.is_ascii_alphanumeric() {
                key.push(ch.to_ascii_lowercase());
            }
        }
        match key.as_str() {
            "head" | "bipedhead" => Some(Self::Head),
            "headwear" | "bipedheadwear" | "hat" | "helmet" | "headoverlay" => {
                Some(Self::Headwear)
            }
            "body" | "bipedbody" | "lowbody" | "torso" | "chest" | "shoulder" => {
                Some(Self::Body)
            }
            "rightarm" | "armright" | "bipedrightarm" | "lowrightarm" | "rightsleeve" => {
                Some(Self::RightArm)
            }
            "leftarm" | "armleft" | "bipedleftarm" | "lowleftarm" | "leftsleeve" => {
                Some(Self::LeftArm)
            }
            "rightleg"
            | "legright"
            | "bipedrightleg"
            | "lowrightleg"
            | "lowlegright"
            | "rightpants"
            | "rightpantsleg" => Some(Self::RightLeg),
            "leftleg"
            | "legleft"
            | "bipedleftleg"
            | "lowleftleg"
            | "lowlegleft"
            | "leftpants"
            | "leftpantsleg" => Some(Self::LeftLeg),
            _ => None,
        }
    }

    /// Resolve a `.gek.json` `attached_bone` value. `NONE` / empty means no
    /// attached bone; `HEAD` is the default; `SHOULDER` maps to the body.
    pub fn from_attached_bone(attached: &str) -> Option<Self> {
        let trimmed = attached.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NONE") {
            return None;
        }
        Self::from_name(trimmed)
    }

    /// Alias for [`Self::from_name`] used on posed cube bones.
    pub fn from_bone_name(name: &str) -> Option<Self> {
        Self::from_name(name)
    }
}

/// One Lunar `yoppwxfbekiprb` part: pivot (`rotatePoint`) in model units,
/// Euler angles (`rotateAngle`) in radians, visibility and parent.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPart {
    pub part: BodyPart,
    /// Rotation point X/Y/Z in model units (`getRotatePointX/Y/Z`).
    pub pivot_x: f32,
    pub pivot_y: f32,
    pub pivot_z: f32,
    /// Rotation angles in radians (`getRotateAngleX/Y/Z`).
    pub rotate_angle_x: f32,
    pub rotate_angle_y: f32,
    pub rotate_angle_z: f32,
    /// Vanilla `ModelRenderer.showModel` / `isVisible`.
    pub visible: bool,
    /// Parent in the part hierarchy.
    pub parent: Option<BodyPart>,
}

impl ModelPart {
    /// A visible part with its vanilla default pivot and parent.
    pub fn new(part: BodyPart) -> Self {
        Self {
            part,
            pivot_x: part.default_pivot()[0],
            pivot_y: part.default_pivot()[1],
            pivot_z: part.default_pivot()[2],
            rotate_angle_x: 0.0,
            rotate_angle_y: 0.0,
            rotate_angle_z: 0.0,
            visible: true,
            parent: part.default_parent(),
        }
    }

    /// Pivot as a model-unit vector.
    pub fn pivot(&self) -> [f32; 3] {
        [self.pivot_x, self.pivot_y, self.pivot_z]
    }

    pub fn pivot_x(&self) -> f32 {
        self.pivot_x
    }

    pub fn pivot_y(&self) -> f32 {
        self.pivot_y
    }

    pub fn pivot_z(&self) -> f32 {
        self.pivot_z
    }

    /// Lunar `setRotatePointX`: set pivot X in model units.
    pub fn rotate_point_x(&mut self, value: f32) -> &mut Self {
        self.pivot_x = value;
        self
    }

    /// Lunar `setRotatePointY`: set pivot Y in model units.
    pub fn rotate_point_y(&mut self, value: f32) -> &mut Self {
        self.pivot_y = value;
        self
    }

    /// Lunar `setRotatePointZ`: set pivot Z in model units.
    pub fn rotate_point_z(&mut self, value: f32) -> &mut Self {
        self.pivot_z = value;
        self
    }

    pub fn set_pivot(&mut self, pivot: [f32; 3]) -> &mut Self {
        self.pivot_x = pivot[0];
        self.pivot_y = pivot[1];
        self.pivot_z = pivot[2];
        self
    }

    pub fn rotate_angle_x(&self) -> f32 {
        self.rotate_angle_x
    }

    pub fn rotate_angle_y(&self) -> f32 {
        self.rotate_angle_y
    }

    pub fn rotate_angle_z(&self) -> f32 {
        self.rotate_angle_z
    }

    pub fn set_rotate_angle_x(&mut self, radians: f32) -> &mut Self {
        self.rotate_angle_x = radians;
        self
    }

    pub fn set_rotate_angle_y(&mut self, radians: f32) -> &mut Self {
        self.rotate_angle_y = radians;
        self
    }

    pub fn set_rotate_angle_z(&mut self, radians: f32) -> &mut Self {
        self.rotate_angle_z = radians;
        self
    }

    /// Copy a vanilla `ModelRenderer` rotation (already radians).
    pub fn set_rotation(&mut self, radians: [f32; 3]) -> &mut Self {
        self.rotate_angle_x = radians[0];
        self.rotate_angle_y = radians[1];
        self.rotate_angle_z = radians[2];
        self
    }

    /// Copy Bedrock degrees through Lunar's `(-x, -y, +z)` convention
    /// (`PlayerModelPartMap.method14`: `rotationX = -part.rotateAngleX`, ...).
    pub fn set_bedrock_rotation_degrees(&mut self, degrees: [f32; 3]) -> &mut Self {
        let radians = lunar_rotation(degrees);
        self.set_rotation(radians)
    }

    /// Copy a vanilla pivot and rotation into this part
    /// (`PlayerModelPartMap.method14` / `rscnoajzlvrtam`).
    pub fn copy_from_vanilla(&mut self, pivot: [f32; 3], radians: [f32; 3]) -> &mut Self {
        self.set_pivot(pivot).set_rotation(radians)
    }

    /// `bridge$isVisible`.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// `bridge$setVisible`.
    pub fn set_visible(&mut self, visible: bool) -> &mut Self {
        self.visible = visible;
        self
    }

    /// Local transform, exactly `yoppwxfbekiprb.aepgzhdkuyjxql`:
    /// `T(pivot / 16) * Rz * Ry * Rx` (radians, X applied first to the point).
    pub fn local_matrix(&self) -> Mat4 {
        let mut m = IDENTITY;
        let has_rotation = self.rotate_angle_x != 0.0
            || self.rotate_angle_y != 0.0
            || self.rotate_angle_z != 0.0;
        let has_pivot = self.pivot_x != 0.0 || self.pivot_y != 0.0 || self.pivot_z != 0.0;
        if has_rotation {
            m = mul_mat4(
                &m,
                &translate(
                    self.pivot_x * MODEL_SCALE,
                    self.pivot_y * MODEL_SCALE,
                    self.pivot_z * MODEL_SCALE,
                ),
            );
            if self.rotate_angle_z != 0.0 {
                m = mul_mat4(&m, &rotate_z(self.rotate_angle_z));
            }
            if self.rotate_angle_y != 0.0 {
                m = mul_mat4(&m, &rotate_y(self.rotate_angle_y));
            }
            if self.rotate_angle_x != 0.0 {
                m = mul_mat4(&m, &rotate_x(self.rotate_angle_x));
            }
        } else if has_pivot {
            m = mul_mat4(
                &m,
                &translate(
                    self.pivot_x * MODEL_SCALE,
                    self.pivot_y * MODEL_SCALE,
                    self.pivot_z * MODEL_SCALE,
                ),
            );
        }
        m
    }

    /// Lunar `applyTransformationsAndScale(Matrix4f)`: post-multiply `matrix`
    /// by this part's `T(pivot / 16) * Rz * Ry * Rx`.
    pub fn apply_transformations_and_scale(&self, matrix: &mut Mat4) {
        *matrix = mul_mat4(matrix, &self.local_matrix());
    }

    /// Non-mutating twin of [`Self::apply_transformations_and_scale`].
    pub fn transformed(&self, matrix: &Mat4) -> Mat4 {
        mul_mat4(matrix, &self.local_matrix())
    }

    /// Transform a model-space (unitless) point by this part's wrapper
    /// transform, returning block units.
    pub fn transform_model_point(&self, point_model_units: [f32; 3]) -> [f32; 3] {
        transform_point(
            &self.local_matrix(),
            [
                point_model_units[0] * MODEL_SCALE,
                point_model_units[1] * MODEL_SCALE,
                point_model_units[2] * MODEL_SCALE,
            ],
        )
    }
}

/// The seven humanoid parts and their parent hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub struct PartRig {
    pub head: ModelPart,
    pub headwear: ModelPart,
    pub body: ModelPart,
    pub right_arm: ModelPart,
    pub left_arm: ModelPart,
    pub right_leg: ModelPart,
    pub left_leg: ModelPart,
}

impl Default for PartRig {
    fn default() -> Self {
        Self::new()
    }
}

impl PartRig {
    /// Vanilla 1.8.9 pivots, zero angles, all parts visible.
    pub fn new() -> Self {
        Self {
            head: ModelPart::new(BodyPart::Head),
            headwear: ModelPart::new(BodyPart::Headwear),
            body: ModelPart::new(BodyPart::Body),
            right_arm: ModelPart::new(BodyPart::RightArm),
            left_arm: ModelPart::new(BodyPart::LeftArm),
            right_leg: ModelPart::new(BodyPart::RightLeg),
            left_leg: ModelPart::new(BodyPart::LeftLeg),
        }
    }

    pub fn part(&self, part: BodyPart) -> &ModelPart {
        match part {
            BodyPart::Head => &self.head,
            BodyPart::Headwear => &self.headwear,
            BodyPart::Body => &self.body,
            BodyPart::RightArm => &self.right_arm,
            BodyPart::LeftArm => &self.left_arm,
            BodyPart::RightLeg => &self.right_leg,
            BodyPart::LeftLeg => &self.left_leg,
        }
    }

    pub fn part_mut(&mut self, part: BodyPart) -> &mut ModelPart {
        match part {
            BodyPart::Head => &mut self.head,
            BodyPart::Headwear => &mut self.headwear,
            BodyPart::Body => &mut self.body,
            BodyPart::RightArm => &mut self.right_arm,
            BodyPart::LeftArm => &mut self.left_arm,
            BodyPart::RightLeg => &mut self.right_leg,
            BodyPart::LeftLeg => &mut self.left_leg,
        }
    }

    /// Change a part's parent, rejecting self-parents and cycles.
    pub fn set_parent(&mut self, part: BodyPart, parent: Option<BodyPart>) -> Result<(), PartError> {
        if let Some(parent) = parent {
            if parent == part {
                return Err(PartError::Hierarchy(format!(
                    "{} cannot parent itself",
                    part.name()
                )));
            }
            let mut cursor = Some(parent);
            let mut hops = 0usize;
            while let Some(current) = cursor {
                if current == part {
                    return Err(PartError::Hierarchy(format!(
                        "cycle through {}",
                        part.name()
                    )));
                }
                hops += 1;
                if hops > ALL_PARTS.len() {
                    return Err(PartError::Hierarchy("existing cycle".into()));
                }
                cursor = self.part(current).parent;
            }
        }
        self.part_mut(part).parent = parent;
        Ok(())
    }

    /// One world (model-space, block units) matrix per part in [`ALL_PARTS`]
    /// order: `parent_world * T(pivot / 16) * Rz * Ry * Rx`.
    pub fn matrices(&self) -> Result<[Mat4; 7], PartError> {
        let locals: Vec<Mat4> = ALL_PARTS
            .iter()
            .map(|part| self.part(*part).local_matrix())
            .collect();
        let parents: Vec<Option<usize>> = ALL_PARTS
            .iter()
            .map(|part| self.part(*part).parent.map(BodyPart::index))
            .collect();
        let composed = compose_hierarchy(&locals, &parents)?;
        let mut out = [IDENTITY; 7];
        for (slot, matrix) in out.iter_mut().zip(composed) {
            *slot = matrix;
        }
        Ok(out)
    }

    /// World matrix for one part.
    pub fn matrix(&self, part: BodyPart) -> Result<Mat4, PartError> {
        Ok(self.matrices()?[part.index()])
    }

    /// Whether a part is visible.
    pub fn is_visible(&self, part: BodyPart) -> bool {
        self.part(part).is_visible()
    }

    /// Resolve a model-unit offset relative to `part` (in the part's rotated
    /// bone space) to a block-space offset through the part's live matrix.
    pub fn anchor_block(
        &self,
        part: BodyPart,
        offset_model_units: [f32; 3],
    ) -> Result<[f32; 3], PartError> {
        let matrix = self.matrix(part)?;
        Ok(transform_point(
            &matrix,
            [
                offset_model_units[0] * MODEL_SCALE,
                offset_model_units[1] * MODEL_SCALE,
                offset_model_units[2] * MODEL_SCALE,
            ],
        ))
    }

    /// Resolve a block-space offset back into model units in `part`'s bone
    /// space (inverse of [`Self::anchor_block`]).
    pub fn bone_space_offset(
        &self,
        part: BodyPart,
        block_offset: [f32; 3],
    ) -> Result<[f32; 3], PartError> {
        let matrix = self.matrix(part)?;
        let inverse = inverse(&matrix)
            .ok_or_else(|| PartError::Hierarchy(format!("singular {} matrix", part.name())))?;
        let local = transform_point(&inverse, block_offset);
        Ok([
            local[0] / MODEL_SCALE,
            local[1] / MODEL_SCALE,
            local[2] / MODEL_SCALE,
        ])
    }
}

/// Multiply two 4x4 row-major matrices: `a * b`.
pub fn mul_mat4(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (col, cell) in out_row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

/// Translation matrix.
pub fn translate(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = IDENTITY;
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

/// Scale matrix.
pub fn scale_matrix(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = IDENTITY;
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

/// Right-handed X rotation in radians.
pub fn rotate_x(radians: f32) -> Mat4 {
    let (sin, cos) = radians.sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos, -sin, 0.0],
        [0.0, sin, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Right-handed Y rotation in radians.
pub fn rotate_y(radians: f32) -> Mat4 {
    let (sin, cos) = radians.sin_cos();
    [
        [cos, 0.0, sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Right-handed Z rotation in radians.
pub fn rotate_z(radians: f32) -> Mat4 {
    let (sin, cos) = radians.sin_cos();
    [
        [cos, -sin, 0.0, 0.0],
        [sin, cos, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// `Rz * Ry * Rx` in radians: X is applied to the point first.
pub fn rotate_z_y_x(radians: [f32; 3]) -> Mat4 {
    mul_mat4(
        &mul_mat4(&rotate_z(radians[2]), &rotate_y(radians[1])),
        &rotate_x(radians[0]),
    )
}

/// Transform a point (translation included).
pub fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

/// Transform a direction (translation ignored).
pub fn transform_vector(m: &Mat4, v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// General 4x4 inverse by Gauss-Jordan elimination with partial pivoting.
/// Returns `None` for singular or non-finite matrices.
pub fn inverse(m: &Mat4) -> Option<Mat4> {
    if m.iter().flatten().any(|value| !value.is_finite()) {
        return None;
    }
    let mut augmented = [[0.0f64; 8]; 4];
    for row in 0..4 {
        for col in 0..4 {
            augmented[row][col] = m[row][col] as f64;
            augmented[row][4 + col] = if row == col { 1.0 } else { 0.0 };
        }
    }
    for col in 0..4 {
        let mut pivot_row = col;
        let mut best = augmented[col][col].abs();
        for row in (col + 1)..4 {
            let value = augmented[row][col].abs();
            if value > best {
                best = value;
                pivot_row = row;
            }
        }
        if best < 1e-12 {
            return None;
        }
        if pivot_row != col {
            augmented.swap(col, pivot_row);
        }
        let pivot = augmented[col][col];
        for cell in augmented[col].iter_mut() {
            *cell /= pivot;
        }
        for row in 0..4 {
            if row == col {
                continue;
            }
            let factor = augmented[row][col];
            if factor == 0.0 {
                continue;
            }
            for k in 0..8 {
                augmented[row][k] -= factor * augmented[col][k];
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for row in 0..4 {
        for col in 0..4 {
            let value = augmented[row][4 + col] as f32;
            if !value.is_finite() {
                return None;
            }
            out[row][col] = value;
        }
    }
    Some(out)
}

/// Inverse-transpose of the upper 3x3 (the normal matrix).
pub fn normal_matrix(m: &Mat4) -> Option<Mat3> {
    let inv = inverse(m)?;
    let mut n = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for col in 0..3 {
            n[row][col] = inv[col][row];
        }
    }
    Some(n)
}

/// Apply a normal matrix to a direction.
pub fn transform_normal(matrix: &Mat3, normal: [f32; 3]) -> [f32; 3] {
    [
        matrix[0][0] * normal[0] + matrix[0][1] * normal[1] + matrix[0][2] * normal[2],
        matrix[1][0] * normal[0] + matrix[1][1] * normal[1] + matrix[1][2] * normal[2],
        matrix[2][0] * normal[0] + matrix[2][1] * normal[1] + matrix[2][2] * normal[2],
    ]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length.is_finite() && length > 1e-12 {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// Compose local matrices through parent chains (`world = parent.world * local`).
/// Iterative and cycle-safe: a missing parent or cycle is a typed error.
pub fn compose_hierarchy(
    local_matrices: &[Mat4],
    parents: &[Option<usize>],
) -> Result<Vec<Mat4>, PartError> {
    if local_matrices.len() != parents.len() {
        return Err(PartError::Hierarchy(
            "local matrix and parent table lengths differ".into(),
        ));
    }
    let count = local_matrices.len();
    let mut resolved: Vec<Option<Mat4>> = vec![None; count];
    let mut visiting = vec![false; count];
    for start in 0..count {
        if resolved[start].is_some() {
            continue;
        }
        let mut chain: Vec<usize> = Vec::new();
        let mut current = start;
        let base = loop {
            if let Some(matrix) = resolved[current] {
                break matrix;
            }
            if visiting[current] {
                return Err(PartError::Hierarchy(format!(
                    "cycle through node {current}"
                )));
            }
            visiting[current] = true;
            chain.push(current);
            match parents[current] {
                Some(parent) => {
                    if parent >= count {
                        return Err(PartError::Hierarchy(format!(
                            "node {current} has missing parent {parent}"
                        )));
                    }
                    current = parent;
                }
                None => break IDENTITY,
            }
        };
        let mut parent_world = base;
        for &node in chain.iter().rev() {
            let world = mul_mat4(&parent_world, &local_matrices[node]);
            resolved[node] = Some(world);
            parent_world = world;
        }
        for &node in &chain {
            visiting[node] = false;
        }
    }
    Ok(resolved
        .into_iter()
        .map(|matrix| matrix.unwrap_or(IDENTITY))
        .collect())
}

/// Bedrock/GeckoLib bone local matrix in block units:
/// `T(pivot / 16) * T(position / 16) * S(scale) * Rz * Ry * Rx * T(-pivot / 16)`,
/// with the Lunar `(-x, -y, +z)` rotation and pivot-X negation conventions.
pub fn geo_bone_local_matrix(
    pivot_model_units: [f32; 3],
    rotation_degrees: [f32; 3],
    position_model_units: [f32; 3],
    scale: [f32; 3],
) -> Mat4 {
    let pivot = lunar_pivot(pivot_model_units);
    let radians = lunar_rotation(rotation_degrees);
    let p = [
        pivot[0] * MODEL_SCALE,
        pivot[1] * MODEL_SCALE,
        pivot[2] * MODEL_SCALE,
    ];
    let pos = [
        position_model_units[0] * MODEL_SCALE,
        position_model_units[1] * MODEL_SCALE,
        position_model_units[2] * MODEL_SCALE,
    ];
    let m = mul_mat4(
        &translate(p[0] + pos[0], p[1] + pos[1], p[2] + pos[2]),
        &scale_matrix(scale[0], scale[1], scale[2]),
    );
    let m = mul_mat4(&m, &rotate_z_y_x(radians));
    mul_mat4(&m, &translate(-p[0], -p[1], -p[2]))
}

/// Anchor resolution by part name.
pub fn resolve_anchor_named(
    rig: &PartRig,
    part_name: &str,
    offset_model_units: [f32; 3],
) -> Result<[f32; 3], PartError> {
    let part = BodyPart::from_name(part_name)
        .ok_or_else(|| PartError::UnknownPart(part_name.to_string()))?;
    resolve_anchor(rig, part, offset_model_units)
}

/// Bone-space anchor: transform `offset_model_units` (relative to the part's
/// pivot) through the part's live matrix into a block-space offset.
pub fn resolve_anchor(
    rig: &PartRig,
    part: BodyPart,
    offset_model_units: [f32; 3],
) -> Result<[f32; 3], PartError> {
    rig.anchor_block(part, offset_model_units)
}

/// Inverse of [`resolve_anchor`]: block-space offset to model units in the
/// part's bone space.
pub fn bone_space_offset(
    rig: &PartRig,
    part: BodyPart,
    block_offset: [f32; 3],
) -> Result<[f32; 3], PartError> {
    rig.bone_space_offset(part, block_offset)
}

/// Normal of a quad from corner winding (`(c1 - c0) x (c2 - c0)`), normalized.
/// Degenerate quads fall back to `+Z`.
pub fn quad_normal(corners: &[[f32; 3]; 4]) -> [f32; 3] {
    let e1 = [
        corners[1][0] - corners[0][0],
        corners[1][1] - corners[0][1],
        corners[1][2] - corners[0][2],
    ];
    let e2 = [
        corners[2][0] - corners[0][0],
        corners[2][1] - corners[0][1],
        corners[2][2] - corners[0][2],
    ];
    normalize3([
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ])
}

/// A posed quad after its body-part matrix has been applied, in block units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartQuad {
    pub part: BodyPart,
    /// Index of the source bone in [`GeoModel::bones`].
    pub bone: usize,
    /// Four transformed corners (block units).
    pub corners: [[f32; 3]; 4],
    /// Unit normal transformed by the inverse-transpose normal matrix.
    pub normal: [f32; 3],
    /// Signed UV rect in texture pixels.
    pub uv: [f32; 4],
}

impl PartQuad {
    /// Alias for [`Self::corners`].
    pub fn positions(&self) -> &[[f32; 3]; 4] {
        &self.corners
    }
}

/// Map posed cubes into named body parts and apply each visible part's matrix.
/// Cubes whose bone name does not resolve to a part are skipped; see
/// [`transform_posed_model_with_default`] to attach them to a fallback part.
pub fn transform_posed_model(
    posed: &PosedModel,
    model: &GeoModel,
    rig: &PartRig,
) -> Result<Vec<PartQuad>, PartError> {
    transform_posed_model_with_default(posed, model, rig, None)
}

/// [`transform_posed_model`] with a fallback part for unbounded/unrecognised
/// bone names (for example a single-part cosmetic attached to `HEAD`).
pub fn transform_posed_model_with_default(
    posed: &PosedModel,
    model: &GeoModel,
    rig: &PartRig,
    default_part: Option<BodyPart>,
) -> Result<Vec<PartQuad>, PartError> {
    let matrices = rig.matrices()?;
    let mut out = Vec::new();
    for cube in &posed.cubes {
        let Some(bone) = model.bones.get(cube.bone) else {
            continue;
        };
        let part = match BodyPart::from_bone_name(&bone.name).or(default_part) {
            Some(part) => part,
            None => continue,
        };
        if !rig.is_visible(part) {
            continue;
        }
        let matrix = &matrices[part.index()];
        let normals = normal_matrix(matrix).unwrap_or(IDENTITY_3);
        for quad in &cube.quads {
            out.push(transform_quad(part, cube.bone, quad, matrix, &normals));
        }
    }
    Ok(out)
}

fn transform_quad(
    part: BodyPart,
    bone: usize,
    quad: &GeoQuad,
    matrix: &Mat4,
    normals: &Mat3,
) -> PartQuad {
    let mut corners = [[0.0f32; 3]; 4];
    for (slot, corner) in corners.iter_mut().zip(quad.corners.iter()) {
        *slot = transform_point(matrix, *corner);
    }
    let normal = normalize3(transform_normal(normals, quad_normal(&quad.corners)));
    PartQuad {
        part,
        bone,
        corners,
        normal,
        uv: quad.uv,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gecko::{evaluate_pose, GeoQuad, PosedCube, PosedModel};
    use crate::molang::MolangContext;

    fn assert_close(a: [f32; 3], b: [f32; 3], eps: f32) {
        for axis in 0..3 {
            assert!(
                (a[axis] - b[axis]).abs() <= eps,
                "expected {b:?}, got {a:?} (axis {axis})"
            );
        }
    }

    fn assert_matrix_close(a: &Mat4, b: &Mat4, eps: f32) {
        for row in 0..4 {
            for col in 0..4 {
                assert!(
                    (a[row][col] - b[row][col]).abs() <= eps,
                    "row {row} col {col}: expected {}, got {}",
                    b[row][col],
                    a[row][col]
                );
            }
        }
    }

    #[test]
    fn pivot_translation_and_rotation_addition() {
        let mut part = ModelPart::new(BodyPart::RightArm);
        assert_eq!(part.pivot(), [-5.0, 2.0, 0.0]);
        // Identity angles: pure pivot translation in block units.
        let matrix = part.local_matrix();
        assert_close(transform_point(&matrix, [0.0, 0.0, 0.0]), [-5.0 / 16.0, 2.0 / 16.0, 0.0], 1e-6);
        // Rotations are applied about the part origin after the pivot translation.
        part.rotate_angle_z = std::f32::consts::FRAC_PI_2;
        let matrix = part.local_matrix();
        assert_close(
            transform_point(&matrix, [0.25, 0.0, 0.0]),
            [-5.0 / 16.0, 2.0 / 16.0 + 0.25, 0.0],
            1e-6,
        );
    }

    #[test]
    fn known_simple_rotation_matrices() {
        let mut part = ModelPart::new(BodyPart::Head);
        part.set_pivot([0.0, 8.0, 0.0]);
        part.set_rotate_angle_x(std::f32::consts::FRAC_PI_2);
        let m = part.local_matrix();
        // Rx(90): +Y -> +Z, +Z -> -Y, pivot translation in blocks.
        assert_close(transform_point(&m, [0.0, 0.0, 1.0]), [0.0, -0.5, 0.0], 1e-6);
        assert_close(transform_point(&m, [0.0, 1.0, 0.0]), [0.0, 0.5, 1.0], 1e-6);

        let mut part = ModelPart::new(BodyPart::Body);
        part.set_pivot([1.0, 2.0, 3.0]);
        part.set_rotate_angle_y(std::f32::consts::FRAC_PI_2);
        let m = part.local_matrix();
        // Ry(90): +Z -> +X, +X -> -Z.
        assert_close(transform_point(&m, [0.0, 0.0, 1.0]), [1.0 / 16.0 + 1.0, 2.0 / 16.0, 3.0 / 16.0], 1e-6);
        assert_close(transform_point(&m, [1.0, 0.0, 0.0]), [1.0 / 16.0, 2.0 / 16.0, 3.0 / 16.0 - 1.0], 1e-6);

        let mut part = ModelPart::new(BodyPart::Body);
        part.set_pivot([0.0, 0.0, 0.0]);
        part.set_rotate_angle_z(std::f32::consts::FRAC_PI_2);
        let m = part.local_matrix();
        // Rz(90): +X -> +Y, +Y -> -X.
        assert_close(transform_point(&m, [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0], 1e-6);
        assert_close(transform_point(&m, [0.0, 1.0, 0.0]), [-1.0, 0.0, 0.0], 1e-6);
    }

    #[test]
    fn rotation_order_is_z_then_y_then_x() {
        let degrees = [30.0f32, 40.0, 50.0];
        let mut part = ModelPart::new(BodyPart::Body);
        part.set_pivot([0.0, 0.0, 0.0]);
        part.set_rotation([degrees[0].to_radians(), degrees[1].to_radians(), degrees[2].to_radians()]);
        let expected = rotate_z_y_x([degrees[0].to_radians(), degrees[1].to_radians(), degrees[2].to_radians()]);
        assert_matrix_close(&part.local_matrix(), &expected, 1e-6);
        // X is applied first: apply Rx, then Ry, then Rz.
        let point = [0.3f32, -0.7, 1.1];
        let stepwise = transform_point(
            &rotate_z(degrees[2].to_radians()),
            transform_point(
                &rotate_y(degrees[1].to_radians()),
                transform_point(&rotate_x(degrees[0].to_radians()), point),
            ),
        );
        assert_close(transform_point(&part.local_matrix(), point), stepwise, 1e-6);
    }

    #[test]
    fn apply_transformations_and_scale_post_multiplies() {
        let mut rig = PartRig::new();
        rig.head.set_rotate_angle_y(0.5);
        let mut matrix = translate(1.0, 2.0, 3.0);
        rig.head.apply_transformations_and_scale(&mut matrix);
        let expected = mul_mat4(&translate(1.0, 2.0, 3.0), &rig.head.local_matrix());
        assert_matrix_close(&matrix, &expected, 1e-6);
        assert_eq!(rig.head.rotate_point_x(4.0).pivot_x, 4.0);
        assert_eq!(rig.head.rotate_angle_y(), 0.5);
        assert!(rig.head.is_visible());
        rig.head.set_visible(false);
        assert!(!rig.head.is_visible());
    }

    #[test]
    fn part_accessors_expose_lunar_state() {
        let mut part = ModelPart::new(BodyPart::LeftLeg);
        part.rotate_point_x(3.0).rotate_point_y(4.5).rotate_point_z(-1.5);
        assert_eq!((part.pivot_x(), part.pivot_y(), part.pivot_z()), (3.0, 4.5, -1.5));
        part.set_rotate_angle_x(0.1).set_rotate_angle_y(0.2).set_rotate_angle_z(0.3);
        assert_eq!(part.rotate_angle_x(), 0.1);
        assert_eq!(part.rotate_angle_y(), 0.2);
        assert_eq!(part.rotate_angle_z(), 0.3);
        assert_eq!(BodyPart::from_name("bipedRightArm"), Some(BodyPart::RightArm));
        assert_eq!(BodyPart::from_name("low_body"), Some(BodyPart::Body));
        assert_eq!(BodyPart::from_attached_bone("SHOULDER"), Some(BodyPart::Body));
        assert_eq!(BodyPart::from_attached_bone("NONE"), None);
        assert_eq!(BodyPart::from_attached_bone("LEFT_ARM"), Some(BodyPart::LeftArm));
    }

    #[test]
    fn hierarchy_composes_parent_chain() {
        let mut rig = PartRig::new();
        rig.body.set_rotate_angle_z(std::f32::consts::FRAC_PI_2);
        rig.head.set_rotate_angle_x(std::f32::consts::FRAC_PI_2);
        rig.headwear.set_pivot([0.0, 2.0, 0.0]);
        let matrices = rig.matrices().unwrap();
        // head = body_rotation * head_local; headwear additionally follows head.
        let expected_head = mul_mat4(&rig.body.local_matrix(), &rig.head.local_matrix());
        assert_matrix_close(&matrices[BodyPart::Head.index()], &expected_head, 1e-6);
        let expected_headwear = mul_mat4(&expected_head, &rig.headwear.local_matrix());
        assert_matrix_close(&matrices[BodyPart::Headwear.index()], &expected_headwear, 1e-6);
        // Body Rz(90) then head Rx(90): the headwear offset (0,2,0) model units
        // becomes +Z under Rx(90), then Rz(90) leaves Z unchanged -> (0,0,2/16).
        let headwear = matrices[BodyPart::Headwear.index()];
        assert_close(transform_point(&headwear, [0.0, 0.0, 0.0]), [0.0, 0.0, 0.125], 1e-6);
    }

    #[test]
    fn hierarchy_rejects_cycles_and_missing_parents() {
        let mut rig = PartRig::new();
        assert!(rig.set_parent(BodyPart::Body, Some(BodyPart::Head)).is_err());
        assert!(rig.set_parent(BodyPart::Head, Some(BodyPart::Head)).is_err());
        assert!(rig.set_parent(BodyPart::Head, None).is_ok());

        // Raw composer cases.
        assert!(compose_hierarchy(&[IDENTITY, IDENTITY], &[Some(1), Some(0)]).is_err());
        assert!(compose_hierarchy(&[IDENTITY], &[Some(3)]).is_err());
        assert!(compose_hierarchy(&[IDENTITY], &[None, None]).is_err());
    }

    #[test]
    fn compose_hierarchy_multiplies_parent_before_child() {
        let local_parent = mul_mat4(&translate(1.0, 0.0, 0.0), &rotate_z(std::f32::consts::FRAC_PI_2));
        let local_child = translate(0.0, 2.0, 0.0);
        let out = compose_hierarchy(
            &[local_parent, local_child, IDENTITY],
            &[None, Some(0), Some(0)],
        )
        .unwrap();
        // Child origin: parent rotates (0,2,0) to (-2,0,0), then translates by (1,0,0).
        assert_close(transform_point(&out[1], [0.0, 0.0, 0.0]), [-1.0, 0.0, 0.0], 1e-6);
        // Child translation axis also rotates with the parent.
        assert_close(transform_point(&out[1], [0.0, 1.0, 0.0]), [-2.0, 0.0, 0.0], 1e-6);
        assert_matrix_close(&out[2], &out[0], 1e-6);
    }

    #[test]
    fn gecko_bone_local_order_matches_pivot_rotation_translation() {
        let scale = [1.0, 2.0, 1.0];
        let position = [4.0, 0.0, 0.0];
        let m = geo_bone_local_matrix([0.0, 8.0, 0.0], [0.0, 90.0, 0.0], position, scale);
        // Pivot (0,8,0) model units -> (0,0.5,0) blocks; Bedrock Y 90 -> Lunar -90.
        // Origin of bone space: pivot + position rotated? T(p+pos) * R * T(-p) * 0.
        let p = [0.0, 0.5, 0.0];
        let pos = [4.0 / 16.0, 0.0, 0.0];
        let expected_origin = transform_point(
            &mul_mat4(
                &mul_mat4(&translate(p[0] + pos[0], p[1] + pos[1], p[2] + pos[2]), &scale_matrix(scale[0], scale[1], scale[2])),
                &rotate_z_y_x(lunar_rotation([0.0, 90.0, 0.0])),
            ),
            [-p[0], -p[1], -p[2]],
        );
        assert_close(transform_point(&m, [0.0, 0.0, 0.0]), expected_origin, 1e-6);
        // A point offset from the pivot rotates first (Rz*Ry*Rx), then scales,
        // then gets pivot + position translation.
        let local = [0.0, 0.0, 1.0];
        let point_in = [local[0] - p[0], local[1] - p[1], local[2] - p[2]];
        let rotated = transform_point(&rotate_z_y_x(lunar_rotation([0.0, 90.0, 0.0])), point_in);
        let scaled = [rotated[0] * scale[0], rotated[1] * scale[1], rotated[2] * scale[2]];
        let expected = [scaled[0] + p[0] + pos[0], scaled[1] + p[1] + pos[1], scaled[2] + p[2] + pos[2]];
        assert_close(transform_point(&m, local), expected, 1e-5);
    }

    #[test]
    fn anchor_math_at_several_rotations() {
        let rig = PartRig::new();
        // Head at origin: 4 model units up -> 0.25 blocks up.
        assert_close(resolve_anchor(&rig, BodyPart::Head, [0.0, 4.0, 0.0]).unwrap(), [0.0, 0.25, 0.0], 1e-6);
        // Right arm default pivot (-5, 2, 0): zero offset lands on the pivot in blocks.
        assert_close(
            resolve_anchor(&rig, BodyPart::RightArm, [0.0, 0.0, 0.0]).unwrap(),
            [-5.0 / 16.0, 2.0 / 16.0, 0.0],
            1e-6,
        );
        // Named lookup accepts Lunar attached-bone names.
        assert_close(
            resolve_anchor_named(&rig, "SHOULDER", [0.0, 0.0, 0.0]).unwrap(),
            [0.0, 0.0, 0.0],
            1e-6,
        );

        let mut rig = PartRig::new();
        rig.right_arm.set_rotate_angle_x(std::f32::consts::FRAC_PI_2);
        // +Y local offset rotates to +Z around the pivot.
        assert_close(
            resolve_anchor(&rig, BodyPart::RightArm, [0.0, 4.0, 0.0]).unwrap(),
            [-5.0 / 16.0, 2.0 / 16.0, 0.25],
            1e-6,
        );

        let mut rig = PartRig::new();
        rig.head.set_rotate_angle_y(std::f32::consts::FRAC_PI_2);
        // Ry(90): local +Z -> +X, local +X -> -Z.
        assert_close(resolve_anchor(&rig, BodyPart::Head, [0.0, 0.0, 4.0]).unwrap(), [0.25, 0.0, 0.0], 1e-6);
        assert_close(resolve_anchor(&rig, BodyPart::Head, [4.0, 0.0, 0.0]).unwrap(), [0.0, 0.0, -0.25], 1e-6);

        let mut rig = PartRig::new();
        rig.left_leg.set_rotate_angle_z(std::f32::consts::FRAC_PI_2);
        // Left leg pivot (1.9, 12, 0), local +Y rotates to -X.
        assert_close(
            resolve_anchor(&rig, BodyPart::LeftLeg, [0.0, 4.0, 0.0]).unwrap(),
            [1.9 / 16.0 - 0.25, 12.0 / 16.0, 0.0],
            1e-6,
        );

        // Names inside the hierarchy follow parent rotations too.
        let mut rig = PartRig::new();
        rig.body.set_rotate_angle_y(std::f32::consts::FRAC_PI_2);
        // Head is a child of body; its local +Z offset rotates with the body.
        assert_close(resolve_anchor(&rig, BodyPart::Head, [0.0, 0.0, 4.0]).unwrap(), [0.25, 0.0, 0.0], 1e-6);
    }

    #[test]
    fn anchor_round_trip_through_inverse() {
        let mut rig = PartRig::new();
        rig.right_arm.set_rotate_angle_z(0.7);
        rig.right_arm.set_rotate_angle_x(-0.4);
        rig.head.set_rotate_angle_y(1.1);
        let cases = [
            (BodyPart::Head, [3.0, -2.0, 5.5]),
            (BodyPart::RightArm, [0.5, 7.0, -1.25]),
            (BodyPart::LeftLeg, [-4.0, 0.0, 2.0]),
        ];
        for (part, offset) in cases {
            let block = resolve_anchor(&rig, part, offset).unwrap();
            let back = bone_space_offset(&rig, part, block).unwrap();
            assert_close(back, offset, 1e-4);
        }
    }

    #[test]
    fn matrix_inverse_is_correct() {
        let m = mul_mat4(
            &mul_mat4(&translate(1.5, -2.25, 0.75), &rotate_z(0.6)),
            &mul_mat4(&rotate_y(-0.8), &mul_mat4(&rotate_x(1.2), &scale_matrix(2.0, 0.5, 3.0))),
        );
        let inv = inverse(&m).expect("invertible");
        assert_matrix_close(&mul_mat4(&m, &inv), &IDENTITY, 1e-4);
        assert_matrix_close(&mul_mat4(&inv, &m), &IDENTITY, 1e-4);
        let point = [0.5, -1.25, 2.0];
        assert_close(transform_point(&inv, transform_point(&m, point)), point, 1e-4);

        // A pure rotation's inverse is its transpose.
        let rot = rotate_z_y_x([0.3, -0.7, 1.1]);
        let rot_inv = inverse(&rot).unwrap();
        for row in 0..3 {
            for col in 0..3 {
                assert!((rot_inv[row][col] - rot[col][row]).abs() < 1e-5);
            }
        }
        // Singular matrix fails closed.
        let singular = scale_matrix(1.0, 0.0, 1.0);
        assert!(inverse(&singular).is_none());
        let nan = [[f32::NAN; 4]; 4];
        assert!(inverse(&nan).is_none());
    }

    #[test]
    fn normal_matrix_handles_nonuniform_scale() {
        let m = mul_mat4(&rotate_z(0.5), &scale_matrix(2.0, 1.0, 1.0));
        let n = normal_matrix(&m).unwrap();
        // Tangent (1, 1, 0) is perpendicular to normal (1, -1, 0) before transform.
        let tangent = [1.0f32, 1.0, 0.0];
        let normal = [1.0f32, -1.0, 0.0];
        let t2 = transform_vector(&m, tangent);
        let n2 = transform_normal(&n, normal);
        let dot = t2[0] * n2[0] + t2[1] * n2[1] + t2[2] * n2[2];
        assert!(dot.abs() < 1e-5, "dot = {dot}");
        // Pure rotation leaves normals rotated by the same rotation.
        let rot = rotate_y(0.9);
        let n_rot = normal_matrix(&rot).unwrap();
        assert_close(
            normalize3(transform_normal(&n_rot, [0.0, 0.0, 1.0])),
            transform_vector(&rot, [0.0, 0.0, 1.0]),
            1e-5,
        );
    }

    fn test_geo() -> GeoModel {
        let json = r#"{
            "format_version": "1.12.0",
            "minecraft:geometry": [{
                "description": {"identifier": "geometry.parts", "texture_width": 16, "texture_height": 16},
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
        crate::gecko::parse_geo(json).unwrap()
    }

    #[test]
    fn posed_cubes_map_to_parts_and_apply_matrix() {
        let model = test_geo();
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        let mut rig = PartRig::new();
        rig.head.set_rotate_angle_x(std::f32::consts::FRAC_PI_2);
        let quads = transform_posed_model(&posed, &model, &rig).unwrap();
        assert!(!quads.is_empty());
        assert_eq!(quads.iter().filter(|q| q.part == BodyPart::Head).count(), 6);
        assert_eq!(quads.iter().filter(|q| q.part == BodyPart::Body).count(), 6);
        for quad in &quads {
            let magnitude = (quad.normal[0] * quad.normal[0]
                + quad.normal[1] * quad.normal[1]
                + quad.normal[2] * quad.normal[2])
                .sqrt();
            assert!((magnitude - 1.0).abs() < 1e-4, "{:?}", quad.normal);
        }
        // Head quad transforms through T(0) * Rx(90): original y (0..4/16) maps to z.
        let head_quad = quads
            .iter()
            .find(|q| q.part == BodyPart::Head && q.uv[3] > 0.0)
            .unwrap();
        let max_z = head_quad
            .corners
            .iter()
            .map(|c| c[2])
            .fold(f32::MIN, f32::max);
        assert!((max_z - 0.25).abs() < 1e-4, "{:?}", head_quad.corners);
    }

    #[test]
    fn visibility_filters_posed_parts() {
        let model = test_geo();
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        let mut rig = PartRig::new();
        rig.head.set_visible(false);
        let quads = transform_posed_model(&posed, &model, &rig).unwrap();
        assert_eq!(quads.len(), 6);
        assert!(quads.iter().all(|q| q.part == BodyPart::Body));

        rig.head.set_visible(true);
        rig.body.set_visible(false);
        let quads = transform_posed_model(&posed, &model, &rig).unwrap();
        assert_eq!(quads.len(), 6);
        assert!(quads.iter().all(|q| q.part == BodyPart::Head));

        rig.head.set_visible(false);
        assert!(transform_posed_model(&posed, &model, &rig).unwrap().is_empty());
    }

    #[test]
    fn fallback_part_maps_unrecognised_bones() {
        let json = r#"{
            "format_version": "1.12.0",
            "minecraft:geometry": [{
                "description": {"texture_width": 16, "texture_height": 16},
                "bones": [{"name": "mystery", "cubes": [
                    {"origin": [0, 0, 0], "size": [1, 1, 1], "uv": [0, 0]}
                ]}]
            }]
        }"#;
        let model = crate::gecko::parse_geo(json).unwrap();
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        let rig = PartRig::new();
        assert!(transform_posed_model(&posed, &model, &rig).unwrap().is_empty());
        let quads = transform_posed_model_with_default(&posed, &model, &rig, Some(BodyPart::Head)).unwrap();
        assert_eq!(quads.len(), 6);
        assert!(quads.iter().all(|q| q.part == BodyPart::Head));
    }

    #[test]
    fn quad_normal_follows_winding_and_handles_degenerate() {
        let up_face = [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        assert_close(quad_normal(&up_face), [0.0, 1.0, 0.0], 1e-6);
        let degenerate = [[0.0; 3]; 4];
        assert_eq!(quad_normal(&degenerate), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn transform_quad_matches_manual_matrix_and_normal() {
        let quad = GeoQuad {
            corners: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            uv: [0.0, 0.0, 16.0, 16.0],
        };
        let posed = PosedModel {
            texture_width: 16.0,
            texture_height: 16.0,
            cubes: vec![PosedCube { bone: 0, quads: vec![quad] }],
        };
        let model = test_geo();
        let mut rig = PartRig::new();
        rig.head.set_rotate_angle_z(std::f32::consts::FRAC_PI_2);
        let quads = transform_posed_model(&posed, &model, &rig).unwrap();
        assert_eq!(quads.len(), 1);
        let head = rig.matrix(BodyPart::Head).unwrap();
        let expected0 = transform_point(&head, [0.0, 0.0, 0.0]);
        let expected1 = transform_point(&head, [1.0, 0.0, 0.0]);
        assert_close(quads[0].corners[0], expected0, 1e-6);
        assert_close(quads[0].corners[1], expected1, 1e-5);
        // Winding normal +Z rotated 90 deg about Z stays +Z.
        assert_close(quads[0].normal, [0.0, 0.0, 1.0], 1e-5);
        assert_eq!(quads[0].positions(), &quads[0].corners);
    }
}
