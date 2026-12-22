//! The `.resonitepackage` writer (task 022) against the test reader and the reference package of task 021
//! (doc/resonite_package.md): a small GLB built here is written as a package, decoded again and compared with
//! its source; the package's structure is compared with the reference's.

use crate::resonite;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::PathBuf;

use avipack_core::config::{
    AvatarConfig, MeshClone, ShapeKeyConfig, ShapeKeyPurpose, Slider, Targets, TextureOutput,
    TextureQuality, Variant,
};
use avipack_core::derived::DerivedData;
use avipack_core::resonite::package::RecordInfo;
use avipack_core::resonite::{self as writer, ColorProfile, PlaceholderMaterials, expected, glb};
use avipack_core::textures::repack::Repack;
use resonite::{Bson, decode_data_tree, decode_meshx, read_package, sha256_hex};
use serde_json::{Value as Json, json};

const H: f32 = std::f32::consts::FRAC_1_SQRT_2;

// ---------------------------------------------------------------- a GLB like Blender's export

#[derive(Default)]
struct GlbBuilder {
    bin: Vec<u8>,
    views: Vec<Json>,
    accessors: Vec<Json>,
}

impl GlbBuilder {
    fn view(&mut self, bytes: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views
            .push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()}));
        self.bin.extend_from_slice(bytes);
        self.views.len() - 1
    }
    fn f32s(&mut self, ty: &str, v: &[f32]) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        let comps = match ty {
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => 1,
        };
        let view = self.view(&bytes);
        self.accessors.push(json!({"bufferView": view, "componentType": 5126, "count": v.len() / comps, "type": ty}));
        self.accessors.len() - 1
    }
    fn u8s(&mut self, ty: &str, v: &[u8], count: usize) -> usize {
        let view = self.view(v);
        self.accessors
            .push(json!({"bufferView": view, "componentType": 5121, "count": count, "type": ty}));
        self.accessors.len() - 1
    }
    fn u16s(&mut self, v: &[u16]) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        let view = self.view(&bytes);
        self.accessors.push(
            json!({"bufferView": view, "componentType": 5123, "count": v.len(), "type": "SCALAR"}),
        );
        self.accessors.len() - 1
    }
    /// A VEC3 accessor of `count` zeros with one sparse value.
    fn sparse_vec3(&mut self, count: usize, index: u16, value: [f32; 3]) -> usize {
        let iv = self.view(&index.to_le_bytes());
        let vv = self.view(
            &value
                .iter()
                .flat_map(|f| f.to_le_bytes())
                .collect::<Vec<_>>(),
        );
        self.accessors.push(
            json!({"componentType": 5126, "count": count, "type": "VEC3",
            "sparse": {"count": 1, "indices": {"bufferView": iv, "componentType": 5123},
                       "values": {"bufferView": vv}}}),
        );
        self.accessors.len() - 1
    }
    fn finish(self, mut doc: Json) -> Vec<u8> {
        doc["buffers"] = json!([{"byteLength": self.bin.len()}]);
        doc["bufferViews"] = Json::Array(self.views);
        doc["accessors"] = Json::Array(self.accessors);
        let mut js = serde_json::to_vec(&doc).unwrap();
        while !js.len().is_multiple_of(4) {
            js.push(b' ');
        }
        let mut bin = self.bin;
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mut out = b"glTF".to_vec();
        out.extend(2u32.to_le_bytes());
        out.extend(((12 + 8 + js.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend((js.len() as u32).to_le_bytes());
        out.extend(0x4E4F_534Au32.to_le_bytes());
        out.extend(js);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(0x004E_4942u32.to_le_bytes());
        out.extend(bin);
        out
    }
}

/// A quad in the XY plane at height `y`, facing +Z (glTF), as 4 vertices and 2 counter-clockwise triangles.
fn quad(y: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let pos = vec![
        0.0,
        y,
        0.0,
        1.0,
        y,
        0.0,
        1.0,
        y + 1.0,
        0.0,
        0.0,
        y + 1.0,
        0.0,
    ];
    let nrm = [0.0, 0.0, 1.0].repeat(4);
    let uv = vec![0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0];
    (pos, nrm, uv)
}

/// Armature > Hips > Spine; Body (2 primitives, 2 morph targets, one sparse), Hat, Body Light (a clone).
fn sample_glb() -> Vec<u8> {
    let mut b = GlbBuilder::default();
    let mut prims = Vec::new();
    for (i, y) in [0.0f32, 1.0].iter().enumerate() {
        let (p, n, uv) = quad(*y);
        let pos = b.f32s("VEC3", &p);
        let nrm = b.f32s("VEC3", &n);
        let tex = b.f32s("VEC2", &uv);
        let joints = b.u8s("VEC4", &[0, 1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], 4);
        let weights = b.f32s(
            "VEC4",
            &[
                0.25, 0.75, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
            ],
        );
        let idx = b.u16s(&[0, 1, 2, 0, 2, 3]);
        let smile = b.f32s("VEC3", &[0.0, 0.0, 0.1].repeat(4));
        let smile_n = b.f32s("VEC3", &[0.0; 12]);
        let sparse = b.sparse_vec3(4, 2, [0.5, 0.0, 0.0]);
        prims.push(
            json!({"attributes": {"POSITION": pos, "NORMAL": nrm, "TEXCOORD_0": tex,
                "JOINTS_0": joints, "WEIGHTS_0": weights},
            "indices": idx, "material": i,
            "targets": [{"POSITION": smile, "NORMAL": smile_n}, {"POSITION": sparse}]}),
        );
    }
    let (p, n, uv) = quad(2.0);
    let hat = json!({"attributes": {"POSITION": b.f32s("VEC3", &p), "NORMAL": b.f32s("VEC3", &n),
            "TEXCOORD_0": b.f32s("VEC2", &uv),
            "JOINTS_0": b.u8s("VEC4", &[1, 0, 0, 0].repeat(4), 4),
            "WEIGHTS_0": b.f32s("VEC4", &[1.0, 0.0, 0.0, 0.0].repeat(4))},
        "indices": b.u16s(&[0, 1, 2, 0, 2, 3]), "material": 0});
    // inverse bind matrices (column-major): Hips at (0, 1, 0), Spine at (0, 1.5, 0)
    let mut ibm = Vec::new();
    for y in [-1.0f32, -1.5] {
        ibm.extend([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.2, y, 0.0, 1.0,
        ]);
    }
    let ibm = b.f32s("MAT4", &ibm);
    let doc = json!({
        "asset": {"version": "2.0"},
        "scene": 0, "scenes": [{"nodes": [0, 3, 4, 5]}],
        "nodes": [
            {"name": "Armature", "children": [1]},
            {"name": "Hips", "translation": [0.0, 1.0, 0.0], "children": [2]},
            {"name": "Spine", "translation": [0.25, 0.5, 0.0], "rotation": [0.0, H, 0.0, H]},
            {"name": "Body", "mesh": 0, "skin": 0},
            {"name": "Hat", "mesh": 1, "skin": 0},
            {"name": "Body Light", "mesh": 2, "skin": 0}
        ],
        "meshes": [
            {"name": "Body", "primitives": prims.clone(), "extras": {"targetNames": ["Smile", "Sparse"]}},
            {"name": "Hat", "primitives": [hat]},
            {"name": "Body Light", "primitives": prims, "extras": {"targetNames": ["Smile", "Sparse"]}}
        ],
        "materials": [{"name": "Skin"}, {"name": "Cloth"}],
        "skins": [{"joints": [1, 2], "inverseBindMatrices": ibm}]
    });
    b.finish(doc)
}

fn sample_config() -> AvatarConfig {
    AvatarConfig {
        name: "Test Avatar".into(),
        clones: vec![MeshClone {
            name: "Body Light".into(),
            source: "Body".into(),
            decimation: None,
            enabled: false,
        }],
        variants: vec![Variant {
            name: "Light".into(),
            removed: ["Body".to_owned()].into(),
            toggle_defaults: BTreeMap::new(),
            unity: true,
            resonite: true,
            quest: false,
        }],
        ..AvatarConfig::default()
    }
}

/// The written packages of the sample, by file name, read back.
fn write_sample(config: &AvatarConfig) -> BTreeMap<String, resonite::Package> {
    let dir = tempfile::tempdir().unwrap();
    let glb_path = dir.path().join("avatar.glb");
    std::fs::write(&glb_path, sample_glb()).unwrap();
    let out = dir.path().join("out");
    let derived = DerivedData::default();
    let repack = Repack::default();
    let sources = writer::Sources {
        derived: &derived,
        repack: &repack,
    };
    let written = writer::write_all(
        &glb_path,
        config,
        sources,
        &out,
        "2026-11-29T00:00:00.0000000Z",
        None,
    )
    .unwrap();
    written
        .paths
        .iter()
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                read_package(p),
            )
        })
        .collect()
}

// ---------------------------------------------------------------- tree helpers

fn slots<'a>(slot: &'a Bson, parent: &str, out: &mut Vec<(String, &'a Bson)>) {
    let name = slot.at("Name").data().str();
    let path = if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    };
    out.push((path.clone(), slot));
    for child in slot.at("Children").arr() {
        slots(child, &path, out);
    }
}

fn type_name(types: &[Bson], c: &Bson) -> String {
    let Bson::Int32(t) = c.at("Type") else {
        panic!("type index")
    };
    types[*t as usize]
        .str()
        .trim_start_matches("[FrooxEngine]FrooxEngine.")
        .to_string()
}

fn component<'a>(slot: &'a Bson, types: &[Bson], ty: &str) -> &'a Bson {
    slot.at("Components")
        .data()
        .arr()
        .iter()
        .find(|c| type_name(types, c) == ty)
        .unwrap_or_else(|| panic!("no {ty}"))
        .at("Data")
}

pub(crate) struct Tree {
    types: Vec<Bson>,
    root: Bson,
}

impl Tree {
    pub(crate) fn of(pkg: &resonite::Package) -> Self {
        let (version, compression, tree) = decode_data_tree(&pkg.assets[&pkg.main_hash]);
        assert_eq!((version, compression), (0, 3));
        Tree {
            types: tree.at("Types").arr().to_vec(),
            root: tree.at("Object").clone(),
        }
    }
    fn paths(&self) -> Vec<String> {
        let mut all = Vec::new();
        slots(&self.root, "", &mut all);
        all.into_iter().map(|(p, _)| p).collect()
    }
    fn slot(&self, path: &str) -> Bson {
        let mut all = Vec::new();
        slots(&self.root, "", &mut all);
        all.into_iter()
            .find(|(p, _)| p == path)
            .unwrap_or_else(|| panic!("no slot {path}"))
            .1
            .clone()
    }
}

fn id(v: &Bson) -> &str {
    v.at("ID").str()
}

fn f64s(v: &Bson) -> Vec<f64> {
    v.arr()
        .iter()
        .map(|x| match x {
            Bson::Double(d) => *d,
            other => panic!("not a double: {other:?}"),
        })
        .collect()
}

// ---------------------------------------------------------------- tests

#[test]
fn round_trip_matches_the_source_mesh() {
    let pkgs = write_sample(&sample_config());
    assert_eq!(
        pkgs.keys().collect::<Vec<_>>(),
        [
            "Test Avatar-Light.resonitepackage",
            "Test Avatar.resonitepackage"
        ]
    );
    let pkg = &pkgs["Test Avatar.resonitepackage"];
    let tree = Tree::of(pkg);
    assert_eq!(
        tree.paths(),
        [
            "Test Avatar",
            "Test Avatar/Assets",
            "Test Avatar/Assets/Textures",
            "Test Avatar/Assets/Textures/ShadowRamp",
            "Test Avatar/Assets/Materials",
            "Test Avatar/Assets/Materials/Skin",
            "Test Avatar/Assets/Materials/Cloth",
            "Test Avatar/Model",
            "Test Avatar/Model/Armature",
            "Test Avatar/Model/Armature/Hips",
            "Test Avatar/Model/Armature/Hips/Spine",
            "Test Avatar/Model/Body",
            "Test Avatar/Model/Hat",
            "Test Avatar/Model/Body Light",
            // the avatar standard's variables, on a new slot by default
            "Test Avatar/Variables",
            "Test Avatar/Systems",
        ]
    );
    // bone slots: local rest transforms, mirrored on X
    let spine = tree.slot("Test Avatar/Model/Armature/Hips/Spine");
    assert_eq!(f64s(spine.at("Position").data()), [-0.25, 0.5, 0.0]);
    let r = f64s(spine.at("Rotation").data());
    assert!(
        (r[1] + f64::from(H)).abs() < 1e-6 && (r[3] - f64::from(H)).abs() < 1e-6,
        "{r:?}"
    );
    // the clone is off in the base avatar
    let light = tree.slot("Test Avatar/Model/Body Light");
    assert_eq!(light.at("Active").data(), &Bson::Bool(false));
    assert_eq!(
        tree.slot("Test Avatar/Model/Body").at("Active").data(),
        &Bson::Bool(true)
    );

    let body = tree.slot("Test Avatar/Model/Body");
    let smr = component(&body, &tree.types, "SkinnedMeshRenderer");
    let mesh_c = component(&body, &tree.types, "StaticMesh");
    assert_eq!(smr.at("Mesh").data().str(), id(mesh_c));
    let bones: Vec<&str> = smr
        .at("Bones")
        .data()
        .arr()
        .iter()
        .map(|e| e.data().str())
        .collect();
    assert_eq!(
        bones,
        [
            id(&tree.slot("Test Avatar/Model/Armature/Hips")),
            id(&tree.slot("Test Avatar/Model/Armature/Hips/Spine"))
        ]
    );
    let mats: Vec<&str> = smr
        .at("Materials")
        .data()
        .arr()
        .iter()
        .map(|e| e.data().str())
        .collect();
    let skin = tree.slot("Test Avatar/Assets/Materials/Skin");
    let cloth = tree.slot("Test Avatar/Assets/Materials/Cloth");
    assert_eq!(
        mats,
        [
            id(component(&skin, &tree.types, "XiexeToonMaterial")),
            id(component(&cloth, &tree.types, "XiexeToonMaterial"))
        ]
    );
    assert_eq!(smr.at("BlendShapeWeights").data().arr().len(), 2);

    let url = mesh_c.at("URL").data().str();
    let m = decode_meshx(&pkg.assets[url.strip_prefix("@packdb:///").unwrap()]);
    assert_eq!(
        (m.version, m.flags, m.encoding, m.profile.as_str()),
        (7, 0b1011, 1, "Linear")
    );
    assert_eq!(m.positions.len(), 8);
    // X mirrored
    assert_eq!(
        &m.positions[..4],
        [
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [-1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0]
        ]
    );
    assert_eq!(m.positions[4], [0.0, 1.0, 0.0]);
    assert!(m.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
    // winding reversed, the second submesh offset by the first's vertices
    assert_eq!(
        m.submeshes,
        [
            ("Triangles".to_string(), vec![0, 2, 1, 0, 3, 2]),
            ("Triangles".to_string(), vec![4, 6, 5, 4, 7, 6])
        ]
    );
    // front faces as in Unity: (p1 - p0) x (p2 - p0) along the normal
    for (_, idx) in &m.submeshes {
        for t in idx.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.positions[i as usize]);
            let (e1, e2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            assert!(e1[0] * e2[1] - e1[1] * e2[0] > 0.0, "facing +Z");
        }
    }
    // V flipped
    assert_eq!(&m.uvs[0][..4], [0.0, 0.0, 1.0, 0.0]);
    // tangents: U runs along -X after mirroring, V along +Y
    assert!(
        m.tangents
            .iter()
            .all(|t| (t[0] + 1.0).abs() < 1e-6 && t[3] == -1.0),
        "{:?}",
        m.tangents
    );
    // heaviest bone first, unused -1
    assert_eq!(m.bone_bindings[0], ([1, 0, -1, -1], [0.75, 0.25, 0.0, 0.0]));
    assert_eq!(m.bone_bindings[1], ([1, -1, -1, -1], [1.0, 0.0, 0.0, 0.0]));
    // bind poses: rows, mirrored (x translation 0.2 -> -0.2)
    assert_eq!(m.bones[0].0, "Hips");
    assert_eq!(m.bones[1].0, "Spine");
    assert_eq!(
        [m.bones[1].1[3], m.bones[1].1[7], m.bones[1].1[11]],
        [-0.2, -1.5, 0.0]
    );
    // blendshapes by name; normal deltas left out when all zero; the sparse value at its vertex
    let names: Vec<&str> = m.blendshapes.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Smile", "Sparse"]);
    assert_eq!(m.blendshapes[0].flags, 0);
    assert!(
        m.blendshapes[0].frames[0]
            .1
            .iter()
            .all(|d| *d == [0.0, 0.0, 0.1])
    );
    let sparse = &m.blendshapes[1].frames[0].1;
    assert_eq!(sparse[2], [-0.5, 0.0, 0.0]);
    assert_eq!(sparse[6], [-0.5, 0.0, 0.0]);
    assert_eq!(sparse.iter().filter(|d| **d != [0.0; 3]).count(), 2);

    // the clone shares the mesh bytes, so its MeshX is stored once
    let clone_url = component(&light, &tree.types, "StaticMesh")
        .at("URL")
        .data()
        .str()
        .to_owned();
    assert_eq!(clone_url, url);
}

