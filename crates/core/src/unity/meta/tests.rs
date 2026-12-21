//! Tests of the `.meta` importer settings. The full output of a few cases is pinned in `testdata/`
//! (`UPDATE_META=1 cargo test -p avipack-core meta` rewrites them); the structure is also checked by parsing it
//! as YAML.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_yaml::Value;

use super::*;
use crate::config::{TextureOutput, TextureQuality};
use crate::derived::{Armature, Bone, ModelData, ModelKind, Severity, TextureRole, Warning};
use crate::unity::{AvatarPackage, Meta, read_package};

fn armature(bones: &[(&str, Option<&str>)]) -> Armature {
    Armature {
        added_bones: Default::default(),
        name: "Armature".into(),
        bones: bones
            .iter()
            .map(|(n, p)| Bone {
                name: (*n).into(),
                parent: p.map(Into::into),
                head: [0.0; 3],
                axes: None,
            })
            .collect(),
    }
}

/// Bones as `(name, parent)` with `{s}` replaced by each side's text, in order.
fn sided(out: &mut Vec<(String, Option<String>)>, sides: [&str; 2], bones: &[(&str, &str)]) {
    for s in sides {
        for (n, p) in bones {
            out.push((n.replace("{s}", s), Some(p.replace("{s}", s))));
        }
    }
}

fn build(bones: Vec<(String, Option<String>)>) -> Armature {
    let refs: Vec<(&str, Option<&str>)> = bones
        .iter()
        .map(|(n, p)| (n.as_str(), p.as_deref()))
        .collect();
    armature(&refs)
}

/// A Mixamo rig (`mixamorig:` prefix, `Spine`/`Spine1`/`Spine2`, `UpLeg`/`Leg`, fingers 1-4 with 4 the tip).
fn mixamo() -> Armature {
    let mut b: Vec<(String, Option<String>)> = vec![("mixamorig:Hips".into(), None)];
    for (n, p) in [
        ("Spine", "Hips"),
        ("Spine1", "Spine"),
        ("Spine2", "Spine1"),
        ("Neck", "Spine2"),
        ("Head", "Neck"),
        ("HeadTop_End", "Head"),
        ("LeftEye", "Head"),
        ("RightEye", "Head"),
    ] {
        b.push((format!("mixamorig:{n}"), Some(format!("mixamorig:{p}"))));
    }
    let mut limbs = Vec::new();
    sided(
        &mut limbs,
        ["Left", "Right"],
        &[
            ("{s}Shoulder", "Spine2"),
            ("{s}Arm", "{s}Shoulder"),
            ("{s}ForeArm", "{s}Arm"),
            ("{s}Hand", "{s}ForeArm"),
            ("{s}HandThumb1", "{s}Hand"),
            ("{s}HandThumb2", "{s}HandThumb1"),
            ("{s}HandThumb3", "{s}HandThumb2"),
            ("{s}HandThumb4", "{s}HandThumb3"),
            ("{s}HandIndex1", "{s}Hand"),
            ("{s}HandIndex2", "{s}HandIndex1"),
            ("{s}HandIndex3", "{s}HandIndex2"),
            ("{s}HandIndex4", "{s}HandIndex3"),
            ("{s}UpLeg", "Hips"),
            ("{s}Leg", "{s}UpLeg"),
            ("{s}Foot", "{s}Leg"),
            ("{s}ToeBase", "{s}Foot"),
            ("{s}Toe_End", "{s}ToeBase"),
        ],
    );
    for (n, p) in limbs {
        b.push((
            format!("mixamorig:{n}"),
            Some(format!("mixamorig:{}", p.unwrap())),
        ));
    }
    build(b)
}

/// An MMD / Cats style rig (`Left leg` is the upper leg, `Thumb0_L` the proximal thumb, `Upper Chest`).
fn cats() -> Armature {
    let mut b: Vec<(String, Option<String>)> = vec![("Hips".into(), None)];
    for (n, p) in [
        ("Spine", "Hips"),
        ("Chest", "Spine"),
        ("Upper Chest", "Chest"),
        ("Neck", "Upper Chest"),
        ("Head", "Neck"),
    ] {
        b.push((n.into(), Some(p.into())));
    }
    sided(
        &mut b,
        ["L", "R"],
        &[("Eye_{s}", "Head"), ("Thumb0_{s}", "{s}_wrist")],
    );
    let mut limbs = Vec::new();
    sided(
        &mut limbs,
        ["Left", "Right"],
        &[
            ("{s} shoulder", "Upper Chest"),
            ("{s} arm", "{s} shoulder"),
            ("{s} elbow", "{s} arm"),
            ("{s} wrist", "{s} elbow"),
            ("{s} leg", "Hips"),
            ("{s} knee", "{s} leg"),
            ("{s} ankle", "{s} knee"),
            ("{s} toe", "{s} ankle"),
        ],
    );
    b.extend(limbs);
    // The thumbs hang below the wrists (named with the other side style).
    for side in ["L", "R"] {
        let wrist = if side == "L" {
            "Left wrist"
        } else {
            "Right wrist"
        };
        for (n, p) in b.iter_mut() {
            if *n == format!("Thumb0_{side}") {
                *p = Some(wrist.into());
            }
        }
        b.push((format!("Thumb1_{side}"), Some(format!("Thumb0_{side}"))));
        b.push((format!("Thumb2_{side}"), Some(format!("Thumb1_{side}"))));
    }
    build(b)
}

/// A VRoid / VRM rig.
fn vroid() -> Armature {
    let mut b: Vec<(String, Option<String>)> = vec![("Root".into(), None)];
    for (n, p) in [
        ("J_Bip_C_Hips", "Root"),
        ("J_Bip_C_Spine", "J_Bip_C_Hips"),
        ("J_Bip_C_Chest", "J_Bip_C_Spine"),
        ("J_Bip_C_UpperChest", "J_Bip_C_Chest"),
        ("J_Bip_C_Neck", "J_Bip_C_UpperChest"),
        ("J_Bip_C_Head", "J_Bip_C_Neck"),
    ] {
        b.push((n.into(), Some(p.into())));
    }
    sided(
        &mut b,
        ["L", "R"],
        &[
            ("J_Adj_{s}_FaceEye", "J_Bip_C_Head"),
            ("J_Bip_{s}_Shoulder", "J_Bip_C_UpperChest"),
            ("J_Bip_{s}_UpperArm", "J_Bip_{s}_Shoulder"),
            ("J_Bip_{s}_LowerArm", "J_Bip_{s}_UpperArm"),
            ("J_Bip_{s}_Hand", "J_Bip_{s}_LowerArm"),
            ("J_Bip_{s}_Little1", "J_Bip_{s}_Hand"),
            ("J_Bip_{s}_Little2", "J_Bip_{s}_Little1"),
            ("J_Bip_{s}_Little3", "J_Bip_{s}_Little2"),
            ("J_Bip_{s}_UpperLeg", "J_Bip_C_Hips"),
            ("J_Bip_{s}_LowerLeg", "J_Bip_{s}_UpperLeg"),
            ("J_Bip_{s}_Foot", "J_Bip_{s}_LowerLeg"),
            ("J_Bip_{s}_ToeBase", "J_Bip_{s}_Foot"),
        ],
    );
    build(b)
}

