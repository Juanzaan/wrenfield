//! Minimal Wavefront OBJ loader for Lunar's cached `.obj` cosmetic models
//! (Blender 2.93 exports: `v`, `vt`, `vn`, `f`, `o`, `g`, `usemtl`, `s`, `mtllib`).
//!
//! Faces are triangulated by fan; negative (relative) indices are resolved against the
//! counts seen so far; groups are kept so the caller can attach materials. Everything is
//! bounded and fail-closed: oversized files, absurd index values and malformed lines return
//! a typed error instead of panicking.

use std::collections::BTreeMap;
/// Maximum OBJ source size in bytes (real Lunar hat/bodywear models are tens of KiB).
pub const MAX_OBJ_BYTES: usize = 16 * 1024 * 1024;
/// Maximum vertices, texture coordinates, normals or triangles in one model.
pub const MAX_OBJ_ELEMENTS: usize = 1_000_000;

/// Why an OBJ could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjError {
    TooLarge(usize),
    TooManyElements(&'static str),
    BadIndex { line: usize, index: i64, available: usize },
    Malformed { line: usize, reason: String },
    NoGeometry,
}

impl std::fmt::Display for ObjError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "obj is {n} bytes (limit {MAX_OBJ_BYTES})"),
            Self::TooManyElements(what) => {
                write!(f, "too many {what} (limit {MAX_OBJ_ELEMENTS})")
            }
            Self::BadIndex { line, index, available } => write!(
                f,
                "line {line}: index {index} out of range ({available} defined)"
            ),
            Self::Malformed { line, reason } => write!(f, "line {line}: {reason}"),
            Self::NoGeometry => write!(f, "obj has no faces"),
        }
    }
}

impl std::error::Error for ObjError {}

/// One triangle with resolved vertex/uv/normal indices.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ObjTriangle {
    pub positions: [u32; 3],
    pub uvs: [Option<u32>; 3],
    pub normals: [Option<u32>; 3],
}

/// Triangles sharing one material name (from `usemtl`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObjGroup {
    pub name: String,
    pub material: Option<String>,
    pub triangles: Vec<ObjTriangle>,
}

/// A parsed OBJ: positions/uvs/normals in file order plus material groups.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObjModel {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub normals: Vec<[f32; 3]>,
    /// Material libraries named by `mtllib`, in file order.
    pub material_libraries: Vec<String>,
    pub groups: Vec<ObjGroup>,
}

impl ObjModel {
    pub fn triangle_count(&self) -> usize {
        self.groups.iter().map(|g| g.triangles.len()).sum()
    }
}

fn resolve(index: i64, available: usize, line: usize) -> Result<u32, ObjError> {
    if index == 0 {
        return Err(ObjError::Malformed {
            line,
            reason: "index 0 is not valid in OBJ".into(),
        });
    }
    let resolved = if index > 0 {
        index - 1
    } else {
        available as i64 + index
    };
    if resolved < 0 || resolved >= available as i64 {
        return Err(ObjError::BadIndex {
            line,
            index,
            available,
        });
    }
    Ok(resolved as u32)
}

fn parse_face_vertex(
    token: &str,
    model: &ObjModel,
    line: usize,
) -> Result<(u32, Option<u32>, Option<u32>), ObjError> {
    let mut parts = token.split('/');
    let position = parts
        .next()
        .filter(|p| !p.is_empty())
        .ok_or_else(|| ObjError::Malformed {
            line,
            reason: "face vertex missing position index".into(),
        })?;
    let position: i64 = position.parse().map_err(|_| ObjError::Malformed {
        line,
        reason: format!("bad position index {position:?}"),
    })?;
    let uv = match parts.next() {
        Some(text) if !text.is_empty() => {
            let index: i64 = text.parse().map_err(|_| ObjError::Malformed {
                line,
                reason: format!("bad uv index {text:?}"),
            })?;
            Some(resolve(index, model.uvs.len(), line)?)
        }
        _ => None,
    };
    let normal = match parts.next() {
        Some(text) if !text.is_empty() => {
            let index: i64 = text.parse().map_err(|_| ObjError::Malformed {
                line,
                reason: format!("bad normal index {text:?}"),
            })?;
            Some(resolve(index, model.normals.len(), line)?)
        }
        _ => None,
    };
    Ok((resolve(position, model.positions.len(), line)?, uv, normal))
}