#[test]
fn variants_leave_out_what_they_remove() {
    let pkgs = write_sample(&sample_config());
    let tree = Tree::of(&pkgs["Test Avatar-Light.resonitepackage"]);
    let paths = tree.paths();
    assert!(
        !paths.iter().any(|p| p.ends_with("/Model/Body")),
        "{paths:?}"
    );
    // the kept clone stands in for its removed source
    let light = tree.slot("Test Avatar (Light)/Model/Body Light");
    assert_eq!(light.at("Active").data(), &Bson::Bool(true));
    assert_eq!(tree.root.at("Name").data().str(), "Test Avatar (Light)");

    // a variant not built for Resonite gets no package; Resonite off: none at all
    let mut config = sample_config();
    config.variants[0].resonite = false;
    assert_eq!(write_sample(&config).len(), 1);
    config.targets = Targets::new(true, false).unwrap();
    assert!(write_sample(&config).is_empty());
}

/// The renderer's blend shape weights of `mesh` in a package.
fn weights(pkg: &resonite::Package, mesh: &str) -> Vec<f64> {
    let tree = Tree::of(pkg);
    let root = tree.root.at("Name").data().str().to_owned();
    let slot = tree.slot(&format!("{root}/Model/{mesh}"));
    component(&slot, &tree.types, "SkinnedMeshRenderer")
        .at("BlendShapeWeights")
        .data()
        .arr()
        .iter()
        .map(|e| num(e.data()))
        .collect()
}

/// Task 075: a shape key's default value is its weight on the renderer; a slider driving the key overrides it,
/// and a default of 0 changes nothing.
#[test]
fn shape_key_default_values_set_the_weight() {
    let key = |key: &str, purpose, default_value| ShapeKeyConfig {
        bake: false,
        mesh: "Body".into(),
        key: key.into(),
        purpose,
        default_value,
    };
    let plain = write_sample(&sample_config());
    assert_eq!(
        weights(&plain["Test Avatar.resonitepackage"], "Body"),
        [0.0, 0.0]
    );

    // 0 writes nothing new
    let mut config = sample_config();
    config.shape_keys = vec![key("Smile", ShapeKeyPurpose::Unassigned, 0.0)];
    let zero = write_sample(&config);
    for (name, pkg) in &plain {
        assert_eq!(
            zero[name].assets[&zero[name].main_hash], pkg.assets[&pkg.main_hash],
            "{name}"
        );
    }

    // Smile at 0.5; Sparse is a slider (starting at 0.25), its default value is not used
    config.shape_keys = vec![
        key("Smile", ShapeKeyPurpose::Unassigned, 0.5),
        key("Sparse", ShapeKeyPurpose::Slider(Slider::default()), 0.75),
    ];
    if let ShapeKeyPurpose::Slider(s) = &mut config.shape_keys[1].purpose {
        s.default_value = 0.25;
    }
    // (the slider drives Sparse from 0.25: its weight starts there, as the driver sets it)
    let pkgs = write_sample(&config);
    assert_eq!(
        weights(&pkgs["Test Avatar.resonitepackage"], "Body"),
        [0.5, 0.25]
    );
    // the clone standing in for Body in the variant gets it too
    assert_eq!(
        weights(&pkgs["Test Avatar-Light.resonitepackage"], "Body Light"),
        [0.5, 0.25]
    );
    // the slider left out of Resonite: its start value stays, not the key's default value
    if let ShapeKeyPurpose::Slider(s) = &mut config.shape_keys[1].purpose {
        s.resonite = false;
    }
    let pkgs = write_sample(&config);
    assert_eq!(
        weights(&pkgs["Test Avatar.resonitepackage"], "Body"),
        [0.5, 0.25]
    );
}

#[test]
fn output_is_the_same_for_the_same_input() {
    let a = write_sample(&sample_config());
    let b = write_sample(&sample_config());
    for (name, pkg) in &a {
        assert_eq!(pkg.assets, b[name].assets, "{name}");
        assert_eq!(pkg.record, b[name].record, "{name}");
    }
}

fn reference() -> resonite::Package {
    read_package(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/resonite/avipack-references.resonitepackage"),
    )
}

/// Component type -> its member keys, for every component in the tree.
fn member_keys(tree: &Tree) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let mut all = Vec::new();
    slots(&tree.root, "", &mut all);
    for (_, s) in all {
        for c in s.at("Components").data().arr() {
            out.entry(type_name(&tree.types, c))
                .or_insert_with(|| c.at("Data").keys().iter().map(|k| k.to_string()).collect());
        }
    }
    out
}

#[test]
fn structure_follows_the_reference_package() {
    let (ours, _, _) = package_with_texture();
    let ours = &ours;
    let theirs = reference();

    // ZIP: assets, the main asset, R-Main.record last; names are SHA-256; the manifest has every other asset
    assert_eq!(
        ours.entries.last().map(String::as_str),
        Some("R-Main.record")
    );
    assert_eq!(
        ours.entries[ours.entries.len() - 2],
        format!("Assets/{}", ours.main_hash)
    );
    for (hash, data) in &ours.assets {
        assert_eq!(&sha256_hex(data), hash);
    }
    let manifest = ours.record["assetManifest"].as_array().unwrap();
    assert_eq!(manifest.len() + 1, ours.assets.len());
    for e in manifest {
        let h = e["hash"].as_str().unwrap();
        assert_eq!(e["bytes"].as_u64().unwrap(), ours.assets[h].len() as u64);
    }
    // the record has the reference's keys, in order
    let keys = |v: &Json| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    let mut ours_keys = keys(&ours.record);
    let mut their_keys = keys(&theirs.record);
    ours_keys.sort();
    their_keys.sort();
    assert_eq!(ours_keys, their_keys);
    assert_eq!(
        keys(&ours.record["version"]).len(),
        keys(&theirs.record["version"]).len()
    );
    assert_eq!(ours.record["recordType"], "object");
    assert_eq!(
        ours.record["assetUri"],
        format!("packdb:///{}", ours.main_hash)
    );

    // the data tree: same top-level keys, version and feature flags
    let (_, _, ours_doc) = decode_data_tree(&ours.assets[&ours.main_hash]);
    let (_, _, their_doc) = decode_data_tree(&theirs.assets[&theirs.main_hash]);
    assert_eq!(ours_doc.keys(), their_doc.keys());
    assert_eq!(ours_doc.at("VersionNumber"), their_doc.at("VersionNumber"));
    assert_eq!(ours_doc.at("FeatureFlags"), their_doc.at("FeatureFlags"));

    let (ours_tree, their_tree) = (Tree::of(ours), Tree::of(&theirs));
    // slots: the same keys, in order, the same member encodings
    let body = ours_tree.slot("Test Avatar/Model/Body");
    let their_body = their_tree.slot("Avipack References/Model/Body");
    assert_eq!(ours_tree.root.keys(), their_tree.root.keys());
    assert_eq!(body.keys(), their_body.keys());
    for key in ["Tag", "Active", "Rotation", "Scale", "OrderOffset"] {
        assert_eq!(body.at(key).data(), their_body.at(key).data(), "{key}");
    }
    assert_eq!(body.at("OrderOffset").data(), &Bson::Int64(0));

    // every component type we write has the reference's members, in the reference's order
    let ours_members = member_keys(&ours_tree);
    let their_members = member_keys(&their_tree);
    assert!(
        ours_members.contains_key("StaticTexture2D"),
        "the sample has a texture"
    );
    for (ty, keys) in &ours_members {
        assert_eq!(Some(keys), their_members.get(ty), "{ty}");
    }
    // member encodings: lists of {ID, Data}, bounds as Min / Max, enums as names, int32 / int64
    let smr = component(&body, &ours_tree.types, "SkinnedMeshRenderer");
    let their_smr = component(&their_body, &their_tree.types, "SkinnedMeshRenderer");
    for key in [
        "ShadowCastMode",
        "MotionVectorMode",
        "SortingOrder",
        "BoundsComputeMethod",
        "ExplicitLocalBounds",
    ] {
        assert_eq!(smr.at(key).data(), their_smr.at(key).data(), "{key}");
    }
    assert_eq!(smr.at("Bones").data().arr()[0].keys(), ["ID", "Data"]);
    assert_eq!(
        component(&body, &ours_tree.types, "StaticMesh")
            .at("Readable")
            .data(),
        &Bson::Bool(false)
    );

    // IDs are unique in the tree
    let mut ids = Vec::new();
    collect_ids(&ours_tree.root, &mut ids);
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "IDs are unique");
}

fn collect_ids(v: &Bson, out: &mut Vec<String>) {
    match v {
        Bson::Object(fields) => {
            for (k, v) in fields {
                if let (true, Bson::String(s)) = (
                    k == "ID" || k.ends_with("-ID") || k.eq_ignore_ascii_case("persistent-ID"),
                    v,
                ) {
                    out.push(s.clone());
                }
                collect_ids(v, out);
            }
        }
        Bson::Array(a) => a.iter().for_each(|v| collect_ids(v, out)),
        _ => {}
    }
}

/// The base package of the sample with one texture (task 023 adds textures this way): the package, the texture
/// bytes and the texture component's ID.
fn package_with_texture() -> (resonite::Package, Vec<u8>, String) {
    let model = glb::Model::parse(&sample_glb()).unwrap();
    let config = sample_config();
    let planned = writer::plan(&config);
    let mut built = writer::build(&model, &config, &planned[0], &mut PlaceholderMaterials);
    let png = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/resonite/source/make_textures.py"),
    )
    .unwrap(); // any bytes: the writer does not decode them
    let id = built
        .builder
        .texture("normal", png.clone(), ColorProfile::Linear, true);
    let mut out = Cursor::new(Vec::new());
    built
        .builder
        .write(
            &mut out,
            &RecordInfo {
                name: "T".into(),
                time: "2026-11-29T00:00:00.0000000Z".into(),
            },
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.resonitepackage");
    std::fs::write(&path, out.into_inner()).unwrap();
    (read_package(&path), png, id)
}

/// Textures: packed byte for byte, one slot each under `Assets/Textures`.
#[test]
fn textures_are_packed_unchanged() {
    let (pkg, png, tex_id) = package_with_texture();
    assert_eq!(pkg.assets[&sha256_hex(&png)], png);
    let tree = Tree::of(&pkg);
    let slot = tree.slot("Test Avatar/Assets/Textures/normal");
    let tex = component(&slot, &tree.types, "StaticTexture2D");
    assert_eq!(id(tex), tex_id);
    assert_eq!(tex.at("IsNormalMap").data(), &Bson::Bool(true));
    assert_eq!(tex.at("PreferredProfile").data().str(), "Linear");
    assert_eq!(
        tex.at("URL").data().str(),
        format!("@packdb:///{}", sha256_hex(&png))
    );
}

// ---------------------------------------------------------------- task 023: materials, toggles, bones

/// `ours` has the same object keys as `theirs` at every level (lists: their first elements).
fn assert_same_shape(ours: &Bson, theirs: &Bson, path: &str) {
    match (ours, theirs) {
        (Bson::Object(_), Bson::Object(_)) => {
            assert_eq!(ours.keys(), theirs.keys(), "{path}");
            for k in ours.keys() {
                assert_same_shape(ours.at(k), theirs.at(k), &format!("{path}.{k}"));
            }
        }
        (Bson::Array(a), Bson::Array(b)) if !a.is_empty() && !b.is_empty() => {
            assert_same_shape(&a[0], &b[0], &format!("{path}[0]"))
        }
        _ => {}
    }
}

/// Every component in `tree`: type, slot path, data.
pub(crate) fn components(tree: &Tree) -> Vec<(String, String, Bson)> {
    let mut all = Vec::new();
    slots(&tree.root, "", &mut all);
    let mut out = Vec::new();
    for (path, s) in all {
        for c in s.at("Components").data().arr() {
            out.push((
                type_name(&tree.types, c),
                path.clone(),
                c.at("Data").clone(),
            ));
        }
    }
    out
}

/// The slots from `base` down, `base` itself as "": path below it, component types, in tree order.
fn slot_types(tree: &Tree, base: &str) -> Vec<(String, Vec<String>)> {
    let mut all = Vec::new();
    let base = tree.slot(base);
    slots(&base, "", &mut all);
    let name = all[0].0.len();
    all.iter()
        .map(|(p, s)| {
            let types = s.at("Components").data().arr();
            (
                p[name..].trim_start_matches('/').to_owned(),
                types.iter().map(|c| type_name(&tree.types, c)).collect(),
            )
        })
        .collect()
}

/// Every component of the toggle logic (below `Toggles`): type, data.
fn logic_components(tree: &Tree) -> Vec<(String, Bson)> {
    components(tree)
        .into_iter()
        .filter(|(_, p, _)| p.starts_with("Test Avatar/Toggles"))
        .map(|(ty, _, c)| (ty, c))
        .collect()
}

fn png(dir: &std::path::Path, name: &str, rgba: [u8; 4]) -> PathBuf {
    let p = dir.join(name);
    image::RgbaImage::from_pixel(4, 4, image::Rgba(rgba))
        .save(&p)
        .unwrap();
    p
}

fn num(v: &Bson) -> f64 {
    match v {
        Bson::Double(d) => *d,
        Bson::Int32(i) => f64::from(*i),
        other => panic!("not a number: {other:?}"),
    }
}

