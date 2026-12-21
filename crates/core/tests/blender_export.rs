//! Exports generated test models (.blend, FBX, glTF, GLB) through the real Blender (plan/006). Skipped (passes with
//! a note) when no supported Blender is installed; `AVIPACK_BLENDER` points the tests at a specific executable.
//!
//! The models are made once per test run by `tests/blender/make_export_model.py` in Cargo's test temp folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use avipack_core::config::AvatarConfig;
use avipack_core::derived::{ModelData, Severity};
use avipack_core::model::export::{self, Contents, Outcome, Request, Target};
use avipack_core::model::{self};
use avipack_core::storage::InputRecord;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use serde::Deserialize;
use serde_json::json;

const MAKE_MODEL: Script<'static> = Script {
    name: "make_export_model.py",
    code: include_str!("blender/make_export_model.py"),
};

type Bounds = [[f32; 3]; 2];

#[derive(Deserialize)]
struct Made {
    paths: BTreeMap<String, PathBuf>,
    #[serde(default)]
    bounds: BTreeMap<String, BTreeMap<String, Bounds>>,
}

fn blender_exe() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let exe = FOUND.get_or_init(|| {
        let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
        discover::discover(
            Tool::Blender,
            &SearchEnv::current(),
            override_path.as_deref(),
        )
        .chosen()
        .filter(|i| i.support == Support::Supported)
        .map(|i| i.exe.clone())
    });
    if exe.is_none() {
        eprintln!("skipped: no Blender 5.x found");
    }
    exe.clone()
}

/// The generated models, made once: (rigged models, weld model).
fn models() -> Option<&'static (Made, Made)> {
    static MODELS: OnceLock<(Made, Made)> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    let exe = blender_exe()?;
    let _guard = LOCK.lock().unwrap();
    Some(MODELS.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blender_export");
        let _ = std::fs::remove_dir_all(&root);
        let (out, work) = (root.join("models"), root.join("work"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        let blender = Blender::new(exe);
        let make = |args: serde_json::Value| -> Made {
            blender
                .run(&MAKE_MODEL, None, &args, &work, &RunOptions::default())
                .unwrap()
                .result
        };
        (
            make(json!({"dir": out})),
            make(json!({"dir": out, "topology": true})),
        )
    }))
}

/// A copy of a generated model in its own folder (so a test can check nothing is written next to it).
fn copy_model(made: &Made, kind: &str) -> (tempfile::TempDir, PathBuf) {
    let src = &made.paths[kind];
    let dir = tempfile::tempdir().unwrap();
    let dst = dir.path().join(src.file_name().unwrap());
    std::fs::copy(src, &dst).unwrap();
    if src.extension().is_some_and(|e| e == "gltf") {
        let bin = src.with_extension("bin");
        std::fs::copy(&bin, dir.path().join(bin.file_name().unwrap())).unwrap();
    }
    (dir, dst)
}

fn fingerprint(path: &Path) -> (String, SystemTime, Vec<PathBuf>) {
    let hash = InputRecord::from_path(path).unwrap().hash;
    let mtime = std::fs::metadata(path).unwrap().modified().unwrap();
    let mut files: Vec<PathBuf> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    (hash, mtime, files)
}

fn blender() -> Blender {
    Blender::new(blender_exe().unwrap())
}

fn derive(path: &Path) -> ModelData {
    let work = tempfile::tempdir().unwrap();
    model::derive(&blender(), path, work.path(), &RunOptions::default())
        .unwrap()
        .model
}

/// The derive of the generated rigged model `kind`, made once and shared by the tests that export it (task 133);
/// it is read from the generated file itself, which must stay as it was (the export checks its own copy).
fn derived(made: &Made, kind: &str) -> ModelData {
    type Cell = Arc<OnceLock<ModelData>>;
    static DERIVED: Mutex<BTreeMap<String, Cell>> = Mutex::new(BTreeMap::new());
    let src = &made.paths[kind];
    // one cell per model, so different models are still read in parallel
    let cell = DERIVED
        .lock()
        .unwrap()
        .entry(src.to_string_lossy().into_owned())
        .or_default()
        .clone();
    cell.get_or_init(|| {
        let before = fingerprint(src);
        let d = derive(src);
        assert_eq!(
            fingerprint(src),
            before,
            "{kind}: the derive changed its input"
        );
        d
    })
    .clone()
}

