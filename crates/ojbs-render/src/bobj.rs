//! Parser for Lunar's `.bobj` emote models.
//!
//! `.bobj` is mchorse's `io_export_bobj` Blender add-on format: a Wavefront OBJ
//! (geometry records `v`, `vt`, `vn`, `f`, `o`, `g`, `usemtl`) with animation
//! records appended:
//!
//! ```text
//! an <animation name>                 starts an animation
//! ao <actor name>                     selects an actor (bone) in that animation
//! ag <location|rotation|scale> <axis>  selects the channel later keyframes go to
//! kf <time> <value> [BEZIER <h1> <h2> <h3> <h4> | LINEAR | CONSTANT | ...]
//! ```
//!
//! Findings from the 271 real files cached under
//! `%USERPROFILE%\.lunarclient\textures\assets\lunar\emotes\models` (54.7 MB,
//! all ASCII with LF endings):
//!
//! - Geometry indices are **file-global**: an `o` block may reference vertices
//!   declared in an earlier block (verified in `props.bobj`). Each [`BobjMesh`]
//!   therefore receives its own arrays holding the vertices its faces actually
//!   use, with the indices remapped to that local array.
//! - `kf` lines always carry seven fields after the keyword, even for `LINEAR`
//!   and `CONSTANT`: `time value interpolation h1 h2 h3 h4`. Interpolations seen:
//!   `BEZIER` 766,085, `LINEAR` 2,448, `CONSTANT` 240 and `SINE` 50. Unknown
//!   interpolation keywords are treated as linear (the handles are still kept).
//! - `ag` groups seen are only `location`, `rotation` and `scale`, each with
//!   axis `0..=2`.
//! - Keyframe times can be negative (102 lines) and reach roughly 695 ticks.
//!   Ticks are 1/20 s in the game, but this parser keeps raw values.
//! - Extra records appear and are deliberately skipped: `vw <bone> <weight>`
//!   (vertex weights), `o_arm Armature`, `arm_name`, `arm_action` and
//!   `arm_bone` (armature metadata). There are no `s`, `mtllib` or `g` lines in
//!   the cached files; `g` and `usemtl` are supported anyway.
//! - `an` names repeat only twice inside `actions.bobj`; animations are kept in
//!   file order rather than merged by name.
//!
//! Everything is bounded and fail-closed: oversized files, absurd indices,
//! non-finite numbers and malformed records return a typed [`BobjError`]
//! instead of panicking.
//!
//! Caps are enforced at the narrowest container that matches the real data:
//! [`MAX_VERTICES`] per position/uv/normal array and [`MAX_FACES`] as a
//! triangle total for the model, [`MAX_ANIMATIONS`] for the model,
//! [`MAX_ACTORS`] per animation and [`MAX_KEYFRAMES`] per actor (the largest
//! real file has 239,053 keyframes, but only 3,189 for one actor).

use std::collections::HashMap;
use std::path::Path;

/// Maximum BOBJ source size in bytes.
pub const MAX_BOBJ_BYTES: usize = 64 * 1024 * 1024;
/// Maximum positions, texture coordinates or normals stored by one model.
pub const MAX_VERTICES: usize = 2_000_000;
/// Maximum triangles stored by one model.
pub const MAX_FACES: usize = 2_000_000;
/// Maximum animations in one model.
pub const MAX_ANIMATIONS: usize = 512;
/// Maximum actors in one animation.
pub const MAX_ACTORS: usize = 1024;
/// Maximum keyframes on one actor.
pub const MAX_KEYFRAMES: usize = 100_000;

/// Why a BOBJ could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BobjError {
    /// The source is bigger than [`MAX_BOBJ_BYTES`].
    TooLarge(usize),
    /// A container hit its cap; the name is the capped thing.
    TooManyElements(&'static str),
    /// A record could not be understood.
    Malformed { line: usize, reason: String },
}

impl std::fmt::Display for BobjError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "bobj is {n} bytes (limit {MAX_BOBJ_BYTES})"),
            Self::TooManyElements(what) => write!(f, "too many {what}"),
            Self::Malformed { line, reason } => write!(f, "line {line}: {reason}"),
        }
    }
}