/// The sample with textures (Skin: Xiexe with base colour + alpha, normal, metallic, outline mask; Cloth: PBS
/// Specular, double-sided, blended), toggles, a slider and two chains with colliders.
fn full_sample(dir: &std::path::Path) -> (AvatarConfig, DerivedData, Repack) {
    use avipack_core::config::{
        ColliderShape, PhysBoneChain, PhysBoneCollider, ResoniteShader, ShapeKeyConfig,
        ShapeKeyPurpose, Slider, Toggle, ToggleAction,
    };
    use avipack_core::derived::{Material, Mesh, ModelData, ModelKind, RenderMethod, ShapeKey};
    use avipack_core::textures::repack::{Layout, MaterialTextures, OutputFile, Shader, Slot};
    let mut config = sample_config();
    config.resonite.material_shaders = [("Cloth".to_owned(), ResoniteShader::PbsSpecular)].into();
    config.shape_keys = vec![
        ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: "Smile".into(),
            purpose: ShapeKeyPurpose::Toggle,
        },
        ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: "Sparse".into(),
            purpose: ShapeKeyPurpose::Slider(Slider {
                resonite_step: 0.25,
                default_value: 0.5,
                ..Slider::default()
            }),
        },
    ];
    config.toggles = vec![Toggle {
        label: "Hat".into(),
        menu: "Clothes/Head".into(),
        default_on: true,
        exclusive_groups: vec!["hats".into()],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![
            ToggleAction::Mesh {
                mesh: "Hat".into(),
                on: true,
            },
            ToggleAction::Material {
                mesh: "Body".into(),
                slot: 0,
                material: "Cloth".into(),
            },
        ],
    }];
    // Smile's toggle, as picking "Toggle" for the key makes it: in its Blender section
    config
        .toggles
        .push(avipack_core::config::key_toggles::new_toggle(
            "Body",
            "Smile",
            Some("Face"),
            &config.toggles,
        ));
    let chain = |root: &str, colliders: &[&str]| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: colliders.iter().map(|c| (*c).to_owned()).collect(),
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    config.physbones.chains = vec![
        chain("Hips", &["Ball", "Pill", "Floor"]),
        chain("Spine", &["Ball"]),
    ];
    config.physbones.colliders = vec![
        PhysBoneCollider {
            name: "Ball".into(),
            bone: "Hips".into(),
            shape: ColliderShape::Sphere { radius: 0.1 },
            offset: [0.0; 3],
            resonite_spheres: None,
            resonite_spheres_off: false,
        },
        PhysBoneCollider {
            name: "Pill".into(),
            bone: "Spine".into(),
            shape: ColliderShape::Capsule {
                radius: 0.05,
                height: 0.3,
            },
            offset: [0.0, 0.1, 0.0],
            resonite_spheres: None,
            resonite_spheres_off: false,
        },
        PhysBoneCollider {
            name: "Floor".into(),
            bone: "Hips".into(),
            shape: ColliderShape::Plane,
            offset: [0.0; 3],
            resonite_spheres: None,
            resonite_spheres_off: false,
        },
    ];
    let key = |n: &str, section: Option<&str>| ShapeKey {
        name: n.into(),
        separator: false,
        section: section.map(str::to_owned),
        moves_vertices: true,
    };
    let mesh = |name: &str, keys: Vec<ShapeKey>| Mesh {
        name: name.into(),
        parent: None,
        hidden: false,
        material_slots: vec![Some("Skin".into()), Some("Cloth".into())],
        shape_keys: keys,
        uv_layers: vec![],
        vertices: 8,
        triangles: 4,
    };
    let derived = DerivedData {
        model: Some(ModelData {
            glb: None,
            meshes: vec![
                mesh(
                    "Body",
                    vec![key("Smile", Some("Face")), key("Sparse", None)],
                ),
                mesh("Hat", vec![]),
            ],
            materials: vec![
                Material {
                    name: "Skin".into(),
                    double_sided: false,
                    render_method: RenderMethod::Dithered,
                },
                Material {
                    name: "Cloth".into(),
                    double_sided: true,
                    render_method: RenderMethod::Blended,
                },
            ],
            kind: ModelKind::Blend,
            armature: None,
            skipped_objects: vec![],
            collections: Vec::new(),
        }),
        ..Default::default()
    };
    let file = |name: &str, layout: Layout, alpha: bool, rgba: [u8; 4]| OutputFile {
        file_name: name.into(),
        path: png(dir, name, rgba),
        layout,
        width: 4,
        height: 4,
        channels: 4,
        bit_depth: 8,
        alpha_used: alpha,
    };
    let repack = Repack {
        dir: dir.to_owned(),
        files: vec![
            file(
                "Skin_BaseColor.png",
                Layout::BaseColor,
                true,
                [200, 100, 50, 128],
            ),
            file(
                "Skin_Normal.png",
                Layout::Normal,
                false,
                [128, 128, 255, 255],
            ),
            file(
                "Skin_MetallicGloss.png",
                Layout::MetallicGloss,
                false,
                [10, 0, 0, 200],
            ),
            file(
                "Skin_OutlineMask.png",
                Layout::OutlineMask,
                false,
                [255, 255, 255, 255],
            ),
            file(
                "Cloth_BaseColor.png",
                Layout::BaseColor,
                true,
                [20, 30, 40, 100],
            ),
        ],
        materials: vec![
            MaterialTextures {
                material: "Skin".into(),
                shader: Shader::XiexeToon,
                slots: [
                    (Slot::BaseColor, "Skin_BaseColor.png".to_owned()),
                    (Slot::Normal, "Skin_Normal.png".to_owned()),
                    (Slot::Metallic, "Skin_MetallicGloss.png".to_owned()),
                    (Slot::OutlineMask, "Skin_OutlineMask.png".to_owned()),
                ]
                .into(),
            },
            MaterialTextures {
                material: "Cloth".into(),
                shader: Shader::PbsSpecular,
                slots: [(Slot::BaseColor, "Cloth_BaseColor.png".to_owned())].into(),
            },
        ],
        warnings: vec![],
    };
    (config, derived, repack)
}

/// Every context's standard variables on the parts they point at, as before a new slot was the default: the tests
/// that look for a variable on its part.
fn each_on_its_part(s: &mut avipack_core::config::AvatarStandard) {
    for ctx in avipack_core::resonite::standard::Context::ALL {
        s.placement
            .insert(ctx.id().to_owned(), avipack_core::config::Placement::Own);
    }
}

fn write_full(dir: &std::path::Path) -> (BTreeMap<String, resonite::Package>, Vec<String>) {
    write_full_with(dir, |_| {})
}

/// [`write_full`] with a change to the sample config.
fn write_full_with(
    dir: &std::path::Path,
    change: impl FnOnce(&mut AvatarConfig),
) -> (BTreeMap<String, resonite::Package>, Vec<String>) {
    let (mut config, derived, repack) = full_sample(dir);
    each_on_its_part(&mut config.resonite.standard);
    change(&mut config);
    let glb_path = dir.join("avatar.glb");
    std::fs::write(&glb_path, sample_glb()).unwrap();
    let written = writer::write_all(
        &glb_path,
        &config,
        writer::Sources {
            derived: &derived,
            repack: &repack,
        },
        &dir.join("out"),
        "2026-11-29T00:00:00.0000000Z",
        None,
    )
    .unwrap();
    let pkgs = written
        .paths
        .iter()
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                read_package(p),
            )
        })
        .collect();
    (
        pkgs,
        written.warnings.iter().map(|w| w.code.clone()).collect(),
    )
}

/// Every component type the full sample writes is in the reference, with the same members at every level.
#[test]
fn components_follow_the_reference_package() {
    let dir = tempfile::tempdir().unwrap();
    // the avatar standard's types are not in the reference (doc/resonite_package.md, types outside the reference)
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        c.resonite.standard = avipack_core::config::AvatarStandard::off()
    });
    let pkg = &pkgs["Test Avatar.resonitepackage"];
    let ours = Tree::of(pkg);
    let theirs = Tree::of(&reference());
    let their_components = components(&theirs);
    let mut types: Vec<String> = Vec::new();
    for (ty, path, data) in components(&ours) {
        let their = their_components
            .iter()
            .find(|(t, ..)| *t == ty)
            .unwrap_or_else(|| panic!("{ty} (at {path}) is not in the reference package"));
        assert_same_shape(&data, &their.2, &format!("{ty} at {path}"));
        if !types.contains(&ty) {
            types.push(ty);
        }
    }
    for ty in [
        "XiexeToonMaterial",
        "PBS_DualSidedSpecular",
        "StaticTexture2D",
        "DynamicBoneChain",
        "DynamicBoneSphereCollider",
        "DynamicBlendShapeDriver",
        "RootContextMenuItem",
        "ContextMenuSubmenu",
        "ContextMenuItemSource",
        "ValueField<bool>",
        "ValueField<float>",
        "ButtonToggle",
        "ButtonValueShift<float>",
        "BooleanValueDriver<bool>",
        "BooleanValueDriver<float>",
        "ValueCopy<bool>",
        "ValueCopy<float>",
    ] {
        assert!(types.iter().any(|t| t == ty), "{ty} written");
    }
    // Xiexe's type version, as in the reference
    let (_, _, doc) = decode_data_tree(&pkg.assets[&pkg.main_hash]);
    assert_eq!(
        doc.at("TypeVersions")
            .at("[FrooxEngine]FrooxEngine.XiexeToonMaterial"),
        &Bson::Int32(2)
    );
}

/// The texture compression reaches each `StaticTexture2D` (tasks 080, 129): `PreferredFormat`, `CrunchCompressed`,
/// `Uncompressed`. Returns per texture name (PreferredFormat, CrunchCompressed, Uncompressed).
fn texture_settings(
    change: impl FnOnce(&mut AvatarConfig),
) -> BTreeMap<String, (Bson, bool, bool)> {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), change);
    let pkg = &pkgs["Test Avatar.resonitepackage"];
    let tree = Tree::of(pkg);
    let mut out = BTreeMap::new();
    for name in [
        "Skin_BaseColor",
        "Skin_Normal",
        "Skin_MetallicGloss",
        "Skin_OutlineMask",
    ] {
        let t = component(
            &tree.slot(&format!("Test Avatar/Assets/Textures/{name}")),
            &tree.types,
            "StaticTexture2D",
        )
        .clone();
        let flag = |m: &str| t.at(m).data() == &Bson::Bool(true);
        out.insert(
            name.to_owned(),
            (
                t.at("PreferredFormat").data().clone(),
                flag("CrunchCompressed"),
                flag("Uncompressed"),
            ),
        );
    }
    out
}

#[test]
fn texture_compression_reaches_resonite() {
    let s = |v: &str| Bson::String(v.to_owned());
    // Auto: LZMA by role (the repack result says the base colour's alpha is used, MetallicGloss's not)
    let auto = texture_settings(|c| c.textures.output.compression = TextureQuality::Auto);
    assert_eq!(auto["Skin_BaseColor"], (s("BC3_LZMA"), false, false));
    assert_eq!(auto["Skin_Normal"], (s("BC3nm_LZMA"), false, false));
    assert_eq!(auto["Skin_MetallicGloss"], (s("BC1_LZMA"), false, false));
    assert_eq!(auto["Skin_OutlineMask"], (s("BC1_LZMA"), false, false));
    // crunch for all
    let crunch = texture_settings(|c| c.textures.output.crunch = true);
    assert_eq!(crunch["Skin_BaseColor"], (s("BC3_Crunched"), true, false));
    assert_eq!(crunch["Skin_Normal"], (s("BC3nm_Crunched"), true, false));
    // high quality (offered on Resonite too): BC7, normal maps BC3nm
    let hq = texture_settings(|c| {
        c.textures.output.compression = TextureQuality::HighQuality;
        c.textures.output.crunch = true;
        c.textures
            .output
            .compression_per_texture
            .insert("Skin_OutlineMask.png".into(), TextureQuality::Uncompressed);
    });
    assert_eq!(hq["Skin_BaseColor"], (s("BC7_LZMA"), false, false));
    assert_eq!(hq["Skin_Normal"], (s("BC3nm_LZMA"), false, false));
    assert_eq!(hq["Skin_OutlineMask"], (Bson::Null, true, true));
    // old projects: as before task 129 (no PreferredFormat, crunched; uncompressed as before)
    for legacy in [
        r#"{"format": "compressed"}"#,
        r#"{"format": "highQuality"}"#,
        r#"{}"#,
        r#"{"format": "uncompressed"}"#,
    ] {
        let output: TextureOutput = serde_json::from_str(legacy).unwrap();
        let old = texture_settings(|c| c.textures.output = output);
        let uncompressed = legacy.contains("uncompressed");
        for (name, v) in &old {
            assert_eq!(v, &(Bson::Null, true, uncompressed), "{legacy} {name}");
        }
    }
}

