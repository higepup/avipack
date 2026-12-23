//! The material preview's wireframes (task 049, doc/generation/material_preview.md, material preview; doc/storage.md, cache).
//!
//! The derive script writes, per model file, the edges of the faces each material is on: world space, metres,
//! Blender axes (Z up, the character facing -Y), the meshes picked for export with their modifiers except the
//! armature (so a mirrored half shows whole, in rest pose). One file per input hash, `<cache>/preview/<hex>.wire`
//! ([`file_path`]), in a small binary format ([`encode`] / [`parse`]); a material with more than
//! [`MAX_EDGES`] edges keeps an even spread of that many. derived.json does not hold them (a large model gives
//! megabytes of numbers).
//!
//! [`for_model`] puts the main model's and the additional models' files together under the merged material names,
//! with a thinned copy of the whole model as faint context, each additional model moved by its offset (task 050).
//! Since version 3 (task 062) each material also says which mesh (object) each stretch of its edges and triangles
//! comes from ([`MeshPart`]), so the meshes page can show one mesh, or what a variant keeps ([`ModelWireframe::meshes`]).
//!
//! [`for_input`] reads one file alone (the placement preview of the Inputs tab). [`View`] is the preview's camera:
//! an orbit around the material's bounds, in perspective or orthographic ([`Lens`], task 152), auto-framed so the
//! material fits at any angle.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::derived::DerivedData;
use crate::storage::Inputs;

pub mod clip;
pub mod dance;
pub mod decimated;
pub mod rig;
pub mod swing;

/// The derive script's module that writes the files (`import avipack_wireframe`).
pub const MODULE: crate::tools::Script<'static> = crate::tools::Script {
    name: "avipack_wireframe.py",
    code: include_str!("../../../../scripts/blender/avipack_wireframe.py"),
};

/// The file's first bytes.
pub const MAGIC: &[u8; 4] = b"AVWF";
/// The format version after the magic. Versions 1 (edges only) and 2 (no meshes) are still read, without what they
/// lack. Version 4 has the layout of 3; its surfaces over [`MAX_TRIANGLES`] are simplified instead of thinned (no
/// holes), so a version 3 file is not current and the derive writes it again. Version 5 adds the shape keys
/// ([`KeyMesh`], task 103) after the materials; a version 4 file is read again for them. Version 6 has the layout of
/// 5 with every edge of a key mesh (version 5 kept an even spread of 20 000), so a version 5 file is read again.
/// Version 7 (task 114) gives each material its points' bone weights ([`Weights`]) after its meshes. Version 8 has
/// the layout of 7 with up to [`MAX_EDGES`] = 250 000 edges a material (7 kept 30 000: the Bones preview shows the
/// model whole), so a version 7 file is read again. Version 9 (task 165) gives each surface its normals, so a version
/// 8 file is read again; until then its faces are shaded flat.
pub const VERSION: u32 = 9;
/// The most edges a material keeps (the derive script thins it to this many, evenly spread).
pub const MAX_EDGES: usize = 250_000;
/// The most triangles of a material's surface (task 051; the derive script simplifies a material over it with
/// Blender's Decimate, collapse, and keeps an even spread only of what is still over).
pub const MAX_TRIANGLES: usize = 60_000;
/// The most edges of the faint whole-model context (the Bones preview draws the materials whole instead).
pub const CONTEXT_EDGES: usize = 20_000;
/// The cache subfolder of the wireframes.
pub const FOLDER: &str = "preview";

/// The edges of one material's faces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaterialWire {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    /// Indices into `positions`, each edge once.
    pub edges: Vec<[u32; 2]>,
    /// The faces themselves with their UVs, for the textured preview (task 051); empty from a version 1 file.
    pub surface: Surface,
    /// The meshes the edges and triangles come from, in order (task 062); empty from a file before version 3.
    pub parts: Vec<MeshPart>,
    /// The bone weights of `positions` (task 114); empty from a file before version 7 or a model without bones.
    pub weights: Weights,
}

/// No bone in a [`Weights`] slot.
pub const NO_BONE: u16 = u16::MAX;

/// The bone weights of a wire's points (task 114, the Bones preview's weight paint): per point the four largest, as
/// the targets keep them, scaled so they add up to 1 (255).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weights {
    /// The bones (vertex group names) the slots point at.
    pub bones: Vec<String>,
    /// Per point (as many as the wire's positions, or none at all): four (bone index, weight 0..=255), an unused
    /// slot [`NO_BONE`].
    pub points: Vec<[(u16, u8); 4]>,
}

impl Weights {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Point `i`'s slots (none used when there are no weights).
    pub fn point(&self, i: usize) -> [(u16, u8); 4] {
        self.points.get(i).copied().unwrap_or([(NO_BONE, 0); 4])
    }

    /// Point `i`'s weight for the bones `pick` takes, 0..=1.
    pub fn of(&self, i: usize, pick: &[bool]) -> f32 {
        self.point(i)
            .iter()
            .filter(|(b, _)| pick.get(*b as usize).copied().unwrap_or(false))
            .map(|(_, w)| *w as f32 / 255.0)
            .sum::<f32>()
            .min(1.0)
    }

    /// Per bone of [`Self::bones`], whether `take` picks it.
    pub fn pick(&self, take: impl Fn(&str) -> bool) -> Vec<bool> {
        self.bones.iter().map(|b| take(b)).collect()
    }

    /// Appends `other`'s points (`other_len` of them) to these (`len` of them now), bone names joined; one side
    /// without weights gets empty points, so the lists stay as long as the positions.
    fn append(&mut self, len: usize, other: &Weights, other_len: usize) {
        if self.is_empty() && other.is_empty() {
            return;
        }
        if self.is_empty() {
            self.points = vec![[(NO_BONE, 0); 4]; len];
        }
        let remap: Vec<u16> = other
            .bones
            .iter()
            .map(|b| match self.bones.iter().position(|x| x == b) {
                Some(i) => i as u16,
                None => {
                    self.bones.push(b.clone());
                    (self.bones.len() - 1) as u16
                }
            })
            .collect();
        for i in 0..other_len {
            let p = other.point(i).map(|(b, w)| match remap.get(b as usize) {
                Some(&r) if b != NO_BONE => (r, w),
                _ => (NO_BONE, 0),
            });
            self.points.push(p);
        }
    }

