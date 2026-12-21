//! Reads the Resonite GLB of the Blender export (doc/generation/model_file.md, export) into Resonite's space.
//!
//! Only what Blender's glTF exporter writes for the app's settings is read: one scene, triangle primitives
//! (`POSITION`, `NORMAL`, `TEXCOORD_n`, `COLOR_0`, `JOINTS_0`, `WEIGHTS_0`), morph targets with `POSITION` / `NORMAL` deltas
//! (dense or sparse accessors) named by the mesh's `extras.targetNames`, skins with inverse bind matrices, and node
//! TRS transforms.
//!
//! glTF is right-handed (Y up, the model faces +Z); Resonite is left-handed like Unity (Y up, +Z forward). The
//! conversion mirrors X: points `(-x, y, z)`, rotations `(x, -y, -z, w)`, matrices `S M S` with `S = diag(-1, 1, 1)`,
//! and every triangle's winding is reversed so front faces stay front faces. glTF's V runs down the texture, so
//! `v' = 1 - v`. `COLOR_0` is linear RGB(A) (glTF's rule) and stays linear; a mesh with colours on only some
//! primitives gets white on the others. Tangents are computed from the UVs (glTF from Blender carries none, normal maps need them).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value as Json;

use super::meshx::{self, BlendShape};

#[derive(Debug, thiserror::Error)]
pub enum GlbError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("not a GLB file: {0}")]
    Format(String),
}

fn bad(msg: impl Into<String>) -> GlbError {
    GlbError::Format(msg.into())
}

/// A node of the glTF scene, in Resonite's space.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub translation: [f32; 3],
    /// Quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

/// One exported mesh object.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshObject {
    /// The object's name (the node's).
    pub name: String,
    pub mesh: meshx::Mesh,
    /// The material of each submesh (glTF material name), in submesh order.
    pub materials: Vec<Option<String>>,
    /// The node of each MeshX bone (same order as `mesh.bones`).
    pub joints: Vec<usize>,
}

/// What the GLB holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub nodes: Vec<Node>,
    pub meshes: Vec<MeshObject>,
}