/// References point at what they should, by ID.
#[test]
fn materials_toggles_and_bones_are_wired() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, warnings) = write_full(dir.path());
    let pkg = &pkgs["Test Avatar.resonitepackage"];
    let tree = Tree::of(pkg);
    let comp = |path: &str, ty: &str| component(&tree.slot(path), &tree.types, ty).clone();
    let member_id = |c: &Bson, m: &str| c.at(m).at("ID").str().to_owned();

    // materials: Skin Xiexe cutout (alpha, dithered) with its textures; Cloth PBS dual-sided specular, blended
    let skin = comp("Test Avatar/Assets/Materials/Skin", "XiexeToonMaterial");
    assert_eq!(skin.at("BlendMode").data().str(), "Cutout");
    assert_eq!(skin.at("Culling").data().str(), "Back");
    assert_eq!(skin.at("Outline").data().str(), "Lit");
    let tex = |name: &str| {
        comp(
            &format!("Test Avatar/Assets/Textures/{name}"),
            "StaticTexture2D",
        )
    };
    let base = tex("Skin_BaseColor");
    assert_eq!(skin.at("MainTexture").data().str(), id(&base));
    assert_eq!(base.at("PreferredProfile").data().str(), "sRGB");
    let normal = tex("Skin_Normal");
    assert_eq!(skin.at("NormalMap").data().str(), id(&normal));
    assert_eq!(normal.at("IsNormalMap").data(), &Bson::Bool(true));
    assert_eq!(normal.at("PreferredProfile").data().str(), "Linear");
    let metal = tex("Skin_MetallicGloss");
    assert_eq!(skin.at("MetallicGlossMap").data().str(), id(&metal));
    assert_eq!(metal.at("PreferredProfile").data().str(), "Linear");
    let ramp = tex("ShadowRamp");
    assert_eq!(skin.at("ShadowRamp").data().str(), id(&ramp));
    assert_eq!(ramp.at("WrapModeU").data().str(), "Clamp");
    let png = std::fs::read(dir.path().join("Skin_BaseColor.png")).unwrap();
    assert_eq!(
        base.at("URL").data().str(),
        format!("@packdb:///{}", sha256_hex(&png))
    );
    let cloth = comp(
        "Test Avatar/Assets/Materials/Cloth",
        "PBS_DualSidedSpecular",
    );
    assert_eq!(cloth.at("AlphaHandling").data().str(), "AlphaBlend");
    assert_eq!(
        cloth.at("AlbedoTexture").data().str(),
        id(&tex("Cloth_BaseColor"))
    );
    let body = tree.slot("Test Avatar/Model/Body");
    let smr = component(&body, &tree.types, "SkinnedMeshRenderer");
    let mats: Vec<&str> = smr
        .at("Materials")
        .data()
        .arr()
        .iter()
        .map(|m| m.data().str())
        .collect();
    assert_eq!(mats, [id(&skin), id(&cloth)]);

    // shape keys: one DynamicBlendShapeDriver on Body, driving the renderer's weights by name
    let bsd = component(&body, &tree.types, "DynamicBlendShapeDriver");
    assert_eq!(bsd.at("Renderer").data().str(), id(smr));
    let weights: Vec<&str> = smr
        .at("BlendShapeWeights")
        .data()
        .arr()
        .iter()
        .map(id)
        .collect();
    let shapes = bsd.at("BlendShapes").data().arr();
    let names: Vec<&str> = shapes
        .iter()
        .map(|s| s.at("BlendShapeName").data().str())
        .collect();
    assert_eq!(names, ["Smile", "Sparse"]);
    assert_eq!(shapes[0].at("_drive").data().str(), weights[0]);
    assert_eq!(shapes[1].at("_drive").data().str(), weights[1]);
    assert_eq!(num(shapes[1].at("Value").data()), 0.5);

    // menu: the root item, the Face section for Smile, Clothes/Head for the hat
    let menu = "Test Avatar/Context menu";
    let root_item = comp(menu, "RootContextMenuItem");
    assert_eq!(
        root_item.at("Item").data().str(),
        id(&comp(menu, "ContextMenuItemSource"))
    );
    assert_eq!(
        comp(menu, "ContextMenuSubmenu")
            .at("ItemsRoot")
            .data()
            .str(),
        id(&tree.slot(menu))
    );
    // every submenu starts with a Back button that opens the menu it came from
    for (sub, parent) in [
        (format!("{menu}/Clothes"), menu.to_owned()),
        (format!("{menu}/Clothes/Head"), format!("{menu}/Clothes")),
        (format!("{menu}/Face"), menu.to_owned()),
    ] {
        let children = tree.slot(&sub).at("Children").arr().to_vec();
        assert_eq!(children[0].at("Name").data().str(), "Back", "{sub}");
        let back = format!("{sub}/Back");
        assert_eq!(
            comp(&back, "ContextMenuItemSource")
                .at("Label")
                .data()
                .str(),
            "Back"
        );
        assert_eq!(
            comp(&back, "ContextMenuSubmenu")
                .at("ItemsRoot")
                .data()
                .str(),
            id(&tree.slot(&parent)),
            "{back}"
        );
    }
    assert!(!tree.paths().contains(&format!("{menu}/Back")));
    let hat_item = format!("{menu}/Clothes/Head/Hat");
    // the states are on the logic's slots
    let toggles = "Test Avatar/Toggles";
    let hat_state = comp(&format!("{toggles}/Clothes/Head/Hat"), "ValueField<bool>");
    assert_eq!(hat_state.at("Value").data(), &Bson::Bool(true));
    // the hat is in an exclusive group: its button sets the group's index
    let hat_set = comp(&hat_item, "ButtonValueSet<int>");
    // red / green from the state
    let hat_colour = comp(&hat_item, "BooleanValueDriver<colorX>");
    assert_eq!(
        hat_colour.at("TargetField").data().str(),
        member_id(&comp(&hat_item, "ContextMenuItemSource"), "Color")
    );
    let item_copy = comp(&hat_item, "ValueCopy<bool>");
    assert_eq!(
        item_copy.at("Source").data().str(),
        member_id(&hat_state, "Value")
    );
    assert_eq!(
        item_copy.at("Target").data().str(),
        member_id(&hat_colour, "State")
    );
    let smile_item = format!("{menu}/Face/Smile");
    let smile_state = comp(&format!("{toggles}/Face/Smile"), "ValueField<bool>");
    assert_eq!(
        comp(&smile_item, "ButtonToggle")
            .at("TargetValue")
            .data()
            .str(),
        member_id(&smile_state, "Value")
    );
    let slider = format!("{menu}/Sparse");
    let slider_state = comp(&format!("{toggles}/Sparse"), "ValueField<float>");
    let shift = comp(&slider, "ButtonValueShift<float>");
    assert_eq!(
        shift.at("TargetValue").data().str(),
        member_id(&slider_state, "Value")
    );
    assert_eq!(num(shift.at("Delta").data()), 0.25);
    assert_eq!(shift.at("WrapAround").data(), &Bson::Bool(true));

    // logic: hat state -> Active driver on the Hat slot; smile state -> float driver on the Smile value; the
    // slider copied straight to the Sparse value
    let all = logic_components(&tree);
    let copies = |ty: &str| -> Vec<(String, String)> {
        all.iter()
            .filter(|(t, _)| t == ty)
            .map(|(_, c)| {
                (
                    c.at("Source").data().str().to_owned(),
                    c.at("Target").data().str().to_owned(),
                )
            })
            .collect()
    };
    let first = |ty: &str| &all.iter().find(|(t, _)| t == ty).unwrap().1;
    let hat = tree.slot("Test Avatar/Model/Hat");
    let active_driver = first("BooleanValueDriver<bool>");
    assert_eq!(
        active_driver.at("TargetField").data().str(),
        hat.at("Active").at("ID").str()
    );
    let key_driver = first("BooleanValueDriver<float>");
    assert_eq!(
        key_driver.at("TargetField").data().str(),
        shapes[0].at("Value").at("ID").str()
    );
    let bools = copies("ValueCopy<bool>");
    assert!(bools.contains(&(
        member_id(&hat_state, "Value"),
        member_id(active_driver, "State")
    )));
    assert!(bools.contains(&(
        member_id(&smile_state, "Value"),
        member_id(key_driver, "State")
    )));
    assert_eq!(
        copies("ValueCopy<float>"),
        [(
            member_id(&slider_state, "Value"),
            shapes[1].at("Value").at("ID").str().to_owned()
        )]
    );
    // exclusive group: the group's field (the hat, index 0, starts on), the hat's state follows it, its button
    // sets 0, or -1 while on
    let group = first("ValueField<int>");
    assert_eq!(group.at("Value").data(), &Bson::Int32(0));
    assert_eq!(
        hat_set.at("TargetValue").data().str(),
        member_id(group, "Value")
    );
    let eq = first("ValueEqualityDriver<int>");
    assert_eq!(eq.at("TargetValue").data().str(), member_id(group, "Value"));
    assert_eq!(eq.at("Reference").data(), &Bson::Int32(0));
    assert_eq!(eq.at("Target").data().str(), member_id(&hat_state, "Value"));
    let int_drivers: Vec<&Bson> = all
        .iter()
        .filter(|(t, _)| t == "BooleanValueDriver<int>")
        .map(|(_, c)| c)
        .collect();
    let set_driver = int_drivers
        .iter()
        .find(|d| d.at("TargetField").data().str() == member_id(&hat_set, "SetValue"))
        .expect("SetValue driver");
    assert_eq!(set_driver.at("FalseValue").data(), &Bson::Int32(0));
    assert_eq!(set_driver.at("TrueValue").data(), &Bson::Int32(-1));
    assert!(bools.contains(&(
        member_id(&hat_state, "Value"),
        member_id(set_driver, "State")
    )));
    // material swap: Body's slot 0 between Skin and Cloth, its index from the hat's state
    let mux = first("AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>");
    assert_eq!(
        mux.at("Target").data().str(),
        smr.at("Materials").data().arr()[0].at("ID").str()
    );
    let assets: Vec<&str> = mux
        .at("Assets")
        .data()
        .arr()
        .iter()
        .map(|a| a.data().str())
        .collect();
    assert_eq!(assets, [id(&skin), id(&cloth)]);
    assert_eq!(mux.at("Index").data(), &Bson::Int32(1));
    let index_driver = int_drivers
        .iter()
        .find(|d| d.at("TargetField").data().str() == member_id(mux, "Index"))
        .expect("Index driver");
    assert!(bools.contains(&(
        member_id(&hat_state, "Value"),
        member_id(index_driver, "State")
    )));

    // bones: Hips' chain over Spine; Spine (no bones below) on Hips with Spine itself
    let hips = tree.slot("Test Avatar/Model/Armature/Hips");
    let spine = tree.slot("Test Avatar/Model/Armature/Hips/Spine");
    let chains: Vec<&Bson> = hips
        .at("Components")
        .data()
        .arr()
        .iter()
        .filter(|c| type_name(&tree.types, c) == "DynamicBoneChain")
        .map(|c| c.at("Data"))
        .collect();
    assert_eq!(chains.len(), 2);
    for c in &chains {
        let bones = c.at("Bones").data().arr();
        assert_eq!(bones.len(), 1);
        assert_eq!(bones[0].at("BoneSlot").data().str(), id(&spine));
        assert_eq!(
            f64s(bones[0].at("OrigPosition").data()),
            f64s(spine.at("Position").data())
        );
        // the chain moves the bone through drives on its slot's Position and Rotation
        assert_eq!(
            bones[0].at("_posDrive").data().str(),
            spine.at("Position").at("ID").str()
        );
        assert_eq!(
            bones[0].at("_rotDrive").data().str(),
            spine.at("Rotation").at("ID").str()
        );
    }
    // default settings: pull 0.2 -> elasticity 40, spring 0.2 -> damping 8, inertia 0.08
    let v = |c: &Bson, k: &str| num(c.at(k).data());
    assert!((v(chains[0], "Elasticity") - 40.0).abs() < 1e-4);
    assert!((v(chains[0], "Damping") - 8.0).abs() < 1e-4);
    assert!((v(chains[0], "Inertia") - 0.08).abs() < 1e-4);
    // colliders: Ball on Hips (shared by both chains), Pill as spheres on child slots of Spine, Floor dropped
    let ball = component(&hips, &tree.types, "DynamicBoneSphereCollider");
    let statics = |c: &Bson| -> Vec<String> {
        c.at("StaticColliders")
            .data()
            .arr()
            .iter()
            .map(|s| s.data().str().to_owned())
            .collect()
    };
    let first_statics = statics(chains[0]);
    assert_eq!(first_statics[0], id(ball));
    assert_eq!(statics(chains[1]), [id(ball).to_owned()]);
    let pills: Vec<String> = tree
        .paths()
        .into_iter()
        .filter(|p| p.contains("/Spine/Pill "))
        .collect();
    assert_eq!(first_statics.len(), 1 + pills.len());
    assert!(pills.len() >= 3, "{pills:?}");

    // left out with a warning: the plane; the swap and the group are built
    assert!(warnings.iter().any(|w| w == "warn-resonite-collider-plane"));
    assert!(
        !warnings
            .iter()
            .any(|w| w == "warn-resonite-material-swap" || w == "warn-resonite-exclusive-group")
    );

    // the Light variant: Body removed, its clone stands in and takes the shape key toggles
    let light = Tree::of(&pkgs["Test Avatar-Light.resonitepackage"]);
    let clone = light.slot("Test Avatar (Light)/Model/Body Light");
    assert_eq!(clone.at("Active").data(), &Bson::Bool(true));
    let bsd = component(&clone, &light.types, "DynamicBlendShapeDriver");
    assert_eq!(bsd.at("BlendShapes").data().arr().len(), 2);
}

/// The UI's count matches what the writer builds.
#[test]
fn menu_item_count_matches_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let (config, derived, _) = full_sample(dir.path());
    // the hat toggle, Smile, Sparse
    assert_eq!(writer::toggles::menu_items(&config, &derived, None), 3);
    let light = &config.variants[0];
    assert_eq!(
        writer::toggles::menu_items(&config, &derived, Some(light)),
        3
    );
}

/// The editors' list order is display only (doc/config/basics.md, list order): the packages don't change with it.
#[test]
fn the_list_order_changes_nothing() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (stored, _) = write_full(a.path());
    let (moved, _) = write_full_with(b.path(), |c| {
        let rev = |n: usize| (0..n).rev().collect::<Vec<_>>();
        c.list_order.toggles = rev(c.toggles.len());
        c.list_order.variants = rev(c.variants.len());
        c.list_order.chains = rev(c.physbones.chains.len());
        c.list_order.colliders = rev(c.physbones.colliders.len());
        assert!(!c.list_order.is_empty());
    });
    assert_eq!(stored.len(), moved.len());
    for (name, pkg) in &stored {
        assert_eq!(pkg.assets, moved[name].assets, "{name}");
        assert_eq!(pkg.record, moved[name].record, "{name}");
    }
}

#[test]
fn warning_keys_are_translated() {
    let ftl = include_str!("../../../locales/en/resonite.ftl");
    for key in writer::codes::ALL {
        assert!(key.starts_with(writer::codes::PREFIX));
        assert!(
            ftl.lines().any(|l| l.starts_with(&format!("{key} ="))),
            "{key} missing from locales/en/resonite.ftl"
        );
    }
}

/// Task 043: a mesh from an additional model is an ordinary mesh: the full sample with its Hat split off into an
/// additional model merges back into the same model data and writes the same packages.
#[test]
fn an_additional_models_mesh_is_written_like_the_main_models() {
    use avipack_core::derived::{AdditionalModel, AttachMode, Material, RenderMethod};
    use avipack_core::model::additional;
    let dir = tempfile::tempdir().unwrap();
    let (config, mut whole, repack) = full_sample(dir.path());
    // the Hat with its own material, all in one model
    let felt = Material {
        name: "Felt".into(),
        double_sided: false,
        render_method: RenderMethod::Dithered,
    };
    let one = whole.model.as_mut().unwrap();
    one.meshes[1].material_slots = vec![Some("Felt".into())];
    one.materials.push(felt.clone());
    let one = one.clone();
    // the same split in two: the main model without the Hat, the Hat in an additional model
    let mut main = one.clone();
    main.meshes.truncate(1);
    main.materials.pop();
    let mut piece = one.clone();
    piece.meshes = vec![one.meshes[1].clone()];
    piece.materials = vec![felt];
    let mut added = [AdditionalModel {
        path: "/in/Hat.fbx".into(),
        mode: AttachMode::Parented,
        bone: None,
        attached_to: None,
        offset: [0.0; 3],
        scene: None,
        data: piece,
        warnings: Vec::new(),
        meshes: Default::default(),
        materials: Default::default(),
        bones: Default::default(),
        added_bones: Vec::new(),
        humanoid_bones: Default::default(),
        placed_bones: Default::default(),
    }];
    let (merged, warnings) = additional::merge(&main, &mut added);
    // the sample has no armature: nothing to attach to, said once
    let codes: Vec<&str> = warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(codes, [additional::WARN_MAIN_NO_ARMATURE]);
    assert_eq!(merged, one);
    let split = DerivedData {
        model: Some(merged),
        main_model: Some(main),
        additional_models: added.to_vec(),
        ..whole.clone()
    };
    let glb_path = dir.path().join("avatar.glb");
    std::fs::write(&glb_path, sample_glb()).unwrap();
    let write = |derived: &DerivedData, out: &str| {
        writer::write_all(
            &glb_path,
            &config,
            writer::Sources {
                derived,
                repack: &repack,
            },
            &dir.path().join(out),
            "2026-11-29T00:00:00.0000000Z",
            None,
        )
        .unwrap()
        .paths
    };
    let a = write(&whole, "one");
    let b = write(&split, "split");
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.file_name(), y.file_name());
        let (px, py) = (read_package(x), read_package(y));
        assert_eq!(
            px.assets[&px.main_hash],
            py.assets[&py.main_hash],
            "{:?}",
            x.file_name()
        );
    }
    let tree = Tree::of(&read_package(&b[0]));
    assert!(tree.paths().iter().any(|p| p.ends_with("/Model/Hat")));
}

/// Task 056: the top menu's label and colour, the submenus' colours and order; icons are left out with a warning.
#[test]
fn the_menu_takes_its_look_from_the_config() {
    use avipack_core::config::{MenuLook, Submenu};
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, warnings) = write_full_with(dir.path(), |c| {
        c.menu.top = MenuLook {
            label: "Outfits".into(),
            icon: "top.png".into(),
            color: "#ff0000".into(),
        };
        let sub = |path: &str, color: &str| Submenu {
            path: path.into(),
            icon: String::new(),
            color: color.into(),
        };
        c.menu.submenus = vec![
            sub("Face", "#00ff00"),
            sub("Clothes/Head", "0000ff"),
            sub("Empty", "#ffffff"),
        ];
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let menu = "Test Avatar/Context menu";
    let rgb = |path: &str| {
        let c = component(&tree.slot(path), &tree.types, "ContextMenuItemSource")
            .at("Color")
            .data()
            .arr()[..3]
            .to_vec();
        f64s(&Bson::Array(c))
    };
    assert_eq!(
        component(&tree.slot(menu), &tree.types, "ContextMenuItemSource")
            .at("Label")
            .data()
            .str(),
        "Outfits"
    );
    assert_eq!(rgb(menu), [1.0, 0.0, 0.0]);
    // the listed Face first, then Clothes and the Sparse slider as first used; nothing for the unused submenu
    let names: Vec<String> = tree
        .slot(menu)
        .at("Children")
        .arr()
        .iter()
        .map(|c| c.at("Name").data().str().to_owned())
        .collect();
    assert_eq!(names, ["Face", "Clothes", "Sparse"]);
    assert_eq!(rgb(&format!("{menu}/Face")), [0.0, 1.0, 0.0]);
    assert_eq!(rgb(&format!("{menu}/Clothes/Head")), [0.0, 0.0, 1.0]);
    // a submenu without a look keeps the default colour
    assert!((rgb(&format!("{menu}/Clothes"))[2] - 0.9).abs() < 1e-6);
    // nested paths: the hat sits in Clothes/Head
    assert!(tree.paths().contains(&format!("{menu}/Clothes/Head/Hat")));
    assert!(warnings.contains(&writer::codes::MENU_ICON.to_owned()));

    // without a look: the avatar's name, no icon warning
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, warnings) = write_full(dir.path());
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    assert_eq!(
        component(&tree.slot(menu), &tree.types, "ContextMenuItemSource")
            .at("Label")
            .data()
            .str(),
        "Test Avatar"
    );
    assert!(!warnings.contains(&writer::codes::MENU_ICON.to_owned()));
}