    /// A copy with no points yet, for picking points into ([`Self::take`]).
    fn empty_like(&self) -> Weights {
        Weights {
            bones: if self.is_empty() {
                Vec::new()
            } else {
                self.bones.clone()
            },
            points: Vec::new(),
        }
    }

    /// Adds `from`'s point `i` (nothing when `from` has none).
    fn take(&mut self, from: &Weights, i: usize) {
        if !from.is_empty() {
            self.points.push(from.point(i));
        }
    }
}

/// One mesh's stretch of a material's edges and surface triangles: from the previous part's ends to its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshPart {
    /// The mesh (object) name; the merged model's name once [`for_model`] has put the files together.
    pub mesh: String,
    /// Where its edges end in [`MaterialWire::edges`] (exclusive).
    pub edges: u32,
    /// Where its triangles end in the surface's triangles (exclusive).
    pub triangles: u32,
}

/// A normal in 1/32767 (the file's and the memory's form: 6 bytes a vertex); all zero: none.
pub type Normal = [i16; 3];

/// A material's faces as triangles: one vertex per face corner kept apart where the UVs are (UV seams) or the normals
/// (flat faces, sharp edges).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Surface {
    pub positions: Vec<[f32; 3]>,
    /// The render UV map, Blender's convention (v up).
    pub uvs: Vec<[f32; 2]>,
    /// Indices into `positions` / `uvs`.
    pub triangles: Vec<[u32; 3]>,
    /// The model's own shading (task 165): Blender's corner normal of each of `positions`, on the side its triangles'
    /// winding gives. A vertex with none (all zero) has its triangles shaded flat; empty (a file before version 9):
    /// all of them.
    pub normals: Vec<Normal>,
}

impl Surface {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    fn append(&mut self, other: &Surface) {
        let offset = self.positions.len() as u32;
        if !self.normals.is_empty() || !other.normals.is_empty() {
            // one side without: its vertices have none
            self.normals.resize(self.positions.len(), [0; 3]);
            self.normals.extend_from_slice(&other.normals);
            self.normals
                .resize(self.positions.len() + other.positions.len(), [0; 3]);
        }
        self.positions.extend_from_slice(&other.positions);
        self.uvs.extend_from_slice(&other.uvs);
        self.triangles
            .extend(other.triangles.iter().map(|t| t.map(|i| i + offset)));
    }
}

/// One model file's wireframes, per material, and its meshes with shape keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wireframe {
    pub materials: Vec<MaterialWire>,
    /// From version 5 (task 103); empty before.
    pub keys: Vec<KeyMesh>,
}

/// A mesh with shape keys (task 103, the toggles' preview): its own vertices (no modifiers) in the rest pose, its
/// edges (thinned, with only the vertices they use), and per key the vertices it moves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyMesh {
    /// The mesh (object) name; the merged model's name once [`for_model`] has put the files together.
    pub mesh: String,
    pub positions: Vec<[f32; 3]>,
    pub edges: Vec<[u32; 2]>,
    pub keys: Vec<KeyShape>,
}

/// One shape key: the vertices it moves and how far at value 1 (against its relative key).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyShape {
    pub name: String,
    pub moved: Vec<(u32, [f32; 3])>,
}

impl KeyMesh {
    /// The mesh with each of `values`' keys at its value (a key not on the mesh does nothing).
    pub fn shaped(&self, values: &[(&str, f32)]) -> Vec<[f32; 3]> {
        let mut out = self.positions.clone();
        for (key, v) in values {
            let Some(k) = self.keys.iter().find(|k| k.name == *key) else {
                continue;
            };
            for (i, d) in &k.moved {
                if let Some(p) = out.get_mut(*i as usize) {
                    for c in 0..3 {
                        p[c] += d[c] * v;
                    }
                }
            }
        }
        out
    }

    /// The mesh as a wire at the positions `positions` (from [`Self::shaped`]): all its edges, and apart the edges
    /// with a vertex one of `keys` moves (to draw in the accent colour).
    pub fn wires(&self, positions: Vec<[f32; 3]>, keys: &[&str]) -> (MaterialWire, MaterialWire) {
        let mut moves = vec![false; self.positions.len()];
        for k in self.keys.iter().filter(|k| keys.contains(&k.name.as_str())) {
            for (i, _) in &k.moved {
                if let Some(m) = moves.get_mut(*i as usize) {
                    *m = true;
                }
            }
        }
        let moved_edges = self
            .edges
            .iter()
            .filter(|e| {
                e.iter()
                    .any(|&i| moves.get(i as usize).copied().unwrap_or(false))
            })
            .copied()
            .collect();
        let all = MaterialWire {
            name: self.mesh.clone(),
            positions: positions.clone(),
            edges: self.edges.clone(),
            ..Default::default()
        };
        let moved = MaterialWire {
            name: self.mesh.clone(),
            positions,
            edges: moved_edges,
            ..Default::default()
        };
        (all, moved)
    }

    pub fn translate(&mut self, offset: [f32; 3]) {
        for p in &mut self.positions {
            for i in 0..3 {
                p[i] += offset[i];
            }
        }
    }
}

/// An axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    pub fn of(points: &[[f32; 3]]) -> Option<Self> {
        let first = *points.first()?;
        let mut b = Self {
            min: first,
            max: first,
        };
        for p in points {
            for i in 0..3 {
                b.min[i] = b.min[i].min(p[i]);
                b.max[i] = b.max[i].max(p[i]);
            }
        }
        Some(b)
    }

    pub fn center(&self) -> [f32; 3] {
        [0, 1, 2].map(|i| (self.min[i] + self.max[i]) / 2.0)
    }

    /// Half the diagonal: every point of the box is at most this far from the centre.
    pub fn radius(&self) -> f32 {
        let d = [0, 1, 2].map(|i| self.max[i] - self.min[i]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / 2.0
    }
}

impl MaterialWire {
    pub fn bounds(&self) -> Option<Bounds> {
        // Only the points an edge uses (a thinned wire keeps every position).
        if self.edges.is_empty() {
            return None;
        }
        let mut used = vec![false; self.positions.len()];
        for e in &self.edges {
            for &i in e {
                if let Some(u) = used.get_mut(i as usize) {
                    *u = true;
                }
            }
        }
        let points: Vec<[f32; 3]> = self
            .positions
            .iter()
            .zip(&used)
            .filter(|(_, u)| **u)
            .map(|(p, _)| *p)
            .collect();
        Bounds::of(&points)
    }

