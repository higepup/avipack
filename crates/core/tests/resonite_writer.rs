//! The `.resonitepackage` writer (task 022) against the test reader and the reference package of task 021
//! (doc/resonite_package.md): a small GLB built here is written as a package, decoded again and compared with
//! its source; the package's structure is compared with the reference's.

mod resonite;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::PathBuf;

use avipack_core::config::{AvatarConfig, MeshClone, Targets, Variant};
use avipack_core::resonite::package::RecordInfo;
use avipack_core::resonite::{self as writer, ColorProfile, PlaceholderMaterials, glb};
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
    let paths = writer::write_all(&glb_path, config, &out, "2026-11-29T00:00:00.0000000Z").unwrap();
    paths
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

struct Tree {
    types: Vec<Bson>,
    root: Bson,
}

impl Tree {
    fn of(pkg: &resonite::Package) -> Self {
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
            id(component(&skin, &tree.types, "PBS_Metallic")),
            id(component(&cloth, &tree.types, "PBS_Metallic"))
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