fn run_export(path: &Path, derived: &ModelData, config: &AvatarConfig, cache: &Path) -> Outcome {
    let work = cache.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let out_dir = export::export_dir(cache);
    export::export(
        &blender(),
        &Request {
            model: path,
            derived,
            config,
            out_dir: &out_dir,
            targets: &[Target::Unity, Target::Resonite],
            additional: &[],
        },
        &work,
        &RunOptions::default(),
    )
    .unwrap()
}

fn config() -> AvatarConfig {
    AvatarConfig {
        name: "Rigged Avatar".into(),
        excluded_meshes: vec!["Excluded".into()],
        ..AvatarConfig::default()
    }
}

fn codes(o: &Outcome) -> Vec<&str> {
    o.warnings.iter().map(|w| w.code.as_str()).collect()
}

fn close(a: &Bounds, b: &Bounds) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(x, y)| (x - y).abs() < 1e-3)
}

fn mesh_names(c: &Contents) -> Vec<&str> {
    let mut v: Vec<&str> = c.meshes.iter().map(|m| m.name.as_str()).collect();
    v.sort();
    v
}

const KEYS: [&str; 4] = ["---- Face ----", "smile", "flat", "Shirt_off"];

/// What every input kind must give.
fn check_kind(kind: &str) {
    let Some((made, _)) = models() else {
        return;
    };
    let derived = derived(made, kind);
    let (dir, input) = copy_model(made, kind);
    let before = fingerprint(&input);
    let cache = tempfile::tempdir().unwrap();
    let o = run_export(&input, &derived, &config(), cache.path());

    // The input is untouched: same bytes, same mtime, nothing new next to it.
    assert_eq!(fingerprint(&input), before, "{kind}");
    drop(dir);

    // No error from the re-import check.
    let errors: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{kind}: {errors:#?}");
    assert!(codes(&o).contains(&export::WARN_BONE_PARENT), "{kind}");

    let expected_bounds = &made.bounds[kind];
    for target in [Target::Unity, Target::Resonite] {
        let file = o.file(target).unwrap();
        assert!(file.path.starts_with(export::export_dir(cache.path())));
        assert_eq!(file.path.extension().unwrap(), target.extension());
        assert_eq!(std::fs::metadata(&file.path).unwrap().len(), file.size);
        let back = &file.reimport;
        // Excluded and unrelated meshes are not in the file; hidden ones are.
        assert_eq!(
            mesh_names(back),
            ["Belt", "Body", "Hat", "Hidden", "Twin"],
            "{kind} {target:?}"
        );
        assert!(back.transforms_applied, "{kind} {target:?}");
        let body = back.mesh("Body").unwrap();
        assert_eq!(body.shape_keys, KEYS, "{kind} {target:?}");
        assert_eq!(
            body.material_slots,
            [Some("Skin".into()), Some("Cloth".into())]
        );
        assert_eq!(body.uv_layers.len(), 2);
        // Unity orders submeshes by the first face that uses them (glTF groups the faces by material).
        if matches!(kind, "blend" | "fbx") && target == Target::Unity {
            assert_eq!(back.mesh("Body").unwrap().submeshes, [1, 0], "{kind}");
            assert_eq!(o.exported.mesh("Body").unwrap().submeshes, [1, 0], "{kind}");
        }
        // Every transform is baked: the meshes are where they were in the world.
        for (name, bounds) in expected_bounds {
            let got = back.mesh(name).unwrap();
            assert!(
                close(&got.bounds, bounds),
                "{kind} {target:?} {name}: {:?} != {bounds:?}",
                got.bounds
            );
        }
        // The bone-parented hat is now skinned to its bone, so it follows it in Unity and Resonite.
        assert!(back.mesh("Hat").unwrap().skinned);
        let arm = back.armature.as_ref().unwrap();
        assert_eq!(arm.name, "Armature");
        let names: Vec<&str> = arm.bones.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Hips", "Spine", "Head"]);
        for (b, d) in arm
            .bones
            .iter()
            .zip(&derived.armature.as_ref().unwrap().bones)
        {
            for i in 0..3 {
                assert!((b.head[i] - d.head[i]).abs() < 1e-3, "{kind} {b:?} {d:?}");
            }
        }
    }
    // The prepared scene: every object at the origin.
    assert!(o.exported.transforms_applied);
}

#[test]
fn blend_export_applies_modifiers_and_keeps_shape_keys() {
    check_kind("blend");
    let Some((made, _)) = models() else {
        return;
    };
    let (_dir, input) = copy_model(made, "blend");
    let derived = derived(made, "blend");
    let cache = tempfile::tempdir().unwrap();
    let o = run_export(&input, &derived, &config(), cache.path());
    // The Mirror modifier is applied (twice the cube), the disabled Subdivision is not (with a notice).
    let unity = &o.file(Target::Unity).unwrap().reimport;
    let body = unity.mesh("Body").unwrap();
    assert_eq!((body.vertices, body.triangles), (16, 24));
    assert_eq!(body.uv_layers, ["UVMap", "UVSecond"]);
    // smile and Shirt_off move one vertex of the half, so two after mirroring; the separator and flat none.
    assert_eq!(body.moved_vertices, [0, 2, 0, 2]);
    assert_eq!(
        o.exported.mesh("Body").unwrap().moved_vertices,
        [0, 2, 0, 2]
    );
    let disabled: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.code == export::WARN_MODIFIER_DISABLED)
        .collect();
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0].args["modifier"], "Subdivision");
    // The files are named after the avatar, in the cache's export folder.
    let names: Vec<String> = std::fs::read_dir(export::export_dir(cache.path()))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.iter().all(|n| n.starts_with("Rigged")), "{names:?}");
}

