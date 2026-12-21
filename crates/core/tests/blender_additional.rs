//! Additional models (task 043) through the real Blender: the test humanoid (`test/unity/make_humanoid.py`) with
//! a clothing FBX on its bones (armature-linked), a separately rigged hair `.blend` (parented to the head), jeans
//! whose leg bones are named for the wrong side (armature-linked, task 055) and a tail rigged from its own `Hips`
//! (parented to the hips, task 055), made by `tests/blender/make_additional_models.py`. Derive merges them, the export imports them into the main
//! scene and binds them, the generation writes both packages. Skipped (passes with a note) when no supported Blender
//! is installed; `AVIPACK_BLENDER` picks one.

use crate::resonite;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use avipack_core::config::{AvatarConfig, Decimation, Variant};
use avipack_core::derive::{self, AdditionalRequest, Step};
use avipack_core::derived::{AttachMode, DerivedData, Severity};
use avipack_core::generate;
use avipack_core::model::additional;
use avipack_core::model::export::{self, Target};
use avipack_core::rules;
use avipack_core::storage::AdditionalModelInput;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use avipack_core::unity::read_package;
use serde::Deserialize;
use serde_json::json;

const MAKE_HUMANOID: Script<'static> = Script {
    name: "make_humanoid.py",
    code: include_str!("../../../test/unity/make_humanoid.py"),
};
const MAKE_ADDITIONAL: Script<'static> = Script {
    name: "make_additional_models.py",
    code: include_str!("blender/make_additional_models.py"),
};

#[derive(Deserialize)]
struct Made {
    paths: BTreeMap<String, PathBuf>,
    bounds: BTreeMap<String, [[f32; 3]; 2]>,
}

fn blender_exe() -> Option<PathBuf> {
    let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
    let exe = discover::discover(
        Tool::Blender,
        &SearchEnv::current(),
        override_path.as_deref(),
    )
    .chosen()
    .filter(|i| i.support == Support::Supported)
    .map(|i| i.exe.clone());
    if exe.is_none() {
        eprintln!("skipped: no Blender 5.x found");
    }
    exe
}

/// Every file below `dir` with its size, modification time and hash.
fn listing(dir: &Path) -> BTreeMap<PathBuf, (u64, std::time::SystemTime, String)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let m = e.metadata().unwrap();
            if m.is_dir() {
                stack.push(e.path());
            } else {
                let hash = blake3::hash(&std::fs::read(e.path()).unwrap())
                    .to_hex()
                    .to_string();
                out.insert(e.path(), (m.len(), m.modified().unwrap(), hash));
            }
        }
    }
    out
}

/// The hair's offset (task 050): 5 cm up.
const HAIR_OFFSET: [f32; 3] = [0.0, 0.0, 0.05];

/// `b` moved by `o`.
fn moved(b: [[f32; 3]; 2], o: [f32; 3]) -> [[f32; 3]; 2] {
    b.map(|p| [0, 1, 2].map(|i| p[i] + o[i]))
}

fn request(
    blend: &Path,
    made: &Made,
    hair_mode: AttachMode,
    cache: &Path,
    exe: &Path,
) -> derive::Request {
    derive::Request {
        model: Some(blend.to_owned()),
        additional_models: vec![
            AdditionalRequest {
                path: made.paths["outfit"].clone(),
                settings: AdditionalModelInput {
                    mode: AttachMode::ArmatureLinked,
                    bone: None,
                    ..Default::default()
                },
                collections: Default::default(),
            },
            AdditionalRequest {
                path: made.paths["hair"].clone(),
                settings: AdditionalModelInput {
                    mode: hair_mode,
                    bone: None,
                    // moved up (task 050): its meshes and added bones end up this much higher
                    offset: HAIR_OFFSET,
                },
                collections: Default::default(),
            },
            AdditionalRequest {
                path: made.paths["pants"].clone(),
                settings: AdditionalModelInput {
                    mode: AttachMode::ArmatureLinked,
                    ..Default::default()
                },
                collections: Default::default(),
            },
            AdditionalRequest {
                path: made.paths["tail"].clone(),
                settings: AdditionalModelInput {
                    mode: AttachMode::Parented,
                    bone: Some("Hips".into()),
                    ..Default::default()
                },
                collections: Default::default(),
            },
        ],
        avatar_name: "Extra Test".into(),
        blender: Some(exe.to_owned()),
        cache_dir: cache.to_owned(),
        ..Default::default()
    }
}

