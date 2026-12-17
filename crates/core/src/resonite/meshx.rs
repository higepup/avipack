//! MeshX, Resonite's mesh asset (doc/resonite_package.md, MeshX): version 7, the body LZ4-compressed in lz4net
//! `LZ4Stream` chunks as in the reference package.

/// Mesh data in Resonite's space (left-handed, Y up, metres; Unity's conventions).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    /// Empty: no normals.
    pub normals: Vec<[f32; 3]>,
    /// `w` = handedness (bitangent = cross(normal, tangent) * w). Empty: no tangents.
    pub tangents: Vec<[f32; 4]>,
    /// Vertex colours RGBA, linear (the header's colour profile is `Linear`). Empty: no colours.
    pub colors: Vec<[f32; 4]>,
    /// Four bone indices (into `bones`, -1 unused) and weights per vertex. Empty: not skinned.
    pub bone_bindings: Vec<([i32; 4], [f32; 4])>,
    /// UV channels, 2 floats per vertex each.
    pub uvs: Vec<Vec<[f32; 2]>>,
    /// Triangles per submesh (one per material slot).
    pub submeshes: Vec<Vec<[u32; 3]>>,
    /// Bone name and bind pose (row-major, translation in m03 / m13 / m23; mesh space -> bone space).
    pub bones: Vec<(String, [f32; 16])>,
    pub blendshapes: Vec<BlendShape>,
}

/// One blendshape with a single frame at weight 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlendShape {
    pub name: String,
    pub position_deltas: Vec<[f32; 3]>,
    /// Empty: no normal deltas.
    pub normal_deltas: Vec<[f32; 3]>,
}

pub const VERSION: i32 = 7;
const FLAG_NORMALS: u32 = 1;
const FLAG_TANGENTS: u32 = 2;
const FLAG_COLORS: u32 = 4;
const FLAG_BONES: u32 = 8;
/// `MeshX` body encoding: LZ4 (what Resonite writes).
const ENCODING_LZ4: u8 = 1;
/// lz4net's default `LZ4Stream` block size.
const CHUNK: usize = 1 << 20;
/// Chunk flags of a compressed chunk as the reference has them (compressed | high compression).
const CHUNK_COMPRESSED: u64 = 3;

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.submeshes.iter().map(Vec::len).sum()
    }
}

/// Encodes the mesh; every per-vertex list must be empty or have one entry per vertex.
pub fn encode(mesh: &Mesh) -> Vec<u8> {
    let n = mesh.positions.len();
    let mut flags = 0;
    if !mesh.normals.is_empty() {
        assert_eq!(mesh.normals.len(), n, "normals per vertex");
        flags |= FLAG_NORMALS;
    }
    if !mesh.tangents.is_empty() {
        assert_eq!(mesh.tangents.len(), n, "tangents per vertex");
        flags |= FLAG_TANGENTS;
    }
    if !mesh.colors.is_empty() {
        assert_eq!(mesh.colors.len(), n, "colours per vertex");
        flags |= FLAG_COLORS;
    }
    if !mesh.bone_bindings.is_empty() {
        assert_eq!(mesh.bone_bindings.len(), n, "bone bindings per vertex");
        flags |= FLAG_BONES;
    }
    let mut out = Vec::new();
    string(&mut out, "MeshX");
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    for count in [
        n,
        mesh.submeshes.len(),
        mesh.bones.len(),
        mesh.blendshapes.len(),
        mesh.uvs.len(),
    ] {
        varint(&mut out, count as u64);
    }
    out.extend(mesh.uvs.iter().map(|_| 2u8));
    // the colour profile: the vertex colours are linear, as glTF's COLOR_0
    string(&mut out, "Linear");
    out.push(ENCODING_LZ4);

    let mut body = Vec::with_capacity(body_size(mesh));
    floats(&mut body, mesh.positions.iter().flatten());
    floats(&mut body, mesh.normals.iter().flatten());
    floats(&mut body, mesh.tangents.iter().flatten());
    floats(&mut body, mesh.colors.iter().flatten());
    for (idx, w) in &mesh.bone_bindings {
        for i in idx {
            varint(&mut body, i64::from(*i) as u64);
        }
        floats(&mut body, w.iter());
    }
    for uv in &mesh.uvs {
        assert_eq!(uv.len(), n, "UVs per vertex");
        floats(&mut body, uv.iter().flatten());
    }
    for tris in &mesh.submeshes {
        string(&mut body, "Triangles");
        varint(&mut body, tris.len() as u64);
        for i in tris.iter().flatten() {
            body.extend_from_slice(&(*i as i32).to_le_bytes());
        }
    }
    for (name, pose) in &mesh.bones {
        string(&mut body, name);
        floats(&mut body, pose.iter());
    }
    for shape in &mesh.blendshapes {
        assert_eq!(
            shape.position_deltas.len(),
            n,
            "blendshape deltas per vertex"
        );
        string(&mut body, &shape.name);
        let normals = !shape.normal_deltas.is_empty();
        varint(&mut body, u64::from(normals));
        varint(&mut body, 1);
        body.extend_from_slice(&1f32.to_le_bytes());
        floats(&mut body, shape.position_deltas.iter().flatten());
        if normals {
            assert_eq!(shape.normal_deltas.len(), n, "normal deltas per vertex");
            floats(&mut body, shape.normal_deltas.iter().flatten());
        }
    }
    lz4_stream(&mut out, &body);
    out
}