/// Task 086: keys with Bake on are mixed into the mesh and left out of both files; a used key (here a toggle)
/// stays a key although its Bake is on. The re-import check expects the files without the baked keys.
#[test]
fn baked_shape_keys_are_left_out_of_the_files() {
    use avipack_core::config::{ShapeKeyConfig, ShapeKeyPurpose};
    let Some((made, _)) = models() else {
        return;
    };
    let (_dir, input) = copy_model(made, "blend");
    let derived = derived(made, "blend");
    let cache = tempfile::tempdir().unwrap();
    let mut c = config();
    let key = |key: &str, purpose, default_value| ShapeKeyConfig {
        mesh: "Body".into(),
        key: key.into(),
        purpose,
        default_value,
        bake: true,
    };
    c.shape_keys = vec![
        key("smile", ShapeKeyPurpose::Unassigned, 1.0),
        key("flat", ShapeKeyPurpose::Ignored, 0.0),
        key("Shirt_off", ShapeKeyPurpose::Toggle, 0.0),
    ];
    c.make_key_toggle("Body", "Shirt_off", None);
    assert_eq!(c.baked_keys().len(), 2);
    let o = run_export(&input, &derived, &c, cache.path());
    let errors: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    for target in [Target::Unity, Target::Resonite] {
        let body = o.file(target).unwrap().reimport.mesh("Body").unwrap();
        assert_eq!(
            body.shape_keys,
            ["---- Face ----", "Shirt_off"],
            "{target:?}"
        );
    }
    // Shirt_off still moves its two vertices (the bake moved the basis and it alike)
    assert_eq!(o.exported.mesh("Body").unwrap().moved_vertices, [0, 2]);
}

#[test]
fn scene_unit_scale_is_baked_into_metres() {
    check_kind("units");
}

#[test]
fn fbx_export() {
    check_kind("fbx");
}

#[test]
fn gltf_export() {
    check_kind("gltf");
}

#[test]
fn glb_export() {
    check_kind("glb");
}