/// A toggle moved to the top level may store `menu: "/"` (files from before shape key toggles were ordinary
/// toggles): no submenu, no empty one.
#[test]
fn a_slash_menu_puts_a_shape_key_toggle_at_the_top() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        let t = c.toggles.iter_mut().find(|t| t.label == "Smile").unwrap();
        t.menu = "/".into();
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let menu = "Test Avatar/Context menu";
    let paths = tree.paths();
    assert!(paths.contains(&format!("{menu}/Smile")));
    assert!(!paths.iter().any(|p| p.starts_with(&format!("{menu}/Face"))));
}

/// A cycler (task 078): the option index with its button, the label following the option, and one multiplexer per
/// field with the value of each option, unset keys and meshes at the opposite of what the other options set (doc/mapping.md, cyclers). Smile's own toggle comes after the
/// cycler and is left out (driven twice).
#[test]
fn a_cycler_steps_its_fields_through_the_options() {
    use avipack_core::config::{CyclerAction, CyclerOption, Toggle};
    let dir = tempfile::tempdir().unwrap();
    let option = |name: &str, actions: Vec<CyclerAction>| CyclerOption {
        name: name.into(),
        actions,
    };
    let smile = |value: f32| CyclerAction::ShapeKey {
        mesh: "Body".into(),
        key: "Smile".into(),
        value,
    };
    let (pkgs, warnings) = write_full_with(dir.path(), |c| {
        c.shape_keys[0].default_value = 0.25;
        c.toggles[0] = Toggle {
            label: "Glove".into(),
            menu: String::new(),
            default_on: false,
            exclusive_groups: Vec::new(),
            options: vec![
                option("glove", vec![smile(1.0)]),
                option(
                    "claw_off",
                    vec![
                        smile(0.5),
                        CyclerAction::Mesh {
                            mesh: "Hat".into(),
                            shown: false,
                        },
                    ],
                ),
                option(
                    "over_claw",
                    vec![CyclerAction::Material {
                        mesh: "Body".into(),
                        slot: 1,
                        material: "Skin".into(),
                    }],
                ),
            ],
            start_option: 1,
            takeover: None,
            saved: true,
            unity: true,
            resonite: true,
            actions: Vec::new(),
        };
    });
    assert!(warnings.iter().any(|w| w == "warn-resonite-driven-twice"));
    let pkg = &pkgs["Test Avatar.resonitepackage"];
    let tree = Tree::of(pkg);
    let comp = |path: &str, ty: &str| component(&tree.slot(path), &tree.types, ty).clone();
    let member_id = |c: &Bson, m: &str| c.at(m).at("ID").str().to_owned();
    let paths = tree.paths();
    assert!(!paths.iter().any(|p| p.ends_with("/Smile")), "{paths:?}");

    // the item: the option (starts at claw_off), stepped by one and wrapping after the third
    let item = "Test Avatar/Context menu/Glove";
    let state = comp("Test Avatar/Toggles/Glove", "ValueField<int>");
    assert_eq!(state.at("Value").data(), &Bson::Int32(1));
    let shift = comp(item, "ButtonValueShift<int>");
    assert_eq!(
        shift.at("TargetValue").data().str(),
        member_id(&state, "Value")
    );
    assert_eq!(shift.at("Delta").data(), &Bson::Int32(1));
    assert_eq!(shift.at("Min").data(), &Bson::Int32(0));
    assert_eq!(shift.at("Max").data(), &Bson::Int32(2));
    assert_eq!(shift.at("WrapAround").data(), &Bson::Bool(true));
    // the label names the current option
    let source = comp(item, "ContextMenuItemSource");
    assert_eq!(source.at("Label").data().str(), "Glove: claw_off");
    let label = comp(item, "ValueMultiplexer<string>");
    assert_eq!(label.at("Target").data().str(), member_id(&source, "Label"));
    let texts: Vec<&str> = label
        .at("Values")
        .data()
        .arr()
        .iter()
        .map(|v| v.data().str())
        .collect();
    assert_eq!(
        texts,
        ["Glove: glove", "Glove: claw_off", "Glove: over_claw"]
    );
    assert_eq!(label.at("Index").data(), &Bson::Int32(1));

    // the fields, each Index copied from the option
    let all = logic_components(&tree);
    let first = |ty: &str| &all.iter().find(|(t, _)| t == ty).unwrap().1;
    let body = tree.slot("Test Avatar/Model/Body");
    let bsd = component(&body, &tree.types, "DynamicBlendShapeDriver");
    let shapes = bsd.at("BlendShapes").data().arr();
    assert_eq!(shapes[0].at("BlendShapeName").data().str(), "Smile");
    // the driver starts at the start option's value, and so does the renderer's weight
    assert_eq!(num(shapes[0].at("Value").data()), 0.5);
    assert_eq!(weights(pkg, "Body")[0], 0.5);
    let key = first("ValueMultiplexer<float>");
    assert_eq!(
        key.at("Target").data().str(),
        shapes[0].at("Value").at("ID").str()
    );
    let values: Vec<f64> = key
        .at("Values")
        .data()
        .arr()
        .iter()
        .map(|v| num(v.data()))
        .collect();
    // over_claw doesn't set Smile, which the others raise: the opposite, 0
    assert_eq!(values, [1.0, 0.5, 0.0]);
    let hat = tree.slot("Test Avatar/Model/Hat");
    let active = first("ValueMultiplexer<bool>");
    assert_eq!(
        active.at("Target").data().str(),
        hat.at("Active").at("ID").str()
    );
    let shown: Vec<&Bson> = active
        .at("Values")
        .data()
        .arr()
        .iter()
        .map(|v| v.data())
        .collect();
    assert_eq!(
        shown,
        [&Bson::Bool(true), &Bson::Bool(false), &Bson::Bool(true)]
    );
    // the Hat slot starts as claw_off has it
    assert_eq!(hat.at("Active").data(), &Bson::Bool(false));
    let smr = component(&body, &tree.types, "SkinnedMeshRenderer");
    let mux = first("AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>");
    assert_eq!(
        mux.at("Target").data().str(),
        smr.at("Materials").data().arr()[1].at("ID").str()
    );
    let skin = comp("Test Avatar/Assets/Materials/Skin", "XiexeToonMaterial");
    let cloth = comp(
        "Test Avatar/Assets/Materials/Cloth",
        "PBS_DualSidedSpecular",
    );
    let assets: Vec<&str> = mux
        .at("Assets")
        .data()
        .arr()
        .iter()
        .map(|a| a.data().str())
        .collect();
    assert_eq!(assets, [id(&cloth), id(&cloth), id(&skin)]);
    let copies: Vec<(String, String)> = all
        .iter()
        .chain(
            tree.slot(item)
                .at("Components")
                .data()
                .arr()
                .iter()
                .map(|c| (type_name(&tree.types, c), c.at("Data").clone()))
                .collect::<Vec<_>>()
                .iter(),
        )
        .filter(|(t, _)| t == "ValueCopy<int>")
        .map(|(_, c)| {
            (
                c.at("Source").data().str().to_owned(),
                c.at("Target").data().str().to_owned(),
            )
        })
        .collect();
    let option = member_id(&state, "Value");
    for m in [&label, key, active, mux] {
        assert!(copies.contains(&(option.clone(), member_id(m, "Index"))));
    }

    // the Light variant removes Body: the key acts on its clone, and the cycler keeps its three options
    let light = Tree::of(&pkgs["Test Avatar-Light.resonitepackage"]);
    let glove = light.slot("Test Avatar (Light)/Context menu/Glove");
    let item = component(&glove, &light.types, "ButtonValueShift<int>");
    assert_eq!(item.at("Max").data(), &Bson::Int32(2));
    let clone = light.slot("Test Avatar (Light)/Model/Body Light");
    let bsd = component(&clone, &light.types, "DynamicBlendShapeDriver");
    assert_eq!(
        bsd.at("BlendShapes").data().arr()[0]
            .at("BlendShapeName")
            .data()
            .str(),
        "Smile"
    );
}

/// The member layout of the types a cycler writes that are not in the reference package, as Resonite
/// 2026.12 shows them over ResoniteLink (doc/resonite_package.md, cyclers): written in that order.
#[test]
fn cycler_types_have_the_members_resonite_has() {
    use avipack_core::config::{CyclerAction, CyclerOption, Toggle};
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        c.toggles = vec![Toggle {
            label: "Glove".into(),
            menu: String::new(),
            default_on: false,
            exclusive_groups: Vec::new(),
            options: ["a", "b"]
                .iter()
                .map(|n| CyclerOption {
                    name: (*n).into(),
                    actions: vec![CyclerAction::Mesh {
                        mesh: "Hat".into(),
                        shown: *n == "a",
                    }],
                })
                .collect(),
            start_option: 0,
            takeover: None,
            saved: true,
            unity: true,
            resonite: true,
            actions: Vec::new(),
        }];
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let members = |c: &Bson| -> Vec<String> {
        c.keys()
            .into_iter()
            .filter(|k| !matches!(*k, "ID" | "persistent-ID" | "UpdateOrder" | "Enabled"))
            .map(str::to_owned)
            .collect()
    };
    let expected: [(&str, &[&str]); 4] = [
        (
            "ValueMultiplexer<string>",
            &["Target", "Index", "Values", "AllowWriteBack"],
        ),
        (
            "ValueMultiplexer<bool>",
            &["Target", "Index", "Values", "AllowWriteBack"],
        ),
        (
            "ButtonValueShift<int>",
            &[
                "TargetValue",
                "Delta",
                "Min",
                "Max",
                "WrapAround",
                "MaxIsExclusive",
            ],
        ),
        ("ValueCopy<int>", &["Source", "Target", "WriteBack"]),
    ];
    for (ty, want) in expected {
        let found = components(&tree)
            .into_iter()
            .find(|(t, ..)| t == ty)
            .unwrap_or_else(|| panic!("{ty} written"));
        assert_eq!(members(&found.2), want, "{ty}");
    }
}

/// Every component of a slot whose type starts with `ty`.
fn components_of<'a>(slot: &'a Bson, types: &[Bson], ty: &str) -> Vec<(String, &'a Bson)> {
    slot.at("Components")
        .data()
        .arr()
        .iter()
        .filter(|c| type_name(types, c).starts_with(ty))
        .map(|c| (type_name(types, c), c.at("Data")))
        .collect()
}

/// The avatar standard (task 087): the `Avatar` space, the variables on the parts they name, and the renderers'
/// material slots driven by the material variables (but not the slot a toggle swaps).
#[test]
fn the_avatar_standard_exposes_the_parts_and_drives_the_materials() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full(dir.path());
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let var = |path: &str, ty: &str| {
        let slot = tree.slot(path);
        let found = components_of(&slot, &tree.types, ty);
        assert_eq!(found.len(), 1, "{ty} on {path}");
        let c = found[0].1.clone();
        (c.at("VariableName").data().str().to_owned(), c)
    };
    let root = tree.slot("Test Avatar");
    let space = component(&root, &tree.types, "DynamicVariableSpace");
    assert_eq!(space.at("SpaceName").data().str(), "Avatar");
    assert_eq!(space.at("OnlyDirectBinding").data(), &Bson::Bool(false));
    let slot_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.Slot>";
    let (name, c) = var("Test Avatar", slot_var);
    assert_eq!(name, "Avatar/Root");
    assert_eq!(c.at("Reference").data().str(), id(&root));
    let (name, c) = var("Test Avatar", "DynamicField<string>");
    assert_eq!(name, "Avatar/Name");
    assert_eq!(c.at("TargetField").data().str(), id(root.at("Name")));
    let (name, _) = var("Test Avatar/Systems", slot_var);
    assert_eq!(name, "Avatar/Systems");
    let (name, _) = var("Test Avatar/Context menu", slot_var);
    assert_eq!(name, "Avatar/Menu");
    // a bone has its own variable and, when humanoid, its body node's
    let hips = tree.slot("Test Avatar/Model/Armature/Hips");
    let names: Vec<String> = components_of(&hips, &tree.types, slot_var)
        .iter()
        .map(|(_, c)| c.at("VariableName").data().str().to_owned())
        .collect();
    assert!(names.contains(&"Avatar/Bone.Hips".to_owned()), "{names:?}");

    // materials: a variable on each material's slot
    let mat_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.IAssetProvider";
    let skin_slot = tree.slot("Test Avatar/Assets/Materials/Skin");
    let skin = component(&skin_slot, &tree.types, "XiexeToonMaterial");
    let (name, c) = var("Test Avatar/Assets/Materials/Skin", mat_var);
    assert_eq!(name, "Avatar/Material.Skin");
    assert_eq!(c.at("Reference").data().str(), id(skin));
    let (name, _) = var("Test Avatar/Assets/Materials/Cloth", mat_var);
    assert_eq!(name, "Avatar/Material.Cloth");

    // Body: slot 0 is swapped by a toggle (no driver), slot 1 (Cloth) follows its variable
    let body = tree.slot("Test Avatar/Model/Body");
    let smr = component(&body, &tree.types, "SkinnedMeshRenderer");
    let (name, c) = var(
        "Test Avatar/Model/Body",
        "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.SkinnedMeshRenderer>",
    );
    assert_eq!(name, "Avatar/Renderer.Body");
    assert_eq!(c.at("Reference").data().str(), id(smr));
    let elements = smr.at("Materials").data().arr();
    let drivers = components_of(&body, &tree.types, "DynamicReferenceVariableDriver<");
    assert_eq!(drivers.len(), 1);
    let d = drivers[0].1;
    assert_eq!(d.at("VariableName").data().str(), "Avatar/Material.Cloth");
    assert_eq!(d.at("Target").data().str(), id(&elements[1]));
    assert_eq!(d.at("DefaultTarget").data().str(), elements[1].data().str());
    // the Hat: every slot driven
    let hat = tree.slot("Test Avatar/Model/Hat");
    let hat_smr = component(&hat, &tree.types, "SkinnedMeshRenderer");
    let hat_drivers = components_of(&hat, &tree.types, "DynamicReferenceVariableDriver<");
    assert_eq!(
        hat_drivers.len(),
        hat_smr.at("Materials").data().arr().len()
    );
}