fn parent(d: &DerivedData, bone: &str) -> Option<String> {
    d.model
        .as_ref()
        .unwrap()
        .armature
        .as_ref()
        .unwrap()
        .bones
        .iter()
        .find(|b| b.name == bone)
        .unwrap_or_else(|| panic!("no bone {bone}"))
        .parent
        .clone()
}

fn close(a: [[f32; 3]; 2], b: [[f32; 3]; 2]) -> bool {
    (0..2).all(|i| (0..3).all(|j| (a[i][j] - b[i][j]).abs() < 1e-3))
}

#[test]
fn additional_models_are_merged_bound_and_exported() {
    let Some(exe) = blender_exe() else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let inputs = tmp.path().join("inputs");
    let cache = tmp.path().join("cache");
    let out = tmp.path().join("out");
    let work = tmp.path().join("make");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    let blender = Blender::new(&exe);
    let made: serde_json::Value = blender
        .run(
            &MAKE_HUMANOID,
            None,
            &json!({"dir": inputs.join("model"), "reference": false}),
            &work,
            &RunOptions::default(),
        )
        .unwrap()
        .result;
    let blend = PathBuf::from(made["blend"].as_str().unwrap());
    let made: Made = blender
        .run(
            &MAKE_ADDITIONAL,
            None,
            &json!({"dir": inputs.join("extra")}),
            &work,
            &RunOptions::default(),
        )
        .unwrap()
        .result;
    let before = listing(&inputs);
    let cancel = Arc::new(AtomicBool::new(false));

    // derive: merged into one model
    let outcome = derive::run(
        &request(&blend, &made, AttachMode::Parented, &cache, &exe),
        &cancel,
        &mut |_, _| {},
    )
    .unwrap();
    let derived = outcome.derived;
    for w in &derived.warnings {
        eprintln!("derive: {} {:?}", w.code, w.args);
    }
    let model = derived.model.as_ref().unwrap();
    let names: Vec<&str> = model.meshes.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        // the FBX importer's order (by name), then the .blend's
        [
            "Body",
            "Hat",
            "Tail",
            "Hat_outfit",
            "Shirt",
            "Skirt",
            "Strands",
            "Clip",
            "Pants",
            "Brush"
        ]
    );
    assert_eq!(derived.main_model.as_ref().unwrap().meshes.len(), 3);
    let hat = &model.meshes[3];
    assert_eq!(hat.material_slots, [Some("Hat_outfit".to_owned())]);
    let outfit = &derived.additional_models[0];
    assert_eq!(outfit.added_bones, ["Skirt", "Skirt.001"]);
    // the VRM-named chest found through the humanoid mapping (task 044)
    assert_eq!(
        outfit.humanoid_bones,
        BTreeMap::from([("J_Bip_C_Chest".to_owned(), "Chest".to_owned())])
    );
    assert_eq!(outfit.bones["Hips"], "Hips");
    let hair = &derived.additional_models[1];
    assert_eq!(hair.attached_to.as_deref(), Some("Head"));
    assert_eq!(hair.offset, HAIR_OFFSET);
    assert_eq!(hair.scene.as_deref(), Some("Scene"));
    assert_eq!(parent(&derived, "Skirt").as_deref(), Some("Hips"));
    assert_eq!(parent(&derived, "HairRoot").as_deref(), Some("Head"));
    assert_eq!(parent(&derived, "Hair_Back").as_deref(), Some("HairRoot"));
    // the jeans' legs, named for the wrong side below the thigh, are the humanoid's legs (task 055)
    let pants = &derived.additional_models[2];
    for (file, main) in [
        ("Right_leg", "UpperLeg.R"),
        ("Left_knee", "LowerLeg.R"),
        ("Left_Foot", "Foot.R"),
        ("Toe_End.L", "Toes.R"),
        ("Left_leg", "UpperLeg.L"),
        ("Right_knee", "LowerLeg.L"),
    ] {
        assert_eq!(pants.bones[file], main, "{file}");
    }
    // only what the humanoid has no bone for (the importer's order)
    assert_eq!(pants.added_bones, ["Pocket", "Hip_R"]);
    assert_eq!(parent(&derived, "Pocket").as_deref(), Some("UpperLeg.R"));
    // the tail's own `Hips` is the main hips: no second hips, its chain below them
    let tail = &derived.additional_models[3];
    assert_eq!(tail.attached_to.as_deref(), Some("Hips"));
    assert_eq!(tail.bones["Hips"], "Hips");
    assert_eq!(tail.added_bones, ["Wolftail.01", "Wolftail.02"]);
    assert_eq!(parent(&derived, "Wolftail.01").as_deref(), Some("Hips"));
    let codes: BTreeSet<&str> = derived.warnings.iter().map(|w| w.code.as_str()).collect();
    assert!(codes.contains(additional::WARN_RENAMED), "{codes:?}");
    assert!(codes.contains(additional::WARN_BONES_ADDED));
    assert!(codes.contains(additional::WARN_BONES_HUMANOID));
    assert!(!codes.contains(additional::WARN_BONES_UNMATCHED));
    assert!(
        !codes.contains(additional::WARN_BONES_OFFSET),
        "5 mm is fine"
    );
    assert!(
        !codes.contains("warn-blender-no-armature"),
        "the parented hair has its own rig, and the outfit too"
    );
    // the inputs.json records carry the settings
    let rec = outcome.inputs.get(&made.paths["hair"]).unwrap();
    assert_eq!(
        rec.additional_model.as_ref().unwrap().mode,
        AttachMode::Parented
    );

    // the default rules see them as ordinary meshes and bones
    let mut config: AvatarConfig = rules::defaults("Extra Test", &derived).config;
    assert!(
        config
            .shape_keys
            .iter()
            .any(|k| k.mesh == "Shirt" && k.key == "Shirt_off"),
        "{:?}",
        config.shape_keys
    );
    let roots: Vec<&str> = config
        .physbones
        .chains
        .iter()
        .map(|c| c.root_bone.as_str())
        .collect();
    assert!(
        roots.contains(&"Skirt") && roots.contains(&"HairRoot"),
        "{roots:?}"
    );
    // `Wolftail.01` says no kind; its file `tail.fbx` does
    assert!(roots.contains(&"Wolftail.01"), "{roots:?}");
    config
        .decimation
        .insert("Strands".into(), Decimation { ratio: 0.5 });
    config.variants.push(Variant {
        name: "NoHat".into(),
        removed: BTreeSet::from(["Hat_outfit".to_owned()]),
        toggle_defaults: BTreeMap::new(),
        unity: true,
        resonite: true,
        quest: false,
    });

    // the export: one armature, every piece bound where it belongs, in place
    let export_cache = tmp.path().join("export");
    let ework = export_cache.join("work");
    std::fs::create_dir_all(&ework).unwrap();
    let exported = export::export(
        &blender,
        &export::Request {
            model: &blend,
            derived: model,
            config: &config,
            out_dir: &export::export_dir(&export_cache),
            targets: &[Target::Unity, Target::Resonite],
            additional: &derived.additional_models,
        },
        &ework,
        &RunOptions::default(),
    )
    .unwrap();
    for w in &exported.warnings {
        eprintln!("export: {} {:?}", w.code, w.args);
    }
    assert!(
        !exported
            .warnings
            .iter()
            .any(|w| w.severity == Severity::Error),
        "the re-import check found differences"
    );
    // the live comparison's stand-in builds the same tree from the read data (task 134)
    crate::resonite_stand_in::assert_same(
        "additional models",
        &derived,
        &config,
        &exported.file(Target::Resonite).unwrap().path,
    );
    let weights = |name: &str| {
        exported
            .exported
            .mesh(name)
            .unwrap_or_else(|| panic!("{name} not exported"))
            .weighted_bones
            .clone()
    };
    // `J_Bip_C_Chest`'s weights went to the main `Chest`
    assert_eq!(weights("Shirt"), ["Chest", "Spine"]);
    assert_eq!(weights("Skirt"), ["Skirt.001"]);
    assert_eq!(weights("Hat_outfit"), ["Head"]);
    assert_eq!(weights("Strands"), ["Hair_Back"]);
    assert_eq!(weights("Clip"), ["HairRoot"]);
    // the jeans follow the main legs, the tail's base the main hips
    assert_eq!(
        weights("Pants"),
        ["LowerLeg.L", "LowerLeg.R", "UpperLeg.L", "UpperLeg.R"]
    );
    assert_eq!(weights("Brush"), ["Hips", "Wolftail.01", "Wolftail.02"]);
    for name in ["Shirt", "Skirt", "Strands", "Clip", "Pants", "Brush"] {
        let e = exported.exported.mesh(name).unwrap();
        assert!(e.skinned, "{name}");
    }
    // in place: the bounds the files had, the hair's moved by its offset (Strands is decimated, so it can only
    // shrink)
    for (file, merged, offset) in [
        ("Shirt", "Shirt", [0.0; 3]),
        ("Skirt", "Skirt", [0.0; 3]),
        ("Hat", "Hat_outfit", [0.0; 3]),
        ("Clip", "Clip", HAIR_OFFSET),
        ("Pants", "Pants", [0.0; 3]),
        ("Brush", "Brush", [0.0; 3]),
    ] {
        let got = exported.exported.mesh(merged).unwrap().bounds;
        let want = moved(made.bounds[file], offset);
        assert!(close(got, want), "{merged}: {got:?} != {want:?}");
    }
    let strands = exported.exported.mesh("Strands").unwrap().bounds;
    let want = moved(made.bounds["Strands"], HAIR_OFFSET);
    assert!(
        (0..3).all(|i| strands[0][i] >= want[0][i] - 1e-3 && strands[1][i] <= want[1][i] + 1e-3),
        "{strands:?} in {want:?}"
    );
    let arm = exported.exported.armature.as_ref().unwrap();
    let bone_parent = |b: &str| {
        arm.bones
            .iter()
            .find(|x| x.name == b)
            .unwrap_or_else(|| panic!("no bone {b}"))
            .parent
            .clone()
    };
    assert_eq!(bone_parent("Skirt.001").as_deref(), Some("Skirt"));
    assert_eq!(bone_parent("HairRoot").as_deref(), Some("Head"));
    // one skeleton: none of the files' own leg or hips bones came along
    for b in [
        "Right_leg",
        "Left_knee",
        "Toe_End.L",
        "Hips_tail",
        "Hips.001",
    ] {
        assert!(!arm.bones.iter().any(|x| x.name == b), "{b}");
    }
    assert_eq!(bone_parent("Pocket").as_deref(), Some("UpperLeg.R"));
    assert_eq!(bone_parent("Wolftail.01").as_deref(), Some("Hips"));
    // the hair's bones keep their world place (HairRig was rotated and moved), moved by the offset
    let root = arm.bones.iter().find(|b| b.name == "HairRoot").unwrap();
    assert!(
        (root.head[2] - 1.65).abs() < 1e-3 && root.head[0].abs() < 1e-3,
        "{:?}",
        root.head
    );
    for f in &exported.files {
        let back: BTreeSet<&str> = f.reimport.meshes.iter().map(|m| m.name.as_str()).collect();
        assert!(
            back.contains("Strands") && back.contains("Hat_outfit"),
            "{back:?}"
        );
        let s = f.reimport.mesh("Strands").unwrap();
        assert_eq!(s.weighted_bones, ["Hair_Back"], "{:?}", f.target);
    }

    // the packages
    let req = generate::Request {
        model: &blend,
        derived: &derived,
        config: &config,
        out_dir: &out,
        cache_dir: &cache,
        blender: Some(&exe),
        replace: false,
        time: "2026-12-01T00:00:00.0000000Z".into(),
    };
    let generated = generate::run(&req, &cancel, &mut |_, _| {}).unwrap();
    let exported_names: BTreeSet<&str> = generated
        .exported_meshes
        .iter()
        .map(|m| m.mesh.as_str())
        .collect();
    assert!(exported_names.contains("Strands") && exported_names.contains("Shirt"));
    // Unity: the FBX's name table and the materials hold the added meshes like the main ones
    let pkg =
        read_package(std::fs::File::open(out.join("Extra Test.unitypackage")).unwrap()).unwrap();
    let paths: BTreeSet<&str> = pkg.iter().map(|e| e.pathname.as_str()).collect();
    let root = "Assets/Avipack/Extra Test";
    for p in [
        "Materials/Body.mat",
        "Materials/Cloth.mat",
        "Materials/Hat_outfit.mat",
        "Materials/HairMat.mat",
        "Extra Test NoHat.prefab",
    ] {
        assert!(paths.contains(format!("{root}/{p}").as_str()), "{p}");
    }
    let fbx = pkg.iter().find(|e| e.pathname.ends_with(".fbx")).unwrap();
    for n in [
        "Body",
        "Shirt",
        "Strands",
        "Hat_outfit",
        "Skirt.001",
        "HairRoot",
    ] {
        assert!(fbx.meta.contains(n), "{n} in the FBX's name table");
    }
    assert!(fbx.meta.contains("animationType: 3"), "still humanoid");
    let base = pkg
        .iter()
        .find(|e| e.pathname == format!("{root}/Extra Test.prefab"))
        .unwrap();
    let prefab = String::from_utf8(base.asset.clone().unwrap()).unwrap();
    assert!(prefab.contains("Shirt_off"), "the shirt toggle");
    // Resonite: the base package has a mesh slot per mesh, the added ones too
    let res = out.join(
        &generate::outputs(&derived, &config)
            .into_iter()
            .find(|o| o.kind == generate::OutputKind::ResonitePackage { variant: None })
            .unwrap()
            .path,
    );
    let rpkg = resonite::read_package(&res);
    let (_, _, tree) = resonite::decode_data_tree(&rpkg.assets[&rpkg.main_hash]);
    let model_slot = tree
        .at("Object")
        .at("Children")
        .arr()
        .iter()
        .find(|s| s.at("Name").data().str() == "Model")
        .unwrap();
    let slots: BTreeSet<&str> = model_slot
        .at("Children")
        .arr()
        .iter()
        .map(|s| s.at("Name").data().str())
        .collect();
    for n in ["Body", "Shirt", "Skirt", "Hat_outfit", "Strands", "Clip"] {
        assert!(slots.contains(n), "{n} in {slots:?}");
    }

    // nothing written next to the inputs, nothing changed
    assert_eq!(listing(&inputs), before);

    // read again with the hair linked instead: no Blender run, merged again
    let mut steps = Vec::new();
    let mut again = request(&blend, &made, AttachMode::ArmatureLinked, &cache, &exe);
    again.previous_inputs = outcome.inputs.clone();
    again.previous = Some(derived.clone());
    let relinked = derive::run(&again, &cancel, &mut |_, s| steps.push(s))
        .unwrap()
        .derived;
    assert!(
        !steps.iter().any(|s| matches!(s, Step::Model(..))),
        "{steps:?}"
    );
    assert_eq!(
        steps
            .iter()
            .filter(|s| matches!(s, Step::ModelUnchanged(..)))
            .count(),
        5
    );
    // the hair's root is not a bone of the humanoid: added under its first root bone
    assert_eq!(parent(&relinked, "HairRoot").as_deref(), Some("Hips"));
    assert_eq!(relinked.additional_models[1].attached_to, None);
    assert_eq!(listing(&inputs), before);
}