#[test]
fn excluding_nothing_exports_every_picked_mesh() {
    let Some((made, _)) = models() else {
        return;
    };
    let (_dir, input) = copy_model(made, "blend");
    let derived = derived(made, "blend");
    let cache = tempfile::tempdir().unwrap();
    let o = run_export(&input, &derived, &AvatarConfig::default(), cache.path());
    assert!(
        o.warnings.iter().all(|w| w.severity != Severity::Error),
        "{:#?}",
        o.warnings
    );
    let unity = &o.file(Target::Unity).unwrap().reimport;
    assert_eq!(
        mesh_names(unity),
        ["Belt", "Body", "Excluded", "Hat", "Hidden", "Twin"]
    );
    assert!(o.file(Target::Unity).unwrap().path.ends_with("avatar.fbx"));
}

#[test]
fn modifier_that_changes_topology_per_key_is_left_out() {
    let Some((_, weld)) = models() else {
        return;
    };
    let (_dir, input) = copy_model(weld, "blend");
    let before = fingerprint(&input);
    let derived = derive(&input);
    assert!(derived.armature.is_none());
    let cache = tempfile::tempdir().unwrap();
    let o = run_export(&input, &derived, &AvatarConfig::default(), cache.path());
    assert_eq!(fingerprint(&input), before);
    let w: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.code == export::WARN_MODIFIER_TOPOLOGY)
        .collect();
    assert_eq!(w.len(), 1, "{:#?}", o.warnings);
    assert_eq!(w[0].args["key"], "pinch");
    assert_eq!(w[0].severity, Severity::Error);
    // The keys are kept, the Weld is not applied.
    let blob = o
        .file(Target::Unity)
        .unwrap()
        .reimport
        .mesh("Blob")
        .unwrap();
    assert_eq!(blob.shape_keys, ["pinch"]);
    assert_eq!(blob.vertices, 8);
    assert!(o.file(Target::Unity).unwrap().reimport.armature.is_none());
}

/// The backwards model (`backwards.blend`), made once.
fn backwards_model() -> Option<&'static Made> {
    static MODEL: OnceLock<Made> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    let exe = blender_exe()?;
    let _guard = LOCK.lock().unwrap();
    Some(MODEL.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blender_export_backwards");
        let _ = std::fs::remove_dir_all(&root);
        let (out, work) = (root.join("models"), root.join("work"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        Blender::new(exe)
            .run(
                &MAKE_MODEL,
                None,
                &json!({"dir": out, "backwards": true}),
                &work,
                &RunOptions::default(),
            )
            .unwrap()
            .result
    }))
}

/// A character facing +Y (its left hand at -X) is turned around to face -Y in both files, like Resonite's importer
/// turns a model facing the wrong way; the input stays as it is.
#[test]
fn a_model_facing_backwards_is_turned_around() {
    let Some(made) = backwards_model() else {
        return;
    };
    let (_dir, input) = copy_model(made, "blend");
    let before = fingerprint(&input);
    let derived = derive(&input);
    let cache = tempfile::tempdir().unwrap();
    let o = run_export(&input, &derived, &AvatarConfig::default(), cache.path());
    assert_eq!(fingerprint(&input), before);
    let errors: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    let turned: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.code == export::WARN_TURNED_AROUND)
        .collect();
    assert_eq!(turned.len(), 1, "{:#?}", o.warnings);
    assert_eq!(turned[0].severity, Severity::Info);
    for target in [Target::Unity, Target::Resonite] {
        let back = &o.file(target).unwrap().reimport;
        let arm = back.armature.as_ref().unwrap();
        let x = |name: &str| arm.bones.iter().find(|b| b.name == name).unwrap().head[0];
        assert!(
            x("Hand.L") > 0.5 && x("Hand.R") < -0.5,
            "{target:?}: {:?}",
            arm.bones
        );
        let body = back.mesh("Body").unwrap();
        assert!(body.bounds[0][0] > 0.3, "{target:?}: {:?}", body.bounds);
    }
}
