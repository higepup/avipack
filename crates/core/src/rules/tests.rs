//! Default rules on hand-built derived data (common VRChat bases, MMD / Cats, VRoid, Blender defaults).

use super::*;
use crate::config::{
    ChainKind, ChainOrigin, Eyelid, PhysBoneChain, PhysBoneConfig, PhysBoneSettings,
    ShapeKeyPurpose, Viseme,
};
use crate::derived::{
    Armature, Bone, Mesh, ModelData, ModelKind, ShapeKey, UnityAvatar, UnityProjectData,
};

fn key(name: &str) -> ShapeKey {
    let sep = name.starts_with("---") || name.starts_with("===");
    ShapeKey {
        name: name.into(),
        separator: sep,
        section: None,
        moves_vertices: !sep,
    }
}

fn mesh(name: &str, keys: &[&str]) -> Mesh {
    Mesh {
        name: name.into(),
        parent: Some("Armature".into()),
        hidden: false,
        material_slots: vec![Some("Mat".into())],
        shape_keys: keys.iter().map(|k| key(k)).collect(),
        uv_layers: vec!["UVMap".into()],
        vertices: 100,
        triangles: 100,
    }
}

fn bone(name: &str, parent: Option<&str>, head: [f32; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(Into::into),
        head,
        axes: None,
    }
}

/// A Unity-named humanoid rig with eyes at 1.5 m (head joint at 1.45 m) and the given extra bones.
fn rig(extra: &[(&str, &str)]) -> Armature {
    let mut bones = vec![
        bone("Hips", None, [0.0, 0.0, 1.0]),
        bone("Spine", Some("Hips"), [0.0, 0.0, 1.1]),
        bone("Chest", Some("Spine"), [0.0, 0.0, 1.2]),
        bone("Neck", Some("Chest"), [0.0, 0.0, 1.4]),
        bone("Head", Some("Neck"), [0.0, 0.0, 1.45]),
        bone("LeftEye", Some("Head"), [0.03, -0.05, 1.5]),
        bone("RightEye", Some("Head"), [-0.03, -0.05, 1.5]),
    ];
    for s in ["Left", "Right"] {
        for (n, p) in [
            ("UpperArm", "Chest"),
            ("LowerArm", "UpperArm"),
            ("Hand", "LowerArm"),
            ("UpperLeg", "Hips"),
            ("LowerLeg", "UpperLeg"),
            ("Foot", "LowerLeg"),
        ] {
            let parent = if p == "Chest" || p == "Hips" {
                p.to_owned()
            } else {
                format!("{s}{p}")
            };
            bones.push(bone(&format!("{s}{n}"), Some(&parent), [0.0; 3]));
        }
    }
    for (n, p) in extra {
        bones.push(bone(n, Some(p), [0.0, 0.0, 1.5]));
    }
    Armature {
        added_bones: Default::default(),
        name: "Armature".into(),
        bones,
    }
}

fn model(armature: Option<Armature>, meshes: Vec<Mesh>) -> ModelData {
    ModelData {
        glb: None,
        kind: ModelKind::Blend,
        armature,
        meshes,
        materials: Vec::new(),
        skipped_objects: Vec::new(),
        collections: Vec::new(),
    }
}

fn derived(model: ModelData) -> DerivedData {
    DerivedData {
        model: Some(model),
        ..DerivedData::default()
    }
}

fn purpose<'a>(d: &'a Defaults, mesh: &str, key: &str) -> &'a ShapeKeyPurpose {
    &d.config
        .shape_keys
        .iter()
        .find(|k| k.mesh == mesh && k.key == key)
        .unwrap_or_else(|| panic!("{mesh}/{key} not listed"))
        .purpose
}

fn codes_of(d: &Defaults) -> Vec<&str> {
    d.warnings.iter().map(|w| w.code.as_str()).collect()
}