    /// Moves every point by `offset` (an additional model's offset, task 050).
    pub fn translate(&mut self, offset: [f32; 3]) {
        if offset == [0.0; 3] {
            return;
        }
        for p in self.positions.iter_mut().chain(&mut self.surface.positions) {
            for i in 0..3 {
                p[i] += offset[i];
            }
        }
    }

    /// Adds `other`'s edges (another mesh, or another file with a material of the same name).
    pub fn append(&mut self, other: &MaterialWire) {
        let (edges, triangles) = (self.edges.len() as u32, self.surface.triangles.len() as u32);
        self.parts.extend(other.parts.iter().map(|p| MeshPart {
            mesh: p.mesh.clone(),
            edges: p.edges + edges,
            triangles: p.triangles + triangles,
        }));
        let offset = self.positions.len() as u32;
        self.weights
            .append(self.positions.len(), &other.weights, other.positions.len());
        self.positions.extend_from_slice(&other.positions);
        self.edges
            .extend(other.edges.iter().map(|[a, b]| [a + offset, b + offset]));
        self.surface.append(&other.surface);
    }

    /// At most `max` edges, evenly spread over the list (the same pick every time), with only the positions they
    /// use. Without the surface (a thinned wire is drawn as lines only).
    pub fn thinned(&self, max: usize) -> MaterialWire {
        if self.edges.len() <= max {
            return MaterialWire {
                surface: Surface::default(),
                parts: Vec::new(),
                ..self.clone()
            };
        }
        let n = self.edges.len();
        let mut index = vec![u32::MAX; self.positions.len()];
        let mut positions = Vec::new();
        let mut weights = self.weights.empty_like();
        let edges = (0..max)
            .map(|i| {
                self.edges[i * n / max].map(|v| {
                    let slot = &mut index[v as usize];
                    if *slot == u32::MAX {
                        *slot = positions.len() as u32;
                        positions.push(self.positions[v as usize]);
                        weights.take(&self.weights, v as usize);
                    }
                    *slot
                })
            })
            .collect();
        MaterialWire {
            name: self.name.clone(),
            positions,
            edges,
            surface: Surface::default(),
            parts: Vec::new(),
            weights,
        }
    }

    /// The edges and faces of the meshes `keep` picks, with only the points they use and their parts (so they can be
    /// picked again); none when it picks no part with edges or faces.
    pub fn of_meshes(&self, keep: impl Fn(&str) -> bool) -> Option<MaterialWire> {
        let mut out = MaterialWire {
            name: self.name.clone(),
            weights: self.weights.empty_like(),
            ..Default::default()
        };
        let mut index = vec![u32::MAX; self.positions.len()];
        let mut sindex = vec![u32::MAX; self.surface.positions.len()];
        let (mut e0, mut t0) = (0usize, 0usize);
        for p in &self.parts {
            let e1 = (p.edges as usize).clamp(e0, self.edges.len());
            let t1 = (p.triangles as usize).clamp(t0, self.surface.triangles.len());
            if keep(&p.mesh) {
                for e in &self.edges[e0..e1] {
                    let e = e.map(|v| {
                        let slot = &mut index[v as usize];
                        if *slot == u32::MAX {
                            *slot = out.positions.len() as u32;
                            out.positions.push(self.positions[v as usize]);
                            out.weights.take(&self.weights, v as usize);
                        }
                        *slot
                    });
                    out.edges.push(e);
                }
                for t in &self.surface.triangles[t0..t1] {
                    let t = t.map(|v| {
                        let slot = &mut sindex[v as usize];
                        if *slot == u32::MAX {
                            *slot = out.surface.positions.len() as u32;
                            out.surface
                                .positions
                                .push(self.surface.positions[v as usize]);
                            out.surface.uvs.push(self.surface.uvs[v as usize]);
                            if let Some(n) = self.surface.normals.get(v as usize) {
                                out.surface.normals.push(*n);
                            }
                        }
                        *slot
                    });
                    out.surface.triangles.push(t);
                }
                out.parts.push(MeshPart {
                    mesh: p.mesh.clone(),
                    edges: out.edges.len() as u32,
                    triangles: out.surface.triangles.len() as u32,
                });
            }
            (e0, t0) = (e1, t1);
        }
        (!out.edges.is_empty() || !out.surface.is_empty()).then_some(out)
    }
}

impl Wireframe {
    /// Without the meshes `off` picks (a mesh that is Off in Meshes & variants, doc/ui/previews.md, previews leave Off
    /// meshes out). A material from a file before version 3 says nothing of its meshes and stays whole.
    pub fn without_meshes(&self, off: impl Fn(&str) -> bool) -> Wireframe {
        Wireframe {
            materials: self
                .materials
                .iter()
                .filter_map(|m| {
                    if m.parts.is_empty() {
                        Some(m.clone())
                    } else {
                        m.of_meshes(|n| !off(n))
                    }
                })
                .collect(),
            keys: self.keys.clone(),
        }
    }

    /// Every material together, thinned to at most `max` edges (a model file as one wire).
    pub fn whole(&self, max: usize) -> MaterialWire {
        let mut all = MaterialWire::default();
        for m in &self.materials {
            all.append(m);
        }
        all.thinned(max)
    }
}

/// Why a wireframe file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("not a wireframe file")]
    Magic,
    #[error("wireframe format version {0} is not supported")]
    Version(u32),
    #[error("the file ends early")]
    Truncated,
    #[error("a material name is not UTF-8")]
    Name,
    #[error("an edge, a triangle or the normals don't fit the positions")]
    Index,
    #[error("{0}")]
    Io(#[from] io::Error),
}

/// The wireframe file of an input with this `inputs.json` hash (`blake3:<hex>`).
pub fn file_path(cache_dir: &Path, hash: &str) -> PathBuf {
    let hex: String = hash
        .rsplit(':')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    cache_dir.join(FOLDER).join(format!("{hex}.wire"))
}

