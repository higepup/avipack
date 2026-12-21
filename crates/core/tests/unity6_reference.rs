//! The reference avatar built by Unity 6000.0.85f2 (task 015, `tests/fixtures/unity6-reference`, see its README):
//! `test/unity2022/reference_build.py --unity-version 6` on the Unity 6 copy of the test project. A small fixture:
//! the generation 1 avatar, the materials and the `.meta` files they reference. The reader must read it exactly as
//! the 2022.3 one, the file ids must be the same, and the few serialization differences of Unity 6
//! (doc/unity_formats.md, Unity 6) are pinned here.

use crate::unity_reference;

use std::fs;
use std::path::{Path, PathBuf};

use avipack_core::unity::fileid::{MODEL_ROOT_NAME, model_file_id, prefab_instance_object_id};
use avipack_core::unity::project::read;
use serde_json::Value;
use unity_reference::AVATAR_FOLDER;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unity6-reference")
}

fn fixture_2022() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unity2022-reference")
}

fn text(path: &str) -> String {
    fs::read_to_string(fixture().join(path)).unwrap()
}

fn json(root: &Path, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(root.join(name)).unwrap()).unwrap()
}

#[test]
fn reads_like_unity_2022() {
    let (data, _) =
        read(&fixture(), "AvipackReferenceGen1").expect("the fixture is a Unity project");
    let avatars: Vec<_> = data
        .avatars
        .iter()
        .map(|a| (a.file.as_str(), a.root.as_str()))
        .collect();
    assert_eq!(
        avatars,
        vec![(
            "Assets/Avipack/AvipackReference/Gen1/AvipackReferenceGen1.prefab",
            "AvipackReferenceGen1"
        )]
    );
    unity_reference::check_scripts_and_dependencies(&data, "6000.0.85f2");
    unity_reference::check_generation_1(&fixture());
}

