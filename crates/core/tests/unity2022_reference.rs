//! The Unity project reader and the file id rules against the reference avatar made by Unity 2022.3.22 itself
//! (task 036, `tests/fixtures/unity2022-reference`, see its README): the SDK 3.10.6 / VRCFury 1.1526.0 /
//! Poiyomi Toon 10.0.31 component and material formats, one avatar on the FBX as the app's `.meta` imports it today
//! (`fileIdsGeneration: 2`, hashed ids) and one on a copy with `fileIdsGeneration: 1` and the app's own name table.

use crate::unity_reference;

use std::fs;
use std::path::{Path, PathBuf};

use avipack_core::derived::{UnityProjectData, Warning};
use avipack_core::unity::fileid::{
    MODEL_ROOT_NAME, dll_script_file_id, model_file_id, prefab_instance_object_id,
};
use avipack_core::unity::project::read;
use unity_reference::AVATAR_FOLDER;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unity2022-reference")
}

fn read_fixture(avatar: &str) -> (UnityProjectData, Vec<Warning>) {
    read(&fixture(), avatar).expect("the fixture is a Unity project")
}

/// GUID in an asset's `.meta` (project path).
fn guid_of(path: &str) -> String {
    unity_reference::guid_of(&fixture(), path)
}

#[test]
fn finds_both_avatars_scripts_and_dependencies() {
    let (data, _) = read_fixture("AvipackReferenceGen1");
    let avatars: Vec<_> = data
        .avatars
        .iter()
        .map(|a| (a.file.as_str(), a.root.as_str()))
        .collect();
    assert_eq!(
        avatars,
        vec![
            (
                "Assets/Avipack/AvipackReference/AvipackReference.prefab",
                "AvipackReference"
            ),
            (
                "Assets/Avipack/AvipackReference/Gen1/AvipackReferenceGen1.prefab",
                "AvipackReferenceGen1"
            ),
        ]
    );
    unity_reference::check_scripts_and_dependencies(&data, "2022.3.22f1");
}

#[test]
fn generation_1_avatar_reads_physbones_colliders_and_materials() {
    unity_reference::check_generation_1(&fixture());
}

#[test]
fn generation_2_avatar_warns_about_hashed_ids() {
    let (data, warnings) = read_fixture("AvipackReference");
    let avatar = data.avatar.expect("the avatar is matched");
    // bones of a generation 2 model can't be named: the chain and the colliders are left out ...
    assert!(avatar.physbones.chains.is_empty() && avatar.physbones.colliders.is_empty());
    let codes: Vec<_> = warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(
        codes
            .iter()
            .filter(|c| **c == "warn-unity-bone-unresolved")
            .count(),
        3
    );
    let hashed: Vec<_> = warnings
        .iter()
        .filter(|w| w.code == "warn-unity-model-hashed-ids")
        .map(|w| w.args["model"].as_str())
        .collect();
    assert_eq!(
        hashed,
        vec![format!("{AVATAR_FOLDER}/AvipackReference.fbx")]
    );
    // ... the materials are still read, only without their renderer's name
    assert_eq!(avatar.renderer_slots.len(), 3);
    assert!(avatar.renderer_slots.iter().all(|s| s.renderer.is_none()));
    assert_eq!(avatar.materials.len(), 3);
}

/// `--- !u!<class> &<id> [stripped]` documents of a Unity YAML file: (class, id, stripped, body).
fn documents(text: &str) -> Vec<(u32, i64, bool, String)> {
    let mut out = Vec::new();
    for part in text.split("\n--- !u!").skip(1) {
        let (header, body) = part.split_once('\n').unwrap();
        let mut h = header.split_whitespace();
        let class = h.next().unwrap().parse().unwrap();
        let id = h.next().unwrap().trim_start_matches('&').parse().unwrap();
        out.push((class, id, h.next() == Some("stripped"), body.to_owned()));
    }
    out
}

/// The `fileID` of the first `<key>: {fileID: ...}` in a document body.
fn file_id(body: &str, key: &str) -> i64 {
    let rest = &body[body.find(&format!("{key}: {{fileID: ")).unwrap() + key.len() + 11..];
    rest[..rest.find([',', '}']).unwrap()].parse().unwrap()
}