impl std::error::Error for BobjError {}

/// One triangle, with indices local to its [`BobjMesh`] arrays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BobjFace {
    pub positions: [u32; 3],
    pub uvs: [Option<u32>; 3],
    pub normals: [Option<u32>; 3],
}

/// A named sub-model (`o`/`g` block), self-contained for rendering.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BobjMesh {
    pub name: String,
    /// Last `usemtl` seen for this mesh, if any.
    pub material: Option<String>,
    pub vertices: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub normals: Vec<[f32; 3]>,
    pub faces: Vec<BobjFace>,
}

/// Keyframe interpolation as written in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolation {
    Linear,
    Bezier,
    Constant,
}

/// The `ag` channel a keyframe belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Location,
    Rotation,
    Scale,
    /// A group name this parser does not know; the name itself is dropped.
    Unknown,
}

impl Default for GroupKind {
    fn default() -> Self {
        Self::Unknown
    }
}

/// One `ag <group> <index>` channel selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BobjGroup {
    pub kind: GroupKind,
    pub index: u8,
}

/// One `kf` record. `time` and `value` are raw file values (ticks, radians or
/// blocks depending on the channel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BobjKeyframe {
    pub time: f32,
    pub value: f32,
    pub interpolation: Interpolation,
    /// Bezier control values (`h1 h2 h3 h4`); zero when the file omitted them.
    pub handles: [f32; 4],
    /// Channel this keyframe belongs to. The `kf` line itself does not carry it,
    /// so it is inherited from the preceding `ag` record.
    pub group: BobjGroup,
}

/// One animated bone/object (`ao`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BobjActor {
    pub name: String,
    pub keyframes: Vec<BobjKeyframe>,
}

/// One `an` block.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BobjAnimation {
    pub name: String,
    pub actors: Vec<BobjActor>,
}

/// A parsed `.bobj`: geometry meshes plus animation tracks, in file order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BobjModel {
    pub meshes: Vec<BobjMesh>,
    pub animations: Vec<BobjAnimation>,
}

/// Names of every animation, in file order.
pub fn animation_names(model: &BobjModel) -> impl Iterator<Item = &str> {
    model.animations.iter().map(|animation| animation.name.as_str())
}

/// Names of every actor in one animation, in file order.
pub fn actor_names(animation: &BobjAnimation) -> impl Iterator<Item = &str> {
    animation.actors.iter().map(|actor| actor.name.as_str())
}

/// Sample an actor's keyframe list at `time`, in the actor's own units.
///
/// The list is treated as one track: the segment between the last keyframe at or
/// before `time` and the first one after it is interpolated linearly (a
/// `CONSTANT` segment holds its left value), and times outside the list clamp to
/// the first/last keyframe. Bezier is sampled as a straight line between the
/// stored values for now; the handles are parsed and kept for a later curve
/// evaluation. An empty actor samples as `0.0`.
///
/// In real files one actor interleaves several channels (`ag rotation 0`,
/// `rotation 1`, ...), so filter on [`BobjKeyframe::group`] first when sampling
/// a specific channel.
pub fn sample_actor(actor: &BobjActor, time: f32) -> f32 {
    let mut previous: Option<&BobjKeyframe> = None;
    let mut next: Option<&BobjKeyframe> = None;
    for keyframe in &actor.keyframes {
        if keyframe.time <= time {
            previous = Some(keyframe);
        } else {
            next = Some(keyframe);
            break;
        }
    }
    match (previous, next) {
        (Some(a), Some(b)) if b.time > a.time => {
            if a.interpolation == Interpolation::Constant {
                return a.value;
            }
            let t = (time - a.time) / (b.time - a.time);
            a.value + (b.value - a.value) * t
        }
        (Some(a), _) => a.value,
        (None, Some(b)) => b.value,
        (None, None) => 0.0,
    }
}

fn malformed(line: usize, reason: impl Into<String>) -> BobjError {
    BobjError::Malformed {
        line,
        reason: reason.into(),
    }
}