/// (type, path) -> fileId of a list of objects in reference.json.
fn object_ids(report: &Value, key: &str) -> Vec<(String, String, i64)> {
    let mut out: Vec<_> = report[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["type"].as_str().unwrap().to_owned(),
                o["path"].as_str().unwrap_or_default().to_owned(),
                o["fileId"].as_i64().unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn model_file_ids_are_the_same_as_in_unity_2022() {
    let six = json(&fixture(), "reference.json");
    let old = json(&fixture_2022(), "reference.json");
    assert_eq!(six["unityVersion"], "6000.0.85f2");
    // both generations: generation 1 (the app's name table) and Unity's hashed generation 2 ids
    for key in ["gen1Fbx", "fbx"] {
        let ids = object_ids(&six, key);
        assert!(ids.len() >= 68, "{key}");
        assert_eq!(ids, object_ids(&old, key), "{key}");
    }
    for key in ["meshFileIdRule", "gen1FileIdRule", "gen1TableUsed"] {
        let checks = six[key].as_array().unwrap();
        assert!(
            !checks.is_empty() && checks.iter().all(|c| c["ok"] == true),
            "{key}"
        );
    }
    // the name table cases behave the same (generation 2 + table: only Meshes; generation 1: every entry)
    assert_eq!(six["nameTable"], {
        let mut t = old["nameTable"].clone();
        for case in t.as_array_mut().unwrap() {
            case.as_object_mut().unwrap().remove("results");
        }
        t
    });
    assert_eq!(six["variantRemoval"], old["variantRemoval"]);
    assert_eq!(
        six["minimalMaterial"]["floats"],
        old["minimalMaterial"]["floats"]
    );
}

#[test]
fn prefabs_follow_the_same_id_rules() {
    let fbx = unity_reference::guid_of(
        &fixture(),
        &format!("{AVATAR_FOLDER}/Gen1/AvipackReference.fbx"),
    );
    let base_path = format!("{AVATAR_FOLDER}/Gen1/AvipackReferenceGen1.prefab");
    let base = text(&base_path);
    assert!(base.contains(&format!(
        "{{fileID: {}, guid: {fbx}",
        model_file_id("Transform", MODEL_ROOT_NAME, 0)
    )));
    let mut instance = None;
    let mut stand_ins = 0;
    for part in base.split("\n--- !u!").skip(1) {
        let (header, body) = part.split_once('\n').unwrap();
        let mut h = header.split_whitespace();
        let class = h.next().unwrap();
        let id: i64 = h.next().unwrap().trim_start_matches('&').parse().unwrap();
        if class == "1001" {
            instance = Some(id);
        }
        if h.next() != Some("stripped") {
            continue;
        }
        let field = |key: &str| -> i64 {
            let rest = &body[body.find(&format!("{key}: {{fileID: ")).unwrap() + key.len() + 11..];
            rest[..rest.find([',', '}']).unwrap()].parse().unwrap()
        };
        let source = field("m_CorrespondingSourceObject");
        assert_eq!(
            prefab_instance_object_id(field("m_PrefabInstance"), source),
            id
        );
        stand_ins += 1;
    }
    assert!(stand_ins > 0);
    // the variant removes Glasses by its id in the base: the stand-in rule on the generation 1 id
    let glasses =
        prefab_instance_object_id(instance.unwrap(), model_file_id("GameObject", "Glasses", 0));
    let variant = text(&format!(
        "{AVATAR_FOLDER}/Gen1/AvipackReferenceGen1 Variant.prefab"
    ));
    assert!(variant.contains(&format!(
        "m_RemovedGameObjects:\n    - {{fileID: {glasses}, guid: {}, type: 3}}",
        unity_reference::guid_of(&fixture(), &base_path)
    )));
}

#[test]
fn unity_6_serialization_differences() {
    // property paths with brackets are quoted (2022.3: plain); YAML reads both the same
    let base = text(&format!("{AVATAR_FOLDER}/Gen1/AvipackReferenceGen1.prefab"));
    assert!(base.contains("propertyPath: 'm_Materials.Array.data[0]'"));
    assert!(!base.contains("propertyPath: m_Materials.Array.data[0]"));
    let variant = text(&format!(
        "{AVATAR_FOLDER}/Gen1/AvipackReferenceGen1 Variant.prefab"
    ));
    assert!(variant.contains("propertyPath: 'm_BlendShapeWeights.Array.data[18]'"));
    // VRCFury records the editor it saved in
    assert_eq!(base.matches("  unityVersion: 6000.0.85f2\n").count(), 2);
    // materials get m_AllowLocking (new in Unity 6) after m_BuildTextureStacks; nothing else is new
    for name in ["Body", "Hat", "Glasses"] {
        let mat = text(&format!("{AVATAR_FOLDER}/Materials/{name}.mat"));
        assert!(
            mat.ends_with("  m_BuildTextureStacks: []\n  m_AllowLocking: 1\n"),
            "{name}"
        );
        let old = fs::read_to_string(
            fixture_2022().join(format!("{AVATAR_FOLDER}/Materials/{name}.mat")),
        )
        .unwrap();
        let keys = |t: &str| -> Vec<String> {
            t.lines()
                .filter(|l| l.starts_with("  ") && !l.starts_with("   ") && l.contains(':'))
                .map(|l| l.split(':').next().unwrap().to_owned())
                .collect()
        };
        let mut want = keys(&old);
        want.push("  m_AllowLocking".to_owned());
        assert_eq!(keys(&mat), want, "{name}");
    }
}

#[test]
fn performance_stats_are_the_same_as_in_unity_2022() {
    // the SDK's stats and ratings of all four prefabs; only the Profiler's texture sizes differ (bookkeeping)
    let six = json(&fixture(), "performance.json");
    let old = json(&fixture_2022(), "performance.json");
    assert_eq!(six["unityVersion"], "6000.0.85f2");
    let (six, old) = (
        six["prefabs"].as_array().unwrap(),
        old["prefabs"].as_array().unwrap(),
    );
    assert_eq!(six.len(), 4);
    for (a, b) in six.iter().zip(old) {
        assert_eq!(a["path"], b["path"]);
        for key in [
            "stats",
            "ratings",
            "text",
            "renderers",
            "uniqueSkinBones",
            "transforms",
        ] {
            assert_eq!(a[key], b[key], "{} {key}", a["path"]);
        }
        let textures = |p: &Value| -> Vec<Value> {
            p["textures"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| {
                    let mut t = t.clone();
                    t.as_object_mut().unwrap().remove("runtimeMemory");
                    t
                })
                .collect()
        };
        assert_eq!(textures(a), textures(b), "{}", a["path"]);
    }
}