/// The file format: `AVWF`, version (u32), material count (u32), then per material its name (u32 byte length,
/// UTF-8), vertex and edge counts (u32 each), the positions (3 x f32 each), the edges (2 x u32 each); version 2 then
/// its surface (task 051): surface vertex and triangle counts (u32 each), per vertex its position and UV (5 x f32),
/// the triangles (3 x u32 each), version 9 its normals (task 165): count (u32, the vertices' or 0), per vertex 3 x i16;
/// version 3 then its meshes (task 062): part count (u32), per part the mesh name
/// (u32 byte length, UTF-8), where its edges and triangles end (u32 each); version 7 then its bone weights
/// ([`encode_weights`]). After the materials, version 5 has the key meshes. Little endian.
pub fn encode(w: &Wireframe) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(w.materials.len() as u32).to_le_bytes());
    for m in &w.materials {
        out.extend_from_slice(&(m.name.len() as u32).to_le_bytes());
        out.extend_from_slice(m.name.as_bytes());
        out.extend_from_slice(&(m.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(m.edges.len() as u32).to_le_bytes());
        for p in &m.positions {
            for c in p {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        for e in &m.edges {
            for i in e {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        let sf = &m.surface;
        out.extend_from_slice(&(sf.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(sf.triangles.len() as u32).to_le_bytes());
        for (p, uv) in sf.positions.iter().zip(&sf.uvs) {
            for c in p.iter().chain(uv) {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        for t in &sf.triangles {
            for i in t {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
        out.extend_from_slice(&(sf.normals.len() as u32).to_le_bytes());
        for c in sf.normals.iter().flatten() {
            out.extend_from_slice(&c.to_le_bytes());
        }
        out.extend_from_slice(&(m.parts.len() as u32).to_le_bytes());
        for p in &m.parts {
            out.extend_from_slice(&(p.mesh.len() as u32).to_le_bytes());
            out.extend_from_slice(p.mesh.as_bytes());
            out.extend_from_slice(&p.edges.to_le_bytes());
            out.extend_from_slice(&p.triangles.to_le_bytes());
        }
        encode_weights(&mut out, m);
    }
    let name = |out: &mut Vec<u8>, n: &str| {
        out.extend_from_slice(&(n.len() as u32).to_le_bytes());
        out.extend_from_slice(n.as_bytes());
    };
    out.extend_from_slice(&(w.keys.len() as u32).to_le_bytes());
    for k in &w.keys {
        name(&mut out, &k.mesh);
        out.extend_from_slice(&(k.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(k.edges.len() as u32).to_le_bytes());
        for c in k.positions.iter().flatten() {
            out.extend_from_slice(&c.to_le_bytes());
        }
        for i in k.edges.iter().flatten() {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out.extend_from_slice(&(k.keys.len() as u32).to_le_bytes());
        for shape in &k.keys {
            name(&mut out, &shape.name);
            out.extend_from_slice(&(shape.moved.len() as u32).to_le_bytes());
            for (i, _) in &shape.moved {
                out.extend_from_slice(&i.to_le_bytes());
            }
            for c in shape.moved.iter().flat_map(|(_, d)| d) {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    out
}

/// A material's weights (version 7): bone count (u32), the names (u32 byte length, UTF-8 each), then, when there are
/// bones, per position four bone indices (u16 each, 65535 unused) and four weights (u8 each, adding up to 255).
fn encode_weights(out: &mut Vec<u8>, m: &MaterialWire) {
    let w = &m.weights;
    if w.points.len() != m.positions.len() || w.bones.is_empty() {
        out.extend_from_slice(&0u32.to_le_bytes());
        return;
    }
    out.extend_from_slice(&(w.bones.len() as u32).to_le_bytes());
    for b in &w.bones {
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b.as_bytes());
    }
    for p in &w.points {
        for (b, _) in p {
            out.extend_from_slice(&b.to_le_bytes());
        }
        out.extend(p.iter().map(|(_, w)| *w));
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], FormatError> {
        if self.0.len() < n {
            return Err(FormatError::Truncated);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }

    fn u32(&mut self) -> Result<u32, FormatError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4")))
    }

    fn f32(&mut self) -> Result<f32, FormatError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().expect("4")))
    }

    /// A count of items of `size` bytes, checked against what is left (so a broken count can't allocate much).
    fn count(&mut self, size: usize) -> Result<usize, FormatError> {
        let n = self.u32()? as usize;
        if n.saturating_mul(size) > self.0.len() {
            return Err(FormatError::Truncated);
        }
        Ok(n)
    }
}

/// Reads [`encode`]'s format.
pub fn parse(bytes: &[u8]) -> Result<Wireframe, FormatError> {
    let mut r = Reader(bytes);
    if r.take(4).map_err(|_| FormatError::Magic)? != MAGIC {
        return Err(FormatError::Magic);
    }
    let version = r.u32()?;
    if !(1..=VERSION).contains(&version) {
        return Err(FormatError::Version(version));
    }
    let count = r.count(12)?;
    let mut materials = Vec::with_capacity(count);
    for _ in 0..count {
        let len = r.count(1)?;
        let name = std::str::from_utf8(r.take(len)?)
            .map_err(|_| FormatError::Name)?
            .to_owned();
        let vertices = r.count(12)?;
        let edges = r.u32()? as usize;
        let mut positions = Vec::with_capacity(vertices);
        for _ in 0..vertices {
            positions.push([r.f32()?, r.f32()?, r.f32()?]);
        }
        if edges.saturating_mul(8) > r.0.len() {
            return Err(FormatError::Truncated);
        }
        let mut list = Vec::with_capacity(edges);
        for _ in 0..edges {
            let e = [r.u32()?, r.u32()?];
            if e.iter().any(|&i| i as usize >= vertices) {
                return Err(FormatError::Index);
            }
            list.push(e);
        }
        let surface = if version >= 2 {
            parse_surface(&mut r, version)?
        } else {
            Surface::default()
        };
        let parts = if version >= 3 {
            parse_parts(&mut r)?
        } else {
            Vec::new()
        };
        let weights = if version >= 7 {
            parse_weights(&mut r, positions.len())?
        } else {
            Weights::default()
        };
        materials.push(MaterialWire {
            name,
            positions,
            edges: list,
            surface,
            parts,
            weights,
        });
    }
    let keys = if version >= 5 {
        parse_keys(&mut r)?
    } else {
        Vec::new()
    };
    Ok(Wireframe { materials, keys })
}

fn parse_name(r: &mut Reader<'_>) -> Result<String, FormatError> {
    let len = r.count(1)?;
    Ok(std::str::from_utf8(r.take(len)?)
        .map_err(|_| FormatError::Name)?
        .to_owned())
}

fn parse_keys(r: &mut Reader<'_>) -> Result<Vec<KeyMesh>, FormatError> {
    let count = r.count(16)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let mesh = parse_name(r)?;
        let vertices = r.count(12)?;
        let edges = r.u32()? as usize;
        let mut positions = Vec::with_capacity(vertices);
        for _ in 0..vertices {
            positions.push([r.f32()?, r.f32()?, r.f32()?]);
        }
        if edges.saturating_mul(8) > r.0.len() {
            return Err(FormatError::Truncated);
        }
        let mut list = Vec::with_capacity(edges);
        for _ in 0..edges {
            let e = [r.u32()?, r.u32()?];
            if e.iter().any(|&i| i as usize >= vertices) {
                return Err(FormatError::Index);
            }
            list.push(e);
        }
        let shapes = r.count(8)?;
        let mut keys = Vec::with_capacity(shapes);
        for _ in 0..shapes {
            let name = parse_name(r)?;
            let moved = r.count(16)?;
            let mut indices = Vec::with_capacity(moved);
            for _ in 0..moved {
                let i = r.u32()?;
                if i as usize >= vertices {
                    return Err(FormatError::Index);
                }
                indices.push(i);
            }
            let mut list = Vec::with_capacity(moved);
            for i in indices {
                list.push((i, [r.f32()?, r.f32()?, r.f32()?]));
            }
            keys.push(KeyShape { name, moved: list });
        }
        out.push(KeyMesh {
            mesh,
            positions,
            edges: list,
            keys,
        });
    }
    Ok(out)
}

fn parse_weights(r: &mut Reader<'_>, points: usize) -> Result<Weights, FormatError> {
    let count = r.count(4)?;
    if count == 0 {
        return Ok(Weights::default());
    }
    let mut bones = Vec::with_capacity(count);
    for _ in 0..count {
        bones.push(parse_name(r)?);
    }
    if points.saturating_mul(12) > r.0.len() {
        return Err(FormatError::Truncated);
    }
    let mut list = Vec::with_capacity(points);
    for _ in 0..points {
        let raw = r.take(12)?;
        let bone = |k: usize| u16::from_le_bytes([raw[2 * k], raw[2 * k + 1]]);
        let p: [(u16, u8); 4] = std::array::from_fn(|k| {
            let b = bone(k);
            if b != NO_BONE && b as usize >= count {
                (NO_BONE, 0)
            } else {
                (b, raw[8 + k])
            }
        });
        list.push(p);
    }
    Ok(Weights {
        bones,
        points: list,
    })
}

fn parse_parts(r: &mut Reader<'_>) -> Result<Vec<MeshPart>, FormatError> {
    let count = r.count(12)?;
    let mut parts = Vec::with_capacity(count);
    for _ in 0..count {
        let len = r.count(1)?;
        let mesh = std::str::from_utf8(r.take(len)?)
            .map_err(|_| FormatError::Name)?
            .to_owned();
        parts.push(MeshPart {
            mesh,
            edges: r.u32()?,
            triangles: r.u32()?,
        });
    }
    Ok(parts)
}

fn parse_surface(r: &mut Reader<'_>, version: u32) -> Result<Surface, FormatError> {
    let vertices = r.count(20)?;
    let triangles = r.u32()? as usize;
    let mut positions = Vec::with_capacity(vertices);
    let mut uvs = Vec::with_capacity(vertices);
    for _ in 0..vertices {
        positions.push([r.f32()?, r.f32()?, r.f32()?]);
        uvs.push([r.f32()?, r.f32()?]);
    }
    if triangles.saturating_mul(12) > r.0.len() {
        return Err(FormatError::Truncated);
    }
    let mut list = Vec::with_capacity(triangles);
    for _ in 0..triangles {
        let t = [r.u32()?, r.u32()?, r.u32()?];
        if t.iter().any(|&i| i as usize >= vertices) {
            return Err(FormatError::Index);
        }
        list.push(t);
    }
    let mut normals = Vec::new();
    if version >= 9 {
        let count = r.count(6)?;
        if count != 0 && count != vertices {
            return Err(FormatError::Index);
        }
        let raw = r.take(count * 6)?.as_chunks::<6>().0;
        normals.extend(
            raw.iter()
                .map(|b| [0, 2, 4].map(|i| i16::from_le_bytes([b[i], b[i + 1]]))),
        );
    }
    Ok(Surface {
        positions,
        uvs,
        triangles: list,
        normals,
    })
}

/// Whether `path` is a wireframe file of the current [`VERSION`] (an older one is read again by the derive, so the
/// textured preview gets its surfaces).
pub fn is_current(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 8];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && &head[..4] == MAGIC
        && u32::from_le_bytes(head[4..].try_into().expect("4")) == VERSION
}

pub fn read(path: &Path) -> Result<Wireframe, FormatError> {
    parse(&std::fs::read(path)?)
}

/// Writes through a temp file and a rename (doc/storage.md, rules).
pub fn write(path: &Path, w: &Wireframe) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("wire.tmp");
    std::fs::write(&tmp, encode(w))?;
    std::fs::rename(&tmp, path)
}

/// Deletes the wireframe files no current input uses (after a derive; a changed model leaves its old one behind).
pub fn prune(cache_dir: &Path, inputs: &Inputs) {
    let keep: Vec<PathBuf> = inputs
        .inputs
        .iter()
        .map(|r| file_path(cache_dir, &r.hash))
        .collect();
    let Ok(entries) = std::fs::read_dir(cache_dir.join(FOLDER)) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if !keep.contains(&path) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The whole avatar's wireframes, by the merged model's material names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelWireframe {
    pub materials: Vec<MaterialWire>,
    /// Every material together, thinned to [`CONTEXT_EDGES`] (drawn faintly behind the material shown).
    pub context: MaterialWire,
    /// The meshes with shape keys, by the merged model's mesh names (task 103).
    pub keys: Vec<KeyMesh>,
}

impl ModelWireframe {
    pub fn material(&self, name: &str) -> Option<&MaterialWire> {
        self.materials.iter().find(|m| m.name == name)
    }

    /// The shape keys of mesh `mesh` (task 103), if the derive wrote them.
    pub fn key_mesh(&self, mesh: &str) -> Option<&KeyMesh> {
        self.keys.iter().find(|k| k.mesh == mesh)
    }

    /// Per material, the edges and faces of the meshes `keep` picks (task 062: the meshes page). A material from a
    /// file before version 3 says nothing of its meshes: it counts as on every mesh `model` has it in a slot (so
    /// it is wholly in or out, right unless meshes share it).
    pub fn meshes(
        &self,
        model: Option<&crate::derived::ModelData>,
        keep: impl Fn(&str) -> bool,
    ) -> Vec<MaterialWire> {
        self.materials
            .iter()
            .filter_map(|m| {
                if !m.parts.is_empty() {
                    return m.of_meshes(&keep);
                }
                let on_kept = model.is_some_and(|d| {
                    d.meshes.iter().any(|mesh| {
                        keep(&mesh.name)
                            && mesh.material_slots.iter().flatten().any(|s| *s == m.name)
                    })
                });
                on_kept.then(|| m.clone())
            })
            .collect()
    }

    /// The model without the meshes `off` picks, the faint context made again from what is left (doc/ui/previews.md,
    /// previews leave Off meshes out). `model` places a material from a file before version 3, as in [`Self::meshes`].
    pub fn without_meshes(
        &self,
        model: Option<&crate::derived::ModelData>,
        off: impl Fn(&str) -> bool,
    ) -> Self {
        let materials = self.meshes(model, |m| !off(m));
        let mut all = MaterialWire::default();
        for m in &materials {
            all.append(m);
        }
        Self {
            context: all.thinned(CONTEXT_EDGES),
            materials,
            keys: self.keys.clone(),
        }
    }

    /// Puts files together, each with its material renames (an additional model's materials whose names
    /// clashed; a name not in the map stays).
    pub fn from_files(files: Vec<(Wireframe, BTreeMap<String, String>)>) -> Self {
        let mut out = ModelWireframe::default();
        for (w, renames) in files {
            out.keys.extend(w.keys);
            for m in w.materials {
                let name = renames.get(&m.name).cloned().unwrap_or(m.name.clone());
                match out.materials.iter_mut().find(|x| x.name == name) {
                    Some(x) => x.append(&m),
                    None => out.materials.push(MaterialWire { name, ..m }),
                }
            }
        }
        let mut all = MaterialWire::default();
        for m in &out.materials {
            all.append(m);
        }
        out.context = all.thinned(CONTEXT_EDGES);
        out
    }
}

/// Reads the wireframes of the model `model` (main input) and of the additional models in `derived`, from the
/// files the last derive wrote. `None` when the main model's file is missing or unreadable (the cache was
/// cleared: the next derive reads the model again); a missing additional model's file is left out.
pub fn for_model(
    cache_dir: &Path,
    inputs: &Inputs,
    model: &Path,
    derived: &DerivedData,
) -> Option<ModelWireframe> {
    let main = read(&file_path(cache_dir, &inputs.get(model)?.hash)).ok()?;
    let mut files = vec![(main, BTreeMap::new())];
    for add in &derived.additional_models {
        let Some(record) = inputs.get(Path::new(&add.path)) else {
            continue;
        };
        let Ok(mut w) = read(&file_path(cache_dir, &record.hash)) else {
            continue;
        };
        for m in &mut w.materials {
            m.translate(add.offset);
            // the merged model's mesh names (a mesh whose name clashed was renamed)
            for p in &mut m.parts {
                if let Some(name) = add.meshes.get(&p.mesh) {
                    p.mesh.clone_from(name);
                }
            }
            // the main armature's bones (task 114)
            for b in &mut m.weights.bones {
                if let Some(name) = add.bones.get(b.as_str()) {
                    b.clone_from(name);
                }
            }
        }
        for k in &mut w.keys {
            k.translate(add.offset);
            if let Some(name) = add.meshes.get(&k.mesh) {
                k.mesh.clone_from(name);
            }
        }
        files.push((w, add.materials.clone()));
    }
    Some(ModelWireframe::from_files(files))
}

/// The wireframe the last derive wrote for the input at `path` (the main model or an additional one, with the
/// file's own material names, not moved); none when it has no record or no readable file.
pub fn for_input(cache_dir: &Path, inputs: &Inputs, path: &Path) -> Option<Wireframe> {
    read(&file_path(cache_dir, &inputs.get(path)?.hash)).ok()
}

// ---------------------------------------------------------------- camera

/// The margin around a framed material (share of the view's half size).
const MARGIN: f32 = 0.9;
/// The angles of a fresh view: a little from the character's right and from above.
pub const DEFAULT_YAW: f32 = -0.45;
pub const DEFAULT_PITCH: f32 = 0.25;
/// The zoom's limits.
pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 50.0;
/// The perspective camera's distance from the centre at zoom 1, in radii: the framed sphere then spans about 32 of
/// the 36 degrees the view's smaller side sees.
const DISTANCE: f32 = 3.42;
/// Zooming in brings the camera this near (in radii) and no nearer, so it never gets into what is framed; from there
/// on the lens gets longer instead.
const MIN_DISTANCE: f32 = 1.2;
/// What is nearer to the camera than this share of its distance is cut off.
const NEAR: f32 = 0.1;
/// How long a [`Glide`] takes (seconds).
pub const GLIDE_SECONDS: f32 = 0.25;

/// The view moving from one camera to another over [`GLIDE_SECONDS`], fast at first and slowing down (task 118:
/// framing again, keyboard zoom, the pivot following a new focus).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glide {
    pub from: View,
    pub to: View,
    /// When it started (seconds, on the caller's clock).
    pub start: f64,
}

impl Glide {
    /// The share of the way done at `now`, 0 to 1.
    fn progress(&self, now: f64) -> f32 {
        (((now - self.start) / GLIDE_SECONDS as f64) as f32).clamp(0.0, 1.0)
    }

    /// The view at `now`: eased out (cubic), exactly `to` once done.
    pub fn at(&self, now: f64) -> View {
        let t = self.progress(now);
        if t >= 1.0 {
            return self.to;
        }
        View::lerp(&self.from, &self.to, 1.0 - (1.0 - t).powi(3))
    }

    pub fn done(&self, now: f64) -> bool {
        self.progress(now) >= 1.0
    }
}

/// How a [`View`] draws depth (task 152).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lens {
    /// Near parts larger, as the eye sees them.
    #[default]
    Perspective,
    /// Every part at the same scale, however near.
    Orthographic,
}

/// An orbit camera around `center`. Yaw turns about the up axis (Z), pitch tilts the view from above (positive) or
/// below; zoom 1 fits a sphere of `radius` in the view. Both lenses show the plane through `center` that faces the
/// viewer at the same scale ([`View::scale`]), so changing the lens, moving and zooming mean the same there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub center: [f32; 3],
    pub radius: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    /// Moved sideways / up, in world units on the screen plane.
    pub pan: [f32; 2],
    pub lens: Lens,
}

/// A projected point: position in the view (pixels from its top left) and depth (-1 nearest to 1 farthest, inside
/// the framing sphere).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projected {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
}

impl View {
    /// Looks at the whole of `bounds` (a fresh view: default angles, zoom 1).
    pub fn framed(bounds: Bounds) -> Self {
        Self {
            center: bounds.center(),
            radius: bounds.radius().max(1e-4),
            yaw: DEFAULT_YAW,
            pitch: DEFAULT_PITCH,
            zoom: 1.0,
            pan: [0.0, 0.0],
            lens: Lens::default(),
        }
    }

    /// Turns the view by a drag of `dx`, `dy` pixels.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx * 0.01) % std::f32::consts::TAU;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.55, 1.55);
    }

    /// Zooms by a scroll of `steps` (positive = closer).
    pub fn zoom_by(&mut self, steps: f32) {
        self.zoom = (self.zoom * (steps * 0.003).exp()).clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// Moves the view by a drag of `dx`, `dy` pixels in a view of `size`.
    pub fn pan_by(&mut self, dx: f32, dy: f32, size: [f32; 2]) {
        let s = self.scale(size);
        self.pan[0] += dx / s;
        self.pan[1] -= dy / s;
    }

    /// Zooms by `factor` (above 1 = closer) about the point `at` (pixels from the view's top left) in a view of
    /// `size`: what is under `at` stays under it (task 118; in perspective what is there at the centre's depth). The
    /// zoom keeps its limits.
    pub fn zoom_at(&mut self, factor: f32, at: [f32; 2], size: [f32; 2]) {
        let half = [size[0] / 2.0, size[1] / 2.0];
        let s = self.scale(size);
        // the point under `at` on the screen plane, from the pivot (world units)
        let wx = (at[0] - half[0]) / s - self.pan[0];
        let wy = (half[1] - at[1]) / s - self.pan[1];
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let s = self.scale(size);
        self.pan = [(at[0] - half[0]) / s - wx, (half[1] - at[1]) / s - wy];
    }

    /// The same picture turning about `pivot` instead (task 118): the pivot becomes the centre and the pan makes
    /// up for it, so nothing moves on the screen. In perspective the camera stays where it is: its distance to the
    /// pivot is another one, and the radius (which it is measured in) changes with it.
    pub fn with_pivot(&self, pivot: [f32; 3]) -> View {
        let d = [0, 1, 2].map(|i| pivot[i] - self.center[i]);
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let x1 = d[0] * cy - d[1] * sy;
        let y1 = d[0] * sy + d[1] * cy;
        let up = d[2] * cp + y1 * sp;
        let radius = match self.lens {
            Lens::Orthographic => self.radius,
            Lens::Perspective => {
                let depth = y1 * cp - d[2] * sp;
                // a pivot behind the camera (or nearly) would turn it round
                self.radius * (1.0 + depth / self.distance()).max(NEAR)
            }
        };
        View {
            center: pivot,
            radius,
            pan: [self.pan[0] + x1, self.pan[1] + up],
            ..*self
        }
    }

    /// Between `a` (`t` 0) and `b` (`t` 1): the zoom evenly in scale, the turn the short way round.
    pub fn lerp(a: &View, b: &View, t: f32) -> View {
        let mix = |x: f32, y: f32| x + (y - x) * t;
        let tau = std::f32::consts::TAU;
        let mut turn = (b.yaw - a.yaw).rem_euclid(tau);
        if turn > std::f32::consts::PI {
            turn -= tau;
        }
        View {
            center: [0, 1, 2].map(|i| mix(a.center[i], b.center[i])),
            radius: mix(a.radius, b.radius),
            yaw: (a.yaw + turn * t) % tau,
            pitch: mix(a.pitch, b.pitch),
            zoom: (a.zoom.ln() + (b.zoom.ln() - a.zoom.ln()) * t).exp(),
            pan: [mix(a.pan[0], b.pan[0]), mix(a.pan[1], b.pan[1])],
            lens: b.lens,
        }
    }

    /// The perspective camera's distance from the plane through the centre: nearer with the zoom, down to
    /// [`MIN_DISTANCE`].
    fn distance(&self) -> f32 {
        self.radius * (DISTANCE / self.zoom).max(MIN_DISTANCE)
    }

    /// Pixels per world unit in a view of `size` (in perspective: at the centre's depth).
    pub fn scale(&self, size: [f32; 2]) -> f32 {
        self.zoom * MARGIN * size[0].min(size[1]) / (2.0 * self.radius)
    }

    /// Where `p` lands in a view of `size` (pixels).
    pub fn project(&self, p: [f32; 3], size: [f32; 2]) -> Projected {
        self.projector(size).project(p)
    }

    /// The projection with its sines and cosines worked out once, for many points.
    pub fn projector(&self, size: [f32; 2]) -> Projector {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Projector {
            view: *self,
            sy,
            cy,
            sp,
            cp,
            scale: self.scale(size),
            distance: match self.lens {
                Lens::Perspective => Some(self.distance()),
                Lens::Orthographic => None,
            },
            half: [size[0] / 2.0, size[1] / 2.0],
        }
    }
}

/// [`View::projector`]. Its view space: x right, y up, z the depth from the plane through the view's centre (farther
/// is larger), in world units, the pan included.
#[derive(Debug, Clone, Copy)]
pub struct Projector {
    view: View,
    sy: f32,
    cy: f32,
    sp: f32,
    cp: f32,
    scale: f32,
    /// The camera's distance from the plane through the centre; none: orthographic.
    distance: Option<f32>,
    half: [f32; 2],
}

impl Projector {
    pub fn project(&self, p: [f32; 3]) -> Projected {
        let v = self.to_view(p);
        let [x, y] = self.to_screen(v);
        Projected {
            x,
            y,
            depth: self.shade_depth(v[2]),
        }
    }

    /// `p` in the view space.
    pub fn to_view(&self, p: [f32; 3]) -> [f32; 3] {
        let c = self.view.center;
        let v = self.turned([p[0] - c[0], p[1] - c[1], p[2] - c[2]]);
        [v[0] + self.view.pan[0], v[1] + self.view.pan[1], v[2]]
    }

    /// The direction `d` in the view space.
    pub fn turned(&self, d: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = d;
        // about Z: the camera starts in front of the character (at -Y, looking along +Y)
        let x1 = x * self.cy - y * self.sy;
        let y1 = x * self.sy + y * self.cy;
        // tilt: from above, farther points rise on the screen
        [x1, z * self.cp + y1 * self.sp, y1 * self.cp - z * self.sp]
    }

    /// The world direction that goes `right` and `up` on the screen, at one depth.
    pub fn across(&self, right: f32, up: f32) -> [f32; 3] {
        [
            right * self.cy + up * self.sy * self.sp,
            -right * self.sy + up * self.cy * self.sp,
            up * self.cp,
        ]
    }

    /// Where a point of the view space lands (pixels). One behind the camera (see [`Self::near`]) is taken as just
    /// in front of it, so it never lands mirrored.
    pub fn to_screen(&self, v: [f32; 3]) -> [f32; 2] {
        let s = self.scale_at(v[2]);
        [self.half[0] + v[0] * s, self.half[1] - v[1] * s]
    }

    /// Pixels per world unit at the depth `z` of the view space.
    pub fn scale_at(&self, z: f32) -> f32 {
        match self.distance {
            Some(d) => self.scale * d / (d + z).max(d * NEAR),
            None => self.scale,
        }
    }

    /// The nearest depth of the view space that is drawn.
    pub fn near(&self) -> f32 {
        self.distance
            .map_or(f32::NEG_INFINITY, |d| d * (NEAR - 1.0))
    }

    /// Whether `p` is in front of the camera.
    pub fn in_front(&self, p: [f32; 3]) -> bool {
        // a handle dragged up to the near plane is still there
        self.to_view(p)[2] >= self.near() * 1.001
    }

    /// The camera's distance from the plane through the centre in perspective.
    pub fn distance(&self) -> Option<f32> {
        self.distance
    }

    /// [`Projected::depth`] of a depth of the view space.
    pub fn shade_depth(&self, z: f32) -> f32 {
        (z / self.view.radius).clamp(-1.0, 1.0)
    }

    /// The part of the segment `a`-`b` (view space) in front of the camera.
    pub fn clip(&self, a: [f32; 3], b: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
        let near = self.near();
        match (a[2] >= near, b[2] >= near) {
            (true, true) => Some((a, b)),
            (false, false) => None,
            (true, false) => Some((a, self.at_near(a, b).0)),
            (false, true) => Some((self.at_near(a, b).0, b)),
        }
    }

    /// Where the segment `a`-`b` (view space, one end behind the near plane) meets it, and the share of the way.
    pub fn at_near(&self, a: [f32; 3], b: [f32; 3]) -> ([f32; 3], f32) {
        let t = (self.near() - a[2]) / (b[2] - a[2]);
        ([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t), t)
    }

    /// The direction from the camera to the point `v` of the view space, in the view space (not of length 1).
    pub fn sight(&self, v: [f32; 3]) -> [f32; 3] {
        match self.distance {
            Some(d) => [v[0], v[1], d + v[2]],
            None => [0.0, 0.0, 1.0],
        }
    }

    /// How a point at `p` moves on the screen going along the world direction `d`: pixels per world unit, there.
    pub fn tangent(&self, p: [f32; 3], d: [f32; 3]) -> [f32; 2] {
        let (v, d) = (self.to_view(p), self.turned(d));
        let s = self.scale_at(v[2]);
        // the picture also spreads from the middle as the point comes nearer
        let spread = self.distance.map_or(0.0, |dist| d[2] / (dist + v[2]));
        [(d[0] - v[0] * spread) * s, -(d[1] - v[1] * spread) * s]
    }

    /// How far (world units) a point at `p` goes along the world direction `d` for a drag by `delta` pixels, so it
    /// keeps up with the pointer along that direction at any depth. It stays in front of the camera, and comes to a
    /// stop far behind the centre when the pointer passes the direction's vanishing point.
    pub fn slide(&self, p: [f32; 3], d: [f32; 3], delta: [f32; 2]) -> f32 {
        let [tx, ty] = self.tangent(p, d);
        let len = tx.hypot(ty);
        if len < 1e-6 {
            return 0.0;
        }
        // along the direction's line on the screen
        let (ex, ey) = (tx / len, ty / len);
        let pixels = delta[0] * ex + delta[1] * ey;
        let Some(dist) = self.distance else {
            return pixels / len;
        };
        let (v, d) = (self.to_view(p), self.turned(d));
        let w = dist + v[2];
        let near = dist * NEAR;
        if w < near * 0.99 {
            return 0.0;
        }
        // solves f·(a + b·t) / (w + d·t) = its place now + pixels
        let f = self.scale * dist;
        let (a, b) = (v[0] * ex - v[1] * ey, d[0] * ex - d[1] * ey);
        let to = f * a / w + pixels;
        let k = f * b - to * d[2];
        let t = if k > 1e-6 * f {
            pixels * w / k
        } else {
            f32::INFINITY.copysign(pixels)
        };
        if d[2].abs() < 1e-6 {
            return if t.is_finite() { t } else { 0.0 };
        }
        let ends = [near, (4.0 * dist).max(w)].map(|end| (end - w) / d[2]);
        t.clamp(ends[0].min(ends[1]).min(0.0), ends[0].max(ends[1]).max(0.0))
    }
}

#[cfg(test)]
mod tests;