/// Parse one number, rejecting non-finite values so untrusted text cannot put
/// NaN or infinity into a model.
fn number(token: &str, line: usize) -> Result<f32, BobjError> {
    let value: f32 = token
        .parse()
        .map_err(|_| malformed(line, format!("bad number {token:?}")))?;
    if !value.is_finite() {
        return Err(malformed(line, format!("non-finite number {token:?}")));
    }
    Ok(value)
}

fn resolve_index(text: &str, available: usize, line: usize) -> Result<u32, BobjError> {
    let index: i64 = text
        .parse()
        .map_err(|_| malformed(line, format!("bad index {text:?}")))?;
    if index == 0 {
        return Err(malformed(line, "index 0 is not valid in OBJ"));
    }
    let resolved = if index > 0 {
        index - 1
    } else {
        available as i64 + index
    };
    if resolved < 0 || resolved >= available as i64 {
        return Err(malformed(
            line,
            format!("index {index} out of range ({available} defined)"),
        ));
    }
    Ok(resolved as u32)
}

fn parse_face_vertex(
    token: &str,
    positions: usize,
    uvs: usize,
    normals: usize,
    line: usize,
) -> Result<(u32, Option<u32>, Option<u32>), BobjError> {
    let mut parts = token.split('/');
    let position = parts
        .next()
        .filter(|part| !part.is_empty())
        .ok_or_else(|| malformed(line, "face vertex missing position index"))?;
    let position = resolve_index(position, positions, line)?;
    let uv = match parts.next() {
        Some(text) if !text.is_empty() => Some(resolve_index(text, uvs, line)?),
        _ => None,
    };
    let normal = match parts.next() {
        Some(text) if !text.is_empty() => Some(resolve_index(text, normals, line)?),
        _ => None,
    };
    Ok((position, uv, normal))
}

/// Append `source[index]` to `into` unless it is already there, and return the
/// local index. `None` means `index` did not exist in `source`.
fn remap<T: Copy>(
    map: &mut HashMap<u32, u32>,
    into: &mut Vec<T>,
    source: &[T],
    index: u32,
) -> Option<u32> {
    if let Some(&local) = map.get(&index) {
        return Some(local);
    }
    let value = *source.get(index as usize)?;
    let local = into.len() as u32;
    into.push(value);
    map.insert(index, local);
    Some(local)
}

struct MeshBuilder {
    mesh: BobjMesh,
    positions: HashMap<u32, u32>,
    uvs: HashMap<u32, u32>,
    normals: HashMap<u32, u32>,
    triangles: usize,
}

impl MeshBuilder {
    fn new(name: String, material: Option<String>) -> Self {
        Self {
            mesh: BobjMesh {
                name,
                material,
                ..BobjMesh::default()
            },
            positions: HashMap::new(),
            uvs: HashMap::new(),
            normals: HashMap::new(),
            triangles: 0,
        }
    }

    fn is_empty(&self) -> bool {
        self.mesh.faces.is_empty()
    }
}

fn group_kind(name: &str) -> GroupKind {
    if name.eq_ignore_ascii_case("location") {
        GroupKind::Location
    } else if name.eq_ignore_ascii_case("rotation") {
        GroupKind::Rotation
    } else if name.eq_ignore_ascii_case("scale") {
        GroupKind::Scale
    } else {
        GroupKind::Unknown
    }
}

