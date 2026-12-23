//! The prefab writer against the reference avatar Unity made (`tests/fixtures/unity2022-reference`, generation 1
//! model): the same fields in the same order per component, the id rules, and what the Base and a variant hold.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use yaml_rust2::Yaml;

use super::*;
use crate::config::{
    Decimation, Eyelid, PhysBoneChain, PhysBoneCollider, ShapeKeyConfig, Slider, Toggle, Viseme,
};
use crate::derived::{Armature, Bone, Material, ModelKind, RenderMethod, ShapeKey};
use crate::model::export::{ExportedArmature, ExportedMesh};
use crate::unity::model_ids::FbxObjects;
use crate::unity::project::yaml::{Doc, UnityFile};

const GEN1: &str = "tests/fixtures/unity2022-reference/Assets/Avipack/AvipackReference/Gen1";

fn fixture(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(GEN1)
        .join(name);
    std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .replace("\r\n", "\n")
}

const VISEMES: [&str; 15] = [
    "vrc.v_sil",
    "vrc.v_pp",
    "vrc.v_ff",
    "vrc.v_th",
    "vrc.v_dd",
    "vrc.v_kk",
    "vrc.v_ch",
    "vrc.v_ss",
    "vrc.v_nn",
    "vrc.v_rr",
    "vrc.v_aa",
    "vrc.v_e",
    "vrc.v_ih",
    "vrc.v_oh",
    "vrc.v_ou",
];

fn bone(name: &str, parent: Option<&str>, head: [f32; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(Into::into),
        head,
        axes: None,
    }
}

fn bones() -> Vec<Bone> {
    let mut b = vec![
        bone("Hips", None, [0.0, 0.0, 1.0]),
        bone("Spine", Some("Hips"), [0.0, 0.0, 1.1]),
        bone("Chest", Some("Spine"), [0.0, 0.0, 1.25]),
        bone("Neck", Some("Chest"), [0.0, 0.0, 1.45]),
        bone("Head", Some("Neck"), [0.0, 0.0, 1.5]),
        bone("Eye.L", Some("Head"), [0.03, -0.08, 1.66]),
        bone("Eye.R", Some("Head"), [-0.03, -0.08, 1.66]),
        bone("Tail", Some("Hips"), [0.0, 0.1, 1.0]),
        bone("Tail.001", Some("Tail"), [0.0, 0.2, 0.9]),
        bone("Tail.002", Some("Tail.001"), [0.0, 0.3, 0.8]),
        bone("Breast", Some("Chest"), [0.0, -0.1, 1.3]),
    ];
    for (side, x) in [("L", 1.0), ("R", -1.0)] {
        let s = |n: &str| format!("{n}.{side}");
        b.extend([
            bone(&s("Shoulder"), Some("Chest"), [0.05 * x, 0.0, 1.4]),
            bone(&s("UpperArm"), Some(&s("Shoulder")), [0.15 * x, 0.0, 1.4]),
            bone(&s("LowerArm"), Some(&s("UpperArm")), [0.4 * x, 0.0, 1.4]),
            bone(&s("Hand"), Some(&s("LowerArm")), [0.6 * x, 0.0, 1.4]),
            bone(&s("UpperLeg"), Some("Hips"), [0.1 * x, 0.0, 0.95]),
            bone(&s("LowerLeg"), Some(&s("UpperLeg")), [0.1 * x, 0.0, 0.5]),
            bone(&s("Foot"), Some(&s("LowerLeg")), [0.1 * x, 0.0, 0.1]),
            bone(&s("Toes"), Some(&s("Foot")), [0.1 * x, -0.1, 0.0]),
        ]);
    }
    b
}

fn mesh(name: &str, materials: &[Option<&str>], keys: &[&str]) -> Mesh {
    Mesh {
        name: name.into(),
        parent: None,
        hidden: false,
        material_slots: materials.iter().map(|m| m.map(Into::into)).collect(),
        shape_keys: keys
            .iter()
            .map(|k| ShapeKey {
                name: (*k).into(),
                separator: k.starts_with("---"),
                section: ["Smile", "Cheeks"].contains(k).then(|| "Face".to_owned()),
                moves_vertices: true,
            })
            .collect(),
        uv_layers: vec!["UVMap".into()],
        vertices: 10,
        triangles: 10,
    }
}

fn body_keys() -> Vec<&'static str> {
    let mut k: Vec<&str> = VISEMES.to_vec();
    k.extend(["Blink", "Smile", "Cheeks", "Sock_off"]);
    k
}

fn derived() -> DerivedData {
    DerivedData {
        model: Some(ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: Some(Armature {
                added_bones: Default::default(),
                name: "Armature".into(),
                bones: bones(),
            }),
            meshes: vec![
                mesh("Body", &[Some("Body"), None, Some("Skin")], &body_keys()),
                mesh("Hat", &[Some("Hat")], &[]),
                mesh("Glasses", &[Some("Glasses")], &[]),
                // named like a bone: renamed in the FBX
                mesh("Tail", &[Some("Body")], &[]),
            ],
            materials: ["Body", "Skin", "Hat", "Glasses", "HatGold"]
                .iter()
                .map(|n| Material {
                    name: (*n).into(),
                    double_sided: false,
                    render_method: RenderMethod::Unknown,
                })
                .collect(),
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        ..Default::default()
    }
}

fn config() -> AvatarConfig {
    let mut shape_keys: Vec<ShapeKeyConfig> = Viseme::ALL
        .iter()
        .zip(VISEMES)
        .map(|(v, k)| ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: k.into(),
            purpose: ShapeKeyPurpose::Viseme { viseme: *v },
        })
        .collect();
    shape_keys.extend([
        ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: "Blink".into(),
            purpose: ShapeKeyPurpose::Eyelid {
                eyelid: Eyelid::Blink,
            },
        },
        ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: "Cheeks".into(),
            purpose: ShapeKeyPurpose::Slider(Slider {
                default_value: 0.3,
                ..Default::default()
            }),
        },
        ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: "Sock_off".into(),
            purpose: ShapeKeyPurpose::Toggle,
        },
    ]);
    AvatarConfig {
        name: "AvipackReference".into(),
        shape_keys,
        toggles: vec![
            Toggle {
                label: "Hat".into(),
                menu: "Clothes".into(),
                default_on: false,
                exclusive_groups: Vec::new(),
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
                    ToggleAction::ShapeKey {
                        mesh: "Body".into(),
                        key: "Smile".into(),
                        off_value: 0.0,
                        on_value: 1.0,
                        uv_discard: false,
                    },
                    ToggleAction::Material {
                        mesh: "Body".into(),
                        slot: 2,
                        material: "HatGold".into(),
                    },
                ],
            },
            Toggle {
                label: "No glasses".into(),
                menu: String::new(),
                default_on: false,
                exclusive_groups: vec!["Face".into(), "Worn".into()],
                options: Vec::new(),
                start_option: 0,
                takeover: None,
                saved: false,
                unity: true,
                resonite: true,
                actions: vec![ToggleAction::Mesh {
                    mesh: "Glasses".into(),
                    on: false,
                }],
            },
            // a toggle on one shape key, as picking "Toggle" for the key makes it: "Sock", off 1, on 0, starts on
            crate::config::key_toggles::new_toggle("Body", "Sock_off", None, &[]),
        ],
        decimation: BTreeMap::new(),
        clones: vec![crate::config::MeshClone {
            name: "Body_Light".into(),
            source: "Body".into(),
            decimation: Some(Decimation { ratio: 0.5 }),
            enabled: false,
        }],
        variants: vec![Variant {
            name: "Light".into(),
            removed: BTreeSet::from(["Body".to_owned(), "Glasses".to_owned()]),
            toggle_defaults: BTreeMap::new(),
            unity: true,
            resonite: true,
            quest: false,
        }],
        physbones: crate::config::PhysBoneConfig {
            chains: vec![
                PhysBoneChain {
                    root_bone: "Tail".into(),
                    ignored_bones: vec!["Tail.002".into()],
                    kind: Default::default(),
                    origin: Default::default(),
                    settings: PhysBoneSettings {
                        pull: 0.3,
                        ..Default::default()
                    },
                    colliders: vec!["Hips".into(), "Leg".into()],
                    resonite_per_child: false,
                    dynamic_bone: None,
                    dynamic_bone_off: false,
                },
                PhysBoneChain {
                    root_bone: "Breast".into(),
                    ignored_bones: vec![],
                    kind: Default::default(),
                    origin: Default::default(),
                    settings: Default::default(),
                    colliders: vec![],
                    resonite_per_child: false,
                    dynamic_bone: None,
                    dynamic_bone_off: false,
                },
            ],
            colliders: vec![
                PhysBoneCollider {
                    name: "Hips".into(),
                    bone: "Hips".into(),
                    shape: ColliderShape::Sphere { radius: 0.12 },
                    offset: [0.0, 0.02, -0.05],
                    resonite_spheres: None,
                    resonite_spheres_off: false,
                },
                PhysBoneCollider {
                    name: "Leg".into(),
                    bone: "UpperLeg.L".into(),
                    shape: ColliderShape::Capsule {
                        radius: 0.06,
                        height: 0.4,
                    },
                    offset: [0.0, 0.2, 0.0],
                    resonite_spheres: None,
                    resonite_spheres_off: false,
                },
            ],
        },
        ..Default::default()
    }
}

use crate::config::{ColliderShape, PhysBoneSettings};