const VRC_VISEMES: [&str; 15] = [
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

#[test]
fn vrchat_base_naming() {
    let mut keys: Vec<&str> = vec!["----- Mouth -----"];
    keys.extend(VRC_VISEMES);
    keys.extend([
        "----- Eyes -----",
        "vrc.blink_left",
        "vrc.blink_right",
        "vrc.lowerlid_left",
        "vrc.lowerlid_right",
        "Blink",
        "Smile",
        "----- Toggles -----",
        "Shirt_off",
        "Hide Collar",
        "Show Belt",
        "Hidden Seam",
        "Hat_On",
        "Glasses_toggle",
    ]);
    let d = defaults(
        "Avi",
        &derived(model(
            Some(rig(&[])),
            vec![
                mesh("Body", &keys),
                mesh("Hat", &["Hat_hide_on", "vrc.v_aa"]),
            ],
        )),
    );
    assert_eq!(d.config.name, "Avi");
    for (name, v) in VRC_VISEMES.iter().zip(Viseme::ALL) {
        assert_eq!(
            purpose(&d, "Body", name),
            &ShapeKeyPurpose::Viseme { viseme: v },
            "{name}"
        );
    }
    let eyelid = |e| ShapeKeyPurpose::Eyelid { eyelid: e };
    assert_eq!(
        purpose(&d, "Body", "vrc.blink_left"),
        &eyelid(Eyelid::BlinkLeft)
    );
    assert_eq!(
        purpose(&d, "Body", "vrc.blink_right"),
        &eyelid(Eyelid::BlinkRight)
    );
    assert_eq!(
        purpose(&d, "Body", "vrc.lowerlid_left"),
        &eyelid(Eyelid::LowerLidLeft)
    );
    assert_eq!(
        purpose(&d, "Body", "vrc.lowerlid_right"),
        &eyelid(Eyelid::LowerLidRight)
    );
    assert_eq!(purpose(&d, "Body", "Blink"), &eyelid(Eyelid::Blink));
    assert_eq!(purpose(&d, "Body", "Smile"), &ShapeKeyPurpose::Unassigned);

    // toggles: ordinary toggles with one shape key action, the values from the name
    let toggle = |key: &str| {
        assert_eq!(purpose(&d, "Body", key), &ShapeKeyPurpose::Toggle, "{key}");
        let t = d
            .config
            .toggles
            .iter()
            .find(|t| t.only_moves_key("Body", key))
            .unwrap_or_else(|| panic!("no toggle for {key}"));
        let crate::config::ToggleAction::ShapeKey {
            off_value,
            on_value,
            ..
        } = &t.actions[0]
        else {
            unreachable!()
        };
        (t.label.clone(), *off_value, *on_value, t.default_on)
    };
    assert_eq!(toggle("Shirt_off"), ("Shirt".into(), 1.0, 0.0, true));
    assert_eq!(toggle("Hat_On"), ("Hat".into(), 0.0, 1.0, false));
    assert_eq!(
        toggle("Glasses_toggle"),
        ("Glasses".into(), 0.0, 1.0, false)
    );
    assert_eq!(toggle("Hide Collar"), ("Collar".into(), 1.0, 0.0, true));
    assert_eq!(toggle("Show Belt"), ("Belt".into(), 0.0, 1.0, false));
    assert_eq!(
        purpose(&d, "Body", "Hidden Seam"),
        &ShapeKeyPurpose::Unassigned
    );
    // Separators are never listed.
    assert!(!d.config.shape_keys.iter().any(|k| k.key.starts_with("---")));
    // Visemes only come from the face mesh; a toggle key on another mesh is still a toggle.
    assert_eq!(purpose(&d, "Hat", "vrc.v_aa"), &ShapeKeyPurpose::Unassigned);
    assert_eq!(purpose(&d, "Hat", "Hat_hide_on"), &ShapeKeyPurpose::Toggle);

    assert_eq!(d.setup.face_mesh.as_deref(), Some("Body"));
    assert!(!codes_of(&d).contains(&codes::VISEMES_PARTIAL));
    assert!(!codes_of(&d).contains(&codes::NO_VISEMES));
}

#[test]
fn mmd_and_short_names() {
    let d = defaults(
        "Avi",
        &derived(model(
            None,
            vec![
                mesh("Hair", &["あ"]),
                mesh(
                    "Face",
                    &[
                        "あ",
                        "い",
                        "う",
                        "え",
                        "お",
                        "まばたき",
                        "ウィンク",
                        "ウィンク右",
                        "笑い",
                    ],
                ),
            ],
        )),
    );
    assert_eq!(d.setup.face_mesh.as_deref(), Some("Face"));
    let v = |viseme| ShapeKeyPurpose::Viseme { viseme };
    assert_eq!(purpose(&d, "Face", "あ"), &v(Viseme::Aa));
    assert_eq!(purpose(&d, "Face", "い"), &v(Viseme::I));
    assert_eq!(purpose(&d, "Face", "う"), &v(Viseme::U));
    assert_eq!(purpose(&d, "Face", "え"), &v(Viseme::E));
    assert_eq!(purpose(&d, "Face", "お"), &v(Viseme::O));
    assert_eq!(
        purpose(&d, "Face", "まばたき"),
        &ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::Blink
        }
    );
    assert_eq!(
        purpose(&d, "Face", "ウィンク右"),
        &ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::BlinkRight
        }
    );
    assert_eq!(purpose(&d, "Face", "笑い"), &ShapeKeyPurpose::Unassigned);
    assert_eq!(purpose(&d, "Hair", "あ"), &ShapeKeyPurpose::Unassigned);

    let partial = d
        .warnings
        .iter()
        .find(|w| w.code == codes::VISEMES_PARTIAL)
        .expect("partial visemes noted");
    assert_eq!(partial.args["found"], "5");
    assert_eq!(
        partial.args["missing"],
        "sil, pp, ff, th, dd, kk, ch, ss, nn, rr"
    );
    // No armature: no eyes, no head, no physbones.
    assert!(codes_of(&d).contains(&codes::NO_VIEW_POSITION));
    assert!(codes_of(&d).contains(&codes::NO_PHYSBONES));
    assert_eq!(d.setup.view_position, None);
}