fn body_size(m: &Mesh) -> usize {
    let n = m.positions.len();
    let shapes: usize = m
        .blendshapes
        .iter()
        .map(|b| 8 + 12 * (b.position_deltas.len() + b.normal_deltas.len()))
        .sum();
    n * (12 + 12 + 16 + 16 + 24 + 8 * m.uvs.len())
        + 12 * m.triangle_count()
        + 64 * m.bones.len()
        + shapes
}

fn floats<'a>(out: &mut Vec<u8>, values: impl Iterator<Item = &'a f32>) {
    for f in values {
        out.extend_from_slice(&f.to_le_bytes());
    }
}

/// .NET 7-bit varint; a negative `i32` goes in as its 64-bit two's complement (10 bytes).
pub(crate) fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// .NET `BinaryWriter.Write(string)`: varint byte length + UTF-8.
fn string(out: &mut Vec<u8>, s: &str) {
    varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

/// lz4net `LZ4Stream` chunks: varint flags, varint original length, varint compressed length (compressed chunks
/// only), then the LZ4 block or the raw bytes when compressing does not help.
fn lz4_stream(out: &mut Vec<u8>, body: &[u8]) {
    for chunk in body.chunks(CHUNK) {
        let block = lz4_flex::block::compress(chunk);
        if block.len() < chunk.len() {
            varint(out, CHUNK_COMPRESSED);
            varint(out, chunk.len() as u64);
            varint(out, block.len() as u64);
            out.extend_from_slice(&block);
        } else {
            varint(out, 0);
            varint(out, chunk.len() as u64);
            out.extend_from_slice(chunk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_follow_dotnet() {
        let mut out = Vec::new();
        varint(&mut out, 300);
        assert_eq!(out, [0xac, 0x02]);
        out.clear();
        varint(&mut out, -1i64 as u64);
        assert_eq!(out.len(), 10);
        assert_eq!(out[9], 0x01);
    }

    #[test]
    fn header_matches_the_reference_layout() {
        let mesh = Mesh {
            positions: vec![[0.0; 3]; 3],
            normals: vec![[0.0, 1.0, 0.0]; 3],
            uvs: vec![vec![[0.0; 2]; 3]],
            submeshes: vec![vec![[0, 1, 2]]],
            ..Mesh::default()
        };
        let bytes = encode(&mesh);
        assert!(bytes.starts_with(
            b"\x05MeshX\x07\x00\x00\x00\x01\x00\x00\x00\x03\x01\x00\x00\x01\x02\x06Linear\x01"
        ));
    }

    #[test]
    fn colours_are_flagged() {
        let mesh = Mesh {
            positions: vec![[0.0; 3]; 3],
            colors: vec![[1.0, 0.5, 0.0, 1.0]; 3],
            submeshes: vec![vec![[0, 1, 2]]],
            ..Mesh::default()
        };
        let bytes = encode(&mesh);
        assert!(bytes.starts_with(b"\x05MeshX\x07\x00\x00\x00\x04\x00\x00\x00"));
    }
}