fn exported(d: &DerivedData, c: &AvatarConfig) -> Contents {
    let model = d.model.as_ref().unwrap();
    let meshes = decimate::plan(model, c)
        .0
        .exported(model, c)
        .into_iter()
        .map(|(name, m)| ExportedMesh {
            name,
            material_slots: m.material_slots.clone(),
            submeshes: Vec::new(),
            shape_keys: m.shape_keys.iter().map(|k| k.name.clone()).collect(),
            moved_vertices: Vec::new(),
            moved_face_vertices: Vec::new(),
            uv_layers: m.uv_layers.clone(),
            vertices: 10,
            triangles: 10,
            bounds: Default::default(),
            skinned: true,
            discard_tiles: Vec::new(),
            weighted_bones: Vec::new(),
        })
        .collect();
    let a = model.armature.as_ref().unwrap();
    Contents {
        meshes,
        armature: Some(ExportedArmature {
            name: a.name.clone(),
            bones: a.bones.clone(),
            object: None,
            rest: Vec::new(),
        }),
        transforms_applied: true,
    }
}

fn guid(n: u8) -> UnityGuid {
    UnityGuid::from_bytes([0xa0 + n; 16])
}

struct Made {
    prefabs: Prefabs,
    objects: FbxObjects,
}

fn make(d: &DerivedData, c: &AvatarConfig) -> Made {
    make_with(d, c, &BTreeMap::new())
}

/// The Quest materials' GUIDs of [`make_quest`].
fn quest_guids() -> BTreeMap<String, UnityGuid> {
    ["Body", "Skin", "Hat", "Glasses", "HatGold"]
        .iter()
        .enumerate()
        .map(|(i, n)| ((*n).to_owned(), guid(30 + i as u8)))
        .collect()
}

fn make_with(d: &DerivedData, c: &AvatarConfig, quest: &BTreeMap<String, UnityGuid>) -> Made {
    make_full(d, c, quest, &BTreeMap::new())
}

fn make_full(
    d: &DerivedData,
    c: &AvatarConfig,
    quest: &BTreeMap<String, UnityGuid>,
    menu_icons: &BTreeMap<String, UnityGuid>,
) -> Made {
    make_exported(d, c, quest, menu_icons, exported(d, c))
}

fn make_exported(
    d: &DerivedData,
    c: &AvatarConfig,
    quest: &BTreeMap<String, UnityGuid>,
    menu_icons: &BTreeMap<String, UnityGuid>,
    e: Contents,
) -> Made {
    // Body, Skin, Hat, Glasses, HatGold, then any merged in (task 043)
    let materials: BTreeMap<String, UnityGuid> = d
        .model
        .as_ref()
        .unwrap()
        .materials
        .iter()
        .enumerate()
        .map(|(i, m)| (m.name.clone(), guid(10 + i as u8)))
        .collect();
    let input = Input {
        derived: d,
        config: c,
        exported: &e,
        fbx_guid: guid(1),
        materials: &materials,
        quest_materials: quest,
        menu_icons,
        clip_guids: &BTreeMap::new(),
    };
    let prefabs = prefabs(&input, guid(2)).unwrap();
    let names = unity_names(d.model.as_ref().unwrap(), c);
    Made {
        prefabs,
        objects: FbxObjects::new(&e, &names),
    }
}

fn parse(yaml: &str) -> UnityFile {
    UnityFile::parse(yaml).unwrap_or_else(|e| panic!("{e:?}\n{yaml}"))
}