#[test]
fn best_name_wins_and_the_rest_stay_unassigned() {
    let d = defaults(
        "Avi",
        &derived(model(
            None,
            vec![mesh(
                "Body",
                &[
                    "aa",
                    "v_aa",
                    "vrc.v_aa",
                    "Mouth_v_aa",
                    "v_OH",
                    "Blink",
                    "blink",
                ],
            )],
        )),
    );
    assert_eq!(
        purpose(&d, "Body", "vrc.v_aa"),
        &ShapeKeyPurpose::Viseme { viseme: Viseme::Aa }
    );
    for k in ["aa", "v_aa", "Mouth_v_aa", "blink"] {
        assert_eq!(purpose(&d, "Body", k), &ShapeKeyPurpose::Unassigned, "{k}");
    }
    assert_eq!(
        purpose(&d, "Body", "v_OH"),
        &ShapeKeyPurpose::Viseme { viseme: Viseme::O }
    );
    assert_eq!(
        purpose(&d, "Body", "Blink"),
        &ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::Blink
        }
    );
    let dups: Vec<&str> = d
        .warnings
        .iter()
        .filter(|w| w.code == codes::DUPLICATE_KEY)
        .map(|w| w.args["key"].as_str())
        .collect();
    assert_eq!(dups, ["aa", "v_aa", "Mouth_v_aa", "blink"]);
}

#[test]
fn matching_functions() {
    assert_eq!(viseme_match("VRC.V_SIL"), Some((Viseme::Sil, 0)));
    assert_eq!(viseme_match("v_ih"), Some((Viseme::I, 1)));
    assert_eq!(viseme_match("ou"), Some((Viseme::U, 2)));
    assert_eq!(viseme_match("Face.v_ch"), Some((Viseme::Ch, 3)));
    assert_eq!(viseme_match("Smile"), None);
    assert_eq!(viseme_match("Shirt_off"), None);
    assert_eq!(eyelid_match("Blink_L"), Some((Eyelid::BlinkLeft, 1)));
    assert_eq!(eyelid_match("vrc.blink"), Some((Eyelid::Blink, 0)));
    assert_eq!(eyelid_match("Wink"), Some((Eyelid::BlinkLeft, 1)));
    assert_eq!(eyelid_match("BlinkHappy"), None);
}

