//! The generation step (task 026) from inputs to packages, on the test humanoid (`test/unity/make_humanoid.py`)
//! with texture files: derive, default rules plus a toggle, a decimated copy and a variant, then `generate::run`.
//! Skipped (passes with a note) when no supported Blender is installed; `AVIPACK_BLENDER` picks one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use avipack_core::config::{
    AvatarConfig, Decimation, MeshClone, Platform, Toggle, ToggleAction, Variant,
};
use avipack_core::generate::{self, GenerateError, OutputKind, Request};
use avipack_core::model::export;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use avipack_core::unity::read_package;
use avipack_core::{derive, rules, textures};
use image::{Rgba, RgbaImage};
use serde_json::json;

const MAKE_HUMANOID: Script<'static> = Script {
    name: "make_humanoid.py",
    code: include_str!("../../../test/unity/make_humanoid.py"),
};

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

/// Every file below `dir` with its size and modification time.
fn listing(dir: &Path) -> BTreeMap<PathBuf, (u64, std::time::SystemTime)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let m = e.metadata().unwrap();
            if m.is_dir() {
                stack.push(e.path());
            } else {
                out.insert(e.path(), (m.len(), m.modified().unwrap()));
            }
        }
    }
    out
}

fn texture(path: &Path, tint: [u8; 3], alpha: bool) {
    RgbaImage::from_fn(64, 64, |x, y| {
        let a = if alpha && y < 16 { 0 } else { 255 };
        Rgba([
            tint[0],
            tint[1].wrapping_add(x as u8),
            tint[2],
            a.max((y % 2) as u8),
        ])
    })
    .save(path)
    .unwrap();
}

/// Whether the VRCFury toggle whose menu path ends with `label` starts on in a written prefab.
fn unity_starts_on(prefab: &str, label: &str) -> bool {
    let toggle = prefab
        .split("\n--- ")
        .find(|d| {
            d.contains("class: Toggle,")
                && d.lines().any(|l| {
                    l.trim_start().starts_with("name: ")
                        && l.trim_end_matches('"').ends_with(&format!("/{label}"))
                })
        })
        .unwrap_or_else(|| panic!("no toggle {label}"));
    toggle.contains("defaultOn: 1")
}

/// Whether the toggle on the logic slot `label` starts on in a written Resonite package: its state's first value.
fn resonite_starts_on(pkg: &crate::resonite::Package, label: &str) -> bool {
    use crate::resonite::Bson;
    let tree = crate::resonite_writer::Tree::of(pkg);
    let end = format!("/Toggles/Clothes/{label}");
    let (_, _, state) = crate::resonite_writer::components(&tree)
        .into_iter()
        .find(|(ty, path, _)| ty == "ValueField<bool>" && path.ends_with(&end))
        .unwrap_or_else(|| panic!("no state of {label}"));
    state.at("Value").data() == &Bson::Bool(true)
}