fn keys(y: &Yaml) -> Vec<String> {
    y.as_hash()
        .map(|h| {
            h.keys()
                .filter_map(|k| k.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn script_id(doc: &Doc) -> i64 {
    doc.body["m_Script"]["fileID"].as_i64().unwrap()
}

fn instance(f: &UnityFile) -> &Doc {
    f.docs.iter().find(|d| d.class_id == 1001).unwrap()
}

/// `m_Modifications` as (target fileID, propertyPath) -> (value, objectReference fileID).
fn modifications(f: &UnityFile) -> BTreeMap<(i64, String), (String, i64)> {
    instance(f).body["m_Modification"]["m_Modifications"]
        .as_vec()
        .unwrap()
        .iter()
        .map(|m| {
            let value = match &m["value"] {
                Yaml::String(s) => s.clone(),
                Yaml::Integer(i) => i.to_string(),
                Yaml::Real(r) => r.clone(),
                _ => String::new(),
            };
            (
                (
                    m["target"]["fileID"].as_i64().unwrap(),
                    m["propertyPath"].as_str().unwrap().to_owned(),
                ),
                (value, m["objectReference"]["fileID"].as_i64().unwrap()),
            )
        })
        .collect()
}

fn id_list(f: &UnityFile, key: &str) -> Vec<i64> {
    instance(f).body["m_Modification"][key]
        .as_vec()
        .unwrap()
        .iter()
        .map(|r| r["fileID"].as_i64().unwrap())
        .collect()
}

#[test]
fn components_have_unitys_fields_in_unitys_order() {
    let m = make(&derived(), &config());
    let ours = parse(&m.prefabs.base.yaml);
    let unity = parse(&fixture("AvipackReferenceGen1.prefab"));
    let mut seen = BTreeSet::new();
    for doc in ours.docs.iter().filter(|d| d.class_id == 114) {
        let reference = unity
            .docs
            .iter()
            .find(|u| u.class_id == 114 && script_id(u) == script_id(doc))
            .unwrap_or_else(|| panic!("no Unity document for script {}", script_id(doc)));
        assert_eq!(
            keys(&doc.body),
            keys(&reference.body),
            "script {}",
            script_id(doc)
        );
        seen.insert(script_id(doc));
        if script_id(doc) == VRCFURY_SCRIPT.file_id {
            // the Toggle and each action class Unity wrote: the same data fields
            for r in doc.body["references"]["RefIds"].as_vec().unwrap() {
                let class = r["type"]["class"].as_str().unwrap();
                let theirs = unity
                    .docs
                    .iter()
                    .filter(|u| u.class_id == 114)
                    .flat_map(|u| {
                        u.body["references"]["RefIds"]
                            .as_vec()
                            .cloned()
                            .unwrap_or_default()
                    })
                    .find(|u| u["type"]["class"].as_str() == Some(class));
                if let Some(theirs) = theirs {
                    assert_eq!(keys(&r["data"]), keys(&theirs["data"]), "{class}");
                    assert_eq!(keys(r), keys(&theirs));
                }
            }
        }
    }
    assert_eq!(seen.len(), 4, "descriptor, PhysBone, collider, VRCFury");
}

#[test]
fn the_base_references_the_fbx_by_generation_1_ids() {
    let m = make(&derived(), &config());
    let f = parse(&m.prefabs.base.yaml);
    let inst = instance(&f);
    let instance_id = inst.file_id;
    assert_eq!(instance_id, stable_id("PrefabInstance\0base"));
    assert_eq!(
        inst.body["m_SourcePrefab"]["fileID"].as_i64(),
        Some(MODEL_PREFAB_FILE_ID)
    );
    assert_eq!(
        inst.body["m_SourcePrefab"]["guid"].as_str(),
        Some(guid(1).to_string().as_str())
    );
    // every stand-in is (instance ^ source) & max, of an FBX object by the rule
    let mut sources = BTreeMap::new();
    for d in f.docs.iter().filter(|d| d.stripped) {
        let source = d.body["m_CorrespondingSourceObject"]["fileID"]
            .as_i64()
            .unwrap();
        assert_eq!(d.file_id, prefab_instance_object_id(instance_id, source));
        assert_eq!(
            d.body["m_PrefabInstance"]["fileID"].as_i64(),
            Some(instance_id)
        );
        sources.insert(source, d.class_id);
    }
    let rule = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);
    assert_eq!(sources[&FbxObjects::root_game_object()], 1);
    assert_eq!(sources[&rule("Transform", "Eye.L")], 4);
    assert_eq!(sources[&rule("Transform", "Tail")], 4);
    assert_eq!(
        sources[&rule("GameObject", "Tail")],
        1,
        "the bone, not the mesh"
    );
    assert_eq!(sources[&rule("SkinnedMeshRenderer", "Body")], 137);
    assert_eq!(sources[&rule("GameObject", "Hat")], 1);
    // every reference inside the file resolves to a document of it
    let ids: BTreeSet<i64> = f.docs.iter().map(|d| d.file_id).collect();
    for d in f.docs.iter().filter(|d| d.class_id == 114) {
        for r in crate::unity::project::yaml::refs(&d.body) {
            if r.guid.is_none() && r.file_id != 0 {
                assert!(ids.contains(&r.file_id), "{} not in the file", r.file_id);
            }
        }
    }
    // the mesh named like a bone is renamed in the FBX
    assert_eq!(m.objects.mesh_name("Tail"), Some("Tail_mesh"));
}

#[test]
fn the_base_holds_the_rest_state() {
    let m = make(&derived(), &config());
    let f = parse(&m.prefabs.base.yaml);
    let mods = modifications(&f);
    let fbx = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);
    let root = FbxObjects::root_game_object();
    assert_eq!(mods[&(root, "m_Name".into())].0, "AvipackReference");
    // Hat is turned on by its toggle: off at rest; Glasses turned off by "No glasses": on at rest (no override)
    assert_eq!(
        mods[&(fbx("GameObject", "Hat"), "m_IsActive".into())].0,
        "0"
    );
    assert!(!mods.contains_key(&(fbx("GameObject", "Glasses"), "m_IsActive".into())));
    // the clone is off in the Base
    assert_eq!(
        mods[&(fbx("GameObject", "Body_Light"), "m_IsActive".into())].0,
        "0"
    );
    // materials: Body's slots without the empty one
    let body = fbx("SkinnedMeshRenderer", "Body");
    assert_eq!(mods[&(body, "m_Materials.Array.data[0]".into())].1, 2100000);
    assert!(mods.contains_key(&(body, "m_Materials.Array.data[1]".into())));
    assert!(!mods.contains_key(&(body, "m_Materials.Array.data[2]".into())));
    // rest weights: Sock_off (index 18) rests at its off value 1, Smile and Cheeks at 0
    assert_eq!(
        mods[&(body, "m_BlendShapeWeights.Array.data[18]".into())].0,
        "100"
    );
    assert_eq!(
        mods[&(body, "m_BlendShapeWeights.Array.data[16]".into())].0,
        "0"
    );
    assert_eq!(
        mods[&(body, "m_BlendShapeWeights.Array.data[17]".into())].0,
        "0"
    );
    // the clone is off; its weights follow its source only in a variant that shows it in its place
    let light = fbx("SkinnedMeshRenderer", "Body_Light");
    assert!(!mods.contains_key(&(light, "m_BlendShapeWeights.Array.data[18]".into())));
}

/// Unity orders submeshes by the first face that uses each material and makes none for an unused slot: the
/// prefab's materials follow the export's report, not the slots.
#[test]
fn materials_follow_unitys_submesh_order() {
    let mut d = derived();
    let slots = ["Body", "Skin", "Hat", "Glasses"].map(|s| Some(s.to_owned()));
    d.model.as_mut().unwrap().meshes[0].material_slots = slots.to_vec();
    let mut c = config();
    c.toggles = vec![Toggle {
        label: "Gold".into(),
        actions: vec![ToggleAction::Material {
            mesh: "Body".into(),
            slot: 3,
            material: "HatGold".into(),
        }],
        ..c.toggles[0].clone()
    }];
    let mut e = exported(&d, &c);
    e.meshes
        .iter_mut()
        .find(|m| m.name == "Body")
        .unwrap()
        .submeshes = vec![0, 3, 2];
    let none = BTreeMap::new();
    let m = make_exported(&d, &c, &none, &none, e);
    let mods = material_modifications(&parse(&m.prefabs.base.yaml));
    let body = crate::unity::fileid::model_file_id("SkinnedMeshRenderer", "Body", 0);
    let material = |i: usize| {
        mods.get(&(body, format!("m_Materials.Array.data[{i}]")))
            .map(ToString::to_string)
    };
    assert_eq!(material(0), Some(guid(10).to_string()));
    assert_eq!(material(1), Some(guid(13).to_string()));
    assert_eq!(material(2), Some(guid(12).to_string()));
    assert_eq!(material(3), None);
    // the swap on Blender slot 3 is on Unity's submesh 1
    assert!(m.prefabs.base.yaml.contains("materialIndex: 1"));
}

/// Task 075: a shape key's default value is its rest weight; a slider driving the key overrides it.
#[test]
fn shape_key_default_values_set_the_rest_weight() {
    let mut c = config();
    for k in &mut c.shape_keys {
        match k.key.as_str() {
            "Blink" => k.default_value = 0.4,
            "Cheeks" => k.default_value = 0.9,
            _ => {}
        }
    }
    let m = make(&derived(), &c);
    let mods = modifications(&parse(&m.prefabs.base.yaml));
    let body = crate::unity::fileid::model_file_id("SkinnedMeshRenderer", "Body", 0);
    let weight = |i: usize| {
        mods[&(body, format!("m_BlendShapeWeights.Array.data[{i}]"))]
            .0
            .clone()
    };
    assert_eq!(weight(15), "40"); // Blink
    assert_eq!(weight(17), "0"); // Cheeks: its slider decides
}

#[test]
fn the_base_components() {
    let m = make(&derived(), &config());
    let f = parse(&m.prefabs.base.yaml);
    let by_script = |s: Script| -> Vec<&Doc> {
        f.docs
            .iter()
            .filter(|d| d.class_id == 114 && script_id(d) == s.file_id)
            .collect()
    };
    let standin_source = |id: i64| -> i64 {
        f.get(id).unwrap().body["m_CorrespondingSourceObject"]["fileID"]
            .as_i64()
            .unwrap()
    };
    let fbx = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);

    let d = &by_script(DESCRIPTOR_SCRIPT)[0].body;
    assert_eq!(d["lipSync"].as_i64(), Some(3));
    let visemes: Vec<&str> = d["VisemeBlendShapes"]
        .as_vec()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(visemes, VISEMES);
    assert_eq!(
        standin_source(d["VisemeSkinnedMesh"]["fileID"].as_i64().unwrap()),
        fbx("SkinnedMeshRenderer", "Body")
    );
    let eyes = &d["customEyeLookSettings"];
    assert_eq!(
        standin_source(eyes["leftEye"]["fileID"].as_i64().unwrap()),
        fbx("Transform", "Eye.L")
    );
    // blink is key 15; looking up / down not set
    assert_eq!(
        eyes["eyelidsBlendshapes"].as_str(),
        Some("0f000000ffffffffffffffff")
    );
    assert_eq!(eyes["eyelidType"].as_i64(), Some(2));
    // eyes at y 1.66, 8 cm in front of the head, the view 3 cm further
    let view = &d["ViewPosition"];
    assert!((view["y"].as_f64().unwrap() - 1.66).abs() < 1e-6);
    assert!((view["z"].as_f64().unwrap() - 0.11).abs() < 1e-6);

    let pbs = by_script(PHYSBONE_SCRIPT);
    assert_eq!(pbs.len(), 2);
    let tail = pbs
        .iter()
        .find(|p| {
            standin_source(p.body["rootTransform"]["fileID"].as_i64().unwrap())
                == fbx("Transform", "Tail")
        })
        .unwrap();
    assert_eq!(tail.body["pull"].as_f64(), Some(0.3));
    // the granular fields (task 110): defaults as the component has them
    assert_eq!(tail.body["integrationType"].as_i64(), Some(0));
    assert_eq!(tail.body["limitType"].as_i64(), Some(0));
    assert_eq!(tail.body["maxAngleX"].as_i64(), Some(45));
    assert_eq!(tail.body["allowPosing"].as_i64(), Some(1));
    assert_eq!(tail.body["grabMovement"].as_f64(), Some(0.5));
    assert_eq!(tail.body["allowCollision"].as_i64(), Some(2));
    assert_eq!(
        tail.body["collisionFilter"]["allowOthers"].as_i64(),
        Some(1)
    );
    assert_eq!(tail.body["colliders"].as_vec().unwrap().len(), 2);
    assert_eq!(tail.body["endpointPosition"]["y"].as_i64(), Some(0));
    let breast = pbs.iter().find(|p| p.file_id != tail.file_id).unwrap();
    assert_eq!(breast.body["endpointPosition"]["y"].as_f64(), Some(0.1));
    let colliders = by_script(COLLIDER_SCRIPT);
    assert_eq!(colliders.len(), 2);
    for c in tail.body["colliders"].as_vec().unwrap() {
        assert!(
            colliders
                .iter()
                .any(|d| Some(d.file_id) == c["fileID"].as_i64())
        );
    }

    let toggles = by_script(VRCFURY_SCRIPT);
    let name = |d: &Doc| {
        d.body["references"]["RefIds"][0]["data"]["name"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let names: BTreeSet<String> = toggles.iter().map(|d| name(d)).collect();
    assert_eq!(
        names,
        BTreeSet::from(["Clothes/Hat", "No glasses", "Face/Cheeks", "Sock"].map(String::from))
    );
    let hat = toggles.iter().find(|d| name(d) == "Clothes/Hat").unwrap();
    let refs = hat.body["references"]["RefIds"].as_vec().unwrap();
    let classes: Vec<&str> = refs
        .iter()
        .map(|r| r["type"]["class"].as_str().unwrap())
        .collect();
    assert_eq!(
        classes,
        [
            "Toggle",
            "ObjectToggleAction",
            "BlendShapeAction",
            "MaterialAction"
        ]
    );
    assert_eq!(
        refs[3]["data"]["materialIndex"].as_i64(),
        Some(1),
        "Blender slot 2 is FBX slot 1"
    );
    let glasses = toggles.iter().find(|d| name(d) == "No glasses").unwrap();
    let data = &glasses.body["references"]["RefIds"][0]["data"];
    assert_eq!(data["exclusiveTag"].as_str(), Some("Face, Worn"));
    assert_eq!(data["saved"].as_i64(), Some(0));
    assert_eq!(
        glasses.body["references"]["RefIds"][1]["data"]["mode"].as_i64(),
        Some(1)
    );
    let sock = toggles.iter().find(|d| name(d) == "Sock").unwrap();
    assert_eq!(
        sock.body["references"]["RefIds"][0]["data"]["defaultOn"].as_i64(),
        Some(1)
    );
    let cheeks = toggles.iter().find(|d| name(d) == "Face/Cheeks").unwrap();
    let data = &cheeks.body["references"]["RefIds"][0]["data"];
    assert_eq!(data["slider"].as_i64(), Some(1));
    assert_eq!(data["defaultSliderValue"].as_f64(), Some(0.3));
}

#[test]
fn a_variant_removes_and_moves_toggles_to_the_clone() {
    let m = make(&derived(), &config());
    assert_eq!(m.prefabs.variants.len(), 1);
    let v = &m.prefabs.variants[0];
    assert_eq!(v.path, "AvipackReference Light.prefab");
    let f = parse(&v.yaml);
    let inst = instance(&f);
    assert_eq!(
        inst.body["m_SourcePrefab"]["guid"].as_str(),
        Some(guid(2).to_string().as_str())
    );
    let base_instance = stable_id("PrefabInstance\0base");
    let fbx = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);
    let in_base = |c: &str, n: &str| prefab_instance_object_id(base_instance, fbx(c, n));
    let removed = id_list(&f, "m_RemovedGameObjects");
    assert_eq!(
        removed.iter().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([
            in_base("GameObject", "Body"),
            in_base("GameObject", "Glasses"),
            hierarchy(&parse(&m.prefabs.base.yaml))["Toggles/No glasses"],
        ])
    );
    let mods = modifications(&f);
    assert_eq!(
        mods[&(in_base("GameObject", "Body_Light"), "m_IsActive".into())].0,
        "1"
    );
    // it rests like Body: Sock_off at 1
    assert_eq!(
        mods[&(
            in_base("SkinnedMeshRenderer", "Body_Light"),
            "m_BlendShapeWeights.Array.data[18]".into()
        )]
            .0,
        "100"
    );
    assert_eq!(
        mods[&(in_base("GameObject", "//RootNode"), "m_Name".into())].0,
        "AvipackReference Light"
    );
    // the descriptor and the toggles acting on Body are removed and added again on the clone; "No glasses"
    // acts on nothing left: its object is removed
    let base = parse(&m.prefabs.base.yaml);
    let base_toggle = |n: &str| {
        base.docs
            .iter()
            .find(|d| {
                d.class_id == 114
                    && d.body["references"]["RefIds"][0]["data"]["name"].as_str() == Some(n)
            })
            .unwrap_or_else(|| panic!("no toggle {n}"))
            .file_id
    };
    let descriptor = base
        .docs
        .iter()
        .find(|d| d.class_id == 114 && script_id(d) == DESCRIPTOR_SCRIPT.file_id)
        .unwrap()
        .file_id;
    let removed_components: BTreeSet<i64> =
        id_list(&f, "m_RemovedComponents").into_iter().collect();
    for id in [
        descriptor,
        base_toggle("Clothes/Hat"),
        base_toggle("Sock"),
        base_toggle("Face/Cheeks"),
    ] {
        assert!(removed_components.contains(&id));
    }
    assert!(!removed_components.contains(&base_toggle("No glasses")));
    let added: Vec<&Doc> = f
        .docs
        .iter()
        .filter(|d| d.class_id == 114 && !d.stripped)
        .collect();
    assert_eq!(added.len(), 4, "descriptor, Hat, Sock, Cheeks");
    let d = added
        .iter()
        .find(|d| script_id(d) == DESCRIPTOR_SCRIPT.file_id)
        .unwrap();
    let mesh = d.body["VisemeSkinnedMesh"]["fileID"].as_i64().unwrap();
    let standin = f.get(mesh).unwrap();
    assert!(standin.stripped);
    assert_eq!(
        standin.body["m_CorrespondingSourceObject"]["fileID"].as_i64(),
        Some(in_base("SkinnedMeshRenderer", "Body_Light"))
    );
    assert_eq!(
        standin.body["m_CorrespondingSourceObject"]["guid"].as_str(),
        Some(guid(2).to_string().as_str())
    );
    assert_eq!(
        standin.file_id,
        prefab_instance_object_id(inst.file_id, in_base("SkinnedMeshRenderer", "Body_Light"))
    );
    // added components sit on the stand-ins of the Base's objects: the descriptor on the root, each toggle on its
    // own object
    let added_list = inst.body["m_Modification"]["m_AddedComponents"]
        .as_vec()
        .unwrap();
    let targets: BTreeSet<i64> = added_list
        .iter()
        .map(|a| {
            a["targetCorrespondingSourceObject"]["fileID"]
                .as_i64()
                .unwrap()
        })
        .collect();
    let objects = hierarchy(&base);
    assert_eq!(
        targets,
        BTreeSet::from([
            in_base("GameObject", "//RootNode"),
            objects["Toggles/Clothes/Hat"],
            objects["Toggles/Sock"],
            objects["Toggles/Face/Cheeks"],
        ])
    );
    assert!(id_list(&f, "m_AddedGameObjects").is_empty());
}

/// The objects a prefab adds, by their path below the avatar's root -> GameObject id. Checks that every parent
/// lists its children and that each object owns its components.
fn hierarchy(f: &UnityFile) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for go in f.docs.iter().filter(|d| d.class_id == 1 && !d.stripped) {
        let components: Vec<&Doc> = go.body["m_Component"]
            .as_vec()
            .unwrap()
            .iter()
            .map(|c| f.get(c["component"]["fileID"].as_i64().unwrap()).unwrap())
            .collect();
        for c in &components {
            assert_eq!(c.body["m_GameObject"]["fileID"].as_i64(), Some(go.file_id));
        }
        let mut path = go.body["m_Name"].as_str().unwrap().to_owned();
        let mut transform = components[0];
        loop {
            let parent = f
                .get(transform.body["m_Father"]["fileID"].as_i64().unwrap())
                .unwrap();
            if parent.stripped {
                break;
            }
            assert!(
                parent.body["m_Children"]
                    .as_vec()
                    .unwrap()
                    .iter()
                    .any(|c| c["fileID"].as_i64() == Some(transform.file_id))
            );
            let parent_object = f
                .get(parent.body["m_GameObject"]["fileID"].as_i64().unwrap())
                .unwrap();
            path = format!("{}/{path}", parent_object.body["m_Name"].as_str().unwrap());
            transform = parent;
        }
        assert!(out.insert(path.clone(), go.file_id).is_none(), "{path}");
    }
    out
}

/// Every toggle has an object of its own under `Toggles`, nested like the menu; nothing of VRCFury is on the root.
#[test]
fn the_toggles_are_on_objects_that_follow_the_menu() {
    let mut c = config();
    c.menu.top.label = "Top".into();
    c.menu.top.color = "#ff8800".into();
    let m = make(&derived(), &c);
    let f = parse(&m.prefabs.base.yaml);
    let objects = hierarchy(&f);
    assert_eq!(
        objects.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "Toggles",
            "Toggles/Clothes",
            "Toggles/Clothes/Hat",
            "Toggles/Face",
            "Toggles/Face/Cheeks",
            "Toggles/No glasses",
            "Toggles/Sock",
        ]
    );
    for d in f
        .docs
        .iter()
        .filter(|d| d.class_id == 114 && script_id(d) == VRCFURY_SCRIPT.file_id)
    {
        let on = d.body["m_GameObject"]["fileID"].as_i64().unwrap();
        let r = &d.body["references"]["RefIds"][0];
        let path = match r["type"]["class"].as_str().unwrap() {
            "Toggle" => r["data"]["name"]
                .as_str()
                .unwrap()
                .replacen("Top", "Toggles", 1),
            _ => "Toggles".to_owned(),
        };
        assert_eq!(on, objects[&path], "{path}");
    }
    // one object is added to the root, the others are in it
    let added = &instance(&f).body["m_Modification"]["m_AddedGameObjects"];
    assert_eq!(added.as_vec().unwrap().len(), 1);
    assert_eq!(
        added[0]["targetCorrespondingSourceObject"]["fileID"].as_i64(),
        Some(FbxObjects::root_transform())
    );

    // no toggles, no objects
    c.toggles.clear();
    c.shape_keys.clear();
    let f = parse(&make(&derived(), &c).prefabs.base.yaml);
    assert!(hierarchy(&f).is_empty());
}