#[test]
fn blender_default_names_are_unassigned() {
    let d = defaults(
        "Avi",
        &derived(model(
            Some(Armature {
                added_bones: Default::default(),
                name: "Armature".into(),
                bones: vec![
                    bone("Bone", None, [0.0; 3]),
                    bone("Bone.001", Some("Bone"), [0.0; 3]),
                ],
            }),
            vec![mesh("Cube", &["Key 1", "Key 2", "_on"])],
        )),
    );
    for k in ["Key 1", "Key 2", "_on"] {
        assert_eq!(purpose(&d, "Cube", k), &ShapeKeyPurpose::Unassigned, "{k}");
    }
    assert_eq!(d.setup.face_mesh, None);
    assert!(d.config.physbones.chains.is_empty());
    let c = codes_of(&d);
    for code in [
        codes::NO_VISEMES,
        codes::NO_PHYSBONES,
        codes::NO_EYE_BONES,
        codes::NO_VIEW_POSITION,
    ] {
        assert!(c.contains(&code), "{code} in {c:?}");
    }
}

#[test]
fn guesses_chains_from_bone_names() {
    let a = rig(&[
        ("Hair_Root", "Head"),
        ("HairFront_1", "Hair_Root"),
        ("HairFront_2", "HairFront_1"),
        ("J_Sec_Hair1_01", "Head"),
        ("Ear_L", "Head"),
        ("Ear_L_end", "Ear_L"),
        ("Earring_L", "Head"),
        ("Tail", "Hips"),
        ("Tail.001", "Tail"),
        ("Skirt_Front", "Hips"),
        ("Breast_L", "Chest"),
        ("Breast_R", "Chest"),
        ("尻尾", "Hips"),
        ("Ribbon", "Head"),
    ]);
    let d = defaults("Avi", &derived(model(Some(a), Vec::new())));
    let chains: Vec<(&str, ChainKind)> = d
        .config
        .physbones
        .chains
        .iter()
        .map(|c| (c.root_bone.as_str(), c.kind))
        .collect();
    assert_eq!(
        chains,
        [
            ("Hair_Root", ChainKind::Hair),
            ("J_Sec_Hair1_01", ChainKind::Hair),
            ("Ear_L", ChainKind::Ear),
            ("Tail", ChainKind::Tail),
            ("Skirt_Front", ChainKind::Skirt),
            ("Breast_L", ChainKind::Breast),
            ("Breast_R", ChainKind::Breast),
            ("尻尾", ChainKind::Tail),
        ]
    );
    for c in &d.config.physbones.chains {
        assert_eq!(c.origin, ChainOrigin::Guessed);
        assert_eq!(c.settings, preset(c.kind));
    }
    assert!(d.config.physbones.colliders.is_empty());
    let w = d
        .warnings
        .iter()
        .find(|w| w.code == codes::PHYSBONES_GUESSED)
        .unwrap();
    assert_eq!(w.args["count"], "8");
}

/// Bones an additional model added whose names say nothing take the kind their file's name says (task 055); a
/// named bone keeps its own, the main model's bones never look at a file.
#[test]
fn added_bones_take_the_kind_of_their_file() {
    let mut a = rig(&[
        ("Wolftail.01", "Hips"),
        ("Wolftail.02", "Wolftail.01"),
        ("Pocket", "LeftUpperLeg"),
        ("Hair_Root", "Head"),
        ("Bone.001", "Hair_Root"),
        ("Strap", "Chest"),
    ]);
    for (bone, file) in [
        ("Wolftail.01", "/m/Wolf-tail.fbx"),
        ("Wolftail.02", "/m/Wolf-tail.fbx"),
        ("Pocket", "/m/KB Clothing.fbx"),
        ("Hair_Root", "/m/Tail.fbx"),
        ("Bone.001", "/m/Tail.fbx"),
    ] {
        a.added_bones.insert(bone.into(), file.into());
    }
    let d = defaults("Avi", &derived(model(Some(a), Vec::new())));
    let chains: Vec<(&str, ChainKind)> = d
        .config
        .physbones
        .chains
        .iter()
        .map(|c| (c.root_bone.as_str(), c.kind))
        .collect();
    assert_eq!(
        chains,
        [
            ("Wolftail.01", ChainKind::Tail),
            ("Hair_Root", ChainKind::Hair)
        ]
    );
}