/// Switched off, the package has none of the standard: the same as with every part switched off, and no
/// dynamic variable types or `Systems` slot.
#[test]
fn the_avatar_standard_switched_off_leaves_the_package_as_before() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (off, _) = write_full_with(a.path(), |c| {
        c.resonite.standard = avipack_core::config::AvatarStandard::off()
    });
    let (parts_off, _) = write_full_with(b.path(), |c| {
        let s = &mut c.resonite.standard;
        (
            s.avatar,
            s.user,
            s.materials,
            s.renderers,
            s.blendshapes,
            s.bones,
            s.body_nodes,
            s.proxies,
            s.anchors,
            s.colliders,
            s.voice,
            s.menu,
        ) = (
            false, false, false, false, false, false, false, false, false, false, false, false,
        );
        // switched on and given values, but their contexts are off
        s.on.extend(["Visible", "Renderers", "Renderer.Body.Enabled"].map(String::from));
        s.base = "Base".into();
    });
    for (name, pkg) in &off {
        assert_eq!(pkg.record, parts_off[name].record, "{name}");
        assert_eq!(pkg.assets, parts_off[name].assets, "{name}");
        let tree = Tree::of(pkg);
        assert!(
            tree.types
                .iter()
                .all(|t| !t.str().contains("FrooxEngine.Dynamic")
                    || t.str().contains("DynamicBlendShapeDriver")
                    || t.str().contains("DynamicBone")),
            "{name}: {:?}",
            tree.types
        );
        assert!(!tree.paths().iter().any(|p| p.ends_with("/Systems")));
    }
}

/// A variable switched off on its own is left out; an old project's rename is ignored (task 093: the standard's
/// names are fixed).
#[test]
fn single_variables_can_be_switched_off_and_keep_their_names() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        let s = &mut c.resonite.standard;
        s.off.insert("Material.Cloth".into());
        s.names
            .insert("Material.Skin".into(), "Material.Fur".into());
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let mat_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.IAssetProvider";
    let cloth = tree.slot("Test Avatar/Assets/Materials/Cloth");
    assert!(components_of(&cloth, &tree.types, mat_var).is_empty());
    let skin = tree.slot("Test Avatar/Assets/Materials/Skin");
    let vars = components_of(&skin, &tree.types, mat_var);
    assert_eq!(
        vars[0].1.at("VariableName").data().str(),
        "Avatar/Material.Skin"
    );
    // Body's Cloth slot has no variable to follow
    let body = tree.slot("Test Avatar/Model/Body");
    assert!(components_of(&body, &tree.types, "DynamicReferenceVariableDriver<").is_empty());
}

/// A box with no place set puts its variables on a new slot `Variables` under the root, one for every box; the
/// variables still point at their parts.
#[test]
fn the_standard_variables_go_on_a_new_slot_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| c.resonite.standard.placement.clear());
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let paths = tree.paths();
    assert_eq!(
        paths
            .iter()
            .filter(|p| p.as_str() == "Test Avatar/Variables")
            .count(),
        1,
        "{paths:?}"
    );
    let slot_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.Slot>";
    let names = |slot: &Bson| -> Vec<String> {
        components_of(slot, &tree.types, slot_var)
            .iter()
            .map(|(_, c)| c.at("VariableName").data().str().to_owned())
            .collect()
    };
    let on_vars = names(&tree.slot("Test Avatar/Variables"));
    assert!(
        on_vars.contains(&"Avatar/Bone.Hips".to_owned()),
        "{on_vars:?}"
    );
    let on_hips = names(&tree.slot("Test Avatar/Model/Armature/Hips"));
    assert!(
        !on_hips.contains(&"Avatar/Bone.Hips".to_owned()),
        "{on_hips:?}"
    );
}

/// Task 093: a box's variables go on the slot picked for it: two boxes naming the same new slot share one slot
/// under the root, a box can use a slot of the avatar, and the variables still point at their parts. The
/// material drivers stay on the meshes.
#[test]
fn a_box_puts_its_variables_on_the_slot_picked() {
    use avipack_core::config::{Placement, SlotPick};
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        let p = &mut c.resonite.standard.placement;
        let new = || Placement::NewSlot(SlotPick::root("Variables"));
        p.insert("bones".into(), new());
        p.insert("renderers".into(), new());
        p.insert("materials".into(), Placement::Slot(SlotPick::default()));
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let paths = tree.paths();
    assert_eq!(
        paths
            .iter()
            .filter(|p| p.as_str() == "Test Avatar/Variables")
            .count(),
        1,
        "one shared slot"
    );
    let names = |slot: &Bson, ty: &str| -> Vec<(String, String)> {
        components_of(slot, &tree.types, ty)
            .iter()
            .map(|(_, c)| {
                (
                    c.at("VariableName").data().str().to_owned(),
                    c.at("Reference").data().str().to_owned(),
                )
            })
            .collect()
    };
    let slot_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.Slot>";
    let vars = tree.slot("Test Avatar/Variables");
    let hips = tree.slot("Test Avatar/Model/Armature/Hips");
    let on_vars = names(&vars, slot_var);
    assert!(
        on_vars.contains(&("Avatar/Bone.Hips".to_owned(), id(&hips).to_owned())),
        "{on_vars:?}"
    );
    // the bone's own variable is gone from it
    let on_hips: Vec<String> = names(&hips, slot_var).into_iter().map(|(n, _)| n).collect();
    assert!(
        !on_hips.contains(&"Avatar/Bone.Hips".to_owned()),
        "{on_hips:?}"
    );
    let body = tree.slot("Test Avatar/Model/Body");
    let smr = component(&body, &tree.types, "SkinnedMeshRenderer");
    let renderer_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.SkinnedMeshRenderer>";
    assert!(
        names(&vars, renderer_var)
            .contains(&("Avatar/Renderer.Body".to_owned(), id(smr).to_owned()))
    );
    assert!(names(&body, renderer_var).is_empty());
    // materials on the root; the drivers still on the mesh
    let mat_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.IAssetProvider";
    let root = tree.slot("Test Avatar");
    let on_root: Vec<String> = names(&root, mat_var).into_iter().map(|(n, _)| n).collect();
    assert!(
        on_root.contains(&"Avatar/Material.Skin".to_owned()),
        "{on_root:?}"
    );
    let skin = tree.slot("Test Avatar/Assets/Materials/Skin");
    assert!(components_of(&skin, &tree.types, mat_var).is_empty());
    assert_eq!(
        components_of(&body, &tree.types, "DynamicReferenceVariableDriver<").len(),
        1
    );
}

/// Task 127: a slot picker's path is made once (a new slot and a target naming the same path share its slots), the
/// colour lands in the name of the slot the path ends in (the ones along the way stay plain), and a new slot
/// without a name writes nothing: its box's variables are left out.
#[test]
fn slot_picker_paths_are_made_once_and_coloured() {
    use avipack_core::config::{Placement, SlotPick, SlotRef, SlotTarget};
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        let s = &mut c.resonite.standard;
        s.placement.insert(
            "bones".into(),
            Placement::NewSlot(SlotPick::root("Systems Group/Vars")),
        );
        s.placement.insert(
            "renderers".into(),
            Placement::Slot(SlotPick::root(" Systems Group / Vars ")),
        );
        // a new slot without a name: its variables are not written
        s.placement
            .insert("materials".into(), Placement::NewSlot(SlotPick::root("")));
        s.slots.insert(
            "Booper".into(),
            SlotTarget::NewSlot {
                slot: SlotRef::Root,
                suffix: "Systems Group/Boop".into(),
                color: Some("#FF8000".into()),
                position: [0.0, 1.0, 0.0],
                rotation: [0.0; 3],
            },
        );
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let paths = tree.paths();
    let count = |p: &str| paths.iter().filter(|x| x.as_str() == p).count();
    assert_eq!(count("Test Avatar/Systems Group"), 1, "{paths:?}");
    assert_eq!(count("Test Avatar/Systems Group/Vars"), 1, "{paths:?}");
    assert_eq!(
        count("Test Avatar/Systems Group/<color=#ff8000>Boop</color>"),
        1,
        "{paths:?}"
    );
    let names = |slot: &Bson| -> Vec<String> {
        slot.at("Components")
            .data()
            .arr()
            .iter()
            .filter_map(|c| {
                c.at("Data")
                    .get("VariableName")
                    .map(|n| n.data().str().to_owned())
            })
            .collect()
    };
    let vars = names(&tree.slot("Test Avatar/Systems Group/Vars"));
    assert!(vars.contains(&"Avatar/Bone.Hips".to_owned()), "{vars:?}");
    assert!(
        vars.contains(&"Avatar/Renderer.Body".to_owned()),
        "{vars:?}"
    );
    let boop = names(&tree.slot("Test Avatar/Systems Group/<color=#ff8000>Boop</color>"));
    assert_eq!(boop, ["Avatar/Booper"]);
    let all: Vec<String> = paths.iter().flat_map(|p| names(&tree.slot(p))).collect();
    assert!(
        !all.iter().any(|n| n.starts_with("Avatar/Material.")),
        "{all:?}"
    );
}

/// Task 088: the switched variables and the ones with a value. `Renderers` / `Visible` move every mesh under one
/// slot (the toggles keep their targets: they refer to the slots, not their place), `Renderer.<mesh>.Enabled` ties
/// the renderer's `Enabled`, `Base` / `Base.Variant` hold the text, `Material.<n>.Away` names the away material,
/// `Blendshape.<key>` ties a free key's weight and `Menu` (colorX) the top menu's colour.
#[test]
fn switched_and_value_variables_are_written() {
    use avipack_core::config::ShapeKeyPurpose;
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        // Sparse becomes a free key (no slider moves it)
        for k in &mut c.shape_keys {
            if k.key == "Sparse" {
                k.purpose = ShapeKeyPurpose::Unassigned;
            }
        }
        c.menu.top.color = "#336699".into();
        let s = &mut c.resonite.standard;
        s.on.extend(["Visible", "Renderers", "Renderer.Body.Enabled"].map(String::from));
        s.base = "Base A".into();
        s.base_variant = " Variant B ".into();
        s.away_materials.insert("Skin".into(), "Cloth".into());
        s.blendshape_keys
            .extend(["Sparse", "Smile"].map(String::from));
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let named = |slot: &Bson, ty: &str, name: &str| -> Bson {
        components_of(slot, &tree.types, ty)
            .into_iter()
            .map(|(_, c)| c.clone())
            .find(|c| c.at("VariableName").data().str() == name)
            .unwrap_or_else(|| panic!("no {ty} {name}"))
    };
    // every mesh under Model/Renderers; the slot's Active is Visible
    let renderers = tree.slot("Test Avatar/Model/Renderers");
    let paths = tree.paths();
    for m in ["Body", "Hat"] {
        assert!(
            paths.contains(&format!("Test Avatar/Model/Renderers/{m}")),
            "{m}"
        );
        assert!(!paths.contains(&format!("Test Avatar/Model/{m}")), "{m}");
    }
    let r = named(
        &renderers,
        "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.Slot>",
        "Avatar/Renderers",
    );
    assert_eq!(r.at("Reference").data().str(), id(&renderers));
    let v = named(&renderers, "DynamicField<bool>", "Avatar/Visible");
    assert_eq!(v.at("TargetField").data().str(), id(renderers.at("Active")));
    // the hat toggle still drives the hat slot's Active
    let hat = tree.slot("Test Avatar/Model/Renderers/Hat");
    let hat_active = id(hat.at("Active")).to_owned();
    let mut driven = Vec::new();
    for p in &paths {
        for c in tree.slot(p).at("Components").data().arr() {
            if let Some(t) = c.at("Data").get("TargetField") {
                driven.push(t.data().str().to_owned());
            }
        }
    }
    assert!(driven.contains(&hat_active), "the hat toggle lost its slot");
    // Renderer.Body.Enabled
    let body = tree.slot("Test Avatar/Model/Renderers/Body");
    let smr = component(&body, &tree.types, "SkinnedMeshRenderer");
    let e = named(&body, "DynamicField<bool>", "Avatar/Renderer.Body.Enabled");
    assert_eq!(e.at("TargetField").data().str(), id(smr.at("Enabled")));
    // Base and Base.Variant on the root, trimmed
    let root = tree.slot("Test Avatar");
    let base = named(&root, "DynamicValueVariable<string>", "Avatar/Base");
    assert_eq!(base.at("Value").data().str(), "Base A");
    let variant = named(&root, "DynamicValueVariable<string>", "Avatar/Base.Variant");
    assert_eq!(variant.at("Value").data().str(), "Variant B");
    // Skin's away material is Cloth
    let skin = tree.slot("Test Avatar/Assets/Materials/Skin");
    let cloth = tree.slot("Test Avatar/Assets/Materials/Cloth");
    let mat_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.IAssetProvider";
    let cloth_material = named(&cloth, mat_var, "Avatar/Material.Cloth");
    let away = named(&skin, mat_var, "Avatar/Material.Skin.Away");
    assert_eq!(
        away.at("Reference").data().str(),
        cloth_material.at("Reference").data().str()
    );
    // Sparse's weight is tied; Smile (a toggle moves it) is not
    let weights = smr.at("BlendShapeWeights").data().arr();
    let fields: Vec<Bson> = components_of(&body, &tree.types, "DynamicField<float>")
        .into_iter()
        .map(|(_, c)| c.clone())
        .collect();
    assert_eq!(fields.len(), 1);
    assert_eq!(
        fields[0].at("VariableName").data().str(),
        "Avatar/Blendshape.Sparse"
    );
    assert!(
        weights
            .iter()
            .any(|w| id(w) == fields[0].at("TargetField").data().str())
    );
    // the menu's colour
    let menu = tree.slot("Test Avatar/Context menu");
    let source = component(&menu, &tree.types, "ContextMenuItemSource");
    let color = named(&root, "DynamicField<colorX>", "Avatar/Menu");
    assert_eq!(color.at("TargetField").data().str(), id(source.at("Color")));
}

/// Task 094: the proposals that need only a slot or a colour are written once set: `Booper` on a new slot under a
/// bone at its pose, `MenuToggles` on the menu, `Color.*` as `colorX` values on the root.
#[test]
fn proposals_with_a_slot_or_a_colour_are_written() {
    use avipack_core::config::{SlotRef, SlotTarget};
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        let s = &mut c.resonite.standard;
        s.slots.insert(
            "Booper".into(),
            SlotTarget::NewSlot {
                slot: SlotRef::Bone {
                    bone: "Spine".into(),
                },
                suffix: "Nose Boop".into(),
                color: None,
                position: [0.0, 0.1, 0.05],
                rotation: [0.0, 90.0, 0.0],
            },
        );
        s.slots.insert(
            "MenuToggles".into(),
            SlotTarget::Slot {
                slot: SlotRef::Menu,
            },
        );
        s.colors.insert("Color.Primary".into(), "#ff8000".into());
        s.colors.insert("Color.Tertiary".into(), "#000000".into());
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let paths = tree.paths();
    let named = |slot: &Bson, ty: &str, name: &str| -> Bson {
        components_of(slot, &tree.types, ty)
            .into_iter()
            .map(|(_, c)| c.clone())
            .find(|c| c.at("VariableName").data().str() == name)
            .unwrap_or_else(|| panic!("no {ty} {name}"))
    };
    let slot_var = "DynamicReferenceVariable<[FrooxEngine]FrooxEngine.Slot>";
    // the booper: a new slot under the bone, at its position and rotation, its variable on it
    let boop_path = paths
        .iter()
        .find(|p| p.ends_with("/Spine/Nose Boop"))
        .expect("the booper's new slot under the bone");
    let boop = tree.slot(boop_path);
    let v = named(&boop, slot_var, "Avatar/Booper");
    assert_eq!(v.at("Reference").data().str(), id(&boop));
    let pos: Vec<f64> = f64s(boop.at("Position").data());
    assert!(
        pos.iter()
            .zip([0.0, 0.1, 0.05])
            .all(|(a, b)| (a - b).abs() < 1e-6),
        "{pos:?}"
    );
    let rot: Vec<f64> = f64s(boop.at("Rotation").data());
    let h = f64::from(H);
    assert!(
        rot.iter()
            .zip([0.0, h, 0.0, h])
            .all(|(a, b)| (a - b).abs() < 1e-5),
        "{rot:?}"
    );
    // MenuToggles on the context menu
    let menu = tree.slot("Test Avatar/Context menu");
    let v = named(&menu, slot_var, "Avatar/MenuToggles");
    assert_eq!(v.at("Reference").data().str(), id(&menu));
    // the colours on the root; Secondary is unset
    let root = tree.slot("Test Avatar");
    let primary = named(
        &root,
        "DynamicValueVariable<colorX>",
        "Avatar/Color.Primary",
    );
    let c: Vec<f64> = primary.at("Value").data().arr()[..4]
        .iter()
        .map(num)
        .collect();
    assert!(
        (c[0] - 1.0).abs() < 1e-6
            && (c[1] - 128.0 / 255.0).abs() < 1e-6
            && c[2] == 0.0
            && c[3] == 1.0,
        "{c:?}"
    );
    named(
        &root,
        "DynamicValueVariable<colorX>",
        "Avatar/Color.Tertiary",
    );
    let names: Vec<String> = components_of(&root, &tree.types, "DynamicValueVariable<colorX>")
        .into_iter()
        .map(|(_, c)| c.at("VariableName").data().str().to_owned())
        .collect();
    assert!(!names.contains(&"Avatar/Color.Secondary".to_owned()));
}