fn mapped(a: &Armature) -> BTreeMap<String, String> {
    let (map, warnings) = map_humanoid(a);
    let map = map.unwrap_or_else(|| panic!("not mapped: {warnings:#?}"));
    map.iter()
        .map(|(h, b)| (h.unity_name(), b.to_owned()))
        .collect()
}

fn codes(w: &[Warning]) -> Vec<(&str, Severity)> {
    // the fixtures' partial hands (Resonite can't pose them) have their own test
    w.iter()
        .filter(|w| w.code != "warn-humanoid-hand-not-posed")
        .map(|w| (w.code.as_str(), w.severity))
        .collect()
}

#[test]
fn maps_mixamo() {
    let m = mapped(&mixamo());
    let get = |h: &str| m.get(h).map(|s| s.trim_start_matches("mixamorig:"));
    assert_eq!(get("Hips"), Some("Hips"));
    assert_eq!(get("Spine"), Some("Spine"));
    assert_eq!(get("Chest"), Some("Spine1"));
    assert_eq!(get("UpperChest"), Some("Spine2"));
    assert_eq!(get("LeftUpperLeg"), Some("LeftUpLeg"));
    assert_eq!(get("LeftLowerLeg"), Some("LeftLeg"));
    assert_eq!(get("RightUpperArm"), Some("RightArm"));
    assert_eq!(get("RightLowerArm"), Some("RightForeArm"));
    assert_eq!(get("LeftToes"), Some("LeftToeBase"));
    assert_eq!(get("RightEye"), Some("RightEye"));
    assert_eq!(get("Left Thumb Proximal"), Some("LeftHandThumb1"));
    assert_eq!(get("Left Thumb Distal"), Some("LeftHandThumb3"));
    assert_eq!(get("Right Index Intermediate"), Some("RightHandIndex2"));
    assert!(
        !m.values()
            .any(|b| b.ends_with("Thumb4") || b.ends_with("End"))
    );
    assert_eq!(m.len(), 6 + 2 * 15);
}

#[test]
fn maps_cats() {
    let m = mapped(&cats());
    let get = |h: &str| m.get(h).map(String::as_str);
    assert_eq!(get("UpperChest"), Some("Upper Chest"));
    assert_eq!(get("LeftUpperLeg"), Some("Left leg"));
    assert_eq!(get("LeftLowerLeg"), Some("Left knee"));
    assert_eq!(get("LeftFoot"), Some("Left ankle"));
    assert_eq!(get("RightLowerArm"), Some("Right elbow"));
    assert_eq!(get("RightHand"), Some("Right wrist"));
    assert_eq!(get("LeftEye"), Some("Eye_L"));
    assert_eq!(get("Right Thumb Proximal"), Some("Thumb0_R"));
    assert_eq!(get("Right Thumb Distal"), Some("Thumb2_R"));
}

#[test]
fn maps_vroid() {
    let m = mapped(&vroid());
    let get = |h: &str| m.get(h).map(String::as_str);
    assert_eq!(get("Hips"), Some("J_Bip_C_Hips"));
    assert_eq!(get("UpperChest"), Some("J_Bip_C_UpperChest"));
    assert_eq!(get("LeftEye"), Some("J_Adj_L_FaceEye"));
    assert_eq!(get("RightShoulder"), Some("J_Bip_R_Shoulder"));
    assert_eq!(get("Left Little Intermediate"), Some("J_Bip_L_Little2"));
    assert!(!m.values().any(|b| b == "Root"));
}

#[test]
fn missing_bone_leaves_the_rig_unmapped() {
    let mut a = mixamo();
    a.bones.retain(|b| b.name != "mixamorig:LeftForeArm");
    for b in &mut a.bones {
        if b.name == "mixamorig:LeftHand" {
            b.parent = Some("mixamorig:LeftArm".into());
        }
    }
    let (map, w) = map_humanoid(&a);
    assert!(map.is_none());
    assert_eq!(
        codes(&w),
        [
            ("warn-humanoid-missing-bone", Severity::Warning),
            ("warn-humanoid-not-mapped", Severity::Warning)
        ]
    );
    assert_eq!(w[0].args["bone"], "LeftLowerArm");
    assert_eq!(w[1].args["armature"], "Armature");
}

#[test]
fn ambiguous_required_bone_is_not_guessed() {
    let mut a = cats();
    a.bones.push(Bone {
        name: "Head.001".into(),
        parent: Some("Neck".into()),
        head: [0.0; 3],
        axes: None,
    });
    a.bones.push(Bone {
        name: "head".into(),
        parent: Some("Neck".into()),
        head: [0.0; 3],
        axes: None,
    });
    let (map, w) = map_humanoid(&a);
    assert!(map.is_none());
    let amb = w
        .iter()
        .find(|w| w.code == "warn-humanoid-ambiguous-bone")
        .unwrap();
    assert_eq!(amb.args["bone"], "Head");
    assert_eq!(amb.args["names"], "Head, head");
    // The eyes below the head are not reported as missing: only required bones are.
    assert!(!w.iter().any(|w| w.code == "warn-humanoid-missing-bone"));
}

#[test]
fn optional_problems_only_drop_the_bone() {
    let mut a = cats();
    // An eye outside the head: dropped with an info warning, the rest still maps.
    for b in &mut a.bones {
        if b.name == "Eye_L" {
            b.parent = Some("Hips".into());
        }
    }
    let (map, w) = map_humanoid(&a);
    let map = map.expect("still humanoid");
    assert_eq!(map.get(HumanBone::Limb(Side::Left, Limb::Eye)), None);
    assert_eq!(
        map.get(HumanBone::Limb(Side::Right, Limb::Eye)),
        Some("Eye_R")
    );
    assert_eq!(codes(&w), [("warn-humanoid-wrong-parent", Severity::Info)]);
    assert_eq!(w[0].args["bone"], "LeftEye");
    assert_eq!(w[0].args["name"], "Eye_L");
    assert_eq!(w[0].args["parent"], "Head");
}

#[test]
fn wrong_parent_of_a_required_bone() {
    let mut a = cats();
    for b in &mut a.bones {
        if b.name == "Right knee" {
            b.parent = Some("Hips".into());
        }
    }
    let (map, w) = map_humanoid(&a);
    assert!(map.is_none());
    assert_eq!(w[0].code, "warn-humanoid-wrong-parent");
    assert_eq!(w[0].args["bone"], "RightLowerLeg");
    assert_eq!(w[0].args["parent"], "RightUpperLeg");
}