#[test]
fn human_bones_are_never_chain_roots() {
    // A "Breast" bone that the humanoid mapping doesn't use stays a chain; the mapped "Chest" never is one.
    assert_eq!(chain_kind("Chest"), None);
    assert_eq!(chain_kind("UpperChest"), None);
    assert_eq!(chain_kind("Earring"), None);
    assert_eq!(chain_kind("Ponytail.002"), Some(ChainKind::Hair));
    assert_eq!(chain_kind("SkirtBack"), Some(ChainKind::Skirt));
    assert_eq!(chain_kind("後ろ髪1"), Some(ChainKind::Hair));
}

#[test]
fn unity_project_physbones_win() {
    let a = rig(&[("Hair_Root", "Head"), ("Tail", "Hips")]);
    let settings = PhysBoneSettings {
        pull: 0.9,
        ..PhysBoneSettings::default()
    };
    let chain = |root: &str, settings: &PhysBoneSettings| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: Vec::new(),
        kind: ChainKind::Custom,
        origin: ChainOrigin::UnityProject,
        settings: settings.clone(),
        colliders: Vec::new(),
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    let mut d = derived(model(Some(a), Vec::new()));
    d.unity_project = Some(UnityProjectData {
        avatar: Some(UnityAvatar {
            file: "Assets/Avi.prefab".into(),
            physbones: PhysBoneConfig {
                chains: vec![
                    chain("Tail", &crate::rules::preset(ChainKind::Tail)),
                    chain("Missing", &settings),
                    chain("Hair_Root", &settings),
                ],
                colliders: Vec::new(),
            },
            ..UnityAvatar::default()
        }),
        ..UnityProjectData::default()
    });
    let out = defaults("Avi", &d);
    let chains: Vec<(&str, ChainKind)> = out
        .config
        .physbones
        .chains
        .iter()
        .map(|c| (c.root_bone.as_str(), c.kind))
        .collect();
    // the name's kind while the values are its preset's, else Custom (task 110)
    assert_eq!(
        chains,
        [("Tail", ChainKind::Tail), ("Hair_Root", ChainKind::Custom)]
    );
    assert!(
        out.config
            .physbones
            .chains
            .iter()
            .all(|c| c.origin == ChainOrigin::UnityProject)
    );
    // the values are the project's, untouched
    assert_eq!(out.config.physbones.chains[1].settings, settings);
    assert_eq!(
        out.config.physbones.chains[0].settings,
        crate::rules::preset(ChainKind::Tail)
    );
    let c = codes_of(&out);
    assert!(c.contains(&codes::PHYSBONES_FROM_UNITY));
    assert!(c.contains(&codes::PHYSBONE_UNKNOWN_BONE));
    assert!(!c.contains(&codes::PHYSBONES_GUESSED));

    // A project without a matched avatar: chains are guessed.
    d.unity_project.as_mut().unwrap().avatar = None;
    let out = defaults("Avi", &d);
    assert!(
        out.config
            .physbones
            .chains
            .iter()
            .all(|c| c.origin == ChainOrigin::Guessed)
    );
    assert_eq!(out.config.physbones.chains.len(), 2);
}