impl Model {
    pub fn read(path: &Path) -> Result<Self, GlbError> {
        let bytes = std::fs::read(path).map_err(|source| GlbError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::parse(&bytes)
    }

    /// Every node used as a joint by any mesh, in node order.
    pub fn joints(&self) -> Vec<usize> {
        let mut j: Vec<usize> = self.meshes.iter().flat_map(|m| m.joints.clone()).collect();
        j.sort_unstable();
        j.dedup();
        j
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, GlbError> {
        let (json, bin) = split(bytes)?;
        let doc = Doc { json: &json, bin };
        let nodes = doc.nodes()?;
        let mut meshes = Vec::new();
        let node_list = json["nodes"].as_array().cloned().unwrap_or_default();
        for (i, node) in node_list.iter().enumerate() {
            let Some(mesh) = node["mesh"].as_u64() else {
                continue;
            };
            meshes.push(doc.mesh(&nodes[i].name, mesh as usize, node["skin"].as_u64())?);
        }
        Ok(Model { nodes, meshes })
    }
}

fn split(bytes: &[u8]) -> Result<(Json, &[u8]), GlbError> {
    let u32_at = |i: usize| -> Result<u32, GlbError> {
        bytes
            .get(i..i + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| bad("truncated"))
    };
    if bytes.get(0..4) != Some(b"glTF") || u32_at(4)? != 2 {
        return Err(bad("no glTF 2 header"));
    }
    let (mut json, mut bin) = (None, &[][..]);
    let mut i = 12;
    while i + 8 <= bytes.len() {
        let len = u32_at(i)? as usize;
        let kind = u32_at(i + 4)?;
        let data = bytes
            .get(i + 8..i + 8 + len)
            .ok_or_else(|| bad("truncated chunk"))?;
        match kind {
            0x4E4F_534A => {
                json = Some(serde_json::from_slice(data).map_err(|e| bad(e.to_string()))?)
            }
            0x004E_4942 => bin = data,
            _ => {}
        }
        i += 8 + len;
    }
    Ok((json.ok_or_else(|| bad("no JSON chunk"))?, bin))
}

struct Doc<'a> {
    json: &'a Json,
    bin: &'a [u8],
}

fn mirror_point(p: [f32; 3]) -> [f32; 3] {
    [-p[0], p[1], p[2]]
}

impl Doc<'_> {
    fn nodes(&self) -> Result<Vec<Node>, GlbError> {
        let list = self.json["nodes"].as_array().cloned().unwrap_or_default();
        let mut nodes: Vec<Node> = list
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let f = |key: &str, default: &[f32]| -> Vec<f32> {
                    n[key].as_array().map_or_else(
                        || default.to_vec(),
                        |a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect(),
                    )
                };
                let t = f("translation", &[0.0; 3]);
                let r = f("rotation", &[0.0, 0.0, 0.0, 1.0]);
                let s = f("scale", &[1.0; 3]);
                let (t, r, s) = if let Some(m) = n["matrix"].as_array() {
                    let m: Vec<f32> = m.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect();
                    decompose(&m)
                } else {
                    (
                        [t[0], t[1], t[2]],
                        [r[0], r[1], r[2], r[3]],
                        [s[0], s[1], s[2]],
                    )
                };
                Node {
                    name: n["name"]
                        .as_str()
                        .map_or_else(|| format!("Node {i}"), str::to_owned),
                    parent: None,
                    children: n["children"]
                        .as_array()
                        .map(|c| {
                            c.iter()
                                .filter_map(|v| v.as_u64())
                                .map(|v| v as usize)
                                .collect()
                        })
                        .unwrap_or_default(),
                    translation: mirror_point(t),
                    rotation: [r[0], -r[1], -r[2], r[3]],
                    scale: s,
                }
            })
            .collect();
        for i in 0..nodes.len() {
            for c in nodes[i].children.clone() {
                let child = nodes.get_mut(c).ok_or_else(|| bad("child index"))?;
                child.parent = Some(i);
            }
        }
        Ok(nodes)
    }

    /// An accessor as floats (normalized integers converted), `count * components` values; sparse values applied.
    fn floats(&self, index: usize) -> Result<(Vec<f32>, usize), GlbError> {
        let a = &self.json["accessors"][index];
        let comps = components(a["type"].as_str().unwrap_or(""))?;
        let count = a["count"].as_u64().ok_or_else(|| bad("accessor count"))? as usize;
        let ctype = a["componentType"].as_u64().unwrap_or(0);
        let normalized = a["normalized"].as_bool().unwrap_or(false);
        let mut out = vec![0.0f32; count * comps];
        if let Some(view) = a["bufferView"].as_u64() {
            let offset = a["byteOffset"].as_u64().unwrap_or(0) as usize;
            self.read_view(
                view as usize,
                offset,
                count,
                comps,
                ctype,
                normalized,
                &mut out,
            )?;
        }
        if let Some(sparse) = a.get("sparse").filter(|s| s.is_object()) {
            let n = sparse["count"].as_u64().unwrap_or(0) as usize;
            let idx = &sparse["indices"];
            let mut indices = vec![0.0f32; n];
            self.read_view(
                idx["bufferView"]
                    .as_u64()
                    .ok_or_else(|| bad("sparse indices"))? as usize,
                idx["byteOffset"].as_u64().unwrap_or(0) as usize,
                n,
                1,
                idx["componentType"].as_u64().unwrap_or(0),
                false,
                &mut indices,
            )?;
            let vals = &sparse["values"];
            let mut values = vec![0.0f32; n * comps];
            self.read_view(
                vals["bufferView"]
                    .as_u64()
                    .ok_or_else(|| bad("sparse values"))? as usize,
                vals["byteOffset"].as_u64().unwrap_or(0) as usize,
                n,
                comps,
                ctype,
                normalized,
                &mut values,
            )?;
            for (k, i) in indices.iter().enumerate() {
                let i = *i as usize;
                if i >= count {
                    return Err(bad("sparse index out of range"));
                }
                out[i * comps..(i + 1) * comps]
                    .copy_from_slice(&values[k * comps..(k + 1) * comps]);
            }
        }
        Ok((out, comps))
    }

    #[allow(clippy::too_many_arguments)]
    fn read_view(
        &self,
        view: usize,
        offset: usize,
        count: usize,
        comps: usize,
        ctype: u64,
        normalized: bool,
        out: &mut [f32],
    ) -> Result<(), GlbError> {
        let v = &self.json["bufferViews"][view];
        if v["buffer"].as_u64().unwrap_or(0) != 0 {
            return Err(bad("only the GLB's own buffer is read"));
        }
        let size = match ctype {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return Err(bad(format!("component type {ctype}"))),
        };
        let stride = v["byteStride"]
            .as_u64()
            .map_or(size * comps, |s| s as usize);
        let start = v["byteOffset"].as_u64().unwrap_or(0) as usize + offset;
        let data = self.bin;
        let need = if count == 0 {
            0
        } else {
            start + stride * (count - 1) + size * comps
        };
        if need > data.len() {
            return Err(bad("accessor outside the buffer"));
        }
        for i in 0..count {
            for c in 0..comps {
                let p = start + i * stride + c * size;
                let b = &data[p..p + size];
                out[i * comps + c] = match (ctype, normalized) {
                    (5126, _) => f32::from_le_bytes(b.try_into().unwrap()),
                    (5121, false) => f32::from(b[0]),
                    (5121, true) => f32::from(b[0]) / 255.0,
                    (5120, false) => f32::from(b[0] as i8),
                    (5120, true) => (f32::from(b[0] as i8) / 127.0).max(-1.0),
                    (5123, false) => f32::from(u16::from_le_bytes([b[0], b[1]])),
                    (5123, true) => f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.0,
                    (5122, false) => f32::from(i16::from_le_bytes([b[0], b[1]])),
                    (5122, true) => {
                        (f32::from(i16::from_le_bytes([b[0], b[1]])) / 32767.0).max(-1.0)
                    }
                    _ => u32::from_le_bytes(b.try_into().unwrap()) as f32,
                };
            }
        }
        Ok(())
    }

    /// Integer accessor (indices, joints): exact for u8 / u16 / u32.
    fn uints(&self, index: usize) -> Result<Vec<u32>, GlbError> {
        let a = &self.json["accessors"][index];
        if a["componentType"].as_u64() == Some(5125) {
            // u32 values above 2^24 don't survive f32: read them directly.
            let count = a["count"].as_u64().unwrap_or(0) as usize
                * components(a["type"].as_str().unwrap_or(""))?;
            let view = &self.json["bufferViews"]
                [a["bufferView"].as_u64().ok_or_else(|| bad("indices"))? as usize];
            let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
                + a["byteOffset"].as_u64().unwrap_or(0) as usize;
            let bytes = self
                .bin
                .get(start..start + count * 4)
                .ok_or_else(|| bad("accessor outside the buffer"))?;
            return Ok(bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect());
        }
        Ok(self
            .floats(index)?
            .0
            .into_iter()
            .map(|f| f as u32)
            .collect())
    }

    fn vec3s(&self, index: usize) -> Result<Vec<[f32; 3]>, GlbError> {
        let (v, c) = self.floats(index)?;
        if c != 3 {
            return Err(bad("expected VEC3"));
        }
        Ok(v.as_chunks::<3>()
            .0
            .iter()
            .map(|p| mirror_point([p[0], p[1], p[2]]))
            .collect())
    }

    /// `COLOR_0` as RGBA (VEC3 gets alpha 1), `n` per primitive.
    fn colors(&self, index: usize, n: usize) -> Result<Vec<[f32; 4]>, GlbError> {
        let (v, c) = self.floats(index)?;
        if !(c == 3 || c == 4) || v.len() != n * c {
            return Err(bad("COLOR_0 must be VEC3 or VEC4 per vertex"));
        }
        Ok(v.chunks_exact(c)
            .map(|p| [p[0], p[1], p[2], if c == 4 { p[3] } else { 1.0 }])
            .collect())
    }

    fn mesh(&self, name: &str, mesh: usize, skin: Option<u64>) -> Result<MeshObject, GlbError> {
        let m = &self.json["meshes"][mesh];
        let names: Vec<String> = m["extras"]["targetNames"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|v| v.as_str().unwrap_or("").to_owned())
                    .collect()
            })
            .unwrap_or_default();
        let mut out = meshx::Mesh::default();
        let mut materials = Vec::new();
        let prims = m["primitives"].as_array().cloned().unwrap_or_default();
        let targets = prims
            .first()
            .and_then(|p| p["targets"].as_array())
            .map_or(0, Vec::len);
        out.blendshapes = (0..targets)
            .map(|i| BlendShape {
                name: names
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("Shape {i}")),
                ..BlendShape::default()
            })
            .collect();
        let uv_channels = prims
            .iter()
            .map(|p| {
                (0..)
                    .take_while(|i| p["attributes"].get(format!("TEXCOORD_{i}")).is_some())
                    .count()
            })
            .min()
            .unwrap_or(0);
        out.uvs = vec![Vec::new(); uv_channels];
        let skinned = skin.is_some()
            && prims.iter().all(|p| {
                p["attributes"].get("JOINTS_0").is_some()
                    && p["attributes"].get("WEIGHTS_0").is_some()
            });
        let has_normals = prims
            .iter()
            .all(|p| p["attributes"].get("NORMAL").is_some());
        let has_colors = prims
            .iter()
            .any(|p| p["attributes"].get("COLOR_0").is_some());
        for p in &prims {
            if p["mode"].as_u64().unwrap_or(4) != 4 {
                continue; // only triangles (Blender writes loose edges / points only when asked)
            }
            let attr = &p["attributes"];
            let pos_index = attr["POSITION"]
                .as_u64()
                .ok_or_else(|| bad("primitive without POSITION"))?
                as usize;
            let positions = self.vec3s(pos_index)?;
            let base = out.positions.len() as u32;
            let n = positions.len();
            out.positions.extend(positions);
            if has_normals {
                out.normals
                    .extend(self.vec3s(attr["NORMAL"].as_u64().unwrap() as usize)?);
            }
            if has_colors {
                match attr["COLOR_0"].as_u64() {
                    Some(i) => out.colors.extend(self.colors(i as usize, n)?),
                    None => out.colors.extend(std::iter::repeat_n([1.0; 4], n)),
                }
            }
            for (ch, uv) in out.uvs.iter_mut().enumerate() {
                let (v, c) =
                    self.floats(attr[format!("TEXCOORD_{ch}")].as_u64().unwrap() as usize)?;
                if c != 2 {
                    return Err(bad("expected VEC2 UVs"));
                }
                uv.extend(v.as_chunks::<2>().0.iter().map(|t| [t[0], 1.0 - t[1]]));
            }
            if skinned {
                let joints = self.uints(attr["JOINTS_0"].as_u64().unwrap() as usize)?;
                let (weights, _) = self.floats(attr["WEIGHTS_0"].as_u64().unwrap() as usize)?;
                if joints.len() != n * 4 || weights.len() != n * 4 {
                    return Err(bad("JOINTS_0 / WEIGHTS_0 must be VEC4"));
                }
                for v in 0..n {
                    out.bone_bindings.push(binding(
                        &joints[v * 4..v * 4 + 4],
                        &weights[v * 4..v * 4 + 4],
                    ));
                }
            }
            let ts = p["targets"].as_array().cloned().unwrap_or_default();
            if ts.len() != targets {
                return Err(bad("primitives with different morph targets"));
            }
            for (shape, t) in out.blendshapes.iter_mut().zip(&ts) {
                match t["POSITION"].as_u64() {
                    Some(i) => shape.position_deltas.extend(self.vec3s(i as usize)?),
                    None => shape
                        .position_deltas
                        .extend(std::iter::repeat_n([0.0; 3], n)),
                }
                match t["NORMAL"].as_u64() {
                    Some(i) => shape.normal_deltas.extend(self.vec3s(i as usize)?),
                    None => shape.normal_deltas.extend(std::iter::repeat_n([0.0; 3], n)),
                }
            }
            let indices = match p["indices"].as_u64() {
                Some(i) => self.uints(i as usize)?,
                None => (0..n as u32).collect(),
            };
            if indices.iter().any(|i| *i as usize >= n) {
                return Err(bad("index out of range"));
            }
            // mirrored, so the winding is reversed
            out.submeshes.push(
                indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| [base + t[0], base + t[2], base + t[1]])
                    .collect(),
            );
            materials.push(
                p["material"]
                    .as_u64()
                    .and_then(|i| self.json["materials"][i as usize]["name"].as_str())
                    .map(str::to_owned),
            );
        }
        for shape in &mut out.blendshapes {
            if shape.normal_deltas.iter().all(|d| *d == [0.0; 3]) {
                shape.normal_deltas.clear();
            }
        }
        if !out.uvs.is_empty() && !out.normals.is_empty() {
            out.tangents = tangents(&out);
        }
        let mut joints = Vec::new();
        if let (true, Some(skin)) = (skinned, skin) {
            let s = &self.json["skins"][skin as usize];
            joints = s["joints"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_u64())
                        .map(|v| v as usize)
                        .collect()
                })
                .unwrap_or_default();
            let ibm = match s["inverseBindMatrices"].as_u64() {
                Some(i) => self.floats(i as usize)?.0,
                None => [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
                ]
                .repeat(joints.len()),
            };
            if ibm.len() != joints.len() * 16 {
                return Err(bad("inverse bind matrices"));
            }
            let node_names: Vec<String> = self.json["nodes"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|n| n["name"].as_str().unwrap_or("").to_owned())
                        .collect()
                })
                .unwrap_or_default();
            for (k, j) in joints.iter().enumerate() {
                let name = node_names
                    .get(*j)
                    .cloned()
                    .ok_or_else(|| bad("joint index"))?;
                out.bones
                    .push((name, mirror_matrix_rows(&ibm[k * 16..k * 16 + 16])));
            }
            if out
                .bone_bindings
                .iter()
                .flat_map(|(i, _)| i)
                .any(|i| *i >= joints.len() as i32)
            {
                return Err(bad("joint index out of range"));
            }
        }
        Ok(MeshObject {
            name: name.to_owned(),
            mesh: out,
            materials,
            joints,
        })
    }
}