fn model(armature: Option<Armature>) -> ModelData {
    ModelData {
        glb: None,
        kind: ModelKind::Blend,
        armature,
        meshes: Vec::new(),
        materials: Vec::new(),
        skipped_objects: Vec::new(),
        collections: Vec::new(),
    }
}

fn yaml(meta: &Meta) -> Value {
    let Meta::Importer(body) = meta else {
        panic!("no importer settings")
    };
    serde_yaml::from_str(body).unwrap_or_else(|e| panic!("not YAML: {e}\n{body}"))
}

fn body(meta: &Meta) -> &str {
    match meta {
        Meta::Importer(b) => b,
        Meta::Default => panic!("no importer settings"),
    }
}

/// Compares `text` with `testdata/<name>`, or rewrites it with `UPDATE_META=1`.
fn golden(name: &str, text: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/unity/meta/testdata")
        .join(name);
    if std::env::var_os("UPDATE_META").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{} missing, run with UPDATE_META=1", path.display()))
        .replace("\r\n", "\n");
    assert!(
        expected == text,
        "{name} changed; check the diff and run with UPDATE_META=1\n{text}"
    );
}

#[test]
fn humanoid_model_meta() {
    let (import, warnings) = ModelImport::for_model(&model(Some(mixamo())));
    // the fixture's hands have a thumb and an index finger only: Resonite can't pose them
    assert!(
        warnings
            .iter()
            .all(|w| w.code == "warn-humanoid-hand-not-posed"),
        "{warnings:#?}"
    );
    assert!(matches!(import.rig, Rig::Humanoid(_)));
    let meta = model_meta(&import);
    golden("humanoid.fbx.meta", body(&meta));

    let y = yaml(&meta);
    let m = &y["ModelImporter"];
    assert_eq!(m["serializedVersion"], 22200);
    assert_eq!(m["animationType"], 3);
    assert_eq!(m["avatarSetup"], 1);
    assert_eq!(m["materials"]["materialImportMode"], 0);
    assert_eq!(m["meshes"]["importBlendShapes"], 1);
    assert_eq!(m["meshes"]["globalScale"], 1);
    assert_eq!(m["meshes"]["useFileScale"], 1);
    assert_eq!(m["meshes"]["fileIdsGeneration"], 1);
    assert_eq!(m["animations"]["isReadable"], 1);
    assert_eq!(m["importAnimation"], 0);
    assert_eq!(m["userData"], Value::Null);
    let human = m["humanDescription"]["human"].as_sequence().unwrap();
    let pairs: BTreeMap<&str, &str> = human
        .iter()
        .map(|h| {
            (
                h["humanName"].as_str().unwrap(),
                h["boneName"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(pairs.len(), human.len());
    // `:` in a bone name is quoted and reads back as the same name.
    assert_eq!(pairs["Hips"], "mixamorig:Hips");
    assert_eq!(pairs["Left Thumb Proximal"], "mixamorig:LeftHandThumb1");
    assert!(human.iter().all(|h| h["limit"]["modified"] == 0));
}

#[test]
fn generic_and_no_rig() {
    let mut a = cats();
    a.bones.retain(|b| b.name != "Hips");
    let (import, w) = ModelImport::for_model(&model(Some(a)));
    assert_eq!(import.rig, Rig::Generic);
    assert!(!w.is_empty());
    let y = yaml(&model_meta(&import));
    assert_eq!(y["ModelImporter"]["animationType"], 2);
    assert_eq!(y["ModelImporter"]["avatarSetup"], 1);
    assert_eq!(
        y["ModelImporter"]["humanDescription"]["human"],
        Value::Sequence(vec![])
    );

    let (import, w) = ModelImport::for_model(&model(None));
    assert_eq!(import.rig, Rig::None);
    assert_eq!(codes(&w), [("warn-model-no-armature", Severity::Warning)]);
    let meta = model_meta(&import);
    golden("no-rig.fbx.meta", body(&meta));
    assert_eq!(yaml(&meta)["ModelImporter"]["animationType"], 0);
}

/// The texture output of a project saved before task 129 (no `compression`, no `format`): the legacy intent.
fn legacy_output() -> TextureOutput {
    serde_json::from_str("{}").unwrap()
}

#[test]
fn texture_metas() {
    // an old project's settings give the `.meta` of before task 129 (the golden files)
    let out = legacy_output();
    assert_eq!(out.compression, TextureQuality::CompressedAsBefore);
    let base = TextureImport::new(TextureRole::BaseColor, "Body_BaseMap.png", &out, true);
    assert_eq!(
        base,
        TextureImport {
            kind: TextureKind::Color,
            max_size: 2048,
            alpha_is_transparency: true,
            format: crate::textures::size::unity_format(
                TextureQuality::CompressedAsBefore,
                false,
                crate::textures::size::TextureUse::Color { alpha: true },
            ),
            android_max_size: None,
        }
    );
    let normal = TextureImport::new(TextureRole::NormalDirectX, "Body_Normal.png", &out, true);
    assert_eq!(normal.kind, TextureKind::Normal);
    assert!(!normal.alpha_is_transparency);
    let mask = TextureImport::new(TextureRole::MetallicSmoothness, "Body_RnS.png", &out, true);
    assert_eq!(mask.kind, TextureKind::Data);
    assert!(!mask.alpha_is_transparency);

    let base_meta = texture_meta(&base);
    golden("basemap.png.meta", body(&base_meta));
    golden("normal.png.meta", body(&texture_meta(&normal)));

    for (t, srgb, ty, alpha) in [(base, 1, 0, 1), (normal, 0, 1, 0), (mask, 0, 0, 0)] {
        let y = yaml(&texture_meta(&t));
        let ti = &y["TextureImporter"];
        assert_eq!(ti["serializedVersion"], 12);
        assert_eq!(ti["mipmaps"]["sRGBTexture"], srgb);
        assert_eq!(ti["textureType"], ty);
        assert_eq!(ti["alphaIsTransparency"], alpha);
        assert_eq!(ti["maxTextureSize"], 2048);
        assert_eq!(ti["streamingMipmaps"], 1);
        assert_eq!(ti["isReadable"], 0);
        let p = &ti["platformSettings"][0];
        assert_eq!(p["buildTarget"], "DefaultTexturePlatform");
        assert_eq!(p["maxTextureSize"], 2048);
        assert_eq!(p["textureCompression"], 1);
        assert_eq!(p["crunchedCompression"], 0);
    }
}

#[test]
fn android_override_for_quest() {
    let mut out = legacy_output();
    let base = TextureImport::new(TextureRole::BaseColor, "Body_BaseMap.png", &out, true);
    // no override without Quest variants
    let y = yaml(&texture_meta(&base));
    assert_eq!(
        y["TextureImporter"]["platformSettings"]
            .as_sequence()
            .unwrap()
            .len(),
        1
    );
    let quest = base.with_android(&out);
    assert_eq!(quest.android_max_size, Some(1024));
    let y = yaml(&texture_meta(&quest));
    let ti = &y["TextureImporter"];
    // the default platform is unchanged (PC keeps its size)
    assert_eq!(ti["maxTextureSize"], 2048);
    assert_eq!(
        ti["platformSettings"][0]["buildTarget"],
        "DefaultTexturePlatform"
    );
    assert_eq!(ti["platformSettings"][0]["maxTextureSize"], 2048);
    let a = &ti["platformSettings"][1];
    assert_eq!(a["serializedVersion"], 3);
    assert_eq!(a["buildTarget"], "Android");
    assert_eq!(a["maxTextureSize"], 1024);
    assert_eq!(a["overridden"], 1);
    assert_eq!(a["textureFormat"], 50);
    assert_eq!(a["textureCompression"], 1);
    assert_eq!(a["crunchedCompression"], 0);
    assert!(ti["spriteSheet"].is_mapping());
    // never above the texture's own max size; rounded down to a Unity size
    out.max_size_per_texture.insert("small.png".into(), 256);
    let small = TextureImport::new(TextureRole::Mask, "small.png", &out, false).with_android(&out);
    assert_eq!(small.android_max_size, Some(256));
    out.quest_max_size = 700;
    assert_eq!(android_max_size(&out, 2048), 512);
    out.quest_max_size = 1;
    assert_eq!(android_max_size(&out, 2048), 32);
}

#[test]
fn max_sizes() {
    let mut out = TextureOutput {
        max_size: 1000,
        ..Default::default()
    };
    out.max_size_per_texture.insert("big.png".into(), 4096);
    let t = TextureImport::new(TextureRole::Mask, "big.png", &out, false);
    let y = yaml(&texture_meta(&t));
    assert_eq!(y["TextureImporter"]["maxTextureSize"], 4096);
    assert_eq!(
        y["TextureImporter"]["platformSettings"][0]["maxTextureSize"],
        4096
    );
    assert_eq!(
        y["TextureImporter"]["platformSettings"][0]["textureCompression"],
        1
    );
}

#[test]
fn legacy_formats_set_the_compression() {
    let out: TextureOutput = serde_json::from_str(
        r#"{"format": "highQuality", "formatPerTexture": {"raw.png": "uncompressed"}}"#,
    )
    .unwrap();
    let compression = |file: &str| {
        let t = TextureImport::new(TextureRole::BaseColor, file, &out, false).with_android(&out);
        let y = yaml(&texture_meta(&t));
        let p = &y["TextureImporter"]["platformSettings"];
        // no Standalone override; Android stays ASTC 6x6, normal quality
        assert_eq!(p.as_sequence().unwrap().len(), 2);
        assert_eq!(p[1]["buildTarget"], "Android");
        assert_eq!(p[1]["textureCompression"], 1);
        p[0]["textureCompression"].as_u64().unwrap()
    };
    assert_eq!(compression("a.png"), 2);
    assert_eq!(compression("raw.png"), 0);
}

/// The default platform entry and the `Standalone` override (`None` without one) of a texture's `.meta`.
fn standalone(t: &TextureImport) -> (Value, Option<Value>) {
    let y = yaml(&texture_meta(t));
    let p = y["TextureImporter"]["platformSettings"]
        .as_sequence()
        .unwrap()
        .clone();
    let s = p.iter().find(|e| e["buildTarget"] == "Standalone").cloned();
    (p[0].clone(), s)
}

#[test]
fn intents_force_the_format_through_a_standalone_override() {
    let mut out = TextureOutput::default();
    out.compression_per_texture
        .insert("hq.png".into(), TextureQuality::HighQuality);
    out.compression_per_texture
        .insert("raw.png".into(), TextureQuality::Uncompressed);
    out.compression_per_texture
        .insert("small.png".into(), TextureQuality::Small);
    let check = |role, file: &str, alpha, code: u64, compression: u64, crunched: u64| {
        let t = TextureImport::new(role, file, &out, alpha);
        let (default, s) = standalone(&t);
        // the default platform keeps the settings of before
        assert_eq!(default["textureFormat"], -1, "{file}");
        assert_eq!(default["textureCompression"], compression, "{file}");
        assert_eq!(default["overridden"], 0);
        let s = s.expect("a Standalone override");
        assert_eq!(s["serializedVersion"], 3);
        assert_eq!(s["overridden"], 1);
        assert_eq!(s["maxTextureSize"], 2048);
        assert_eq!(s["textureFormat"], code, "{file} {role:?}");
        assert_eq!(s["textureCompression"], compression);
        assert_eq!(s["crunchedCompression"], crunched, "{file}");
    };
    // Auto by role
    check(TextureRole::BaseColor, "a.png", false, 10, 1, 0);
    check(TextureRole::BaseColor, "a.png", true, 12, 1, 0);
    check(TextureRole::Normal, "a.png", false, 12, 1, 0);
    check(TextureRole::Occlusion, "a.png", false, 26, 1, 0);
    check(TextureRole::MetallicSmoothness, "a.png", false, 10, 1, 0);
    check(TextureRole::MetallicSmoothness, "a.png", true, 12, 1, 0);
    check(TextureRole::Emission, "a.png", false, 10, 1, 0);
    // high quality: BC7, BC5 for normal maps
    check(TextureRole::BaseColor, "hq.png", false, 25, 2, 0);
    check(TextureRole::Normal, "hq.png", false, 27, 2, 0);
    // Small: crunched
    check(TextureRole::BaseColor, "small.png", false, 28, 1, 1);
    check(TextureRole::BaseColor, "small.png", true, 29, 1, 1);
    check(TextureRole::Occlusion, "small.png", false, 26, 1, 0);
    // uncompressed: no override, as before
    let raw = TextureImport::new(TextureRole::BaseColor, "raw.png", &out, false);
    let (default, s) = standalone(&raw);
    assert!(s.is_none());
    assert_eq!(default["textureCompression"], 0);
    // the crunch option for all
    let mut crunch = out.clone();
    crunch.crunch = true;
    let t = TextureImport::new(TextureRole::Normal, "a.png", &crunch, false);
    assert_eq!(standalone(&t).1.unwrap()["textureFormat"], 29);
    let t = TextureImport::new(TextureRole::BaseColor, "hq.png", &crunch, false);
    assert_eq!(standalone(&t).1.unwrap()["textureFormat"], 25);
    // with Quest variants: default, Standalone, Android
    let quest = TextureImport::new(TextureRole::BaseColor, "a.png", &out, false).with_android(&out);
    let y = yaml(&texture_meta(&quest));
    let p = y["TextureImporter"]["platformSettings"]
        .as_sequence()
        .unwrap();
    let targets: Vec<&str> = p
        .iter()
        .map(|e| e["buildTarget"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["DefaultTexturePlatform", "Standalone", "Android"]);
    assert_eq!(p[2]["textureFormat"], 50);
}

#[test]
fn metas_in_a_package_keep_their_guids() {
    let (import, _) = ModelImport::for_model(&model(Some(vroid())));
    let mut p = AvatarPackage::new("Example");
    let fbx = p
        .add_asset("Example.fbx", "fbx", model_meta(&import))
        .unwrap();
    let tex = TextureImport::new(
        TextureRole::BaseColor,
        "Body_BaseMap.png",
        &TextureOutput::default(),
        false,
    );
    let png = p
        .add_asset("Textures/Body_BaseMap.png", "png", texture_meta(&tex))
        .unwrap();
    // Pinned with the GUID derivation (guid.rs): reimports overwrite in place.
    assert_eq!(png.to_string(), "127b784413bf59b382cf4759d5c57505");
    assert_eq!(
        fbx,
        crate::unity::UnityGuid::for_avatar_asset("Example", "Example.fbx")
    );

    let entries = read_package(p.to_bytes().unwrap().as_slice()).unwrap();
    for e in entries.iter().filter(|e| !e.is_folder()) {
        let y: Value = serde_yaml::from_str(&e.meta).unwrap();
        assert_eq!(y["fileFormatVersion"], 2);
        assert_eq!(y["guid"].as_str().unwrap(), e.guid.to_string());
        let importer = if e.pathname.ends_with(".fbx") {
            "ModelImporter"
        } else {
            "TextureImporter"
        };
        assert!(y[importer].is_mapping(), "{}", e.meta);
    }
    assert_eq!(MODEL_PREFAB_FILE_ID, 100100000);
    assert_eq!(MODEL_AVATAR_FILE_ID, 9000000);
}

#[test]
fn yaml_strings() {
    for (s, want) in [
        ("Hips", "Hips"),
        ("Left knee", "Left knee"),
        ("J_Bip_C_Hips", "J_Bip_C_Hips"),
        ("DEF-spine.001", "DEF-spine.001"),
        ("mixamorig:Hips", "\"mixamorig:Hips\""),
        ("", "\"\""),
        ("yes", "\"yes\""),
        ("-x", "\"-x\""),
        ("a\"b\\", "\"a\\\"b\\\\\""),
        ("頭", "\"\\u982D\""),
    ] {
        assert_eq!(yaml_str(s), want, "{s:?}");
        let back: String = serde_yaml::from_str(&yaml_str(s)).unwrap();
        assert_eq!(back, s);
    }
}

/// Every warning code these modules emit is in the English translations, with the variables it is given.
#[test]
fn warning_keys_are_translated() {
    let ftl = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../locales/en/unity.ftl"),
    )
    .unwrap();
    let mut seen = BTreeMap::<String, BTreeSet<String>>::new();
    let mut ambiguous = cats();
    ambiguous.bones.push(Bone {
        name: "hip".into(),
        parent: None,
        head: [0.0; 3],
        axes: None,
    });
    ambiguous.bones.push(Bone {
        name: "HIPS".into(),
        parent: None,
        head: [0.0; 3],
        axes: None,
    });
    let mut wrong = cats();
    for b in &mut wrong.bones {
        if b.name == "Head" {
            b.parent = Some("Hips".into());
        }
    }
    let mut missing = cats();
    missing.bones.retain(|b| b.name != "Left ankle");
    // mixamo maps, with hands Resonite can't pose
    for a in [
        None,
        Some(ambiguous),
        Some(wrong),
        Some(missing),
        Some(mixamo()),
    ] {
        for w in ModelImport::for_model(&model(a)).1 {
            seen.entry(w.code).or_default().extend(w.args.into_keys());
        }
    }
    assert_eq!(seen.len(), 6, "{seen:?}");
    for (code, args) in seen {
        let line = ftl
            .lines()
            .find(|l| l.starts_with(&format!("{code} =")))
            .unwrap_or_else(|| panic!("{code} missing from locales/en/unity.ftl"));
        for a in args {
            assert!(
                line.contains(&format!("{{ ${a} }}")),
                "{code}: no {{ ${a} }}"
            );
        }
    }
}

/// Rest pose of the humanoid test model as Unity 2022.3 imported it (task 028): the armature gets -90° about X,
/// bones keep Blender's rest matrices, positions and rotations are mirrored on X.
#[test]
fn rest_pose_in_unity_space() {
    use crate::model::export::{BoneRest, ExportedArmature};
    let up = |x: f32, y: f32, z: f32| {
        [
            [1.0, 0.0, 0.0, x],
            [0.0, 0.0, -1.0, y],
            [0.0, 1.0, 0.0, z],
            [0.0, 0.0, 0.0, 1.0],
        ]
    };
    // A bone turned 90° about Blender's Z (a rotation about the bone's own axis after `up`).
    let (c, s) = (0.0f32, 1.0f32);
    let side = [
        [c, -s, 0.0, 0.3],
        [s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 1.4],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let bone = |name: &str, parent: Option<&str>| Bone {
        name: name.into(),
        parent: parent.map(Into::into),
        head: [0.0; 3],
        axes: None,
    };
    let arm = ExportedArmature {
        name: "Armature".into(),
        bones: vec![
            bone("Hips", None),
            bone("Spine", Some("Hips")),
            bone("Side", None),
        ],
        object: None,
        rest: vec![
            BoneRest {
                name: "Hips".into(),
                matrix: up(0.0, 0.0, 0.95),
            },
            BoneRest {
                name: "Spine".into(),
                matrix: up(0.0, 0.0, 1.05),
            },
            BoneRest {
                name: "Side".into(),
                matrix: side,
            },
        ],
    };
    let sk = rest_pose("Avatar", &arm);
    let names: Vec<_> = sk
        .iter()
        .map(|b| (b.name.as_str(), b.parent.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("Avatar(Clone)", ""),
            ("Armature", "Avatar(Clone)"),
            ("Hips", "Armature"),
            ("Spine", "Hips"),
            ("Side", "Armature")
        ]
    );
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let close = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
    assert!(close(&sk[0].rotation, &[0.0, 0.0, 0.0, 1.0]));
    assert!(close(&sk[1].rotation, &[-h, 0.0, 0.0, h]), "{:?}", sk[1]);
    assert!(close(&sk[2].position, &[0.0, 0.0, 0.95]), "{:?}", sk[2]);
    assert!(close(&sk[2].rotation, &[h, 0.0, 0.0, h]), "{:?}", sk[2]);
    assert!(close(&sk[3].position, &[0.0, 0.1, 0.0]), "{:?}", sk[3]);
    assert!(close(&sk[3].rotation, &[0.0, 0.0, 0.0, 1.0]), "{:?}", sk[3]);
    // mirrored: x position negated, rotation about Z reversed
    assert!(close(&sk[4].position, &[-0.3, 0.0, 1.4]), "{:?}", sk[4]);
    assert!(close(&sk[4].rotation, &[0.0, 0.0, -h, h]), "{:?}", sk[4]);
    assert!(sk.iter().all(|b| close(&b.scale, &[1.0; 3])));

    // In the .meta: the humanoid lists it, a generic rig does not.
    let (import, _) = ModelImport::for_model(&model(Some(mixamo())));
    let y = yaml(&model_meta(&import.clone().with_rest_pose("Avatar", &arm)));
    let skeleton = y["ModelImporter"]["humanDescription"]["skeleton"]
        .as_sequence()
        .unwrap();
    assert_eq!(skeleton.len(), 5);
    assert_eq!(skeleton[0]["name"], "Avatar(Clone)");
    assert_eq!(skeleton[0]["parentName"], Value::Null);
    assert_eq!(skeleton[2]["position"]["z"], 0.95);
    assert_eq!(y["ModelImporter"]["humanDescription"]["armTwist"], 0.5);
    let (generic, _) = ModelImport::for_model(&model(None));
    let y = yaml(&model_meta(&generic.with_rest_pose("Avatar", &arm)));
    assert_eq!(
        y["ModelImporter"]["humanDescription"]["skeleton"],
        Value::Sequence(vec![])
    );
}

/// Fingers named `<finger>-base` -> `<finger>-1` and a three-bone thumb (`Thumb-base`, `Thumb-base.001`,
/// `Thumb-1`; the user's Dergal): mapped by chain from the hand, so the unnumbered first bone is the proximal.
/// Numbers alone took `-1` as the proximal (and the thumb's tip as Resonite's metacarpal): the fingers bent at the
/// wrong joints.
#[test]
fn maps_unnumbered_finger_chains() {
    let mut b: Vec<(String, Option<String>)> = vec![("Hips".into(), None)];
    for (n, p) in [
        ("Spine", "Hips"),
        ("Chest", "Spine"),
        ("Neck", "Chest"),
        ("Head", "Neck"),
    ] {
        b.push((n.into(), Some(p.into())));
    }
    sided(
        &mut b,
        ["L", "R"],
        &[
            ("Shoulder.{s}", "Chest"),
            ("Arm.{s}", "Shoulder.{s}"),
            ("Forearm.{s}", "Arm.{s}"),
            ("Hand.{s}", "Forearm.{s}"),
            ("Thumb-base.{s}", "Hand.{s}"),
            ("Thumb-base.{s}.001", "Thumb-base.{s}"),
            ("Thumb-1.{s}", "Thumb-base.{s}.001"),
            ("Index-finger-base.{s}", "Hand.{s}"),
            ("Index-finger-1.{s}", "Index-finger-base.{s}"),
            ("Middle-finger-base.{s}", "Hand.{s}"),
            ("Middle-finger-1.{s}", "Middle-finger-base.{s}"),
            ("Ring-finger-base.{s}", "Hand.{s}"),
            ("Ring-finger-1.{s}", "Ring-finger-base.{s}"),
            ("Little-finger-base.{s}", "Hand.{s}"),
            ("Little-finger-1.{s}", "Little-finger-base.{s}"),
            ("Thigh.{s}", "Hips"),
            ("Shin.{s}", "Thigh.{s}"),
            ("Foot.{s}", "Shin.{s}"),
        ],
    );
    let m = mapped(&build(b));
    let get = |h: &str| m.get(h).map(String::as_str);
    assert_eq!(get("Left Index Proximal"), Some("Index-finger-base.L"));
    assert_eq!(get("Left Index Intermediate"), Some("Index-finger-1.L"));
    assert_eq!(get("Left Index Distal"), None);
    assert_eq!(get("Right Little Proximal"), Some("Little-finger-base.R"));
    assert_eq!(get("Left Thumb Proximal"), Some("Thumb-base.L"));
    assert_eq!(get("Left Thumb Intermediate"), Some("Thumb-base.L.001"));
    assert_eq!(get("Left Thumb Distal"), Some("Thumb-1.L"));
}

/// A rig with bone heads, `(name, parent, head)`: body, arms down to the hands, legs; `fingers` adds bones below
/// the hands (`{s}` is the side, `L` / `R`; the left side at +X, the right mirrored).
fn rig_with(fingers: &[(&str, &str, [f32; 3])]) -> Armature {
    let mut bones: Vec<Bone> = Vec::new();
    let mut add = |name: String, parent: Option<String>, head: [f32; 3]| {
        bones.push(Bone {
            name,
            parent,
            head,
            axes: None,
        })
    };
    add("Hips".into(), None, [0.0, 0.0, 1.0]);
    add("Spine".into(), Some("Hips".into()), [0.0, 0.0, 1.1]);
    add("Chest".into(), Some("Spine".into()), [0.0, 0.0, 1.3]);
    add("Neck".into(), Some("Chest".into()), [0.0, 0.0, 1.5]);
    add("Head".into(), Some("Neck".into()), [0.0, 0.0, 1.6]);
    for (s, k) in [("L", 1.0f32), ("R", -1.0)] {
        let at = |x: f32, z: f32| [x * k, 0.0, z];
        add(
            format!("Shoulder.{s}"),
            Some("Chest".into()),
            at(0.05, 1.45),
        );
        add(
            format!("Arm.{s}"),
            Some(format!("Shoulder.{s}")),
            at(0.15, 1.45),
        );
        add(
            format!("Forearm.{s}"),
            Some(format!("Arm.{s}")),
            at(0.4, 1.45),
        );
        add(
            format!("Hand.{s}"),
            Some(format!("Forearm.{s}")),
            at(0.65, 1.45),
        );
        add(format!("Thigh.{s}"), Some("Hips".into()), at(0.1, 1.0));
        add(
            format!("Shin.{s}"),
            Some(format!("Thigh.{s}")),
            at(0.1, 0.5),
        );
        add(format!("Foot.{s}"), Some(format!("Shin.{s}")), at(0.1, 0.1));
        for (n, p, h) in fingers {
            add(
                n.replace("{s}", s),
                Some(p.replace("{s}", s)),
                [h[0] * k, h[1], h[2]],
            );
        }
    }
    Armature {
        added_bones: Default::default(),
        name: "Armature".into(),
        bones,
    }
}

/// A five-finger hand: per finger a chain of `n` bones named `{name}{i}.{s}` (i from 1), knuckles across the
/// hand (the thumb's nearest the wrist), each bone 3 cm further out; `meta` starts each finger except the thumb
/// with a bone at the wrist.
fn hand(names: [&str; 5], n: usize, meta: bool) -> Vec<(String, String, [f32; 3])> {
    // knuckle positions: x out along the hand from the wrist at 0.65, y across
    let knuckles = [
        [0.68, -0.04],
        [0.75, -0.03],
        [0.76, -0.01],
        [0.755, 0.01],
        [0.74, 0.03],
    ];
    let mut out = Vec::new();
    for (f, name) in names.iter().enumerate() {
        let mut parent = "Hand.{s}".to_owned();
        let mut i = 1;
        if meta && f > 0 {
            let bone = format!("{name}{i}.{{s}}");
            out.push((bone.clone(), parent, [0.66, knuckles[f][1] * 0.5, 1.45]));
            parent = bone;
            i += 1;
        }
        for j in 0..n {
            let bone = format!("{name}{i}.{{s}}");
            let x = knuckles[f][0] + 0.03 * j as f32;
            out.push((bone.clone(), parent, [x, knuckles[f][1], 1.45]));
            parent = bone;
            i += 1;
        }
    }
    out
}

fn rig_from(fingers: &[(String, String, [f32; 3])]) -> Armature {
    let refs: Vec<(&str, &str, [f32; 3])> = fingers
        .iter()
        .map(|(n, p, h)| (n.as_str(), p.as_str(), *h))
        .collect();
    rig_with(&refs)
}

/// Resonite's short finger names (`NameToFingerType`): words of the name, not glued prefixes.
#[test]
fn maps_resonite_short_finger_names() {
    let a = rig_from(&hand(["Thm_", "Point_", "Mid_", "Rin_", "Pnk_"], 3, false));
    let m = mapped(&a);
    let get = |h: &str| m.get(h).map(String::as_str);
    assert_eq!(get("Left Thumb Proximal"), Some("Thm_1.L"));
    assert_eq!(get("Left Index Distal"), Some("Point_3.L"));
    assert_eq!(get("Right Middle Intermediate"), Some("Mid_2.R"));
    assert_eq!(get("Right Ring Proximal"), Some("Rin_1.R"));
    assert_eq!(get("Left Little Distal"), Some("Pnk_3.L"));
}

/// Five fingers whose names don't say which they are: told apart by the hand's shape (the thumb's knuckle is the
/// nearest the wrist along the hand, then index to little by distance from it).
#[test]
fn tells_unnamed_fingers_apart_by_the_hand() {
    let a = rig_from(&hand(["A", "B", "C", "D", "E"], 3, false));
    let m = mapped(&a);
    let get = |h: &str| m.get(h).map(String::as_str);
    assert_eq!(get("Left Thumb Proximal"), Some("A1.L"));
    assert_eq!(get("Left Index Proximal"), Some("B1.L"));
    assert_eq!(get("Left Middle Intermediate"), Some("C2.L"));
    assert_eq!(get("Right Ring Distal"), Some("D3.R"));
    assert_eq!(get("Right Little Proximal"), Some("E1.R"));
}

/// Up to four bones per finger as Resonite has them: a first bone at the wrist is the metacarpal (for the
/// `HandPoser` only; Unity gets the three phalanges after it); so is one named so. The thumb keeps its three bones
/// as Unity's thumb (Resonite's thumb metacarpal is Unity's first thumb bone).
#[test]
fn maps_metacarpals_for_resonite() {
    let a = rig_from(&hand(
        ["Thumb", "Index", "Middle", "Ring", "Little"],
        3,
        true,
    ));
    let (map, _) = map_humanoid(&a);
    let map = map.unwrap();
    assert_eq!(map.metacarpal(Side::Left, Finger::Index), Some("Index1.L"));
    assert_eq!(
        map.get(HumanBone::Finger(Side::Left, Finger::Index, 0)),
        Some("Index2.L")
    );
    assert_eq!(
        map.get(HumanBone::Finger(Side::Right, Finger::Little, 2)),
        Some("Little4.R")
    );
    assert_eq!(map.metacarpal(Side::Left, Finger::Thumb), None);
    assert_eq!(
        map.get(HumanBone::Finger(Side::Left, Finger::Thumb, 0)),
        Some("Thumb1.L")
    );
    // named so, without the geometry (every head at the same place)
    let named = rig_with(&[
        ("Thumb1.{s}", "Hand.{s}", [0.0; 3]),
        ("Thumb2.{s}", "Thumb1.{s}", [0.0; 3]),
        ("IndexMetacarpal.{s}", "Hand.{s}", [0.0; 3]),
        ("Index1.{s}", "IndexMetacarpal.{s}", [0.0; 3]),
        ("Index2.{s}", "Index1.{s}", [0.0; 3]),
        ("Middle1.{s}", "Hand.{s}", [0.0; 3]),
        ("Middle2.{s}", "Middle1.{s}", [0.0; 3]),
    ]);
    let (map, _) = map_humanoid(&named);
    let map = map.unwrap();
    assert_eq!(
        map.metacarpal(Side::Right, Finger::Index),
        Some("IndexMetacarpal.R")
    );
    assert_eq!(
        map.get(HumanBone::Finger(Side::Right, Finger::Index, 0)),
        Some("Index1.R")
    );
    // Mixamo: four numbered bones, the fourth the tip, no metacarpal
    let (map, _) = map_humanoid(&mixamo());
    let map = map.unwrap();
    for f in [Finger::Index, Finger::Middle, Finger::Ring, Finger::Little] {
        assert_eq!(map.metacarpal(Side::Left, f), None);
    }
}

/// `<NoIK>` anywhere in a name, any case: the bone is not mapped, its children are (the wiki's example: a twist
/// bone that would otherwise be taken for the forearm).
#[test]
fn no_ik_bones_are_left_out() {
    let mut a = rig_from(&hand(
        ["Thumb", "Index", "Middle", "Ring", "Little"],
        3,
        false,
    ));
    for b in &mut a.bones {
        if b.name == "Forearm.L" {
            b.name = "Forearm.L <noIK>".into();
        }
        if b.parent.as_deref() == Some("Forearm.L") {
            b.parent = Some("Forearm.L <noIK>".into());
        }
    }
    a.bones.push(Bone {
        name: "Forearm.L".into(),
        parent: Some("Forearm.L <noIK>".into()),
        head: [0.5, 0.0, 1.45],
        axes: None,
    });
    let hand = a.bones.iter().position(|b| b.name == "Hand.L").unwrap();
    a.bones[hand].parent = Some("Forearm.L".into());
    let m = mapped(&a);
    assert_eq!(m.get("LeftLowerArm").map(String::as_str), Some("Forearm.L"));
    assert!(!m.values().any(|b| b.contains("<noIK>")));
    assert_eq!(
        m.get("Left Index Proximal").map(String::as_str),
        Some("Index1.L")
    );
}

/// Names Resonite's importer knows: `bicep` (upper arm), `palm` (hand), `root` (hips, when there is no `hips`),
/// `hip` per side (the thigh).
#[test]
fn maps_resonite_alias_names() {
    let a = armature(&[
        ("Root", None),
        ("Spine", Some("Root")),
        ("Chest", Some("Spine")),
        ("Neck", Some("Chest")),
        ("Head", Some("Neck")),
        ("Bicep.L", Some("Chest")),
        ("Forearm.L", Some("Bicep.L")),
        ("Palm.L", Some("Forearm.L")),
        ("Bicep.R", Some("Chest")),
        ("Forearm.R", Some("Bicep.R")),
        ("Palm.R", Some("Forearm.R")),
        ("Hip.L", Some("Root")),
        ("Knee.L", Some("Hip.L")),
        ("Foot.L", Some("Knee.L")),
        ("Hip.R", Some("Root")),
        ("Knee.R", Some("Hip.R")),
        ("Foot.R", Some("Knee.R")),
    ]);
    let m = mapped(&a);
    let get = |h: &str| m.get(h).map(String::as_str);
    assert_eq!(get("Hips"), Some("Root"));
    assert_eq!(get("LeftUpperArm"), Some("Bicep.L"));
    assert_eq!(get("RightHand"), Some("Palm.R"));
    assert_eq!(get("LeftUpperLeg"), Some("Hip.L"));
    assert_eq!(get("RightLowerLeg"), Some("Knee.R"));
}

/// A hand Resonite can't pose (no thumb, or fewer than three fingers of two bones) is said so; the rig still maps.
#[test]
fn a_hand_without_a_thumb_is_reported() {
    let a = rig_from(&hand(
        ["Thumb", "Index", "Middle", "Ring", "Little"],
        1,
        false,
    ));
    let (map, w) = map_humanoid(&a);
    assert!(map.is_some());
    let hands: Vec<&Warning> = w
        .iter()
        .filter(|w| w.code == "warn-humanoid-hand-not-posed")
        .collect();
    assert_eq!(hands.len(), 2, "{w:#?}");
    assert_eq!(hands[0].severity, Severity::Info);
    let good = rig_from(&hand(
        ["Thumb", "Index", "Middle", "Ring", "Little"],
        2,
        false,
    ));
    let (_, w) = map_humanoid(&good);
    assert!(!w.iter().any(|w| w.code == "warn-humanoid-hand-not-posed"));
}

fn placed(name: &str, parent: Option<&str>, head: [f32; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(Into::into),
        head,
        axes: None,
    }
}

/// A clothing rig like the ones made for a base: the bones sit where the base's are, but the legs are named for the
/// wrong side halfway down (`Right_leg` > `Left_knee` > `Left_Foot`), and a leaf `Hip_R` (a jiggle bone) would
/// be taken for the upper leg by its name. `left` is the x of the character's left (+1 in Blender's axes).
fn misnamed_legs(left: f32) -> Armature {
    let mut bones = vec![
        placed("Hips", None, [0.0, 0.0, 1.0]),
        placed("Spine", Some("Hips"), [0.0, 0.0, 1.1]),
        placed("Chest", Some("Spine"), [0.0, 0.0, 1.2]),
        placed("Left_arm", Some("Chest"), [0.15 * left, 0.0, 1.4]),
        placed("Right_arm", Some("Chest"), [-0.15 * left, 0.0, 1.4]),
    ];
    for (named, wrong, x) in [
        ("Right", "Left", -0.1 * left),
        ("Left", "Right", 0.1 * left),
    ] {
        let (n, w) = (&named[..1], &wrong[..1]);
        let leg = format!("{named}_leg");
        let knee = format!("{wrong}_knee");
        let foot = format!("{wrong}_Foot");
        let toes = format!("Toe_End.{w}");
        let butt = format!("Butt_{n}");
        bones.extend([
            placed(&format!("Hip_{n}"), Some("Hips"), [x * 0.9, 0.0, 1.05]),
            placed(&butt, Some("Hips"), [x * 0.6, 0.1, 0.95]),
            placed(&format!("{butt}.001"), Some(&butt), [x * 0.6, 0.1, 0.85]),
            placed(&leg, Some("Hips"), [x, 0.0, 0.95]),
            placed(&knee, Some(&leg), [x, 0.0, 0.5]),
            placed(&format!("Jiggle.{n}"), Some(&leg), [x * 1.2, 0.0, 0.8]),
            placed(&foot, Some(&knee), [x, 0.0, 0.1]),
            placed(&toes, Some(&foot), [x, -0.05, 0.03]),
            placed(&format!("Toe_A.{w}"), Some(&toes), [x, -0.1, 0.02]),
        ]);
    }
    Armature {
        name: "Armature".into(),
        bones,
        added_bones: Default::default(),
    }
}

/// The lenient mapping takes a leg the names leave incomplete from the rig's shape (task 055), whichever way the
/// rig faces.
#[test]
fn humanoid_bones_take_misnamed_legs_from_the_shape() {
    for left in [1.0, -1.0] {
        let m = humanoid_bones(&misnamed_legs(left));
        let get = |s: Side, l: Limb| m.get(HumanBone::Limb(s, l));
        assert_eq!(get(Side::Right, Limb::UpperLeg), Some("Right_leg"));
        assert_eq!(get(Side::Right, Limb::LowerLeg), Some("Left_knee"));
        assert_eq!(get(Side::Right, Limb::Foot), Some("Left_Foot"));
        assert_eq!(get(Side::Right, Limb::Toes), Some("Toe_End.L"));
        assert_eq!(get(Side::Left, Limb::UpperLeg), Some("Left_leg"));
        assert_eq!(get(Side::Left, Limb::Foot), Some("Right_Foot"));
        // the names still give the rest
        assert_eq!(get(Side::Left, Limb::UpperArm), Some("Left_arm"));
        assert_eq!(m.get(HumanBone::Chest), Some("Chest"));
        assert!(
            !m.iter()
                .any(|(_, b)| b.starts_with("Hip_") || b.starts_with("Butt")),
            "{m:?}"
        );
    }
}

/// A rig whose names give whole legs keeps them; a piece with only thighs (shorts) keeps its named upper legs.
#[test]
fn humanoid_bones_keep_named_legs() {
    let a = vroid();
    assert_eq!(humanoid_bones(&a), map_humanoid(&a).0.unwrap());
    let shorts = Armature {
        name: "Armature".into(),
        bones: vec![
            placed("Hips", None, [0.0, 0.0, 1.0]),
            placed("UpperLeg.L", Some("Hips"), [0.1, 0.0, 0.95]),
            placed("UpperLeg.R", Some("Hips"), [-0.1, 0.0, 0.95]),
        ],
        added_bones: Default::default(),
    };
    let m = humanoid_bones(&shorts);
    assert_eq!(
        m.get(HumanBone::Limb(Side::Left, Limb::UpperLeg)),
        Some("UpperLeg.L")
    );
    assert_eq!(m.len(), 3);
}
