//! Reference `.resonitepackage` exported from Resonite (task 021); format in doc/resonite_package.md.
//! Checks that the package decodes as documented and that the readable dump next to it is current.
//!
//! Regenerate the dump after replacing the package:
//!   UPDATE_RESONITE_DUMP=1 cargo test -p avipack-core --test integration resonite_reference::

use crate::resonite;

use std::collections::BTreeMap;
use std::path::PathBuf;

use resonite::{Bson, decode_data_tree, decode_meshx, read_package, sha256_hex};

const RESONITE_VERSION: &str = "2026.11.26.1331";

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resonite")
}

/// slot path ("A/B/C") -> slot, in tree order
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

/// short type names of a slot's components
fn component_types(slot: &Bson, types: &[Bson]) -> Vec<String> {
    let comps = slot.at("Components").data().arr();
    comps
        .iter()
        .map(|c| {
            let Bson::Int32(t) = c.at("Type") else {
                panic!("type index")
            };
            types[*t as usize]
                .str()
                .trim_start_matches("[FrooxEngine]FrooxEngine.")
                .to_string()
        })
        .collect()
}

fn component<'a>(slot: &'a Bson, types: &[Bson], ty: &str) -> &'a Bson {
    let i = component_types(slot, types)
        .iter()
        .position(|t| t == ty)
        .unwrap_or_else(|| panic!("no {ty}"));
    slot.at("Components").data().arr()[i].at("Data")
}

#[test]
fn reference_package() {
    let pkg = read_package(&fixtures().join("avipack-references.resonitepackage"));

    // ZIP: assets first, the main asset last before R-Main.record; every asset named by its SHA-256
    assert_eq!(
        pkg.entries.last().map(String::as_str),
        Some("R-Main.record")
    );
    for (hash, data) in &pkg.assets {
        assert_eq!(&sha256_hex(data), hash, "asset name is its SHA-256");
    }
    let manifest: BTreeMap<String, u64> = pkg.record["assetManifest"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["hash"].as_str().unwrap().to_string(),
                a["bytes"].as_u64().unwrap(),
            )
        })
        .collect();
    for (hash, data) in &pkg.assets {
        if *hash == pkg.main_hash {
            assert!(
                !manifest.contains_key(hash),
                "the main asset is not in the manifest"
            );
        } else {
            assert_eq!(
                manifest.get(hash),
                Some(&(data.len() as u64)),
                "manifest entry for {hash}"
            );
        }
    }
    assert_eq!(manifest.len() + 1, pkg.assets.len());
    // texture metadata (`<hash>.bitmap`, JSON) only for the asset that came from Resonite itself
    for name in pkg.metadata.keys() {
        let hash = name.strip_suffix(".bitmap").expect("bitmap metadata");
        assert!(pkg.assets.contains_key(hash), "metadata for a packed asset");
    }
    assert_eq!(pkg.metadata.len(), 1);
    assert_eq!(pkg.record["recordType"], "object");
    assert_eq!(pkg.record["name"], "Avipack References");
    assert_eq!(pkg.record["id"], "R-Main");

    // main asset: FrDT v0, Brotli, BSON
    let (version, compression, tree) = decode_data_tree(&pkg.assets[&pkg.main_hash]);
    assert_eq!((version, compression), (0, 3));
    assert_eq!(
        tree.keys(),
        [
            "VersionNumber",
            "FeatureFlags",
            "Types",
            "TypeVersions",
            "Object",
            "Assets"
        ]
    );
    assert_eq!(tree.at("VersionNumber").str(), RESONITE_VERSION);
    let types = tree.at("Types").arr();

    let mut all = Vec::new();
    slots(tree.at("Object"), "", &mut all);
    let by_path: BTreeMap<&str, &Bson> = all.iter().map(|(p, s)| (p.as_str(), *s)).collect();
    let slot = |p: &str| *by_path.get(p).unwrap_or_else(|| panic!("no slot {p}"));
    let root = "Avipack References";
    assert_eq!(
        slot(root).keys(),
        [
            "ID",
            "Components",
            "Name",
            "Tag",
            "Active",
            "Persistent-ID",
            "Position",
            "Rotation",
            "Scale",
            "OrderOffset",
            "ParentReference",
            "Children"
        ]
    );
    assert_eq!(slot(root).at("OrderOffset").data(), &Bson::Int64(0));
    let body = slot(&format!("{root}/Model/Body"));
    assert_eq!(
        component_types(body, types),
        [
            "StaticMesh",
            "SkinnedMeshRenderer",
            "DynamicBlendShapeDriver"
        ]
    );
    assert_eq!(
        component_types(slot(&format!("{root}/Model/Armature/Hips/Tail1")), types),
        ["DynamicBoneChain"]
    );

    // references are member / component / slot IDs
    let id = |v: &Bson| v.at("ID").str().to_string();
    let smr = component(body, types, "SkinnedMeshRenderer");
    let mesh = component(body, types, "StaticMesh");
    assert_eq!(smr.at("Mesh").data().str(), id(mesh));
    let bones: Vec<&str> = smr
        .at("Bones")
        .data()
        .arr()
        .iter()
        .map(|e| e.data().str())
        .collect();
    let hips = slot(&format!("{root}/Model/Armature/Hips"));
    assert_eq!(bones[0], id(hips));
    assert_eq!(smr.at("Materials").data().arr().len(), 5);
    let weights = smr.at("BlendShapeWeights").data().arr();
    assert_eq!(weights.len(), 3);
    let driver = component(body, types, "DynamicBlendShapeDriver");
    let shapes = driver.at("BlendShapes").data().arr();
    assert_eq!(
        shapes[0].at("BlendShapeName").data().str(),
        "Chest_Shrink_toggle"
    );
    assert_eq!(shapes[0].at("_drive").data().str(), id(&weights[0]));

    // meshes: URLs are "@packdb:///<hash>", the asset a MeshX
    let url = mesh.at("URL").data().str();
    let hash = url.strip_prefix("@packdb:///").expect("packdb url");
    let m = decode_meshx(&pkg.assets[hash]);
    assert_eq!((m.version, m.flags, m.encoding), (7, 0b1011, 1));
    assert_eq!(m.positions.len(), 120);
    assert_eq!(m.uv_dimensions, [2]);
    assert_eq!(m.profile, "Linear");
    assert_eq!(m.submeshes.len(), 5);
    assert!(
        m.submeshes
            .iter()
            .all(|(t, i)| t == "Triangles" && i.len() == 36)
    );
    let bone_names: Vec<&str> = m.bones.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        bone_names,
        ["Hips", "Spine", "Chest", "Tail1", "Tail2", "Tail3"]
    );
    assert_eq!(m.bones[0].1[7], -0.15, "bind pose translation in m13");
    let shape_names: Vec<&str> = m.blendshapes.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        shape_names,
        ["Chest_Shrink_toggle", "Belly_Bulge", "Unused_Zero"]
    );
    assert_eq!(m.bone_bindings[0], ([0, 0, -1, -1], [1.0, 0.0, 0.0, 0.0]));

    // readable dump of the record and the meshes next to the package
    let mut dump = tree.to_json();
    dump.push_str(&mesh_summary(&pkg));
    let path = fixtures().join("avipack-references.dump.txt");
    if std::env::var_os("UPDATE_RESONITE_DUMP").is_some() {
        std::fs::write(&path, &dump).unwrap();
    }
    let on_disk = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        on_disk == dump,
        "{} is out of date (UPDATE_RESONITE_DUMP=1)",
        path.display()
    );
}