fn components(ty: &str) -> Result<usize, GlbError> {
    Ok(match ty {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        other => return Err(bad(format!("accessor type {other}"))),
    })
}

/// Four influences, heaviest first, weights normalised; unused ones are index -1, weight 0.
fn binding(joints: &[u32], weights: &[f32]) -> ([i32; 4], [f32; 4]) {
    let mut pairs: Vec<(u32, f32)> = joints
        .iter()
        .zip(weights)
        .filter(|(_, w)| **w > 0.0)
        .map(|(j, w)| (*j, *w))
        .collect();
    // the same joint twice (allowed by glTF): add up
    let mut merged: BTreeMap<u32, f32> = BTreeMap::new();
    for (j, w) in pairs.drain(..) {
        *merged.entry(j).or_default() += w;
    }
    let mut pairs: Vec<(u32, f32)> = merged.into_iter().collect();
    pairs.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let sum: f32 = pairs.iter().map(|p| p.1).sum();
    let mut idx = [-1; 4];
    let mut w = [0.0; 4];
    for (k, (j, wt)) in pairs.iter().enumerate().take(4) {
        idx[k] = *j as i32;
        w[k] = if sum > 0.0 { wt / sum } else { 0.0 };
    }
    (idx, w)
}

/// glTF matrix (column-major) mirrored on X, as MeshX rows (`m00 m01 .. m33`).
fn mirror_matrix_rows(m: &[f32]) -> [f32; 16] {
    let s = [-1.0f32, 1.0, 1.0, 1.0];
    std::array::from_fn(|k| {
        let (r, c) = (k / 4, k % 4);
        m[c * 4 + r] * s[r] * s[c]
    })
}