/// An object of the model named `Toggles` keeps its name; a slash in a label doesn't end up in an object's name.
#[test]
fn toggle_object_names_are_safe() {
    let mut d = derived();
    let mut c = config();
    let meshes = &mut d.model.as_mut().unwrap().meshes;
    meshes
        .iter_mut()
        .find(|m| m.name == "Glasses")
        .unwrap()
        .name = "Toggles".into();
    c.toggles[0].label = "Hat/Cap".into();
    let objects = hierarchy(&parse(&make(&d, &c).prefabs.base.yaml));
    assert!(
        objects.contains_key("Toggles 2/Clothes/Hat-Cap"),
        "{objects:?}"
    );
}

/// `m_Modifications` setting materials: (target fileID, propertyPath) -> material GUID.
fn material_modifications(f: &UnityFile) -> BTreeMap<(i64, String), String> {
    instance(f).body["m_Modification"]["m_Modifications"]
        .as_vec()
        .unwrap()
        .iter()
        .filter(|m| {
            m["propertyPath"]
                .as_str()
                .unwrap()
                .starts_with("m_Materials")
        })
        .map(|m| {
            (
                (
                    m["target"]["fileID"].as_i64().unwrap(),
                    m["propertyPath"].as_str().unwrap().to_owned(),
                ),
                m["objectReference"]["guid"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn a_quest_variant_sets_the_mobile_materials() {
    let mut c = config();
    let v = &mut c.variants[0];
    v.name = "Quest".into();
    v.quest = true;
    // the Sock toggle hides faces with UV tile discard (Poiyomi only)
    for t in &mut c.toggles {
        if let [
            ToggleAction::ShapeKey {
                key, uv_discard, ..
            },
        ] = t.actions.as_mut_slice()
            && key == "Sock_off"
        {
            *uv_discard = true;
        }
    }
    let quest = quest_guids();
    let m = make_with(&derived(), &c, &quest);
    let base = parse(&m.prefabs.base.yaml);
    let f = parse(&m.prefabs.variants[0].yaml);
    let base_instance = stable_id("PrefabInstance\0base");
    let fbx = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);
    let in_base = |c: &str, n: &str| prefab_instance_object_id(base_instance, fbx(c, n));
    let g = |n: u8| guid(n).to_string();

    // the Base keeps Poiyomi's; every slot of every renderer in the variant gets its Quest version
    let base_mats = material_modifications(&base);
    assert_eq!(
        base_mats[&(
            fbx("SkinnedMeshRenderer", "Hat"),
            "m_Materials.Array.data[0]".into()
        )],
        g(12)
    );
    let mats = material_modifications(&f);
    let slot = |mesh: &str, i: usize| {
        mats.get(&(
            in_base("SkinnedMeshRenderer", mesh),
            format!("m_Materials.Array.data[{i}]"),
        ))
        .cloned()
    };
    assert_eq!(slot("Body_Light", 0), Some(g(30)), "Body");
    assert_eq!(slot("Body_Light", 1), Some(g(31)), "Skin (FBX slot 1)");
    assert_eq!(slot("Hat", 0), Some(g(32)));
    assert_eq!(slot("Tail_mesh", 0), Some(g(30)));
    assert_eq!(slot("Body", 0), None, "removed");
    assert_eq!(mats.len(), 4);
    assert!(
        mats.values()
            .all(|v| quest.values().any(|q| q.to_string() == *v))
    );

    // the Hat toggle's material swap uses the Quest HatGold; no tile discard property anywhere
    let hat = f
        .docs
        .iter()
        .find(|d| {
            d.class_id == 114
                && !d.stripped
                && d.body["references"]["RefIds"][0]["data"]["name"].as_str() == Some("Clothes/Hat")
        })
        .expect("the Hat toggle is added again");
    let refs = hat.body["references"]["RefIds"].as_vec().unwrap();
    let mat = refs
        .iter()
        .find(|r| r["type"]["class"].as_str() == Some("MaterialAction"))
        .unwrap();
    assert_eq!(
        mat["data"]["mat"]["objRef"]["guid"].as_str(),
        Some(g(34).as_str())
    );
    assert!(!m.prefabs.variants[0].yaml.contains("_UDIMDiscard"));
    assert!(m.prefabs.base.yaml.contains("_UDIMDiscard"));
    assert!(
        m.prefabs
            .warnings
            .iter()
            .any(|w| w.code == crate::unity::quest::codes::UV_DISCARD
                && w.args["variant"] == "Quest")
    );

    // without UV tile discard no note; a PC variant keeps Poiyomi's materials
    let mut pc = config();
    pc.variants[0].removed.clear();
    let m = make_with(&derived(), &pc, &quest);
    assert!(material_modifications(&parse(&m.prefabs.variants[0].yaml)).is_empty());
    assert!(
        m.prefabs
            .warnings
            .iter()
            .all(|w| w.code != crate::unity::quest::codes::UV_DISCARD)
    );
}

/// The editors' order of variants, chains and colliders is display only (doc/config/basics.md, list order): the prefabs
/// don't change with it.
#[test]
fn the_list_order_changes_nothing() {
    let c = config();
    let mut moved = c.clone();
    moved.list_order = crate::config::ListOrder {
        variants: vec![0],
        chains: vec![1, 0],
        colliders: vec![1, 0],
        ..Default::default()
    };
    assert_eq!(
        make(&derived(), &c).prefabs,
        make(&derived(), &moved).prefabs
    );
}

/// "Resonite: one chain per child" is Resonite only (doc/mapping.md, physbones): the PhysBones don't change.
#[test]
fn the_resonite_per_child_flag_changes_nothing() {
    let c = config();
    let mut split = c.clone();
    for chain in &mut split.physbones.chains {
        chain.resonite_per_child = true;
    }
    assert_eq!(
        make(&derived(), &c).prefabs,
        make(&derived(), &split).prefabs
    );
}

/// A used curve is written with its keys, straight lines (task 113; Linear both sides, broken: `tangentMode` 69 as
/// Unity writes it, task 116); one switched off is written empty.
#[test]
fn physbone_curves_are_written_with_straight_line_slopes() {
    use crate::config::PbCurve;
    let mut c = config();
    let curves = &mut c.physbones.chains[0].settings.curves;
    curves.pull = Some(PbCurve::of(&[(0.0, 1.0), (0.5, 0.5), (1.0, 0.25)]));
    curves.spring = Some(PbCurve::of(&[(0.5, 0.8)]));
    curves.radius = Some(PbCurve {
        off: true,
        ..PbCurve::of(&[(0.0, 1.0), (1.0, 0.0)])
    });
    let m = make(&derived(), &c);
    let yaml = &m.prefabs.base.yaml;
    // Unity's layout: the keys as a list under m_Curve, 4 spaces in
    assert!(yaml.contains(
        "  pullCurve:\n    serializedVersion: 2\n    m_Curve:\n    - serializedVersion: 3\n      time: 0\n      \
         value: 1\n      inSlope: -1\n      outSlope: -1\n      tangentMode: 69\n      weightedMode: 0\n      \
         inWeight: 0.33333334\n      outWeight: 0.33333334\n"
    ));
    let f = parse(yaml);
    let tail = f
        .docs
        .iter()
        .find(|d| {
            d.class_id == 114
                && script_id(d) == PHYSBONE_SCRIPT.file_id
                && d.body["pull"].as_f64() == Some(0.3)
        })
        .unwrap();
    let keys = tail.body["pullCurve"]["m_Curve"].as_vec().unwrap();
    let got: Vec<[f64; 4]> = keys
        .iter()
        .map(|k| {
            ["time", "value", "inSlope", "outSlope"].map(|n| {
                k[n].as_f64()
                    .or_else(|| k[n].as_i64().map(|i| i as f64))
                    .unwrap()
            })
        })
        .collect();
    assert_eq!(
        got,
        vec![
            [0.0, 1.0, -1.0, -1.0],
            [0.5, 0.5, -1.0, -0.5],
            [1.0, 0.25, -0.5, -0.5]
        ]
    );
    assert_eq!(tail.body["pullCurve"]["m_PostInfinity"].as_i64(), Some(2));
    // one key: flat
    let spring = &tail.body["springCurve"]["m_Curve"][0];
    assert_eq!(spring["inSlope"].as_i64(), Some(0));
    assert_eq!(spring["outSlope"].as_i64(), Some(0));
    // switched off and absent: empty
    assert!(yaml.contains("  radiusCurve:\n    serializedVersion: 2\n    m_Curve: []\n"));
    assert!(
        tail.body["radiusCurve"]["m_Curve"]
            .as_vec()
            .unwrap()
            .is_empty()
    );
    assert!(
        tail.body["gravityCurve"]["m_Curve"]
            .as_vec()
            .unwrap()
            .is_empty()
    );
}

/// Unity's tangent modes (task 116): the slopes each mode gives, `Infinity` for Constant, `tangentMode` with the
/// broken bit and both modes (Clamped Auto on both sides 136, Unity's default); the reader brings them back.
#[test]
fn physbone_curve_tangents_are_written_and_read_back() {
    use crate::config::{CurveKey, PbCurve, TangentMode};
    let mut c = config();
    let pull = PbCurve {
        keys: vec![
            CurveKey::clamped_auto(0.0, 0.0),
            CurveKey::clamped_auto(0.4, 0.5),
            CurveKey {
                left: TangentMode::Free,
                right: TangentMode::Constant,
                in_slope: 0.7,
                broken: true,
                ..CurveKey::new(0.7, 0.9)
            },
            CurveKey {
                left: TangentMode::Free,
                right: TangentMode::Free,
                in_slope: -0.3,
                out_slope: -0.3,
                ..CurveKey::new(1.0, 0.6)
            },
        ],
        off: false,
    };
    c.physbones.chains[0].settings.curves.pull = Some(pull.clone());
    let m = make(&derived(), &c);
    let yaml = &m.prefabs.base.yaml;
    let f = parse(yaml);
    let tail = f
        .docs
        .iter()
        .find(|d| {
            d.class_id == 114
                && script_id(d) == PHYSBONE_SCRIPT.file_id
                && d.body["pull"].as_f64() == Some(0.3)
        })
        .unwrap();
    let keys = tail.body["pullCurve"]["m_Curve"].as_vec().unwrap();
    let mode = |i: usize| keys[i]["tangentMode"].as_i64().unwrap();
    assert_eq!(mode(0), 136);
    assert_eq!(mode(1), 136);
    assert_eq!(mode(2), 1 | (3 << 5), "broken, Free left, Constant right");
    assert_eq!(mode(3), 0, "Free Smooth");
    assert!(yaml.contains("      inSlope: 0.7\n      outSlope: Infinity\n"));
    // Clamped Auto: the ends flat, the middle key limited
    assert_eq!(keys[0]["outSlope"].as_i64(), Some(0));
    let (inn, out) = pull.slopes(1);
    assert_eq!(inn, out);
    assert!((keys[1]["inSlope"].as_f64().unwrap() as f32 - inn).abs() < 1e-6);
    assert!(yaml.contains("      inSlope: -0.3\n      outSlope: -0.3\n      tangentMode: 0\n"));
    // read back as they were
    let read = crate::unity::project::avatar::read_curves(&tail.body);
    let got = read.pull.unwrap();
    for (a, b) in got.keys.iter().zip(&pull.keys) {
        assert_eq!(
            (a.left, a.right, a.broken),
            (b.left, b.right, b.broken),
            "{a:?} {b:?}"
        );
        assert!((a.in_slope - b.in_slope).abs() < 1e-6);
    }
    for s in 0..=20 {
        let t = s as f32 / 20.0;
        assert!((got.eval(t) - pull.eval(t)).abs() < 1e-5, "{t}");
    }
}

#[test]
fn a_variant_that_changes_nothing_only_renames() {
    let mut c = config();
    c.variants[0].removed.clear();
    let m = make(&derived(), &c);
    let f = parse(&m.prefabs.variants[0].yaml);
    assert!(id_list(&f, "m_RemovedComponents").is_empty());
    assert!(id_list(&f, "m_RemovedGameObjects").is_empty());
    assert_eq!(f.docs.len(), 1);
    assert_eq!(
        modifications(&f).len(),
        11,
        "root Transform values and the name"
    );
    // a different start state re-adds that toggle only
    c.variants[0].toggle_defaults.insert("Hat".into(), true);
    let m = make(&derived(), &c);
    let f = parse(&m.prefabs.variants[0].yaml);
    assert_eq!(id_list(&f, "m_RemovedComponents").len(), 1);
    let added: Vec<&Doc> = f
        .docs
        .iter()
        .filter(|d| d.class_id == 114 && !d.stripped)
        .collect();
    assert_eq!(added.len(), 1);
    assert_eq!(
        added[0].body["references"]["RefIds"][0]["data"]["defaultOn"].as_i64(),
        Some(1)
    );
}

#[test]
fn the_reference_variant_follows_the_stand_in_rule() {
    // Unity's own variant removes Glasses by its id in the base: the base instance's stand-in rule applied to the
    // FBX's generation 1 id
    let base = parse(&fixture("AvipackReferenceGen1.prefab"));
    let variant = parse(&fixture("AvipackReferenceGen1 Variant.prefab"));
    let removed = id_list(&variant, "m_RemovedGameObjects");
    assert_eq!(
        removed,
        [prefab_instance_object_id(
            instance(&base).file_id,
            crate::unity::fileid::model_file_id("GameObject", "Glasses", 0)
        )]
    );
}

#[test]
fn nothing_without_unity() {
    let mut c = config();
    c.targets = crate::config::Targets::only(Platform::Resonite);
    let d = derived();
    let e = exported(&d, &c);
    let materials = BTreeMap::new();
    let input = Input {
        derived: &d,
        config: &c,
        exported: &e,
        fbx_guid: guid(1),
        materials: &materials,
        quest_materials: &BTreeMap::new(),
        menu_icons: &BTreeMap::new(),
        clip_guids: &BTreeMap::new(),
    };
    assert!(prefabs(&input, guid(2)).is_none());
}

#[test]
fn the_name_table_is_the_one_unity_used() {
    // the generation 1 copy of the reference model: every entry of its table (Unity used all of them) comes out
    // of FbxObjects for the same objects
    let meta = fixture("AvipackReference.fbx.meta");
    let mut table = BTreeSet::new();
    let mut lines = meta
        .lines()
        .skip_while(|l| !l.starts_with("  internalIDToNameTable:"));
    lines.next();
    while let (Some("  - first:"), Some(pair), Some(name)) =
        (lines.next(), lines.next(), lines.next())
    {
        let (class, id) = pair.trim().split_once(": ").unwrap();
        let name = name.trim().strip_prefix("second: ").unwrap().to_owned();
        table.insert((
            class.parse::<i32>().unwrap(),
            id.parse::<i64>().unwrap(),
            name,
        ));
    }
    let meshes = ["Body", "Glasses", "Hat"];
    let bones: Vec<Bone> = table
        .iter()
        .filter(|(c, _, n)| *c == 1 && n != "Armature" && !meshes.contains(&n.as_str()))
        .map(|(_, _, n)| bone(n, None, [0.0; 3]))
        .collect();
    let contents = Contents {
        meshes: meshes
            .iter()
            .map(|n| ExportedMesh {
                name: (*n).into(),
                material_slots: Vec::new(),
                submeshes: Vec::new(),
                shape_keys: Vec::new(),
                moved_vertices: Vec::new(),
                moved_face_vertices: Vec::new(),
                uv_layers: Vec::new(),
                vertices: 0,
                triangles: 0,
                bounds: Default::default(),
                skinned: true,
                discard_tiles: Vec::new(),
                weighted_bones: Vec::new(),
            })
            .collect(),
        armature: Some(ExportedArmature {
            name: "Armature".into(),
            bones,
            object: None,
            rest: Vec::new(),
        }),
        transforms_applied: true,
    };
    let ours: BTreeSet<(i32, i64, String)> = FbxObjects::new(&contents, &BTreeMap::new())
        .name_table()
        .iter()
        .map(|o| (o.class, o.file_id, o.name.clone()))
        .collect();
    assert_eq!(table.len(), 66);
    assert_eq!(ours, table);
}

/// Task 043: a clothing piece merged in from an additional model is written like the model's own meshes: its
/// renderer gets its materials, a toggle switches it, a variant removes it.
#[test]
fn an_additional_models_meshes_are_ordinary_meshes() {
    use crate::derived::{AdditionalModel, AttachMode};
    let mut d = derived();
    let main = d.model.clone().unwrap();
    let mut piece = main.clone();
    piece.armature = Some(Armature {
        added_bones: Default::default(),
        name: "Armature".into(),
        bones: vec![bone("Hips", None, [0.0, 0.0, 1.0])],
    });
    piece.meshes = vec![
        mesh("Shirt", &[Some("Cloth")], &[]),
        // clashes with the main model's Hat: renamed
        mesh("Hat", &[Some("Cloth")], &[]),
    ];
    piece.materials = vec![Material {
        name: "Cloth".into(),
        double_sided: false,
        render_method: RenderMethod::Unknown,
    }];
    let mut added = [AdditionalModel {
        path: "/in/Outfit.fbx".into(),
        mode: AttachMode::ArmatureLinked,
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
    let (merged, _) = crate::model::additional::merge(&main, &mut added);
    d.model = Some(merged);
    let mut c = config();
    c.toggles.push(Toggle {
        label: "Shirt".into(),
        menu: "Clothes".into(),
        default_on: false,
        exclusive_groups: Vec::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![crate::config::ToggleAction::Mesh {
            mesh: "Shirt".into(),
            on: true,
        }],
    });
    c.variants[0].removed.insert("Hat_Outfit".into());
    let m = make(&d, &c);
    let fbx = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);
    let base = parse(&m.prefabs.base.yaml);
    let mods = modifications(&base);
    // off at rest like the main model's Hat, with the merged material
    assert_eq!(
        mods[&(fbx("GameObject", "Shirt"), "m_IsActive".into())].0,
        "0"
    );
    for name in ["Shirt", "Hat_Outfit"] {
        let r = fbx("SkinnedMeshRenderer", name);
        assert_eq!(
            mods[&(r, "m_Materials.Array.data[0]".into())].1,
            2100000,
            "{name}"
        );
    }
    assert!(
        m.prefabs.base.yaml.contains(&guid(15).to_string()),
        "Cloth's GUID"
    );
    // the variant removes the renamed piece
    let v = parse(&m.prefabs.variants[0].yaml);
    let base_instance = stable_id("PrefabInstance\0base");
    let removed = id_list(&v, "m_RemovedGameObjects");
    assert!(removed.contains(&prefab_instance_object_id(
        base_instance,
        fbx("GameObject", "Hat_Outfit")
    )));
}

/// The VRCFury components of a prefab as (feature class, its data).
fn vrcfury_features(yaml: &str) -> Vec<(String, Yaml)> {
    let f = parse(yaml);
    f.docs
        .iter()
        .filter(|d| d.class_id == 114 && script_id(d) == VRCFURY_SCRIPT.file_id)
        .map(|d| {
            let r = &d.body["references"]["RefIds"][0];
            (
                r["type"]["class"].as_str().unwrap().to_owned(),
                r["data"].clone(),
            )
        })
        .collect()
}

fn toggle_names(features: &[(String, Yaml)]) -> BTreeSet<String> {
    features
        .iter()
        .filter(|(c, _)| c == "Toggle")
        .map(|(_, d)| d["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn without_a_top_menu_look_the_toggles_stay_in_the_root_menu() {
    let m = make(&derived(), &config());
    let features = vrcfury_features(&m.prefabs.base.yaml);
    assert!(features.iter().all(|(c, _)| c == "Toggle"));
    assert!(toggle_names(&features).contains("Clothes/Hat"));
}

#[test]
fn the_top_menu_and_submenus_get_their_look() {
    let mut c = config();
    c.menu.top = crate::config::MenuLook {
        label: "My/Avatar".into(),
        icon: "top.png".into(),
        color: "#FF8800".into(),
    };
    c.toggles[0].menu = "Appearance / Clothes".into();
    c.toggles[1].menu = "Appearance/Accessories/Glasses".into();
    c.menu.submenus = vec![
        crate::config::Submenu {
            path: "Unused".into(),
            icon: "unused.png".into(),
            color: "#00ff00".into(),
        },
        crate::config::Submenu {
            path: "Appearance/Accessories".into(),
            icon: "acc.png".into(),
            color: "not a colour".into(),
        },
        crate::config::Submenu {
            path: "Appearance".into(),
            icon: "missing.png".into(),
            color: "0000ff".into(),
        },
    ];
    let icons = BTreeMap::from([
        ("top.png".to_owned(), guid(40)),
        ("acc.png".to_owned(), guid(41)),
        ("unused.png".to_owned(), guid(42)),
    ]);
    let m = make_full(&derived(), &c, &BTreeMap::new(), &icons);
    let features = vrcfury_features(&m.prefabs.base.yaml);
    // every toggle under the top menu (its slash escaped), nested paths kept
    assert_eq!(
        toggle_names(&features),
        BTreeSet::from(
            [
                "My\\/Avatar/Appearance/Clothes/Hat",
                "My\\/Avatar/Appearance/Accessories/Glasses/No glasses",
                "My\\/Avatar/Face/Cheeks",
                "My\\/Avatar/Sock",
            ]
            .map(String::from)
        )
    );
    let of = |class: &str| -> Vec<&Yaml> {
        features
            .iter()
            .filter(|(c, _)| c == class)
            .map(|(_, d)| d)
            .collect()
    };
    // icons: the top menu's and the used submenu's whose icon was read; not the unused or unread ones
    let icons: Vec<(String, String)> = of("SetIcon")
        .iter()
        .map(|d| {
            assert_eq!(d["version"].as_i64(), Some(1));
            assert_eq!(d["icon"]["objRef"]["fileID"].as_i64(), Some(2800000));
            assert_eq!(d["icon"]["objRef"]["type"].as_i64(), Some(3));
            (
                d["path"].as_str().unwrap().to_owned(),
                d["icon"]["objRef"]["guid"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        icons,
        [
            ("My\\/Avatar".to_owned(), guid(40).to_string()),
            (
                "My\\/Avatar/Appearance/Accessories".to_owned(),
                guid(41).to_string()
            ),
        ]
    );
    // VRCFury adds the buttons in the order of the list: nothing to reorder
    assert!(of("ReorderMenuItem").is_empty());
    // colours as rich text renames, innermost first, the top menu last; the invalid colour is left out
    let moves: Vec<(String, String)> = of("MoveMenuItem")
        .iter()
        .map(|d| {
            assert_eq!(d["version"].as_i64(), Some(3));
            (
                d["fromPath"].as_str().unwrap().to_owned(),
                d["toPath"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        moves,
        [
            (
                "My\\/Avatar/Appearance".to_owned(),
                "My\\/Avatar/<color=#0000ff>Appearance<\\/color>".to_owned()
            ),
            (
                "My\\/Avatar".to_owned(),
                "<color=#ff8800>My\\/Avatar<\\/color>".to_owned()
            ),
        ]
    );
    // the variant (which removes Glasses) keeps the Base's menu features that still apply and drops the rest
    let v = vrcfury_features(&m.prefabs.variants[0].yaml);
    assert!(
        v.iter().all(|(c, _)| c == "Toggle"),
        "a variant re-adds only toggles"
    );
    let vf = parse(&m.prefabs.variants[0].yaml);
    let removed = id_list(&vf, "m_RemovedComponents");
    let accessories = component_id("base", "menu\0icon\0My\\/Avatar/Appearance/Accessories");
    assert!(removed.contains(&accessories));
    assert!(!removed.contains(&component_id("base", "menu\0icon\0My\\/Avatar")));
}

#[test]
fn a_top_label_alone_names_the_menu_every_toggle_is_in() {
    let mut c = config();
    c.menu.top.label = "Outfits".into();
    let m = make(&derived(), &c);
    let features = vrcfury_features(&m.prefabs.base.yaml);
    assert!(toggle_names(&features).contains("Outfits/Clothes/Hat"));
    assert!(features.iter().all(|(c, _)| c == "Toggle"));
    // a colour alone also makes the top menu, named after the avatar
    let mut c = config();
    c.menu.top.color = "#123456".into();
    let m = make(&derived(), &c);
    let features = vrcfury_features(&m.prefabs.base.yaml);
    assert!(toggle_names(&features).contains("AvipackReference/Sock"));
}

#[test]
fn menu_icons_are_textures_in_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let icon = dir.path().join("my icon.png");
    image::RgbaImage::from_pixel(512, 512, image::Rgba([0, 0, 255, 255]))
        .save(&icon)
        .unwrap();
    let icon = icon.to_string_lossy().into_owned();
    let mut c = config();
    c.menu.top.icon = icon.clone();
    c.menu.submenus = vec![
        crate::config::Submenu {
            path: "Clothes".into(),
            icon: icon.clone(),
            color: String::new(),
        },
        crate::config::Submenu {
            path: "Face".into(),
            icon: dir
                .path()
                .join("missing.png")
                .to_string_lossy()
                .into_owned(),
            color: String::new(),
        },
    ];
    let mut pkg = AvatarPackage::new(&c.name);
    let icons = add_menu_icons(&mut pkg, &c).unwrap();
    // one texture for the file both menus use; the missing one is left out
    assert_eq!(icons.len(), 1);
    let entries = pkg.entries().unwrap();
    let e = entries
        .iter()
        .find(|e| e.pathname.ends_with("/Menu icons/my icon.png"))
        .unwrap();
    assert_eq!(e.guid, icons[&icon]);
    assert!(e.meta.contains("TextureImporter:"));
    assert!(e.meta.contains("maxTextureSize: 256"));
    assert!(e.meta.contains("alphaIsTransparency: 1"));
    let png = image::load_from_memory(e.asset.as_ref().unwrap()).unwrap();
    assert_eq!(png.width(), 256);
    // nothing without Unity
    c.targets = crate::config::Targets::only(Platform::Resonite);
    assert!(
        add_menu_icons(&mut AvatarPackage::new(&c.name), &c)
            .unwrap()
            .is_empty()
    );
}

/// A shape key slider moved to the top level stores `menu: "/"`: no Blender section, no `//` in the name; with a
/// top menu it goes straight into it.
#[test]
fn a_slash_menu_puts_a_shape_key_slider_at_the_top() {
    let mut c = config();
    for s in &mut c.shape_keys {
        if let ShapeKeyPurpose::Slider(sl) = &mut s.purpose {
            sl.menu = "/".into();
        }
    }
    let names = toggle_names(&vrcfury_features(&make(&derived(), &c).prefabs.base.yaml));
    assert!(names.contains("Cheeks"), "{names:?}");
    c.menu.top.label = "Top".into();
    let names = toggle_names(&vrcfury_features(&make(&derived(), &c).prefabs.base.yaml));
    assert!(names.contains("Top/Cheeks"), "{names:?}");
}

#[test]
fn a_toggle_on_a_mesh_that_is_off_is_left_out_without_a_warning() {
    // task 072: "No glasses" only acts on Glasses; turning Glasses off keeps the toggle in the config, and the
    // prefab leaves it out quietly
    let mut c = config();
    c.excluded_meshes.push("Glasses".into());
    let m = make(&derived(), &c);
    assert!(
        !m.prefabs
            .warnings
            .iter()
            .any(|w| w.code == codes::TOGGLE_EMPTY),
        "{:?}",
        m.prefabs.warnings
    );
    let names = toggle_names(&vrcfury_features(&m.prefabs.base.yaml));
    assert!(names.contains("Clothes/Hat"));
    assert!(!names.iter().any(|n| n.contains("No glasses")), "{names:?}");
    assert_eq!(c.toggles.len(), 3);
}

/// A cycler (task 078): a submenu with one VRCFury toggle per option, one exclusive tag, the start option on and
/// the tag's off state; every option sets every field (an unset key at its default value, an unset mesh as the
/// model has it, an unset slot its own material). At rest the prefab shows the start option.
#[test]
fn a_cycler_is_a_submenu_of_exclusive_toggles() {
    use crate::config::{CyclerAction, CyclerOption};
    let mut c = config();
    let option = |name: &str, actions: Vec<CyclerAction>| CyclerOption {
        name: name.into(),
        actions,
    };
    let smile = |value: f32| CyclerAction::ShapeKey {
        mesh: "Body".into(),
        key: "Smile".into(),
        value,
    };
    c.toggles = vec![Toggle {
        label: "Glove".into(),
        menu: "Hands".into(),
        default_on: false,
        exclusive_groups: Vec::new(),
        options: vec![
            option("glove", vec![smile(1.0)]),
            option(
                "claw_off",
                vec![
                    smile(0.5),
                    CyclerAction::Mesh {
                        mesh: "Glasses".into(),
                        shown: false,
                    },
                ],
            ),
            option(
                "over_claw",
                vec![CyclerAction::Material {
                    mesh: "Body".into(),
                    slot: 2,
                    material: "HatGold".into(),
                }],
            ),
        ],
        start_option: 1,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions: Vec::new(),
    }];
    let m = make(&derived(), &c);
    let features = vrcfury_features(&m.prefabs.base.yaml);
    let toggles: Vec<&Yaml> = features
        .iter()
        .filter(|(class, d)| class == "Toggle" && d["name"].as_str().unwrap().starts_with("Hands/"))
        .map(|(_, d)| d)
        .collect();
    let names: Vec<&str> = toggles
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Hands/Glove/glove",
            "Hands/Glove/claw_off",
            "Hands/Glove/over_claw"
        ]
    );
    for (i, d) in toggles.iter().enumerate() {
        assert_eq!(d["enableExclusiveTag"].as_i64(), Some(1));
        assert_eq!(d["exclusiveTag"].as_str(), Some("cycler Glove"));
        let start = i64::from(i == 1);
        assert_eq!(d["defaultOn"].as_i64(), Some(start), "{}", names[i]);
        assert_eq!(d["exclusiveOffState"].as_i64(), Some(start), "{}", names[i]);
    }
    // the actions of each option, in the cycler's field order: Smile, Glasses, Body's slot
    let f = parse(&m.prefabs.base.yaml);
    let refs: Vec<Vec<Yaml>> = f
        .docs
        .iter()
        .filter(|d| d.class_id == 114 && script_id(d) == VRCFURY_SCRIPT.file_id)
        .map(|d| d.body["references"]["RefIds"].as_vec().unwrap().clone())
        .filter(|r| r[0]["data"]["name"].as_str().unwrap().starts_with("Hands/"))
        .collect();
    for (i, r) in refs.iter().enumerate() {
        let classes: Vec<&str> = r
            .iter()
            .map(|x| x["type"]["class"].as_str().unwrap())
            .collect();
        assert_eq!(
            classes,
            [
                "Toggle",
                "BlendShapeAction",
                "ObjectToggleAction",
                "MaterialAction"
            ],
            "{}",
            names[i]
        );
        assert_eq!(r[3]["data"]["materialIndex"].as_i64(), Some(1));
    }
    let values: Vec<f64> = refs
        .iter()
        .map(|r| {
            let v = &r[1]["data"]["blendShapeValue"];
            v.as_f64().or(v.as_i64().map(|i| i as f64)).unwrap()
        })
        .collect();
    assert_eq!(values, [100.0, 50.0, 0.0]);
    // Glasses: shown as the model has it except in claw_off (mode 0 turns on, 1 turns off)
    let modes: Vec<i64> = refs
        .iter()
        .map(|r| r[2]["data"]["mode"].as_i64().unwrap())
        .collect();
    assert_eq!(modes, [0, 1, 0]);
    // over_claw shows HatGold in the slot, the others the slot's own Skin
    let guids: Vec<&str> = refs
        .iter()
        .map(|r| r[3]["data"]["mat"]["objRef"]["guid"].as_str().unwrap())
        .collect();
    assert_eq!(guids[0], guids[1]);
    assert_ne!(guids[0], guids[2]);

    // at rest: claw_off
    let mods = modifications(&f);
    let fbx = |c: &str, n: &str| crate::unity::fileid::model_file_id(c, n, 0);
    let body = fbx("SkinnedMeshRenderer", "Body");
    assert_eq!(
        mods[&(body, "m_BlendShapeWeights.Array.data[16]".into())].0,
        "50"
    );
    assert_eq!(
        mods[&(fbx("GameObject", "Glasses"), "m_IsActive".into())].0,
        "0"
    );
}

/// Takeovers (task 128): a VRCFury toggle each, after every other toggle (in `Toggles/Takeovers`, the lowest in the
/// takeovers' order first, so the highest gets the last layer), with an exit time (no direct blend tree) and one
/// clip that sets what it takes: a forced toggle as its actions at that state, its own values first.
#[test]
fn takeovers_come_after_the_toggles_and_play_their_clip() {
    use crate::config::{TakeTarget, Takeover};
    let mut c = config();
    let takeover = |label: &str, order: u32, takes: Vec<TakeTarget>| Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: false,
        exclusive_groups: Vec::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: Some(Takeover { takes, order }),
        saved: true,
        unity: true,
        resonite: true,
        actions: Vec::new(),
    };
    // Bikini first in the list but higher in the order: it comes last
    c.toggles.insert(
        0,
        takeover(
            "Bikini",
            0,
            vec![
                TakeTarget::Toggle {
                    toggle: "Hat".into(),
                    on: false,
                },
                TakeTarget::ShapeKey {
                    mesh: "Body".into(),
                    key: "Smile".into(),
                    value: 0.8,
                },
            ],
        ),
    );
    c.toggles.push(takeover(
        "Low",
        1,
        vec![TakeTarget::Mesh {
            mesh: "Glasses".into(),
            shown: false,
        }],
    ));
    let m = make(&derived(), &c);
    let features = vrcfury_features(&m.prefabs.base.yaml);
    let toggles: Vec<&Yaml> = features
        .iter()
        .filter(|(class, _)| class == "Toggle")
        .map(|(_, d)| d)
        .collect();
    let names: Vec<&str> = toggles
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(names[names.len() - 2..], ["Low", "Bikini"], "{names:?}");
    for d in &toggles {
        let takeover = ["Low", "Bikini"].contains(&d["name"].as_str().unwrap());
        assert_eq!(d["hasExitTime"].as_i64(), Some(i64::from(takeover)));
    }
    let objects = hierarchy(&parse(&m.prefabs.base.yaml));
    assert!(objects.contains_key("Toggles/Takeovers/Bikini"));
    assert!(objects.contains_key("Toggles/Takeovers/Low"));

    // Bikini's one action plays its clip
    let f = parse(&m.prefabs.base.yaml);
    let bikini = f
        .docs
        .iter()
        .filter(|d| d.class_id == 114 && script_id(d) == VRCFURY_SCRIPT.file_id)
        .map(|d| d.body["references"]["RefIds"].as_vec().unwrap().clone())
        .find(|r| r[0]["data"]["name"].as_str() == Some("Bikini"))
        .unwrap();
    assert_eq!(bikini.len(), 2);
    assert_eq!(
        bikini[1]["type"]["class"].as_str(),
        Some("AnimationClipAction")
    );
    let guid = bikini[1]["data"]["clip"]["objRef"]["guid"]
        .as_str()
        .unwrap()
        .to_owned();
    let clip = m
        .prefabs
        .clips
        .iter()
        .find(|x| x.path == "Takeovers/AvipackReference Bikini.anim")
        .expect("Bikini's clip");
    assert_eq!(
        UnityGuid::for_avatar_asset("AvipackReference", &clip.path).to_string(),
        guid
    );
    let clip_file = parse(&clip.yaml);
    let y = &clip_file.docs[0].body;
    let floats: Vec<(String, String, f64)> = y["m_FloatCurves"]
        .as_vec()
        .unwrap()
        .iter()
        .map(|c| {
            let v = &c["curve"]["m_Curve"][0]["value"];
            (
                c["path"].as_str().unwrap().to_owned(),
                c["attribute"].as_str().unwrap().to_owned(),
                v.as_f64().or(v.as_i64().map(|i| i as f64)).unwrap(),
            )
        })
        .collect();
    // its own Smile (80) wins over the forced-off Hat's (0); the Hat hidden
    assert_eq!(
        floats,
        [
            ("/Body".to_owned(), "blendShape.Smile".to_owned(), 80.0),
            ("/Hat".to_owned(), "m_IsActive".to_owned(), 0.0),
        ]
    );
    // the forced-off Hat's material swap: the slot's own material (Skin) in Unity's slot 1
    let pptr = &y["m_PPtrCurves"][0];
    assert_eq!(
        pptr["attribute"].as_str(),
        Some("m_Materials.Array.data[1]")
    );
    assert_eq!(
        pptr["curve"][0]["value"]["guid"].as_str(),
        Some(guid_of_material("Skin").as_str())
    );
    // the Light variant puts Body_Light in Body's place: Bikini gets a clip of its own there, Low's is the Base's
    let paths: Vec<&str> = m.prefabs.clips.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "Takeovers/AvipackReference Low.anim",
            "Takeovers/AvipackReference Bikini.anim",
            "Takeovers/AvipackReference Light Bikini.anim",
        ]
    );
    assert!(m.prefabs.clips[2].yaml.contains("path: \"/Body_Light\""));
}

/// The GUID the tests give a material ([`make_exported`]).
fn guid_of_material(name: &str) -> String {
    let i = ["Body", "Skin", "Hat", "Glasses", "HatGold"]
        .iter()
        .position(|n| *n == name)
        .unwrap();
    guid(10 + i as u8).to_string()
}

/// [`vrcfury_features`] in the order of the hierarchy, depth first.
fn vrcfury_in_hierarchy(yaml: &str) -> Vec<(String, Yaml)> {
    let f = parse(yaml);
    let get = |v: &Yaml| f.get(v["fileID"].as_i64().unwrap()).unwrap();
    let mut out = Vec::new();
    // the `Toggles` object: its parent is the model's root
    let mut next: Vec<&Doc> = f
        .docs
        .iter()
        .filter(|d| d.class_id == 4 && !d.stripped && get(&d.body["m_Father"]).stripped)
        .collect();
    while let Some(transform) = next.pop() {
        for c in get(&transform.body["m_GameObject"]).body["m_Component"]
            .as_vec()
            .unwrap()
        {
            let d = get(&c["component"]);
            if d.class_id == 114 {
                let r = &d.body["references"]["RefIds"][0];
                let class = r["type"]["class"].as_str().unwrap().to_owned();
                out.push((class, r["data"].clone()));
            }
        }
        let children = transform.body["m_Children"].as_vec().unwrap();
        next.extend(children.iter().rev().map(get));
    }
    out
}

/// The prefab's toggles in the order VRCFury finds their components: the hierarchy under the root, depth first.
fn buttons_in_hierarchy(yaml: &str) -> Vec<String> {
    vrcfury_in_hierarchy(yaml)
        .iter()
        .filter(|(c, _)| c == "Toggle")
        .map(|(_, d)| d["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The menu as VRCFury makes it (`MenuManager`): each button added in turn, a submenu with its first one, then the
/// `ReorderMenuItem`s. Menu path -> what is on it.
fn vrcfury_menu(yaml: &str) -> BTreeMap<String, Vec<String>> {
    let mut menus: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in buttons_in_hierarchy(yaml) {
        let mut menu = String::new();
        for name in path.split('/') {
            let on = menus.entry(menu.clone()).or_default();
            if !on.iter().any(|n| n == name) {
                on.push(name.to_owned());
            }
            menu = format!("{menu}/{name}").trim_start_matches('/').to_owned();
        }
    }
    for (_, d) in vrcfury_in_hierarchy(yaml)
        .iter()
        .filter(|(c, _)| c == "ReorderMenuItem")
    {
        let path = d["path"].as_str().unwrap();
        let (menu, name) = path.rsplit_once('/').unwrap_or(("", path));
        let on = menus.get_mut(menu).unwrap();
        on.retain(|n| n != name);
        let at = d["position"].as_i64().unwrap() as usize;
        on.insert(at.min(on.len()), name.to_owned());
    }
    menus
}

/// Task 168: submenus stand among the toggles as on the Toggles page, a takeover (whose component comes last) and a
/// cycler too.
#[test]
fn the_menu_has_the_lists_order() {
    use crate::config::{MenuPlace, TakeTarget, Takeover};
    let place = |s: &str| MenuPlace::Submenu(s.into());
    let mut c = config();
    let mut takeover = c.toggles[0].clone();
    takeover.label = "Bikini".into();
    takeover.menu = String::new();
    takeover.actions.clear();
    takeover.takeover = Some(Takeover {
        takes: vec![TakeTarget::Toggle {
            toggle: "Hat".into(),
            on: false,
        }],
        order: 0,
    });
    c.toggles.push(takeover);

    // not ordered: the toggles, the slider, then the submenus
    let usual = vrcfury_menu(&make(&derived(), &c).prefabs.base.yaml);
    assert_eq!(
        usual[""],
        ["No glasses", "Sock", "Bikini", "Clothes", "Face"]
    );
    // free: a submenu first, one between, the takeover between them
    c.list_order.menu = vec![
        place("Face"),
        MenuPlace::Toggle(3),
        place("Clothes"),
        MenuPlace::Toggle(1),
        MenuPlace::Toggle(0),
    ];
    let free = make(&derived(), &c).prefabs;
    let menu = vrcfury_menu(&free.base.yaml);
    assert_eq!(
        menu[""],
        ["Face", "Bikini", "Clothes", "No glasses", "Sock"]
    );
    // only the menu's order is another: every toggle does what it did
    c.list_order.menu.clear();
    let stored = make(&derived(), &c).prefabs;
    let toggles = |yaml: &str| {
        let mut t: Vec<String> = vrcfury_features(yaml)
            .into_iter()
            .filter(|(c, _)| c == "Toggle")
            .map(|(_, d)| d["name"].as_str().unwrap().to_owned())
            .collect();
        t.sort();
        t
    };
    assert_eq!(toggles(&stored.base.yaml), toggles(&free.base.yaml));
}