/// Parse a `.bobj` from text.
///
/// `o` and `g` start meshes, `usemtl` attaches a material to the current mesh,
/// `f` polygons are fan-triangulated, and unknown records are skipped.
pub fn parse_bobj(text: &str) -> Result<BobjModel, BobjError> {
    if text.len() > MAX_BOBJ_BYTES {
        return Err(BobjError::TooLarge(text.len()));
    }

    let mut model = BobjModel::default();
    let mut global_positions: Vec<[f32; 3]> = Vec::new();
    let mut global_uvs: Vec<[f32; 2]> = Vec::new();
    let mut global_normals: Vec<[f32; 3]> = Vec::new();

    let mut mesh: Option<MeshBuilder> = None;
    let mut pending_name = String::new();
    let mut pending_material: Option<String> = None;
    let mut triangles = 0usize;

    let mut animation: Option<usize> = None;
    let mut actor: Option<usize> = None;
    let mut group = BobjGroup::default();

    for (offset, raw) in text.lines().enumerate() {
        let line = offset + 1;
        let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        // `#` starts a comment everywhere; real names never contain one.
        let content = raw.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let keyword = content.split_whitespace().next().unwrap_or("");
        let rest = content[keyword.len()..].trim();

        match keyword {
            "v" | "vn" | "vt" => {
                let width = if keyword == "vt" { 2 } else { 3 };
                let mut values = [0.0f32; 3];
                let mut tokens = rest.split_whitespace();
                for slot in values.iter_mut().take(width) {
                    let Some(token) = tokens.next() else {
                        return Err(malformed(
                            line,
                            format!("{keyword} needs {width} coordinates"),
                        ));
                    };
                    *slot = number(token, line)?;
                }
                match keyword {
                    "v" => {
                        if global_positions.len() >= MAX_VERTICES {
                            return Err(BobjError::TooManyElements("vertices"));
                        }
                        global_positions.push([values[0], values[1], values[2]]);
                    }
                    "vn" => {
                        if global_normals.len() >= MAX_VERTICES {
                            return Err(BobjError::TooManyElements("normals"));
                        }
                        global_normals.push(values);
                    }
                    _ => {
                        if global_uvs.len() >= MAX_VERTICES {
                            return Err(BobjError::TooManyElements("texture coordinates"));
                        }
                        global_uvs.push([values[0], values[1]]);
                    }
                }
            }
            "f" => {
                let mut face: Vec<(u32, Option<u32>, Option<u32>)> = Vec::new();
                for token in rest.split_whitespace() {
                    face.push(parse_face_vertex(
                        token,
                        global_positions.len(),
                        global_uvs.len(),
                        global_normals.len(),
                        line,
                    )?);
                }
                if face.len() < 3 {
                    return Err(malformed(
                        line,
                        format!("face has {} vertices", face.len()),
                    ));
                }
                if mesh.is_none() {
                    mesh = Some(MeshBuilder::new(
                        std::mem::take(&mut pending_name),
                        pending_material.take(),
                    ));
                }
                let builder = mesh.as_mut().expect("mesh was just created");
                for i in 1..face.len() - 1 {
                    if triangles >= MAX_FACES {
                        return Err(BobjError::TooManyElements("faces"));
                    }
                    let corners = [face[0], face[i], face[i + 1]];
                    let mut triangle = BobjFace::default();
                    for (slot, corner) in corners.into_iter().enumerate() {
                        triangle.positions[slot] = remap(
                            &mut builder.positions,
                            &mut builder.mesh.vertices,
                            &global_positions,
                            corner.0,
                        )
                        .ok_or_else(|| malformed(line, "position index out of range"))?;
                        if let Some(index) = corner.1 {
                            triangle.uvs[slot] = Some(
                                remap(
                                    &mut builder.uvs,
                                    &mut builder.mesh.uvs,
                                    &global_uvs,
                                    index,
                                )
                                .ok_or_else(|| malformed(line, "uv index out of range"))?,
                            );
                        }
                        if let Some(index) = corner.2 {
                            triangle.normals[slot] = Some(
                                remap(
                                    &mut builder.normals,
                                    &mut builder.mesh.normals,
                                    &global_normals,
                                    index,
                                )
                                .ok_or_else(|| malformed(line, "normal index out of range"))?,
                            );
                        }
                    }
                    builder.mesh.faces.push(triangle);
                    builder.triangles += 1;
                    triangles += 1;
                }
            }
            "o" | "g" => {
                if let Some(builder) = mesh.take() {
                    if !builder.is_empty() {
                        model.meshes.push(builder.mesh);
                    }
                }
                pending_name = rest.to_string();
            }
            "usemtl" => match mesh.as_mut() {
                Some(builder) => builder.mesh.material = Some(rest.to_string()),
                None => pending_material = Some(rest.to_string()),
            },
            "an" => {
                if rest.is_empty() {
                    return Err(malformed(line, "animation name missing"));
                }
                if model.animations.len() >= MAX_ANIMATIONS {
                    return Err(BobjError::TooManyElements("animations"));
                }
                model.animations.push(BobjAnimation {
                    name: rest.to_string(),
                    actors: Vec::new(),
                });
                animation = Some(model.animations.len() - 1);
                actor = None;
                group = BobjGroup::default();
            }
            "ao" => {
                if rest.is_empty() {
                    return Err(malformed(line, "actor name missing"));
                }
                let Some(animation_index) = animation else {
                    return Err(malformed(line, "actor outside animation"));
                };
                let animation = &mut model.animations[animation_index];
                let index = match animation.actors.iter().position(|a| a.name == rest) {
                    Some(index) => index,
                    None => {
                        if animation.actors.len() >= MAX_ACTORS {
                            return Err(BobjError::TooManyElements("actors"));
                        }
                        animation.actors.push(BobjActor {
                            name: rest.to_string(),
                            keyframes: Vec::new(),
                        });
                        animation.actors.len() - 1
                    }
                };
                actor = Some(index);
            }
            "ag" => {
                let mut tokens = rest.split_whitespace();
                let Some(kind) = tokens.next() else {
                    return Err(malformed(line, "ag needs a group and an index"));
                };
                let Some(index) = tokens.next() else {
                    return Err(malformed(line, "ag needs a group and an index"));
                };
                let index: u8 = index
                    .parse()
                    .map_err(|_| malformed(line, format!("bad group index {index:?}")))?;
                if actor.is_none() {
                    return Err(malformed(line, "group outside actor"));
                }
                group = BobjGroup {
                    kind: group_kind(kind),
                    index,
                };
            }
            "kf" => {
                let (Some(animation_index), Some(actor_index)) = (animation, actor) else {
                    return Err(malformed(line, "keyframe outside actor"));
                };
                let mut tokens = rest.split_whitespace();
                let Some(token) = tokens.next() else {
                    return Err(malformed(line, "kf needs a time and a value"));
                };
                let time = number(token, line)?;
                let Some(token) = tokens.next() else {
                    return Err(malformed(line, "kf needs a time and a value"));
                };
                let value = number(token, line)?;
                let mut interpolation = Interpolation::Linear;
                let mut needs_handles = false;
                match tokens.next() {
                    Some(kind) if kind.eq_ignore_ascii_case("BEZIER") => {
                        interpolation = Interpolation::Bezier;
                        needs_handles = true;
                    }
                    Some(kind) if kind.eq_ignore_ascii_case("CONSTANT") => {
                        interpolation = Interpolation::Constant;
                    }
                    // LINEAR and unknown keywords (SINE in real files) sample linearly.
                    _ => {}
                }
                let mut handles = [0.0f32; 4];
                let mut parsed = 0;
                for slot in &mut handles {
                    let Some(token) = tokens.next() else { break };
                    *slot = number(token, line)?;
                    parsed += 1;
                }
                if needs_handles && parsed < 4 {
                    return Err(malformed(line, "BEZIER keyframe needs four handles"));
                }
                let actor = &mut model.animations[animation_index].actors[actor_index];
                if actor.keyframes.len() >= MAX_KEYFRAMES {
                    return Err(BobjError::TooManyElements("keyframes"));
                }
                actor.keyframes.push(BobjKeyframe {
                    time,
                    value,
                    interpolation,
                    handles,
                    group,
                });
            }
            // `vw`, `o_arm`, `arm_*`, `s`, `mtllib` and anything unknown.
            _ => {}
        }
    }

    if let Some(builder) = mesh.take() {
        if !builder.is_empty() {
            model.meshes.push(builder.mesh);
        }
    }
    Ok(model)
}

