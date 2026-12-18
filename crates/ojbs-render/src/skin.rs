//! Lunar `vw` skin weights and 4-influence CPU skinning.
//!
//! `.bobj` files carry per-vertex influences as `vw <bone> <weight>` records that
//! follow their `v` line. The installed client (`research/51` §2.1-2.4,
//! `research/62` §2.2) finalises each vertex when the next `v` (or EOF) arrives:
//!
//! - influences with `factor < 0.05` are dropped,
//! - if what remains sums to less than `1.0`, the remainder is added to the
//!   **last** influence,
//! - flattening keeps `min(influences, 4)` lanes; a lane whose bone does not
//!   resolve gets weight `0` and bone index `-1`, and unused lanes stay at
//!   `(-1, -1)` like the `Arrays.fill(..., -1)` upstream.
//!
//! Skinning is the same CPU formula: `p' = sum w_i * (M_i * p)` with the
//! translation column included, `n' = sum w_i * (M_i.xyz * n)` without it and
//! **no** normal renormalisation; the result keeps a homogeneous `w` and is
//! divided only when emitted. A vertex with no usable influence passes through
//! unchanged. The inverse-transpose normal matrix is a separate draw-time step
//! ([`normal_matrix`]).
//!
//! Hostile input fails closed: malformed records are a typed [`SkinError`],
//! non-finite numbers are rejected, and a bone index that is negative or past
//! the palette is skipped instead of panicking. Container growth is capped by
//! the input text itself (one influence per `vw` token), so there is no
//! unbounded path.

use std::collections::HashMap;
use std::fmt;

/// Lanes a flattened vertex keeps (`MAX_INFLUENCES` in the port notes).
pub const MAX_INFLUENCES: usize = 4;
/// Influences below this weight are dropped when a vertex is finalised.
pub const MIN_WEIGHT: f32 = 0.05;

/// Why weight records could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinError {
    /// A `vw`/`v` record could not be understood.
    Malformed { line: usize, reason: String },
}

impl fmt::Display for SkinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { line, reason } => write!(f, "line {line}: {reason}"),
        }
    }
}

impl std::error::Error for SkinError {}

fn malformed(line: usize, reason: impl Into<String>) -> SkinError {
    SkinError::Malformed {
        line,
        reason: reason.into(),
    }
}

/// One named influence as written in the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NamedInfluence {
    pub bone: String,
    pub weight: f32,
}