fn mesh_summary(pkg: &resonite::Package) -> String {
    let mut out = String::from("\n# MeshX assets\n");
    for (hash, data) in &pkg.assets {
        if !data.starts_with(b"\x05MeshX") {
            continue;
        }
        let m = decode_meshx(data);
        out.push_str(&format!(
            "{hash}: version {} flags {:#06b} encoding {} profile {} vertices {} uv dims {:?}\n",
            m.version,
            m.flags,
            m.encoding,
            m.profile,
            m.positions.len(),
            m.uv_dimensions
        ));
        for (t, i) in &m.submeshes {
            out.push_str(&format!(
                "  submesh {t} indices {} first {:?}\n",
                i.len(),
                &i[..6.min(i.len())]
            ));
        }
        for (n, p) in &m.bones {
            out.push_str(&format!("  bone {n} bind pose {p:?}\n"));
        }
        for b in &m.blendshapes {
            let moved: Vec<usize> = b
                .frames
                .iter()
                .map(|(_, d)| d.iter().filter(|v| v.iter().any(|x| *x != 0.0)).count())
                .collect();
            let weights: Vec<f32> = b.frames.iter().map(|(w, _)| *w).collect();
            out.push_str(&format!(
                "  blendshape {} flags {} frame weights {weights:?} vertices moved {moved:?}\n",
                b.name, b.flags
            ));
        }
        for (i, v) in m.positions.iter().enumerate().take(4) {
            out.push_str(&format!(
                "  vertex {i}: position {v:?} normal {:?} tangent {:?} bones {:?} uv {:?}\n",
                m.normals[i],
                m.tangents[i],
                m.bone_bindings[i],
                &m.uvs[0][i * 2..i * 2 + 2]
            ));
        }
    }
    out
}