/// Unset values and the switched variables left off write nothing of theirs (task 088).
#[test]
fn unset_values_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full(dir.path());
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let paths = tree.paths();
    assert!(paths.contains(&"Test Avatar/Model/Body".to_owned()));
    assert!(!paths.iter().any(|p| p.ends_with("/Renderers")));
    let mut names = Vec::new();
    for p in &paths {
        for c in tree.slot(p).at("Components").data().arr() {
            if let Some(n) = c.at("Data").get("VariableName") {
                names.push(n.data().str().to_owned());
            }
        }
    }
    for n in [
        "Avatar/Base",
        "Avatar/Base.Variant",
        "Avatar/Visible",
        "Avatar/Renderers",
        "Avatar/Renderer.Body.Enabled",
        "Avatar/Material.Skin.Away",
        "Avatar/User",
        "Avatar/IsAway",
        "Avatar/Booper",
        "Avatar/IsBooped",
        "Avatar/MenuToggles",
        "Avatar/Color.Primary",
        "Avatar/Color.Secondary",
        "Avatar/Color.Tertiary",
    ] {
        assert!(!names.iter().any(|x| x == n), "{n} written");
    }
    assert!(!names.iter().any(|x| x.starts_with("Avatar/Blendshape.")));
}

/// Task 089: a new project has no custom space, and the package has only the standard's space.
#[test]
fn no_custom_space_by_default() {
    assert!(AvatarConfig::default().resonite.custom_spaces.is_empty());
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full(dir.path());
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let root = tree.slot("Test Avatar");
    let spaces: Vec<&str> = components_of(&root, &tree.types, "DynamicVariableSpace")
        .iter()
        .map(|(_, c)| c.at("SpaceName").data().str())
        .collect();
    assert_eq!(spaces, ["Avatar"]);
}

/// The project's side of the live comparison (doc/resonite_link.md): the full sample's expected tree per package.
fn expected_trees(dir: &std::path::Path) -> Vec<(Option<String>, expected::KeyedTree)> {
    let (mut config, derived, repack) = full_sample(dir);
    each_on_its_part(&mut config.resonite.standard);
    let model = glb::Model::parse(&sample_glb()).unwrap();
    let sources = writer::Sources {
        derived: &derived,
        repack: &repack,
    };
    [None, Some("Light")]
        .into_iter()
        .map(|v| {
            let k = expected::expected(&model, &config, v, sources).unwrap();
            (v.map(str::to_owned), k)
        })
        .collect()
}

#[test]
fn every_value_of_the_expected_tree_has_a_type() {
    let dir = tempfile::tempdir().unwrap();
    for (variant, k) in expected_trees(dir.path()) {
        let untyped: Vec<String> = k
            .entries()
            .into_iter()
            .filter(|(_, t)| t.ty.is_none())
            .map(|(key, t)| format!("{key} = {:?}", t.value))
            .collect();
        assert!(untyped.is_empty(), "{variant:?}: {untyped:#?}");
    }
}

#[test]
fn the_expected_tree_is_what_the_package_holds() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full(dir.path());
    let trees = expected_trees(dir.path());
    for (variant, k) in &trees {
        let file = match variant {
            None => "Test Avatar.resonitepackage".to_owned(),
            Some(v) => format!("Test Avatar-{v}.resonitepackage"),
        };
        let tree = Tree::of(&pkgs[&file]);
        let mut all = Vec::new();
        slots(&tree.root, "", &mut all);
        let root = format!("{}/", k.root_name);
        let written: Vec<(String, Vec<String>)> = all
            .iter()
            .map(|(p, slot)| {
                let path = p.strip_prefix(&root).unwrap_or("").to_owned();
                let types = slot
                    .at("Components")
                    .data()
                    .arr()
                    .iter()
                    .map(|c| type_name(&tree.types, c))
                    .collect();
                (path, types)
            })
            .collect();
        let ours: Vec<(String, Vec<String>)> = k
            .slots
            .iter()
            .map(|s| {
                let types = s
                    .components
                    .iter()
                    .map(|c| {
                        c.key
                            .ty
                            .trim_start_matches("[FrooxEngine]FrooxEngine.")
                            .to_owned()
                    })
                    .collect();
                (s.path.clone(), types)
            })
            .collect();
        let sorted = |mut v: Vec<(String, Vec<String>)>| {
            v.sort();
            v
        };
        assert_eq!(sorted(ours), sorted(written), "{variant:?}");
    }
    // the variant without Body has no Body slot; the base has it with its renderer
    let base = &trees[0].1;
    let light = &trees[1].1;
    let body = base.slot("Model/Body").unwrap();
    assert_eq!(body.components_of("SkinnedMeshRenderer").count(), 1);
    assert!(light.slot("Model/Body").is_none());
    assert!(light.slot("Model/Body Light").unwrap().active());
}

// ---------------------------------------------------------------- takeovers (task 128)

/// Every member of the package by ID (`{"ID", "Data"}` documents anywhere, list elements and slot fields too), and
/// the components with their short type: what [`evaluate`] runs the drivers over.
struct Live {
    values: BTreeMap<String, Bson>,
    components: Vec<(String, Bson)>,
}

impl Live {
    fn of(tree: &Tree) -> Self {
        fn walk(v: &Bson, out: &mut BTreeMap<String, Bson>) {
            match v {
                Bson::Object(fields) => {
                    if let (Some(Bson::String(id)), Some(data)) = (v.get("ID"), v.get("Data")) {
                        out.insert(id.clone(), data.clone());
                    }
                    for (_, x) in fields {
                        walk(x, out);
                    }
                }
                Bson::Array(items) => items.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut values = BTreeMap::new();
        walk(&tree.root, &mut values);
        let mut all = Vec::new();
        slots(&tree.root, "", &mut all);
        let components = all
            .iter()
            .flat_map(|(_, s)| s.at("Components").data().arr().to_vec())
            .map(|c| (type_name(&tree.types, &c), c.at("Data").clone()))
            .collect();
        Live { values, components }
    }

    /// Runs the drivers (copies, boolean drivers, multiplexers, equality drivers, blendshape drivers) until
    /// nothing changes.
    fn evaluate(&mut self) {
        for _ in 0..32 {
            let mut writes: Vec<(String, Bson)> = Vec::new();
            let v = |id: &str| self.values.get(id).cloned().unwrap_or(Bson::Null);
            for (ty, c) in &self.components {
                let target = |m: &str| c.at(m).data().str().to_owned();
                if ty.starts_with("ValueCopy<") {
                    writes.push((target("Target"), v(target("Source").as_str())));
                } else if ty.starts_with("BooleanValueDriver<") {
                    let on = v(id(c.at("State"))) == Bson::Bool(true);
                    // a member of its own, which another driver may drive
                    let value = v(id(c.at(if on { "TrueValue" } else { "FalseValue" })));
                    writes.push((target("TargetField"), value));
                } else if ty.starts_with("ValueMultiplexer<") || ty.starts_with("AssetMultiplexer<")
                {
                    let list = if ty.starts_with("Asset") {
                        "Assets"
                    } else {
                        "Values"
                    };
                    let Bson::Int32(i) = v(id(c.at("Index"))) else {
                        panic!("index")
                    };
                    let element = &c.at(list).data().arr()[i as usize];
                    writes.push((target("Target"), v(id(element))));
                } else if ty == "ValueEqualityDriver<int>" {
                    let same = v(target("TargetValue").as_str()) == *c.at("Reference").data();
                    writes.push((target("Target"), Bson::Bool(same)));
                } else if ty == "DynamicBlendShapeDriver" {
                    for e in c.at("BlendShapes").data().arr() {
                        let drive = e.at("_drive").data();
                        if let Bson::String(d) = drive {
                            writes.push((d.clone(), v(id(e.at("Value")))));
                        }
                    }
                }
            }
            let mut changed = false;
            for (k, x) in writes {
                if self.values.get(&k) != Some(&x) {
                    self.values.insert(k, x);
                    changed = true;
                }
            }
            if !changed {
                return;
            }
        }
        panic!("the drivers do not settle");
    }

    /// Sets a member (a state the menu would flip).
    fn set(&mut self, member: &str, v: Bson) {
        self.values.insert(member.to_owned(), v);
    }

    /// Presses the button of a toggle's menu item, then runs the drivers: every button component on the slot gets the
    /// press, before the drivers follow (doc/mapping.md, toggles).
    fn press(&mut self, tree: &Tree, item: &Bson) {
        let buttons = |ty| {
            components_of(item, &tree.types, ty)
                .into_iter()
                .map(|b| b.1)
        };
        let mut writes = Vec::new();
        for b in buttons("ButtonToggle") {
            let state = b.at("TargetValue").data().str();
            let on = self.values[state] == Bson::Bool(true);
            writes.push((state, Bson::Bool(!on)));
        }
        for b in buttons("ButtonValueSet<int>") {
            let v = self.values[id(b.at("SetValue"))].clone();
            writes.push((b.at("TargetValue").data().str(), v));
        }
        assert!(!writes.is_empty(), "a toggle's button");
        for (member, v) in writes {
            self.set(member, v);
        }
        self.evaluate();
    }
}

/// A takeover sits in front of the fields it takes (doc/mapping.md, takeovers): off, a field shows what its own
/// toggle or slider gives; on, the takeover's value; two takeovers on one field follow the takeovers' order; a forced
/// toggle's targets follow the forced state while its own state is never driven by the takeover.
#[test]
fn takeovers_take_over_while_on_and_give_back_while_off() {
    use avipack_core::config::{TakeTarget, Takeover, Toggle};
    let dir = tempfile::tempdir().unwrap();
    let takeover = |label: &str, order: u32, takes: Vec<TakeTarget>| Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: false,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: Vec::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: Some(Takeover { takes, order }),
    };
    let smile = |value: f32| TakeTarget::ShapeKey {
        mesh: "Body".into(),
        key: "Smile".into(),
        value,
    };
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        // the lower one first in `toggles`: the order decides, not the list
        c.toggles.push(takeover("Low", 1, vec![smile(0.3)]));
        c.toggles.push(takeover(
            "Bikini",
            0,
            vec![
                smile(0.8),
                TakeTarget::Group {
                    group: "hats".into(),
                    on: false,
                },
            ],
        ));
    });
    let pkg = &pkgs["Test Avatar.resonitepackage"];
    let tree = Tree::of(pkg);
    let comp = |path: &str, ty: &str| component(&tree.slot(path), &tree.types, ty).clone();
    let state_of = |path: &str| id(comp(path, "ValueField<bool>").at("Value")).to_owned();
    let bikini = state_of("Test Avatar/Toggles/Bikini");
    let low = state_of("Test Avatar/Toggles/Low");
    let smile_toggle = state_of("Test Avatar/Toggles/Face/Smile");
    let hat = state_of("Test Avatar/Toggles/Clothes/Head/Hat");
    let body = comp("Test Avatar/Model/Body", "DynamicBlendShapeDriver");
    let smile_value = body
        .at("BlendShapes")
        .data()
        .arr()
        .iter()
        .find(|e| e.at("BlendShapeName").data().str() == "Smile")
        .map(|e| id(e.at("Value")).to_owned())
        .unwrap();
    let hat_active = id(tree.slot("Test Avatar/Model/Hat").at("Active")).to_owned();

    let mut live = Live::of(&tree);
    let mut check = |bikini_on: bool, low_on: bool, smile_on: bool, smile: f64, hat_shown: bool| {
        live.set(&bikini, Bson::Bool(bikini_on));
        live.set(&low, Bson::Bool(low_on));
        live.set(&smile_toggle, Bson::Bool(smile_on));
        live.evaluate();
        let Bson::Double(v) = live.values[&smile_value] else {
            panic!("smile")
        };
        assert!(
            (v - smile).abs() < 1e-6,
            "bikini {bikini_on} low {low_on} smile {smile_on}: {v}"
        );
        assert_eq!(live.values[&hat_active], Bson::Bool(hat_shown));
        // the hat's own state stays as its own logic has it (on: it starts on)
        assert_eq!(live.values[&hat], Bson::Bool(true));
    };
    check(false, false, false, 0.0, true);
    check(false, false, true, 1.0, true);
    check(true, false, true, 0.8, false);
    check(false, true, true, 0.3, true);
    check(true, true, false, 0.8, false);
    check(false, false, false, 0.0, true);

    // each takeover's part of the chains is on its own slot, the forced state on the hat's
    let count = |path: &str, ty: &str| {
        let slot = tree.slot(&format!("Test Avatar/Toggles/{path}"));
        components_of(&slot, &tree.types, ty).len()
    };
    assert_eq!(count("Bikini", "ValueMultiplexer<"), 2);
    assert_eq!(count("Low", "ValueMultiplexer<"), 1);
    assert_eq!(count("Face/Smile", "ValueMultiplexer<"), 0);
    assert_eq!(count("Clothes/Head/Hat", "ValueField<bool>"), 2);

    // nothing but the hat's own group logic drives its state
    let all = Live::of(&tree);
    let drivers: Vec<&str> = all
        .components
        .iter()
        .filter(|(_, c)| {
            ["Target", "TargetField"].iter().any(|m| {
                c.get(m)
                    .is_some_and(|x| x.data() == &Bson::String(hat.clone()))
            })
        })
        .map(|(ty, _)| ty.as_str())
        .collect();
    assert!(
        drivers
            .iter()
            .all(|t| *t == "ValueEqualityDriver<int>" || t.starts_with("Button")),
        "{drivers:?}"
    );
}

// ---------------------------------------------------------------- the toggle logic's slots (task 147)

fn toggle(
    label: &str,
    menu: &str,
    group: &str,
    action: avipack_core::config::ToggleAction,
) -> avipack_core::config::Toggle {
    avipack_core::config::Toggle {
        label: label.into(),
        menu: menu.into(),
        exclusive_groups: avipack_core::config::split_groups(group),
        actions: vec![action],
        ..avipack_core::config::key_toggles::new_toggle("Body", "Smile", None, &[])
    }
}