/// Parse the `v`/`vw` records of a `.bobj` into one influence list per vertex.
///
/// Every `v` line opens a new vertex, every `vw` line appends to the most recent
/// one (a `vw` before any `v` is an error), and `weight == 0` records are
/// ignored exactly like the source. Other records are skipped; this parser only
/// owns weights, geometry is [`crate::bobj`]'s job.
pub fn parse_weights(text: &str) -> Result<Vec<Vec<NamedInfluence>>, SkinError> {
    let mut vertices: Vec<Vec<NamedInfluence>> = Vec::new();
    for (offset, raw) in text.lines().enumerate() {
        let line = offset + 1;
        let content = raw.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let mut tokens = content.split_whitespace();
        let keyword = tokens.next().unwrap_or("");
        match keyword {
            "v" => vertices.push(Vec::new()),
            "vw" => {
                let Some(bone) = tokens.next() else {
                    return Err(malformed(line, "vw needs a bone name and a weight"));
                };
                let Some(token) = tokens.next() else {
                    return Err(malformed(line, "vw needs a bone name and a weight"));
                };
                let weight: f32 = token
                    .parse()
                    .map_err(|_| malformed(line, format!("bad weight {token:?}")))?;
                if !weight.is_finite() {
                    return Err(malformed(line, format!("non-finite weight {token:?}")));
                }
                if weight != 0.0 {
                    let vertex = vertices
                        .last_mut()
                        .ok_or_else(|| malformed(line, "vw before any v"))?;
                    vertex.push(NamedInfluence {
                        bone: bone.to_string(),
                        weight,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(vertices)
}

/// Apply the installed client's finalisation: drop `< 0.05`, then push a
/// missing remainder onto the last influence so the weights sum to one when
/// any influence survives.
///
/// A `NaN` weight is dropped (it fails `>= MIN_WEIGHT`); the source's
/// `factor < 0.05` test would keep it, but a NaN weight would poison every
/// skinned vertex, so this parser refuses it at the boundary instead.
pub fn finalize_weights(mut influences: Vec<NamedInfluence>) -> Vec<NamedInfluence> {
    influences.retain(|influence| influence.weight >= MIN_WEIGHT);
    if let Some(last) = influences.len().checked_sub(1) {
        let sum: f32 = influences.iter().map(|influence| influence.weight).sum();
        if sum < 1.0 {
            influences[last].weight += 1.0 - sum;
        }
    }
    influences
}

/// One flattened vertex: four weight/bone lanes.
///
/// Unused lanes are `(-1, -1)`, mirroring the source's `Arrays.fill(..., -1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkinInfluences {
    pub weights: [f32; MAX_INFLUENCES],
    pub bones: [i32; MAX_INFLUENCES],
}

impl Default for SkinInfluences {
    fn default() -> Self {
        Self {
            weights: [-1.0; MAX_INFLUENCES],
            bones: [-1; MAX_INFLUENCES],
        }
    }
}

impl SkinInfluences {
    /// True when no lane carries a usable influence (all weights `<= 0`).
    pub fn is_empty(&self) -> bool {
        !self.weights.iter().any(|weight| *weight > 0.0)
    }
}

/// Flatten finalised influences into four lanes, resolving bone names.
///
/// Only the first four influences are kept. An unresolved bone writes weight
/// `0` and index `-1` (never a panic).
pub fn flatten_influences(
    influences: &[NamedInfluence],
    resolve: impl Fn(&str) -> Option<i32>,
) -> SkinInfluences {
    let mut flat = SkinInfluences::default();
    for (lane, influence) in influences.iter().take(MAX_INFLUENCES).enumerate() {
        match resolve(&influence.bone) {
            Some(index) => {
                flat.weights[lane] = influence.weight;
                flat.bones[lane] = index;
            }
            None => {
                flat.weights[lane] = 0.0;
                flat.bones[lane] = -1;
            }
        }
    }
    flat
}

/// Convenience: parse, finalise and flatten every vertex in one pass.
pub fn parse_skin(
    text: &str,
    resolve: impl Fn(&str) -> Option<i32>,
) -> Result<Vec<SkinInfluences>, SkinError> {
    let vertices = parse_weights(text)?;
    Ok(vertices
        .into_iter()
        .map(|influences| flatten_influences(&finalize_weights(influences), &resolve))
        .collect())
}

fn bone_matrix(bone: i32, matrices: &[[[f32; 4]; 4]]) -> Option<&[[f32; 4]; 4]> {
    let index = usize::try_from(bone).ok()?;
    matrices.get(index)
}

/// Skin one position with up to four influences.
///
/// Each lane with `weight > 0` and a valid bone index adds
/// `w * (M * (x, y, z, 1))`; the accumulated homogeneous `w` divides the
/// result (a zero `w` is treated as one). No usable lane returns `position`.
pub fn skin_position(
    position: [f32; 3],
    influences: SkinInfluences,
    matrices: &[[[f32; 4]; 4]],
) -> [f32; 3] {
    let mut acc = [0.0f32; 4];
    let mut any = false;
    for lane in 0..MAX_INFLUENCES {
        let weight = influences.weights[lane];
        if !(weight > 0.0) {
            continue;
        }
        let Some(m) = bone_matrix(influences.bones[lane], matrices) else {
            continue;
        };
        let [x, y, z] = position;
        for (row, slot) in acc.iter_mut().enumerate() {
            *slot += (m[row][0] * x + m[row][1] * y + m[row][2] * z + m[row][3]) * weight;
        }
        any = true;
    }
    if !any {
        return position;
    }
    let w = if acc[3] != 0.0 { acc[3] } else { 1.0 };
    [acc[0] / w, acc[1] / w, acc[2] / w]
}

/// Skin one normal with up to four influences, without the translation column
/// and without renormalising (the source leaves the length as-is).
pub fn skin_normal(
    normal: [f32; 3],
    influences: SkinInfluences,
    matrices: &[[[f32; 4]; 4]],
) -> [f32; 3] {
    let mut acc = [0.0f32; 3];
    let mut any = false;
    for lane in 0..MAX_INFLUENCES {
        let weight = influences.weights[lane];
        if !(weight > 0.0) {
            continue;
        }
        let Some(m) = bone_matrix(influences.bones[lane], matrices) else {
            continue;
        };
        let [x, y, z] = normal;
        for (row, slot) in acc.iter_mut().enumerate() {
            *slot += (m[row][0] * x + m[row][1] * y + m[row][2] * z) * weight;
        }
        any = true;
    }
    if any {
        acc
    } else {
        normal
    }
}

/// Inverse-transpose of a 4x4's rotation/scale block (`pxydlsfroxrpyq.jxyuqoslylpitd`).
///
/// The upper-left 3x3 is inverted and transposed so normals survive non-uniform
/// scale. A singular or non-finite block returns `None` (the source catches
/// `SingularMatrixException` and skips the draw).
pub fn normal_matrix(matrix: &[[f32; 4]; 4]) -> Option<[[f32; 3]; 3]> {
    let a = matrix[0][0];
    let b = matrix[0][1];
    let c = matrix[0][2];
    let d = matrix[1][0];
    let e = matrix[1][1];
    let f = matrix[1][2];
    let g = matrix[2][0];
    let h = matrix[2][1];
    let i = matrix[2][2];
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if !det.is_finite() || det.abs() <= f32::MIN_POSITIVE {
        return None;
    }
    let inv_det = 1.0 / det;
    // inverse = adjugate / det; then transpose.
    let inverse = [
        [(e * i - f * h) * inv_det, (c * h - b * i) * inv_det, (b * f - c * e) * inv_det],
        [(f * g - d * i) * inv_det, (a * i - c * g) * inv_det, (c * d - a * f) * inv_det],
        [(d * h - e * g) * inv_det, (b * g - a * h) * inv_det, (a * e - b * d) * inv_det],
    ];
    let transpose = [
        [inverse[0][0], inverse[1][0], inverse[2][0]],
        [inverse[0][1], inverse[1][1], inverse[2][1]],
        [inverse[0][2], inverse[1][2], inverse[2][2]],
    ];
    if transpose.iter().flatten().all(|value| value.is_finite()) {
        Some(transpose)
    } else {
        None
    }
}

/// A packed identity key for one mesh corner: float bits of the attributes
/// followed by four `(weight bits, bone index)` lanes.
///
/// `attributes` is `[x, y, z, 1]` for positions and `[nx, ny, nz, 0]` for
/// normals; shorter slices are padded with zero, so the layout is the source's
/// packed int list (`jqsmjrtubqyrhh`) with a fixed stride.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VertexKey {
    pub attributes: [u32; 4],
    pub lanes: [(u32, i32); MAX_INFLUENCES],
}

fn float_bits(value: f32) -> u32 {
    // Java's floatToIntBits canonicalises NaN; Rust's to_bits does not.
    if value.is_nan() {
        f32::NAN.to_bits()
    } else {
        value.to_bits()
    }
}

impl VertexKey {
    pub fn new(attributes: &[f32], influences: SkinInfluences) -> Self {
        let mut packed = [0u32; 4];
        for (slot, value) in packed.iter_mut().zip(attributes.iter().take(4)) {
            *slot = float_bits(*value);
        }
        let mut lanes = [(0u32, -1i32); MAX_INFLUENCES];
        for lane in 0..MAX_INFLUENCES {
            lanes[lane] = (
                float_bits(influences.weights[lane]),
                influences.bones[lane],
            );
        }
        Self {
            attributes: packed,
            lanes,
        }
    }
}

/// One corner of a triangle before deduplication.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub influences: SkinInfluences,
}

/// Unique vertex order plus corner-to-unique maps for positions and normals.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deduped {
    pub position_keys: Vec<VertexKey>,
    pub corner_to_position: Vec<u32>,
    pub normal_keys: Vec<VertexKey>,
    pub corner_to_normal: Vec<u32>,
}

fn intern(key: VertexKey, keys: &mut Vec<VertexKey>, map: &mut HashMap<VertexKey, u32>) -> u32 {
    if let Some(&index) = map.get(&key) {
        return index;
    }
    let index = keys.len() as u32;
    keys.push(key);
    map.insert(key, index);
    index
}

/// Deduplicate corners by the packed position key and the packed normal key,
/// keeping first-seen order (the two maps of `aiynrulfjurwtg$iumrtxxqgwuvbe`).
///
/// Position attributes use stride four (`x, y, z, 1`), normal attributes stride
/// three (`x, y, z`); both include the four weight/bone lanes in the key, so two
/// corners at the same coordinate with different influences stay distinct.
pub fn dedupe(corners: &[Corner]) -> Deduped {
    let mut result = Deduped::default();
    let mut position_map: HashMap<VertexKey, u32> = HashMap::new();
    let mut normal_map: HashMap<VertexKey, u32> = HashMap::new();
    for corner in corners {
        let [x, y, z] = corner.position;
        let position_key = VertexKey::new(&[x, y, z, 1.0], corner.influences);
        let [nx, ny, nz] = corner.normal;
        let normal_key = VertexKey::new(&[nx, ny, nz], corner.influences);
        let position = intern(position_key, &mut result.position_keys, &mut position_map);
        let normal = intern(normal_key, &mut result.normal_keys, &mut normal_map);
        result.corner_to_position.push(position);
        result.corner_to_normal.push(normal);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    fn translation(x: f32, y: f32, z: f32) -> [[f32; 4]; 4] {
        let mut m = IDENTITY;
        m[0][3] = x;
        m[1][3] = y;
        m[2][3] = z;
        m
    }

    fn scale(x: f32, y: f32, z: f32) -> [[f32; 4]; 4] {
        let mut m = IDENTITY;
        m[0][0] = x;
        m[1][1] = y;
        m[2][2] = z;
        m
    }

    fn influence(bone: &str, weight: f32) -> NamedInfluence {
        NamedInfluence {
            bone: bone.to_string(),
            weight,
        }
    }

    #[test]
    fn parses_vw_per_vertex_and_skips_zero() {
        let text = "\
v 0 0 0
vw arm 0.5
vw body 0.5
v 1 0 0
vw head 0.0
v 2 0 0
";
        let vertices = parse_weights(text).unwrap();
        assert_eq!(vertices.len(), 3);
        assert_eq!(
            vertices[0],
            vec![influence("arm", 0.5), influence("body", 0.5)]
        );
        assert!(vertices[1].is_empty(), "zero weight is ignored");
        assert!(vertices[2].is_empty());

        assert!(matches!(
            parse_weights("vw arm 1\n"),
            Err(SkinError::Malformed { line: 1, .. })
        ));
        assert!(matches!(
            parse_weights("v 0 0 0\nvw arm\n"),
            Err(SkinError::Malformed { line: 2, .. })
        ));
        assert!(matches!(
            parse_weights("v 0 0 0\nvw arm NaN\n"),
            Err(SkinError::Malformed { .. })
        ));
    }

    #[test]
    fn drops_tiny_weights_and_moves_remainder_to_last() {
        let finalized = finalize_weights(vec![
            influence("a", 0.049),
            influence("b", 0.3),
            influence("c", 0.4),
        ]);
        assert_eq!(finalized.len(), 2);
        assert_eq!(finalized[0].bone, "b");
        assert_eq!(finalized[1].bone, "c");
        assert!((finalized[1].weight - 0.7).abs() < 1e-6, "last gets the 0.3 remainder");

        // Already summing to one: untouched.
        let exact = finalize_weights(vec![influence("a", 0.25), influence("b", 0.75)]);
        assert_eq!(exact[1].weight, 0.75);

        // Over one: untouched, no negative remainder.
        let over = finalize_weights(vec![influence("a", 0.8), influence("b", 0.8)]);
        assert_eq!(over[1].weight, 0.8);

        // Everything dropped: empty, and a NaN never survives.
        assert!(finalize_weights(vec![influence("a", 0.01)]).is_empty());
        assert!(finalize_weights(vec![influence("a", f32::NAN)]).is_empty());
    }

    #[test]
    fn flattens_four_lanes_with_minus_one_defaults() {
        let resolve = |name: &str| match name {
            "b0" => Some(0),
            "b1" => Some(1),
            "b2" => Some(2),
            "b3" => Some(3),
            "b4" => Some(4),
            _ => None,
        };
        let influences = vec![
            influence("b0", 0.1),
            influence("missing", 0.2),
            influence("b2", 0.3),
            influence("b3", 0.4),
            influence("b4", 0.5),
        ];
        let flat = flatten_influences(&influences, resolve);
        assert_eq!(flat.weights, [0.1, 0.0, 0.3, 0.4]);
        assert_eq!(flat.bones, [0, -1, 2, 3]);
        assert!(!flat.is_empty());

        let empty = flatten_influences(&[], resolve);
        assert_eq!(empty, SkinInfluences::default());
        assert_eq!(empty.bones, [-1; 4]);
        assert!(empty.is_empty());
    }

    #[test]
    fn parse_skin_end_to_end() {
        let text = "\
v 0 0 0
vw a 0.2
vw b 0.2
v 1 0 0
vw c 1.0
";
        let resolve = |name: &str| match name {
            "a" => Some(4),
            "b" => Some(9),
            _ => None,
        };
        let skins = parse_skin(text, resolve).unwrap();
        assert_eq!(skins.len(), 2);
        // 0.4 total -> the last influence absorbs the 0.6 remainder.
        assert_eq!(skins[0].bones, [4, 9, -1, -1]);
        assert!((skins[0].weights[0] - 0.2).abs() < 1e-6);
        assert!((skins[0].weights[1] - 0.8).abs() < 1e-6);
        // Unknown bone: weight zero, index -1.
        assert_eq!(skins[1].weights, [0.0, -1.0, -1.0, -1.0]);
        assert_eq!(skins[1].bones, [-1; 4]);
    }

    fn one(bone: i32, weight: f32) -> SkinInfluences {
        let mut flat = SkinInfluences::default();
        flat.weights[0] = weight;
        flat.bones[0] = bone;
        flat
    }

    #[test]
    fn skins_positions_with_homogeneous_divide() {
        let palette = [translation(1.0, 2.0, 3.0), IDENTITY];
        assert_eq!(
            skin_position([0.5, -1.0, 2.0], one(0, 1.0), &palette),
            [1.5, 1.0, 5.0]
        );
        // Two influences at half weight average the two transforms.
        let mut two = one(0, 0.5);
        two.weights[1] = 0.5;
        two.bones[1] = 1;
        assert_eq!(
            skin_position([0.0, 0.0, 0.0], two, &palette),
            [0.5, 1.0, 1.5]
        );

        // Homogeneous divide: a matrix whose last row yields w = 2.
        let mut projective = IDENTITY;
        projective[3][3] = 2.0;
        assert_eq!(
            skin_position([2.0, 4.0, 6.0], one(0, 1.0), &[projective]),
            [1.0, 2.0, 3.0]
        );

        // No usable lane (bad bone, zero weight) passes through.
        assert_eq!(
            skin_position([1.0, 2.0, 3.0], one(-1, 1.0), &palette),
            [1.0, 2.0, 3.0]
        );
        assert_eq!(
            skin_position([1.0, 2.0, 3.0], one(0, 0.0), &palette),
            [1.0, 2.0, 3.0]
        );
        assert_eq!(
            skin_position([1.0, 2.0, 3.0], one(7, 1.0), &palette),
            [1.0, 2.0, 3.0]
        );
        // NaN weight is not > 0, so it is skipped, never propagated.
        assert_eq!(
            skin_position([1.0, 2.0, 3.0], one(0, f32::NAN), &palette),
            [1.0, 2.0, 3.0]
        );
    }

    #[test]
    fn skins_normals_without_translation_or_renormalizing() {
        let palette = [translation(10.0, 10.0, 10.0), scale(2.0, 2.0, 2.0)];
        // Translation never touches a normal.
        assert_eq!(
            skin_normal([0.0, 1.0, 0.0], one(0, 1.0), &palette),
            [0.0, 1.0, 0.0]
        );
        // Scaling doubles the length and it is kept doubled.
        let scaled = skin_normal([1.0, 0.0, 0.0], one(1, 1.0), &palette);
        assert_eq!(scaled, [2.0, 0.0, 0.0]);
        assert!((scaled[0] - 2.0).abs() < 1e-6);
        // No lane: passthrough.
        assert_eq!(
            skin_normal([0.0, 0.0, 1.0], one(-1, 1.0), &palette),
            [0.0, 0.0, 1.0]
        );
    }

    #[test]
    fn normal_matrix_is_inverse_transpose() {
        let m = scale(2.0, 4.0, 8.0);
        let n = normal_matrix(&m).unwrap();
        assert!((n[0][0] - 0.5).abs() < 1e-6);
        assert!((n[1][1] - 0.25).abs() < 1e-6);
        assert!((n[2][2] - 0.125).abs() < 1e-6);
        // Translating does not change the normal matrix.
        assert_eq!(normal_matrix(&translation(5.0, 6.0, 7.0)).unwrap(), normal_matrix(&IDENTITY).unwrap());
        assert_eq!(normal_matrix(&IDENTITY).unwrap(), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        // Singular -> None instead of NaN.
        assert_eq!(normal_matrix(&scale(1.0, 0.0, 1.0)), None);
        let mut nan = IDENTITY;
        nan[0][0] = f32::NAN;
        assert_eq!(normal_matrix(&nan), None);
    }

    #[test]
    fn dedupes_by_attribute_and_influence_bits() {
        let a = SkinInfluences::default();
        let mut b = SkinInfluences::default();
        b.weights[0] = 1.0;
        b.bones[0] = 3;
        let corners = [
            Corner { position: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], influences: a },
            Corner { position: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], influences: a },
            Corner { position: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], influences: a },
            Corner { position: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], influences: b },
            Corner { position: [0.0, 0.0, 0.0], normal: [0.0, 1.0, 0.0], influences: a },
        ];
        let deduped = dedupe(&corners);
        assert_eq!(deduped.corner_to_position, vec![0, 1, 0, 2, 0]);
        assert_eq!(deduped.position_keys.len(), 3, "same coordinate, different weights stays distinct");
        assert_eq!(deduped.corner_to_normal, vec![0, 0, 0, 1, 2]);
        assert_eq!(deduped.normal_keys.len(), 3);
        // Position key includes the homogeneous 1 in the fourth slot.
        assert_eq!(deduped.position_keys[0].attributes[3], 1.0f32.to_bits());
        assert_eq!(deduped.normal_keys[0].attributes[3], 0.0f32.to_bits());
    }

    #[test]
    fn nan_attribute_bits_are_canonical() {
        let left = VertexKey::new(&[f32::NAN], SkinInfluences::default());
        let right = VertexKey::new(&[f32::from_bits(0x7fc0_1234)], SkinInfluences::default());
        assert_eq!(left, right);
    }
}