#[test]
fn full_generation() {
    let Some(exe) = blender_exe() else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let inputs = tmp.path().join("inputs");
    let cache = tmp.path().join("cache");
    let out = tmp.path().join("out");
    let work = tmp.path().join("make");
    std::fs::create_dir_all(&work).unwrap();
    let made: serde_json::Value = Blender::new(&exe)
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
    let tex = inputs.join("textures");
    std::fs::create_dir_all(&tex).unwrap();
    texture(&tex.join("Body_BaseColor.png"), [220, 120, 90], true);
    texture(&tex.join("Hat_BaseColor.png"), [60, 60, 200], false);
    let before = listing(&inputs);

    let cancel = Arc::new(AtomicBool::new(false));
    std::fs::create_dir_all(&cache).unwrap();
    let derived = derive::run(
        &derive::Request {
            model: Some(blend.clone()),
            textures: vec![tex.clone()],
            avatar_name: "Gen Test".into(),
            blender: Some(exe.clone()),
            cache_dir: cache.clone(),
            ..Default::default()
        },
        &cancel,
        &mut |_, _| {},
    )
    .unwrap()
    .derived;
    let mut config: AvatarConfig = rules::defaults("Gen Test", &derived).config;
    // two of one exclusive group that both start on, as an older project can have them: the list's first counts,
    // which is not the one written first
    let n = config.toggles.len();
    config.toggles.extend(["Hat", "Tail"].map(|mesh| Toggle {
        label: mesh.into(),
        menu: "Clothes".into(),
        default_on: true,
        exclusive_groups: vec!["Extras".into()],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::Mesh {
            mesh: mesh.into(),
            on: true,
        }],
    }));
    config.list_order.toggles = vec![n + 1, n];
    config.clones.push(MeshClone {
        name: "Body_Light".into(),
        source: "Body".into(),
        decimation: Some(Decimation { ratio: 0.5 }),
        enabled: false,
    });
    config.variants.push(Variant {
        name: "Light".into(),
        removed: BTreeSet::from(["Body".to_owned(), "Tail".to_owned()]),
        toggle_defaults: BTreeMap::new(),
        unity: true,
        resonite: true,
        quest: false,
    });
    config.textures.output.write_loose_files = true;

    // what a run will write
    let planned = generate::outputs(&derived, &config);
    let kinds: Vec<_> = planned.iter().map(|o| &o.kind).collect();
    assert_eq!(kinds[0], &OutputKind::UnityPackage);
    assert_eq!(
        planned
            .iter()
            .filter(|o| matches!(o.kind, OutputKind::ResonitePackage { .. }))
            .count(),
        2
    );
    assert!(planned.iter().any(|o| o.kind == OutputKind::Model));
    assert!(planned.iter().any(|o| o.kind == OutputKind::Texture));
    assert!(generate::existing(&out, &planned).is_empty());

    let req = Request {
        model: &blend,
        derived: &derived,
        config: &config,
        out_dir: &out,
        cache_dir: &cache,
        blender: Some(&exe),
        replace: false,
        time: "2026-11-30T00:00:00.0000000Z".into(),
    };
    let mut steps = Vec::new();
    let outcome = generate::run(&req, &cancel, &mut |f, s| steps.push((f, s))).unwrap();
    for w in &outcome.warnings {
        eprintln!("warning: {} {:?}", w.code, w.args);
    }
    assert!(steps.windows(2).all(|w| w[0].0 <= w[1].0), "{steps:?}");
    assert_eq!(steps.last().unwrap().1, generate::Step::Cleaning);

    // every planned file written, nothing else
    let written: BTreeSet<_> = outcome.files.iter().map(|f| f.path.clone()).collect();
    let expected: BTreeSet<_> = planned.iter().map(|o| out.join(&o.path)).collect();
    assert_eq!(written, expected);
    let on_disk: BTreeSet<_> = listing(&out).into_keys().collect();
    assert_eq!(on_disk, expected, "no temp files left");
    for f in &outcome.files {
        assert!(f.size > 0, "{f:?}");
        assert_eq!(std::fs::metadata(&f.path).unwrap().len(), f.size);
    }

    // the unitypackage: FBX, materials, textures, Base + variant prefab
    let pkg =
        read_package(std::fs::File::open(out.join("Gen Test.unitypackage")).unwrap()).unwrap();
    let paths: BTreeSet<_> = pkg.iter().map(|e| e.pathname.as_str()).collect();
    let root = "Assets/Avipack/Gen Test";
    for p in [
        "Gen Test.fbx",
        "Gen Test.prefab",
        "Gen Test Light.prefab",
        "Materials/Body.mat",
        "Materials/Hat.mat",
    ] {
        assert!(
            paths.contains(format!("{root}/{p}").as_str()),
            "{p} in {paths:?}"
        );
    }
    assert!(
        paths
            .iter()
            .any(|p| p.starts_with(&format!("{root}/Textures/")))
    );
    // both written packages start the same single toggle of the group (task 150)
    let base = pkg
        .iter()
        .find(|e| e.pathname == format!("{root}/Gen Test.prefab"))
        .unwrap();
    let base = String::from_utf8(base.asset.clone().unwrap()).unwrap();
    let starts = [("Hat", false), ("Tail", true)];
    assert_eq!(starts.map(|(t, _)| (t, unity_starts_on(&base, t))), starts);
    let resonite = crate::resonite::read_package(&out.join("Gen Test.resonitepackage"));
    assert_eq!(
        starts.map(|(t, _)| (t, resonite_starts_on(&resonite, t))),
        starts
    );
    let fbx = pkg.iter().find(|e| e.pathname.ends_with(".fbx")).unwrap();
    let meta = &fbx.meta;
    assert!(meta.contains("animationType: 3"), "humanoid");
    assert!(meta.contains("fileIdsGeneration: 1"));

    // decimation and export counts for derived.json
    let light = outcome
        .decimation
        .iter()
        .find(|d| d.mesh == "Body_Light")
        .unwrap();
    assert!(light.triangles_after < light.triangles_before);
    let names: BTreeSet<_> = outcome
        .exported_meshes
        .iter()
        .map(|m| m.mesh.as_str())
        .collect();
    assert_eq!(names, BTreeSet::from(["Body", "Hat", "Tail", "Body_Light"]));

    // the cache: the run's files removed
    assert!(!export::export_dir(&cache).exists());
    assert!(!textures::repack::cache_dir(&cache).exists());
    assert!(!cache.join(generate::WORK_FOLDER).exists());
    // the inputs untouched
    assert_eq!(listing(&inputs), before);

    // a second run refuses to replace without the user's yes, before writing anything
    let mtimes = listing(&out);
    match generate::run(&req, &cancel, &mut |_, _| {}) {
        Err(GenerateError::WouldReplace(p)) => assert_eq!(p.len(), expected.len()),
        other => panic!("{other:?}"),
    }
    assert_eq!(listing(&out), mtimes);

    // Unity only: no Resonite files, into another folder
    let mut config = config.clone();
    config.targets = avipack_core::config::Targets::only(Platform::Unity);
    config.textures.output.write_loose_files = false;
    let out2 = tmp.path().join("out2");
    let only = generate::run(
        &Request {
            config: &config,
            out_dir: &out2,
            ..req.clone()
        },
        &cancel,
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(only.files.len(), 1);
    assert_eq!(only.files[0].kind, OutputKind::UnityPackage);
    assert!(!config.targets.has(Platform::Resonite));
}

#[test]
fn cancelled_before_start() {
    let Some(exe) = blender_exe() else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let derived = avipack_core::derived::DerivedData {
        model: Some(avipack_core::derived::ModelData {
            glb: None,
            kind: avipack_core::derived::ModelKind::Blend,
            armature: None,
            meshes: Vec::new(),
            materials: Vec::new(),
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        ..Default::default()
    };
    let config = AvatarConfig::default();
    let out = tmp.path().join("out");
    let cancel = Arc::new(AtomicBool::new(true));
    let r = generate::run(
        &Request {
            model: &tmp.path().join("missing.blend"),
            derived: &derived,
            config: &config,
            out_dir: &out,
            cache_dir: &tmp.path().join("cache"),
            blender: Some(&exe),
            replace: false,
            time: String::new(),
        },
        &cancel,
        &mut |_, _| {},
    );
    assert!(matches!(r, Err(GenerateError::Cancelled)), "{r:?}");
    assert!(!out.exists());
}