/// Parse an OBJ from text.
pub fn parse_obj(text: &str) -> Result<ObjModel, ObjError> {
    if text.len() > MAX_OBJ_BYTES {
        return Err(ObjError::TooLarge(text.len()));
    }
    let mut model = ObjModel::default();
    for (line_no, raw) in text.lines().enumerate() {
        let line = line_no + 1;
        let raw = raw.split('#').next().unwrap_or("").trim();
        if raw.is_empty() {
            continue;
        }
        let mut parts = raw.split_whitespace();
        let Some(keyword) = parts.next() else { continue };
        match keyword {
            "v" | "vn" => {
                let mut values = [0.0f32; 3];
                for (slot, text) in values.iter_mut().zip(parts) {
                    *slot = text.parse().map_err(|_| ObjError::Malformed {
                        line,
                        reason: format!("bad number {text:?}"),
                    })?;
                }
                if keyword == "v" {
                    if model.positions.len() >= MAX_OBJ_ELEMENTS {
                        return Err(ObjError::TooManyElements("vertices"));
                    }
                    model.positions.push(values);
                } else {
                    if model.normals.len() >= MAX_OBJ_ELEMENTS {
                        return Err(ObjError::TooManyElements("normals"));
                    }
                    model.normals.push(values);
                }
            }
            "vt" => {
                let mut values = [0.0f32; 2];
                for (slot, text) in values.iter_mut().zip(parts) {
                    *slot = text.parse().map_err(|_| ObjError::Malformed {
                        line,
                        reason: format!("bad number {text:?}"),
                    })?;
                }
                if model.uvs.len() >= MAX_OBJ_ELEMENTS {
                    return Err(ObjError::TooManyElements("texture coordinates"));
                }
                model.uvs.push(values);
            }
            "f" => {
                let face: Vec<(u32, Option<u32>, Option<u32>)> = parts
                    .map(|token| parse_face_vertex(token, &model, line))
                    .collect::<Result<_, _>>()?;
                if face.len() < 3 {
                    return Err(ObjError::Malformed {
                        line,
                        reason: format!("face has {} vertices", face.len()),
                    });
                }
                if model.groups.is_empty() {
                    model.groups.push(ObjGroup::default());
                }
                let group_index = model.groups.len() - 1;
                for i in 1..face.len() - 1 {
                    if model.triangle_count() >= MAX_OBJ_ELEMENTS {
                        return Err(ObjError::TooManyElements("triangles"));
                    }
                    let (a, b, c) = (face[0], face[i], face[i + 1]);
                    model.groups[group_index].triangles.push(ObjTriangle {
                        positions: [a.0, b.0, c.0],
                        uvs: [a.1, b.1, c.1],
                        normals: [a.2, b.2, c.2],
                    });
                }
            }
            "o" | "g" => {
                let name: String = parts.collect::<Vec<_>>().join(" ");
                model.groups.push(ObjGroup {
                    name: if name.is_empty() {
                        format!("group{}", model.groups.len())
                    } else {
                        name
                    },
                    material: model.groups.last().and_then(|g| g.material.clone()),
                    triangles: Vec::new(),
                });
            }
            "usemtl" => {
                let material: String = parts.collect::<Vec<_>>().join(" ");
                match model.groups.last_mut() {
                    Some(group) if group.triangles.is_empty() => group.material = Some(material),
                    _ => model.groups.push(ObjGroup {
                        name: String::new(),
                        material: Some(material),
                        triangles: Vec::new(),
                    }),
                }
            }
            "mtllib" => model.material_libraries.extend(parts.map(str::to_string)),
            // `s` (smoothing) and anything unknown are ignored deliberately.
            _ => {}
        }
    }
    if model.triangle_count() == 0 {
        return Err(ObjError::NoGeometry);
    }
    Ok(model)
}

/// Load and parse an OBJ file from disk.
pub fn load_obj(path: &std::path::Path) -> Result<ObjModel, ObjError> {
    let text = std::fs::read_to_string(path).map_err(|e| ObjError::Malformed {
        line: 0,
        reason: e.to_string(),
    })?;
    parse_obj(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: &str = "\
# cube
mtllib cube.mtl
o Cube
v -1 -1 -1
v 1 -1 -1
v 1 1 -1
v -1 1 -1
vt 0 0
vt 1 0
vt 1 1
usemtl Red
f 1/1 2/2 3/3
f 1/1 2/2 3/3 4/1
";

    #[test]
    fn parses_vertices_uvs_and_fans() {
        let model = parse_obj(CUBE).unwrap();
        assert_eq!(model.positions.len(), 4);
        assert_eq!(model.uvs.len(), 3);
        assert_eq!(model.material_libraries, vec!["cube.mtl"]);
        // First face is one triangle, the quad fans into two more.
        assert_eq!(model.triangle_count(), 3);
        assert_eq!(model.groups[0].material.as_deref(), Some("Red"));
        assert_eq!(model.groups[0].triangles[0].positions, [0, 1, 2]);
        assert_eq!(model.groups[0].triangles[0].uvs, [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn resolves_negative_indices() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n";
        let model = parse_obj(text).unwrap();
        assert_eq!(model.groups[0].triangles[0].positions, [0, 1, 2]);
    }

    #[test]
    fn rejects_bad_indices_and_empty_geometry() {
        assert!(matches!(
            parse_obj("v 0 0 0\nf 1 2 3\n"),
            Err(ObjError::BadIndex { .. })
        ));
        assert_eq!(parse_obj("v 0 0 0\n"), Err(ObjError::NoGeometry));
        assert!(matches!(parse_obj("f 0 1 2\n"), Err(ObjError::Malformed { .. })));
        assert!(matches!(parse_obj("f 1\n"), Err(ObjError::BadIndex { .. }) | Err(ObjError::Malformed { .. })));
    }

    #[test]
    fn local_lunar_objs_parse_when_present() {
        let Some(home) = std::env::var_os("USERPROFILE") else { return };
        let root = std::path::Path::new(&home).join(".lunarclient");
        if !root.exists() {
            return;
        }
        let mut counts = (0usize, 0usize, 0usize);
        let mut stack = vec![
            root.join("jit").join("assets").join("lunar-jit"),
            root.join("textures").join("assets").join("lunar"),
        ];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("obj") {
                    continue;
                }
                counts.0 += 1;
                match load_obj(&path) {
                    Ok(model) => {
                        counts.1 += 1;
                        counts.2 += model.triangle_count();
                    }
                    Err(err) => eprintln!("obj scan: {} failed: {err}", path.display()),
                }
            }
        }
        eprintln!(
            "obj scan: files={} parsed={} triangles={}",
            counts.0, counts.1, counts.2
        );
        assert_eq!(counts.0, counts.1, "all cached Lunar OBJs must parse");
    }
}