/// Load and parse a `.bobj` file from disk.
///
/// Invalid UTF-8 is decoded lossily rather than rejected; the size cap is
/// checked on the raw bytes before parsing.
pub fn load_bobj(path: &Path) -> Result<BobjModel, BobjError> {
    let bytes = std::fs::read(path).map_err(|error| malformed(0, error.to_string()))?;
    if bytes.len() > MAX_BOBJ_BYTES {
        return Err(BobjError::TooLarge(bytes.len()));
    }
    let text = String::from_utf8_lossy(&bytes);
    parse_bobj(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# Blender v2.79 (sub 0) BOBJ keyframes: 'sample.blend'
# Animation data
o Cube
o_arm Armature
v 0 0 0
vw bone_a 1.0
v 1 0 0
v 1 1 0
v 0 1 0
vt 0 0
vt 1 0
vt 1 1
vt 0 1
vn 0 0 1
usemtl skin
f 1/1/1 2/2/1 3/3/1
f -4/1/1 -2/3/1 -1/4/1
f 1//1 2//1 3//1
f 1 2 3 4
s off
an walk
ao body
ag rotation 0
kf 0 0.0 BEZIER -1 0 1 0
kf 10 1.0 LINEAR
ao head
ag location 1
kf 5 0.5 CONSTANT
an idle
ao body
ag rotation 0
kf 0 0.25 SINE 0 0 1 1
";

    #[test]
    fn parses_geometry_and_animations() {
        let model = parse_bobj(SAMPLE).unwrap();
        assert_eq!(model.meshes.len(), 1);
        let mesh = &model.meshes[0];
        assert_eq!(mesh.name, "Cube");
        assert_eq!(mesh.material.as_deref(), Some("skin"));
        // Four positions are referenced, the quad's fan adds one more triangle.
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.uvs.len(), 4);
        assert_eq!(mesh.normals.len(), 1);
        assert_eq!(mesh.faces.len(), 5);
        assert_eq!(mesh.faces[0].positions, [0, 1, 2]);
        // Negative indices resolve globally (-4 -2 -1 -> 0 2 3), then remap locally.
        assert_eq!(mesh.faces[1].positions, [0, 2, 3]);
        assert_eq!(mesh.faces[2].uvs, [None, None, None]);

        assert_eq!(
            animation_names(&model).collect::<Vec<_>>(),
            vec!["walk", "idle"]
        );
        let walk = &model.animations[0];
        assert_eq!(
            actor_names(walk).collect::<Vec<_>>(),
            vec!["body", "head"]
        );
        let body = &walk.actors[0];
        assert_eq!(body.keyframes.len(), 2);
        assert_eq!(body.keyframes[0].interpolation, Interpolation::Bezier);
        assert_eq!(body.keyframes[0].handles, [-1.0, 0.0, 1.0, 0.0]);
        assert_eq!(body.keyframes[1].interpolation, Interpolation::Linear);
        assert_eq!(body.keyframes[1].handles, [0.0; 4]);
        assert_eq!(body.keyframes[0].group.kind, GroupKind::Rotation);
        assert_eq!(walk.actors[1].keyframes[0].group.kind, GroupKind::Location);
        assert_eq!(walk.actors[1].keyframes[0].group.index, 1);
        // SINE is kept as a linear keyframe but its handles survive.
        let idle = &model.animations[1];
        assert_eq!(idle.actors[0].keyframes[0].interpolation, Interpolation::Linear);
        assert_eq!(idle.actors[0].keyframes[0].handles, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn rejects_malformed_lines() {
        assert!(matches!(
            parse_bobj("v 1 2\n"),
            Err(BobjError::Malformed { line: 1, .. })
        ));
        assert!(matches!(
            parse_bobj("v 0 0 0\nf 4 1 2\n"),
            Err(BobjError::Malformed { .. })
        ));
        assert!(matches!(
            parse_bobj("v NaN 0 0\n"),
            Err(BobjError::Malformed { .. })
        ));
        assert!(matches!(
            parse_bobj("kf 0 0 LINEAR\n"),
            Err(BobjError::Malformed { .. })
        ));
        assert!(matches!(
            parse_bobj("an\n"),
            Err(BobjError::Malformed { .. })
        ));
        assert!(matches!(
            parse_bobj("an a\nkf 0 0\n"),
            Err(BobjError::Malformed { .. })
        ));
        assert!(matches!(
            parse_bobj("an a\nao b\nag rotation 0\nkf 0 0 BEZIER 1 2\n"),
            Err(BobjError::Malformed { .. })
        ));
        assert!(matches!(
            parse_bobj("f 0 1 2\n"),
            Err(BobjError::Malformed { .. })
        ));
    }

    #[test]
    fn enforces_caps() {
        assert!(matches!(
            parse_bobj(&"#".repeat(MAX_BOBJ_BYTES + 1)),
            Err(BobjError::TooLarge(_))
        ));

        let mut text = String::new();
        for index in 0..=MAX_ANIMATIONS {
            text.push_str(&format!("an a{index}\n"));
        }
        assert_eq!(
            parse_bobj(&text),
            Err(BobjError::TooManyElements("animations"))
        );

        let mut text = String::from("an a\n");
        for index in 0..=MAX_ACTORS {
            text.push_str(&format!("ao a{index}\n"));
        }
        assert_eq!(parse_bobj(&text), Err(BobjError::TooManyElements("actors")));

        let mut text = String::from("an a\nao b\n");
        for _ in 0..=MAX_KEYFRAMES {
            text.push_str("kf 0 0 LINEAR\n");
        }
        assert_eq!(
            parse_bobj(&text),
            Err(BobjError::TooManyElements("keyframes"))
        );

        let text = "v 0 0 0\n".repeat(MAX_VERTICES + 1);
        assert_eq!(
            parse_bobj(&text),
            Err(BobjError::TooManyElements("vertices"))
        );

        let mut text = String::from("v 0 0 0\nv 0 0 0\nv 0 0 0\n");
        text.push_str(&"f 1 1 1\n".repeat(MAX_FACES + 1));
        assert_eq!(parse_bobj(&text), Err(BobjError::TooManyElements("faces")));
    }

    fn kf(time: f32, value: f32) -> BobjKeyframe {
        BobjKeyframe {
            time,
            value,
            interpolation: Interpolation::Linear,
            handles: [0.0; 4],
            group: BobjGroup::default(),
        }
    }

    #[test]
    fn samples_actor_linearly() {
        let actor = BobjActor {
            name: "a".into(),
            keyframes: vec![kf(0.0, 0.0), kf(10.0, 1.0), kf(20.0, 0.0)],
        };
        assert_eq!(sample_actor(&actor, -5.0), 0.0);
        assert_eq!(sample_actor(&actor, 0.0), 0.0);
        assert!((sample_actor(&actor, 5.0) - 0.5).abs() < 1e-6);
        assert_eq!(sample_actor(&actor, 10.0), 1.0);
        assert!((sample_actor(&actor, 15.0) - 0.5).abs() < 1e-6);
        assert_eq!(sample_actor(&actor, 20.0), 0.0);
        assert_eq!(sample_actor(&actor, 25.0), 0.0);

        let mut hold = actor.clone();
        hold.keyframes[0].interpolation = Interpolation::Constant;
        assert_eq!(sample_actor(&hold, 5.0), 0.0);

        assert_eq!(sample_actor(&BobjActor::default(), 3.0), 0.0);
    }

    #[test]
    fn local_lunar_bobjs_parse_when_present() {
        let Some(home) = std::env::var_os("USERPROFILE") else {
            return;
        };
        let root = Path::new(&home)
            .join(".lunarclient")
            .join("textures")
            .join("assets")
            .join("lunar")
            .join("emotes")
            .join("models");
        if !root.exists() {
            return;
        }
        let mut files = 0usize;
        let mut animations = 0usize;
        let mut actors = 0usize;
        let mut keyframes = 0usize;
        let mut meshes = 0usize;
        let mut faces = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|extension| extension.to_str()) != Some("bobj") {
                    continue;
                }
                files += 1;
                match load_bobj(&path) {
                    Ok(model) => {
                        animations += model.animations.len();
                        actors += model
                            .animations
                            .iter()
                            .map(|animation| animation.actors.len())
                            .sum::<usize>();
                        keyframes += model
                            .animations
                            .iter()
                            .flat_map(|animation| &animation.actors)
                            .map(|actor| actor.keyframes.len())
                            .sum::<usize>();
                        meshes += model.meshes.len();
                        faces += model
                            .meshes
                            .iter()
                            .map(|mesh| mesh.faces.len())
                            .sum::<usize>();
                    }
                    Err(error) => panic!("bobj scan: {} failed: {error}", path.display()),
                }
            }
        }
        eprintln!(
            "bobj scan: files={files} animations={animations} actors={actors} \
             keyframes={keyframes} meshes={meshes} faces={faces}"
        );
    }
}