#[test]
fn eye_bones_and_view_position() {
    let d = defaults("Avi", &derived(model(Some(rig(&[])), Vec::new())));
    assert_eq!(d.setup.head.as_deref(), Some("Head"));
    assert_eq!(d.setup.eye_left.as_deref(), Some("LeftEye"));
    assert_eq!(d.setup.eye_right.as_deref(), Some("RightEye"));
    assert_eq!(d.setup.view_source, Some(ViewSource::Eyes));
    let v = d.setup.view_position.unwrap();
    assert!(v[0].abs() < 1e-6);
    assert!((v[2] - 1.5).abs() < 1e-6);
    assert!(v[1] < -0.05, "in front of the eyes: {v:?}");
    assert!(!codes_of(&d).contains(&codes::NO_EYE_BONES));

    // Without eye bones: from the head.
    let mut a = rig(&[]);
    a.bones.retain(|b| !b.name.ends_with("Eye"));
    let d = defaults("Avi", &derived(model(Some(a), Vec::new())));
    assert_eq!(d.setup.eye_left, None);
    assert_eq!(d.setup.view_source, Some(ViewSource::Head));
    let v = d.setup.view_position.unwrap();
    assert!(v[2] > 1.45 && v[1] < 0.0, "{v:?}");
    let c = codes_of(&d);
    assert!(c.contains(&codes::NO_EYE_BONES) && c.contains(&codes::VIEW_FROM_HEAD));
}

#[test]
fn no_model_gives_an_empty_config() {
    let d = defaults("Avi", &DerivedData::default());
    assert!(d.config.shape_keys.is_empty());
    assert!(d.config.physbones.chains.is_empty());
    assert_eq!(d.setup, AvatarSetup::default());
    // The result is a valid avatar.json.
    let json = d.config.to_json();
    assert_eq!(
        crate::config::AvatarConfig::from_json(&json).unwrap(),
        d.config
    );
}

#[test]
fn warning_keys_are_translated() {
    let ftl = include_str!("../../../../locales/en/rules.ftl");
    for key in codes::ALL {
        assert!(
            ftl.lines().any(|l| l.starts_with(&format!("{key} ="))),
            "{key} missing from locales/en/rules.ftl"
        );
    }
}

/// Face tracking keys (ARKit, Unified Expressions) get the Resonite expression that drives them, on any mesh;
/// ARKit / Unified Expressions blink keys are the eyelids; plain names stay unassigned.
#[test]
fn face_tracking_names() {
    use crate::config::FaceExpression as F;
    let d = defaults(
        "Avatar",
        &derived(model(
            Some(rig(&[])),
            vec![
                mesh(
                    "Face",
                    &[
                        "vrc.v_aa",
                        "jawOpen",
                        "mouthSmileLeft",
                        "MouthCornerPullRight",
                        "noseSneer_L",
                        "eyeBlinkLeft",
                        "EyeClosedRight",
                        "browInnerUp",
                        "Smile",
                        "TongueOut_on",
                    ],
                ),
                mesh("Teeth", &["tongueOut"]),
            ],
        )),
    );
    let e = |expression| ShapeKeyPurpose::Expression { expression };
    assert_eq!(purpose(&d, "Face", "jawOpen"), &e(F::JawOpen));
    assert_eq!(purpose(&d, "Face", "mouthSmileLeft"), &e(F::SmileLeft));
    assert_eq!(
        purpose(&d, "Face", "MouthCornerPullRight"),
        &e(F::SmileRight)
    );
    assert_eq!(purpose(&d, "Face", "noseSneer_L"), &e(F::NoseWrinkleLeft));
    assert_eq!(purpose(&d, "Teeth", "tongueOut"), &e(F::TongueOut));
    assert_eq!(
        purpose(&d, "Face", "eyeBlinkLeft"),
        &ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::BlinkLeft
        }
    );
    assert_eq!(
        purpose(&d, "Face", "EyeClosedRight"),
        &ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::BlinkRight
        }
    );
    // no Resonite expression for the brows; a plain name is no face tracking key; a toggle suffix wins
    assert_eq!(
        purpose(&d, "Face", "browInnerUp"),
        &ShapeKeyPurpose::Unassigned
    );
    assert_eq!(purpose(&d, "Face", "Smile"), &ShapeKeyPurpose::Unassigned);
    assert_eq!(
        purpose(&d, "Face", "TongueOut_on"),
        &ShapeKeyPurpose::Toggle
    );
}