/// TRS of a column-major matrix without shear.
fn decompose(m: &[f32]) -> ([f32; 3], [f32; 4], [f32; 3]) {
    if m.len() != 16 {
        return ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    }
    let col = |c: usize| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (x, y, z) = (col(0), col(1), col(2));
    let mut s = [len(x), len(y), len(z)];
    let det = x[0] * (y[1] * z[2] - y[2] * z[1]) - y[0] * (x[1] * z[2] - x[2] * z[1])
        + z[0] * (x[1] * y[2] - x[2] * y[1]);
    if det < 0.0 {
        s[0] = -s[0];
    }
    let n = |v: [f32; 3], l: f32| {
        if l == 0.0 {
            v
        } else {
            [v[0] / l, v[1] / l, v[2] / l]
        }
    };
    let (x, y, z) = (n(x, s[0]), n(y, s[1]), n(z, s[2]));
    // rotation matrix (columns x, y, z) -> quaternion
    let (m00, m11, m22) = (x[0], y[1], z[2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let k = (tr + 1.0).sqrt() * 2.0;
        [
            (y[2] - z[1]) / k,
            (z[0] - x[2]) / k,
            (x[1] - y[0]) / k,
            0.25 * k,
        ]
    } else if m00 > m11 && m00 > m22 {
        let k = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [
            0.25 * k,
            (y[0] + x[1]) / k,
            (z[0] + x[2]) / k,
            (y[2] - z[1]) / k,
        ]
    } else if m11 > m22 {
        let k = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [
            (y[0] + x[1]) / k,
            0.25 * k,
            (z[1] + y[2]) / k,
            (z[0] - x[2]) / k,
        ]
    } else {
        let k = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [
            (z[0] + x[2]) / k,
            (z[1] + y[2]) / k,
            0.25 * k,
            (x[1] - y[0]) / k,
        ]
    };
    ([m[12], m[13], m[14]], q, s)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot(v, v).sqrt();
    (l > 1e-12).then(|| [v[0] / l, v[1] / l, v[2] / l])
}

/// Per-vertex tangents from UV channel 0 (triangle tangents summed, made orthogonal to the normal); `w` is the
/// handedness with Unity's convention, bitangent = cross(normal, tangent) * w.
pub(crate) fn tangents(m: &meshx::Mesh) -> Vec<[f32; 4]> {
    let n = m.positions.len();
    let mut t = vec![[0.0f32; 3]; n];
    let mut b = vec![[0.0f32; 3]; n];
    let uv = &m.uvs[0];
    for tri in m.submeshes.iter().flatten() {
        let [i0, i1, i2] = tri.map(|i| i as usize);
        let (p0, p1, p2) = (m.positions[i0], m.positions[i1], m.positions[i2]);
        let (e1, e2) = (sub(p1, p0), sub(p2, p0));
        let (du1, dv1) = (uv[i1][0] - uv[i0][0], uv[i1][1] - uv[i0][1]);
        let (du2, dv2) = (uv[i2][0] - uv[i0][0], uv[i2][1] - uv[i0][1]);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-20 {
            continue;
        }
        let r = 1.0 / det;
        let tt = std::array::from_fn::<f32, 3, _>(|k| (e1[k] * dv2 - e2[k] * dv1) * r);
        let bb = std::array::from_fn::<f32, 3, _>(|k| (e2[k] * du1 - e1[k] * du2) * r);
        for i in [i0, i1, i2] {
            for k in 0..3 {
                t[i][k] += tt[k];
                b[i][k] += bb[k];
            }
        }
    }
    (0..n)
        .map(|i| {
            let nrm = m.normals[i];
            let ortho = sub(t[i], nrm.map(|c| c * dot(nrm, t[i])));
            let tan = normalize(ortho).unwrap_or_else(|| {
                // no UV direction: any vector perpendicular to the normal
                let axis = if nrm[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                normalize(cross(nrm, axis)).unwrap_or([1.0, 0.0, 0.0])
            });
            let w = if dot(cross(nrm, tan), b[i]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            [tan[0], tan[1], tan[2], w]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tangents_match_the_reference_vertex() {
        // the reference package's first face: normal +X, U along -Z, V along +Y -> tangent (0, 0, -1, 1)
        let m = meshx::Mesh {
            positions: vec![[0.15, 0.0, 0.1], [0.15, 0.0, -0.1], [0.15, 0.3, -0.1]],
            normals: vec![[1.0, 0.0, 0.0]; 3],
            uvs: vec![vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]],
            submeshes: vec![vec![[0, 1, 2]]],
            ..Default::default()
        };
        for t in tangents(&m) {
            assert!((t[2] + 1.0).abs() < 1e-6 && t[3] == 1.0, "{t:?}");
        }
    }

    #[test]
    fn bindings_are_sorted_and_normalised() {
        assert_eq!(
            binding(&[3, 1, 0, 0], &[0.25, 0.5, 0.0, 0.0]),
            ([1, 3, -1, -1], [2.0 / 3.0, 1.0 / 3.0, 0.0, 0.0])
        );
    }

    #[test]
    fn matrices_are_mirrored_into_rows() {
        // translation (1, 2, 3) column-major -> rows with x negated
        let mut m = [0.0f32; 16];
        for i in 0..4 {
            m[i * 5] = 1.0;
        }
        m[12..15].copy_from_slice(&[1.0, 2.0, 3.0]);
        let r = mirror_matrix_rows(&m);
        assert_eq!([r[3], r[7], r[11]], [-1.0, 2.0, 3.0]);
        assert_eq!(r[0], 1.0);
    }

    #[test]
    fn decompose_round_trips_a_rotation() {
        // 90 degrees about Y, column-major
        let m = [
            0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 4.0, 5.0, 6.0, 1.0,
        ];
        let (t, q, s) = decompose(&m);
        assert_eq!(t, [4.0, 5.0, 6.0]);
        let h = std::f32::consts::FRAC_1_SQRT_2;
        assert!((q[1] - h).abs() < 1e-6 && (q[3] - h).abs() < 1e-6, "{q:?}");
        assert!(s.iter().all(|v| (v - 1.0).abs() < 1e-6));
    }
}