/// The slots below `Toggles` of the full sample: the menu's folders and the pick itself are empty, an item's slot
/// has its state and drivers, the group's only its index.
#[test]
fn the_toggle_logic_has_a_slot_per_item_and_group() {
    let dir = tempfile::tempdir().unwrap();
    let (pkgs, warnings) = write_full(dir.path());
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let ours = slot_types(&tree, "Test Avatar/Toggles");
    let ours: Vec<(&str, Vec<&str>)> = ours
        .iter()
        .map(|(p, t)| (p.as_str(), t.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(
        ours,
        [
            ("", vec![]),
            ("Clothes", vec![]),
            ("Clothes/Head", vec![]),
            (
                "Clothes/Head/Hat",
                vec![
                    "ValueField<bool>",
                    "ValueEqualityDriver<int>",
                    "BooleanValueDriver<int>",
                    "ValueCopy<bool>",
                    "BooleanValueDriver<bool>",
                    "ValueCopy<bool>",
                    "AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>",
                    "BooleanValueDriver<int>",
                    "ValueCopy<bool>",
                ]
            ),
            ("Clothes/Head/hats", vec!["ValueField<int>"]),
            ("Face", vec![]),
            (
                "Face/Smile",
                vec![
                    "ValueField<bool>",
                    "BooleanValueDriver<float>",
                    "ValueCopy<bool>"
                ]
            ),
            ("Sparse", vec!["ValueField<float>", "ValueCopy<float>"]),
        ]
    );
    assert!(!tree.paths().contains(&"Test Avatar/Toggle logic".into()));
    assert!(!warnings.contains(&writer::codes::ASSET_SLOT.to_owned()));
}

/// Toggles stay in their own menu folders and a group's slot is in the deepest one they share, also when labels and
/// group names are equal; the buttons do what they did.
#[test]
fn groups_sit_beside_their_toggles_and_equal_labels_stay_apart() {
    use avipack_core::config::ToggleAction;
    let dir = tempfile::tempdir().unwrap();
    let key = |key: &str| ToggleAction::ShapeKey {
        mesh: "Body".into(),
        key: key.into(),
        off_value: 0.0,
        on_value: 1.0,
        uv_discard: false,
    };
    let mesh = |mesh: &str| ToggleAction::Mesh {
        mesh: mesh.into(),
        on: true,
    };
    let swap = ToggleAction::Material {
        mesh: "Body".into(),
        slot: 0,
        material: "Cloth".into(),
    };
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        c.shape_keys.clear();
        c.toggles = vec![
            toggle("outfit", "Clothes", "outfit", mesh("Hat")),
            toggle("Tie", "Clothes/Formal", "outfit", key("Smile")),
            toggle("Same", "Clothes", "", key("Sparse")),
            toggle("Same", "Clothes", "far", swap),
            toggle("Body", "Skin", "far", mesh("Body")),
        ];
        c.toggles[0].default_on = true;
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    let all = slot_types(&tree, "Test Avatar/Toggles");
    let paths: Vec<&str> = all.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        paths,
        [
            "",
            "Clothes",
            "Clothes/outfit",
            "Clothes/Formal",
            "Clothes/Formal/Tie",
            "Clothes/Same",
            "Clothes/Same",
            "Clothes/outfit",
            "Skin",
            "Skin/Body",
            "far",
        ]
    );
    for (i, (path, types)) in all.iter().enumerate() {
        match i {
            0 | 1 | 3 | 8 => assert!(types.is_empty(), "{path}: {types:?}"),
            7 | 10 => assert_eq!(*types, ["ValueField<int>"], "{path}"),
            _ => assert_eq!(types[0], "ValueField<bool>", "{path}"),
        }
    }

    let mut items = Vec::new();
    let menu = tree.slot("Test Avatar/Context menu");
    slots(&menu, "", &mut items);
    let item = |path: &str, nth: usize| {
        let path = format!("Context menu/{path}");
        items.iter().filter(|(p, _)| *p == path).nth(nth).unwrap().1
    };
    let body = tree.slot("Test Avatar/Model/Body");
    let shapes = component(&body, &tree.types, "DynamicBlendShapeDriver")
        .at("BlendShapes")
        .data()
        .arr();
    let materials = component(&body, &tree.types, "SkinnedMeshRenderer")
        .at("Materials")
        .data()
        .arr();
    let hat = tree.slot("Test Avatar/Model/Hat");
    let own = materials[0].data().clone();
    let mut live = Live::of(&tree);
    live.evaluate();
    // hat shown, Smile (Tie), Sparse (the first Same), Body's first material swapped (the second), Body shown
    let check = |live: &Live, expected: [bool; 5], step: &str| {
        let v = |x: &Bson| live.values[id(x)].clone();
        let shown = [
            v(hat.at("Active")) == Bson::Bool(true),
            num(&v(shapes[0].at("Value"))) == 1.0,
            num(&v(shapes[1].at("Value"))) == 1.0,
            v(&materials[0]) != own,
            v(body.at("Active")) == Bson::Bool(true),
        ];
        assert_eq!(shown, expected, "{step}");
    };
    check(&live, [true, false, false, false, false], "start");
    for (path, nth, expected) in [
        ("Clothes/Formal/Tie", 0, [false, true, false, false, false]),
        ("Clothes/Same", 0, [false, true, true, false, false]),
        ("Clothes/Same", 1, [false, true, true, true, false]),
        ("Skin/Body", 0, [false, true, true, false, true]),
        ("Clothes/Formal/Tie", 0, [false, false, true, false, true]),
        ("Clothes/outfit", 0, [true, false, true, false, true]),
        ("Skin/Body", 0, [true, false, true, false, false]),
    ] {
        live.press(&tree, item(path, nth));
        check(&live, expected, path);
    }
}

/// Toggles in several exclusive groups (task 148): every way of pressing a few of them, in the written package, leaves
/// on what the app's simulation leaves on, whatever groups still point at a toggle that went off, with a takeover
/// on top, and from a start with one on.
#[test]
fn several_exclusive_groups_do_what_the_simulation_does() {
    use avipack_core::config::{TakeTarget, Takeover, Toggle, ToggleAction};
    use avipack_core::targets::State;

    /// Presses the toggles in `pressed` in both, comparing after each one.
    fn follow(config: &AvatarConfig, tree: &Tree, pressed: &[usize]) {
        let states: Vec<(String, String)> = config
            .toggles
            .iter()
            .map(|t| {
                let logic = tree.slot(&format!("Test Avatar/Toggles/{}", t.label));
                let bools = components_of(&logic, &tree.types, "ValueField<bool>");
                let of = |c: &(String, &Bson)| id(c.1.at("Value")).to_owned();
                // own, and what its targets follow (a second field when a takeover can force it)
                (of(&bools[0]), of(bools.last().unwrap()))
            })
            .collect();
        let mut live = Live::of(tree);
        live.evaluate();
        let mut menu = config.simulate(None, None);
        let check = |live: &Live, menu: &avipack_core::targets::Simulation, at: usize| {
            for (i, (own, effective)) in states.iter().enumerate() {
                let is = |m: &String| State::On(live.values[m] == Bson::Bool(true));
                let label = &config.toggles[i].label;
                let found = (is(own), is(effective));
                let expected = (menu.items[i].own, menu.items[i].effective);
                assert_eq!(found, expected, "{label} after {:?}", &pressed[..at]);
            }
        };
        check(&live, &menu, 0);
        for (n, i) in pressed.iter().enumerate() {
            let label = &config.toggles[*i].label;
            live.press(
                tree,
                &tree.slot(&format!("Test Avatar/Context menu/{label}")),
            );
            menu.press(*i, State::On(menu.items[*i].own != State::On(true)));
            check(&live, &menu, n + 1);
        }
    }

    let key = |key: &str| ToggleAction::ShapeKey {
        mesh: "Body".into(),
        key: key.into(),
        off_value: 0.0,
        on_value: 1.0,
        uv_discard: false,
    };
    let mesh = |mesh: &str| ToggleAction::Mesh {
        mesh: mesh.into(),
        on: true,
    };
    let swap = ToggleAction::Material {
        mesh: "Body".into(),
        slot: 0,
        material: "Cloth".into(),
    };
    let write = |toggles: Vec<Toggle>| {
        let dir = tempfile::tempdir().unwrap();
        let mut config = None;
        let (pkgs, _) = write_full_with(dir.path(), |c| {
            c.shape_keys.clear();
            c.toggles = toggles;
            config = Some(c.clone());
        });
        let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
        (config.unwrap(), tree)
    };
    // every sequence of `n` presses of the first `of` toggles
    let sequences = |of: usize, n: u32| {
        (0..of.pow(n)).map(move |x| (0..n).map(|k| x / of.pow(k) % of).collect::<Vec<_>>())
    };

    let clothes = |dress: &str| {
        vec![
            toggle("Shirt", "", "Tops", mesh("Hat")),
            toggle("Pants", "", "Bottoms", key("Smile")),
            toggle("Dress", "", dress, key("Sparse")),
            toggle("Shoes", "", "Shoes", swap.clone()),
        ]
    };
    let (config, tree) = write(clothes("Tops, Bottoms"));
    for pressed in sequences(4, 5) {
        follow(&config, &tree, &pressed);
    }
    // one group: the components of before; two: one more button and comparison, and what joins them
    let types = |path: &str| {
        slot_types(&tree, &format!("Test Avatar/{path}"))
            .remove(0)
            .1
    };
    let buttons = |path: &str| {
        let types = types(&format!("Context menu/{path}"));
        types.iter().filter(|t| t.starts_with("Button")).count()
    };
    assert_eq!((buttons("Shirt"), buttons("Dress")), (1, 2));
    let driver = ["BooleanValueDriver<float>", "ValueCopy<bool>"];
    let own = ["BooleanValueDriver<int>", "ValueCopy<bool>"];
    let equal = "ValueEqualityDriver<int>";
    assert_eq!(
        types("Toggles/Pants"),
        [&["ValueField<bool>", equal], &own[..], &driver].concat()
    );
    assert_eq!(
        types("Toggles/Dress"),
        [
            &["ValueField<bool>", "BooleanValueDriver<bool>", equal, equal],
            &own[..],
            &driver
        ]
        .concat()
    );

    // three groups, chained with a second toggle in two of them; one starts on
    let mut toggles = clothes("Tops, Bottoms, Shoes");
    toggles[1].exclusive_groups.push("Shoes".into());
    toggles[2].default_on = true;
    let (config, tree) = write(toggles);
    for pressed in sequences(4, 5) {
        follow(&config, &tree, &pressed);
    }

    // a takeover forces one of the dress's groups off
    let mut toggles = clothes("Tops, Bottoms");
    toggles.push(Toggle {
        actions: Vec::new(),
        takeover: Some(Takeover {
            takes: vec![TakeTarget::Group {
                group: "Tops".into(),
                on: false,
            }],
            order: 0,
        }),
        ..toggle("Bikini", "", "", mesh("Hat"))
    });
    let (config, tree) = write(toggles);
    for pressed in sequences(5, 4) {
        follow(&config, &tree, &pressed);
    }
}

/// The logic goes under the slot picked, with everything it points at still there; a pick that can't be used gives
/// the default and a warning; no items, no slot.
#[test]
fn the_toggle_logic_goes_on_the_slot_picked() {
    use avipack_core::config::{SlotPick, SlotRef};
    fn references(v: &Bson, out: &mut Vec<String>) {
        match v {
            Bson::String(s) if s.ends_with("-0000-0000-0000-000000000000") => out.push(s.clone()),
            // `ParentReference` is an ID of its own
            Bson::Object(fields) => fields
                .iter()
                .filter(|(k, _)| k != "ParentReference")
                .for_each(|(_, v)| references(v, out)),
            Bson::Array(a) => a.iter().for_each(|v| references(v, out)),
            _ => {}
        }
    }
    let write = |pick: SlotPick| {
        let dir = tempfile::tempdir().unwrap();
        let (pkgs, warnings) =
            write_full_with(dir.path(), |c| c.resonite.assets.toggles = pick.clone());
        let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
        let (mut ids, mut refs) = (Vec::new(), Vec::new());
        collect_ids(&tree.root, &mut ids);
        references(&tree.root, &mut refs);
        let ids: std::collections::BTreeSet<String> = ids.into_iter().collect();
        let lost: Vec<&String> = refs.iter().filter(|r| !ids.contains(*r)).collect();
        assert!(lost.is_empty(), "{pick:?}: {lost:?}");
        let warned = warnings.contains(&writer::codes::ASSET_SLOT.to_owned());
        (tree, warned)
    };
    let on = |slot: SlotRef, suffix: &str| SlotPick {
        slot,
        suffix: suffix.into(),
        color: None,
    };
    let bone = |b: &str| SlotRef::Bone { bone: b.into() };

    let (tree, _) = write(SlotPick::root("Toggles"));
    let default = slot_types(&tree, "Test Avatar/Toggles");
    for (pick, base) in [
        (SlotPick::root("Systems/My logic"), "Systems/My logic"),
        (
            on(bone("Spine"), "Logic"),
            "Model/Armature/Hips/Spine/Logic",
        ),
    ] {
        let (tree, warned) = write(pick);
        assert_eq!(
            slot_types(&tree, &format!("Test Avatar/{base}")),
            default,
            "{base}"
        );
        assert!(!warned, "{base}");
        assert!(!tree.paths().contains(&"Test Avatar/Toggles".into()));
    }
    // right on the root, and on the materials' slot: beside what is there
    for (suffix, base) in [("", ""), ("Assets/Materials", "Assets/Materials/")] {
        let (tree, warned) = write(SlotPick::root(suffix));
        assert!(!warned, "{suffix}");
        for (path, types) in &default[1..] {
            let path = format!("Test Avatar/{base}{path}");
            assert_eq!(slot_types(&tree, &path)[0].1, *types, "{path}");
        }
        assert!(
            tree.paths()
                .contains(&"Test Avatar/Assets/Materials/Skin".into())
        );
    }
    for pick in [
        on(
            SlotRef::Mesh {
                mesh: "Body".into(),
            },
            "x",
        ),
        on(bone("Gone"), "x"),
        SlotPick::root("Model/x"),
    ] {
        let (tree, warned) = write(pick.clone());
        assert!(warned, "{pick:?}");
        assert_eq!(slot_types(&tree, "Test Avatar/Toggles"), default);
    }

    let dir = tempfile::tempdir().unwrap();
    let (pkgs, _) = write_full_with(dir.path(), |c| {
        c.toggles.clear();
        c.shape_keys.clear();
    });
    let tree = Tree::of(&pkgs["Test Avatar.resonitepackage"]);
    assert!(!tree.paths().contains(&"Test Avatar/Toggles".into()));
}

/// The live comparison's side (`resonite::expected`) sees the takeovers as the writer builds them: the button, its
/// state and the multiplexers in front of a taken field, every value typed.
#[test]
fn the_expected_tree_has_the_takeovers() {
    use avipack_core::config::{TakeTarget, Takeover, Toggle};
    let dir = tempfile::tempdir().unwrap();
    let (mut config, derived, repack) = full_sample(dir.path());
    config.toggles.push(Toggle {
        label: "Bikini".into(),
        menu: String::new(),
        default_on: true,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: Vec::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: Some(Takeover {
            takes: vec![TakeTarget::Mesh {
                mesh: "Hat".into(),
                shown: false,
            }],
            order: 0,
        }),
    });
    let model = glb::Model::parse(&sample_glb()).unwrap();
    let sources = writer::Sources {
        derived: &derived,
        repack: &repack,
    };
    let k = expected::expected(&model, &config, None, sources).unwrap();
    let item = k
        .slot("Context menu/Bikini")
        .expect("the takeover's button");
    let logic = k.slot("Toggles/Bikini").expect("the takeover's logic");
    assert!(logic.components_of("ValueField<bool>").next().is_some());
    assert!(item.components_of("ButtonToggle").next().is_some());
    let muxes = k
        .entries()
        .into_iter()
        .filter(|(key, _)| {
            key.slot == "Toggles/Bikini"
                && key
                    .component
                    .as_ref()
                    .is_some_and(|c| c.short_type() == "ValueMultiplexer<bool>")
                && key.member == "Target"
        })
        .count();
    assert!(muxes >= 1, "a multiplexer in front of the hat's Active");
    // it starts on: the hat starts hidden
    assert!(!k.slot("Model/Hat").unwrap().active());
    let untyped: Vec<String> = k
        .entries()
        .into_iter()
        .filter(|(_, t)| t.ty.is_none())
        .map(|(key, _)| key.to_string())
        .collect();
    assert!(untyped.is_empty(), "{untyped:?}");
}
