//! Reader for `.resonitepackage` files, test-only (task 021). Decodes the parts described in
//! doc/resonite_package.md: the ZIP layout, the `R-Main.record` JSON, the main asset (`FrDT` header,
//! Brotli, BSON) and MeshX meshes. Kept small and dependency-light so the writer (task 022) can
//! check its output against the reference packages with it.

#![allow(dead_code)] // each test binary uses a different part

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

pub mod dump;

/// BSON value, objects keep their key order (Resonite writes them in a fixed order).
#[derive(Debug, Clone, PartialEq)]
pub enum Bson {
    Null,
    Bool(bool),
    Int32(i32),
    Int64(i64),
    Double(f64),
    String(String),
    Array(Vec<Bson>),
    Object(Vec<(String, Bson)>),
}

impl Bson {
    pub fn get(&self, key: &str) -> Option<&Bson> {
        match self {
            Bson::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    /// `get` that panics with the key name, for tests.
    pub fn at(&self, key: &str) -> &Bson {
        self.get(key).unwrap_or_else(|| panic!("missing key {key}"))
    }
    pub fn str(&self) -> &str {
        match self {
            Bson::String(s) => s,
            other => panic!("not a string: {other:?}"),
        }
    }
    pub fn arr(&self) -> &[Bson] {
        match self {
            Bson::Array(a) => a,
            other => panic!("not an array: {other:?}"),
        }
    }
    pub fn keys(&self) -> Vec<&str> {
        match self {
            Bson::Object(fields) => fields.iter().map(|(k, _)| k.as_str()).collect(),
            _ => vec![],
        }
    }
    /// `{"ID": ..., "Data": x}` wrapper of every synced member: returns `x`.
    pub fn data(&self) -> &Bson {
        self.at("Data")
    }

    /// Pretty JSON with the key order kept (serde_json's map would sort the keys).
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write_json(&mut out, 0);
        out.push('\n');
        out
    }
    fn write_json(&self, out: &mut String, depth: usize) {
        let pad = |out: &mut String, d: usize| {
            out.push('\n');
            out.push_str(&" ".repeat(d));
        };
        match self {
            Bson::Null => out.push_str("null"),
            Bson::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Bson::Int32(i) => out.push_str(&i.to_string()),
            Bson::Int64(i) => out.push_str(&i.to_string()),
            Bson::Double(f) => out.push_str(
                &serde_json::Number::from_f64(*f).map_or("null".into(), |n| n.to_string()),
            ),
            Bson::String(s) => out.push_str(&serde_json::to_string(s).unwrap()),
            Bson::Array(a) if a.is_empty() => out.push_str("[]"),
            Bson::Object(o) if o.is_empty() => out.push_str("{}"),
            Bson::Array(a) => {
                // short arrays of numbers / strings (vectors, colours) on one line
                if a.len() <= 16
                    && a.iter()
                        .all(|v| !matches!(v, Bson::Array(_) | Bson::Object(_)))
                {
                    out.push('[');
                    for (i, v) in a.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        v.write_json(out, depth);
                    }
                    out.push(']');
                    return;
                }
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    pad(out, depth + 1);
                    v.write_json(out, depth + 1);
                }
                pad(out, depth);
                out.push(']');
            }
            Bson::Object(o) => {
                out.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    pad(out, depth + 1);
                    out.push_str(&serde_json::to_string(k).unwrap());
                    out.push_str(": ");
                    v.write_json(out, depth + 1);
                }
                pad(out, depth);
                out.push('}');
            }
        }
    }
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn new(b: &'a [u8]) -> Self {
        Cursor { b, i: 0 }
    }
    fn take(&mut self, n: usize) -> &'a [u8] {
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        s
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn i32(&mut self) -> i32 {
        i32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn i64(&mut self) -> i64 {
        i64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn f64(&mut self) -> f64 {
        f64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn f32s<const N: usize>(&mut self) -> [f32; N] {
        std::array::from_fn(|_| self.f32())
    }
    /// .NET `Write7BitEncodedInt64`-style varint (little-endian groups of 7 bits).
    fn varint(&mut self) -> u64 {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = self.u8();
            v |= u64::from(b & 0x7f) << shift;
            shift += 7;
            if b < 0x80 {
                return v;
            }
        }
    }
    /// .NET `BinaryWriter.Write(string)`: varint byte length + UTF-8.
    fn string(&mut self) -> String {
        let n = self.varint() as usize;
        String::from_utf8(self.take(n).to_vec()).unwrap()
    }
    fn cstring(&mut self) -> String {
        let end = self.b[self.i..].iter().position(|&c| c == 0).unwrap();
        let s = String::from_utf8(self.take(end).to_vec()).unwrap();
        self.i += 1;
        s
    }
    fn done(&self) -> bool {
        self.i >= self.b.len()
    }
}

pub fn decode_bson(bytes: &[u8]) -> Bson {
    let mut c = Cursor::new(bytes);
    let doc = bson_doc(&mut c, false);
    assert!(c.done(), "trailing bytes after BSON document");
    doc
}

fn bson_doc(c: &mut Cursor, array: bool) -> Bson {
    let start = c.i;
    let len = c.i32() as usize;
    let mut fields = Vec::new();
    loop {
        let t = c.u8();
        if t == 0 {
            break;
        }
        let key = c.cstring();
        let v = match t {
            0x01 => Bson::Double(c.f64()),
            0x02 => {
                let n = c.i32() as usize;
                let s = String::from_utf8(c.take(n - 1).to_vec()).unwrap();
                c.i += 1;
                Bson::String(s)
            }
            0x03 => bson_doc(c, false),
            0x04 => bson_doc(c, true),
            0x08 => Bson::Bool(c.u8() != 0),
            0x0a => Bson::Null,
            0x10 => Bson::Int32(c.i32()),
            0x12 => Bson::Int64(c.i64()),
            other => panic!("unsupported BSON type {other:#x} for {key}"),
        };
        fields.push((key, v));
    }
    assert_eq!(c.i - start, len, "BSON document length");
    if array {
        Bson::Array(fields.into_iter().map(|(_, v)| v).collect())
    } else {
        Bson::Object(fields)
    }
}

/// Main asset of a record: `FrDT`, i32 version (0), compression byte (0 none, 1 LZ4, 2 LZMA, 3 Brotli).
pub fn decode_data_tree(bytes: &[u8]) -> (i32, u8, Bson) {
    let mut c = Cursor::new(bytes);
    assert_eq!(c.take(4), b"FrDT", "data tree magic");
    let version = c.i32();
    let compression = c.u8();
    let rest = &bytes[c.i..];
    let raw = match compression {
        3 => {
            let mut out = Vec::new();
            brotli::Decompressor::new(rest, 4096)
                .read_to_end(&mut out)
                .unwrap();
            out
        }
        other => panic!("data tree compression {other} not handled by this reader"),
    };
    (version, compression, decode_bson(&raw))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub struct Package {
    /// every ZIP entry, in archive order
    pub entries: Vec<String>,
    pub record: serde_json::Value,
    /// `Assets/<sha256>` contents by hash
    pub assets: BTreeMap<String, Vec<u8>>,
    /// `Metadata/<sha256>.<kind>` contents by file name
    pub metadata: BTreeMap<String, Vec<u8>>,
    /// hash of the main asset (the record's `assetUri`)
    pub main_hash: String,
}

pub fn read_package(path: &Path) -> Package {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut entries = Vec::new();
    let mut files = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        entries.push(f.name().to_string());
        files.insert(f.name().to_string(), data);
    }
    let record: serde_json::Value = serde_json::from_slice(&files["R-Main.record"]).unwrap();
    let uri = record["assetUri"].as_str().unwrap();
    let main_hash = uri.strip_prefix("packdb:///").unwrap().to_string();
    let mut assets = BTreeMap::new();
    let mut metadata = BTreeMap::new();
    for (name, data) in files {
        if let Some(h) = name.strip_prefix("Assets/") {
            assets.insert(h.to_string(), data);
        } else if let Some(m) = name.strip_prefix("Metadata/") {
            metadata.insert(m.to_string(), data);
        }
    }
    Package {
        entries,
        record,
        assets,
        metadata,
        main_hash,
    }
}

// ---------------------------------------------------------------- MeshX

#[derive(Debug, Default)]
pub struct MeshX {
    pub version: i32,
    /// bit 0 normals, 1 tangents, 2 colours, 3 bone bindings
    pub flags: u32,
    pub uv_dimensions: Vec<u8>,
    pub profile: String,
    /// 0 plain, 1 LZ4, 2 LZMA
    pub encoding: u8,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub colors: Vec<[f32; 4]>,
    /// four bone indices (-1 = unused) and four weights per vertex
    pub bone_bindings: Vec<([i64; 4], [f32; 4])>,
    /// per channel, `dimension` floats per vertex
    pub uvs: Vec<Vec<f32>>,
    /// topology name and indices
    pub submeshes: Vec<(String, Vec<i32>)>,
    /// name and bind pose (row-major m00..m33, translation in m03 / m13 / m23)
    pub bones: Vec<(String, [f32; 16])>,
    pub blendshapes: Vec<BlendShape>,
}

#[derive(Debug)]
pub struct BlendShape {
    pub name: String,
    /// bit 0 normal deltas, 1 tangent deltas
    pub flags: u64,
    /// weight and position deltas (normal / tangent deltas are skipped)
    pub frames: Vec<(f32, Vec<[f32; 3]>)>,
}

pub fn decode_meshx(bytes: &[u8]) -> MeshX {
    let mut c = Cursor::new(bytes);
    let mut m = MeshX::default();
    assert_eq!(c.string(), "MeshX");
    m.version = c.i32();
    m.flags = c.u32();
    let vertices = c.varint() as usize;
    let submeshes = c.varint() as usize;
    let bones = c.varint() as usize;
    let blendshapes = c.varint() as usize;
    let channels = c.varint() as usize;
    m.uv_dimensions = (0..channels).map(|_| c.u8()).collect();
    m.profile = c.string();
    m.encoding = c.u8();
    let body = match m.encoding {
        0 => bytes[c.i..].to_vec(),
        1 => lz4_stream(&mut c),
        other => panic!("MeshX encoding {other} not handled by this reader"),
    };
    let mut c = Cursor::new(&body);
    m.positions = (0..vertices).map(|_| c.f32s()).collect();
    if m.flags & 1 != 0 {
        m.normals = (0..vertices).map(|_| c.f32s()).collect();
    }
    if m.flags & 2 != 0 {
        m.tangents = (0..vertices).map(|_| c.f32s()).collect();
    }
    if m.flags & 4 != 0 {
        m.colors = (0..vertices).map(|_| c.f32s()).collect();
    }
    if m.flags & 8 != 0 {
        m.bone_bindings = (0..vertices)
            .map(|_| {
                let idx = std::array::from_fn(|_| c.varint() as i64);
                (idx, c.f32s())
            })
            .collect();
    }
    for &d in &m.uv_dimensions {
        m.uvs
            .push((0..vertices * d as usize).map(|_| c.f32()).collect());
    }
    for _ in 0..submeshes {
        let topology = c.string();
        let count = c.varint() as usize;
        let per = if topology == "Triangles" { 3 } else { 1 };
        m.submeshes
            .push((topology, (0..count * per).map(|_| c.i32()).collect()));
    }
    for _ in 0..bones {
        let name = c.string();
        m.bones.push((name, c.f32s()));
    }
    for _ in 0..blendshapes {
        let name = c.string();
        let flags = c.varint();
        let frames = (0..c.varint())
            .map(|_| {
                let w = c.f32();
                let deltas = (0..vertices).map(|_| c.f32s()).collect();
                for bit in [1, 2] {
                    if flags & bit != 0 {
                        for _ in 0..vertices {
                            let _ = c.f32s::<3>();
                        }
                    }
                }
                (w, deltas)
            })
            .collect();
        m.blendshapes.push(BlendShape {
            name,
            flags,
            frames,
        });
    }
    assert!(c.done(), "trailing bytes in MeshX body");
    m
}

/// lz4net `LZ4Stream` chunks: varint flags (bit 0 compressed), varint original length,
/// varint compressed length when compressed, then the bytes (an LZ4 block when compressed).
fn lz4_stream(c: &mut Cursor) -> Vec<u8> {
    let mut out = Vec::new();
    while !c.done() {
        let flags = c.varint();
        let original = c.varint() as usize;
        if flags & 1 != 0 {
            let len = c.varint() as usize;
            let block = lz4_block(c.take(len));
            assert_eq!(block.len(), original, "LZ4 chunk length");
            out.extend(block);
        } else {
            out.extend_from_slice(c.take(original));
        }
    }
    out
}

fn lz4_block(src: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    let more = |i: &mut usize, mut n: usize| {
        loop {
            let b = src[*i];
            *i += 1;
            n += b as usize;
            if b != 255 {
                return n;
            }
        }
    };
    while i < src.len() {
        let token = src[i];
        i += 1;
        let mut lit = (token >> 4) as usize;
        if lit == 15 {
            lit = more(&mut i, lit);
        }
        out.extend_from_slice(&src[i..i + lit]);
        i += lit;
        if i >= src.len() {
            break;
        }
        let offset = u16::from_le_bytes([src[i], src[i + 1]]) as usize;
        i += 2;
        let mut len = (token & 15) as usize;
        if len == 15 {
            len = more(&mut i, len);
        }
        for _ in 0..len + 4 {
            out.push(out[out.len() - offset]);
        }
    }
    out
}