#[test]
fn ids_follow_the_rules() {
    // the name table written for the generation 1 copy holds Unity's own generation 1 ids, and Unity used them
    let meta = fs::read_to_string(
        fixture().join(format!("{AVATAR_FOLDER}/Gen1/AvipackReference.fbx.meta")),
    )
    .unwrap();
    assert!(meta.contains("fileIdsGeneration: 1"));
    let mut entries = 0;
    let mut lines = meta
        .lines()
        .skip_while(|l| !l.starts_with("  internalIDToNameTable:"));
    lines.next();
    while let (Some(first), Some(pair), Some(name)) = (lines.next(), lines.next(), lines.next()) {
        if first != "  - first:" {
            break;
        }
        let (class, id) = pair.trim().split_once(": ").unwrap();
        let name = name.trim().strip_prefix("second: ").unwrap();
        let class = match class {
            "1" => "GameObject",
            "4" => "Transform",
            "43" => "Mesh",
            "137" => "SkinnedMeshRenderer",
            c => panic!("class {c}"),
        };
        assert_eq!(
            model_file_id(class, name, 0),
            id.parse::<i64>().unwrap(),
            "{class} {name}"
        );
        entries += 1;
    }
    assert_eq!(entries, 66);

    // the generation 1 avatar's prefab references the FBX's objects by exactly those ids (root by the rule)
    let prefab = fs::read_to_string(
        fixture().join(format!("{AVATAR_FOLDER}/Gen1/AvipackReferenceGen1.prefab")),
    )
    .unwrap();
    assert!(prefab.contains(&format!(
        "{{fileID: {}, guid: {}",
        model_file_id("Transform", MODEL_ROOT_NAME, 0),
        guid_of(&format!("{AVATAR_FOLDER}/Gen1/AvipackReference.fbx"))
    )));
    assert!(prefab.contains(&format!(
        "{{fileID: {},",
        model_file_id("GameObject", "Tail", 0)
    )));

    // stand-ins of the prefab instance: (instance ^ source) & i64::MAX, in both generations (the variants hold
    // no stand-ins, only their PrefabInstance)
    for path in [
        format!("{AVATAR_FOLDER}/AvipackReference.prefab"),
        format!("{AVATAR_FOLDER}/Gen1/AvipackReferenceGen1.prefab"),
    ] {
        let text = fs::read_to_string(fixture().join(&path)).unwrap();
        let docs = documents(&text);
        let stripped: Vec<_> = docs.iter().filter(|d| d.2).collect();
        assert!(!stripped.is_empty(), "{path}");
        for (_, id, _, body) in stripped {
            let source = file_id(body, "m_CorrespondingSourceObject");
            let instance = file_id(body, "m_PrefabInstance");
            assert_eq!(
                prefab_instance_object_id(instance, source),
                *id,
                "{path} &{id}"
            );
        }
    }

    // m_Script of the SDK's components
    let text =
        fs::read_to_string(fixture().join(format!("{AVATAR_FOLDER}/AvipackReference.prefab")))
            .unwrap();
    for (ns, class) in [
        ("VRC.SDK3.Avatars.Components", "VRCAvatarDescriptor"),
        ("VRC.SDK3.Dynamics.PhysBone.Components", "VRCPhysBone"),
        (
            "VRC.SDK3.Dynamics.PhysBone.Components",
            "VRCPhysBoneCollider",
        ),
    ] {
        let id = dll_script_file_id(ns, class);
        assert!(
            text.contains(&format!("m_Script: {{fileID: {id}, guid: ")),
            "{class}"
        );
    }

    // the variant removes Glasses by the id its stand-in has in the base prefab (whether or not the base holds one):
    // the rule applied to the base's PrefabInstance and the FBX's Glasses GameObject (generation 2 id from the
    // fixture's reference.json)
    let variant = fs::read_to_string(
        fixture().join(format!("{AVATAR_FOLDER}/AvipackReference Variant.prefab")),
    )
    .unwrap();
    let base_instance = documents(&text)
        .iter()
        .find(|d| d.0 == 1001)
        .expect("the base prefab's PrefabInstance")
        .1;
    let glasses = prefab_instance_object_id(base_instance, -7_730_075_261_853_647_636);
    assert!(variant.contains(&format!(
        "m_RemovedGameObjects:\n    - {{fileID: {glasses}, guid: {}, type: 3}}",
        guid_of(&format!("{AVATAR_FOLDER}/AvipackReference.prefab"))
    )));
}

#[test]
fn reader_warning_codes_are_translated() {
    let ftl = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales/en/unity.ftl"),
    )
    .unwrap();
    let src = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/unity/project/avatar.rs"),
    )
    .unwrap();
    for code in src.split('"').filter(|s| s.starts_with("warn-unity-")) {
        assert!(
            ftl.contains(&format!("\n{code} = ")),
            "{code} missing in unity.ftl"
        );
    }
}
