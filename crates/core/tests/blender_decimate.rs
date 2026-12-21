//! Decimation and clones through the real Blender (plan/007). Skipped (passes with a note) when no supported
//! Blender is installed; `AVIPACK_BLENDER` points the tests at a specific executable.
//!
//! The model is made once per test run by `tests/blender/make_decimate_model.py` in Cargo's test temp folder; the
//! exported files are read back by `tests/blender/key_regions.py`, which reports where each shape key moves.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use avipack_core::config::{AvatarConfig, Decimation, MeshClone};
use avipack_core::derived::{ModelData, Severity};
use avipack_core::model::export::{self, Outcome, Request, Target};
use avipack_core::model::{self, SCENE_MODULE};
use avipack_core::storage::InputRecord;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use serde::Deserialize;
use serde_json::json;

const MAKE_MODEL: Script<'static> = Script {
    name: "make_decimate_model.py",
    code: include_str!("blender/make_decimate_model.py"),
};

const KEY_REGIONS: Script<'static> = Script {
    name: "key_regions.py",
    code: include_str!("blender/key_regions.py"),
};

const KEYS: [&str; 3] = ["top_up", "side_out", "flat"];

#[derive(Deserialize)]
struct Region {
    min: [f32; 3],
    max: [f32; 3],
    direction: [f32; 3],
}

#[derive(Deserialize)]
struct Made {
    paths: BTreeMap<String, PathBuf>,
    regions: BTreeMap<String, Option<Region>>,
}

#[derive(Debug, Deserialize)]
struct KeyRegion {
    moved: u32,
    min: [f32; 3],
    max: [f32; 3],
    mean: [f32; 3],
}

#[derive(Debug, Deserialize)]
struct MeshRegions {
    triangles: u32,
    keys: BTreeMap<String, Option<KeyRegion>>,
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

fn blender() -> Blender {
    Blender::new(blender_exe().unwrap())
}

fn made() -> Option<&'static Made> {
    static MADE: OnceLock<Made> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    blender_exe()?;
    let _guard = LOCK.lock().unwrap();
    Some(MADE.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blender_decimate");
        let _ = std::fs::remove_dir_all(&root);
        let (out, work) = (root.join("models"), root.join("work"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        blender()
            .run(
                &MAKE_MODEL,
                None,
                &json!({"dir": out}),
                &work,
                &RunOptions::default(),
            )
            .unwrap()
            .result
    }))
}

fn config() -> AvatarConfig {
    AvatarConfig {
        name: "Decimated".into(),
        decimation: BTreeMap::from([
            ("Body".into(), Decimation { ratio: 0.5 }),
            ("Cape".into(), Decimation { ratio: 0.5 }),
        ]),
        clones: vec![
            MeshClone {
                name: "Body_Low".into(),
                source: "Body".into(),
                decimation: Some(Decimation { ratio: 0.25 }),
                enabled: false,
            },
            MeshClone {
                name: "Body_Copy".into(),
                source: "Body".into(),
                decimation: None,
                enabled: false,
            },
            // takes the name of an object that is not exported
            MeshClone {
                name: "Prop".into(),
                source: "Hat".into(),
                decimation: Some(Decimation { ratio: 0.5 }),
                enabled: false,
            },
        ],
        ..AvatarConfig::default()
    }
}

fn regions(path: &Path, kind: &str) -> BTreeMap<String, MeshRegions> {
    let work = tempfile::tempdir().unwrap();
    blender()
        .run_with_modules(
            &KEY_REGIONS,
            &[SCENE_MODULE],
            None,
            &json!({"path": path, "kind": kind}),
            work.path(),
            &RunOptions::default(),
        )
        .unwrap()
        .result
}

/// The derive of the generated model `kind`, read once per model and shared by the tests (task 133).
fn derived(made: &Made, kind: &str) -> ModelData {
    type Cell = Arc<OnceLock<ModelData>>;
    static DERIVED: Mutex<BTreeMap<String, Cell>> = Mutex::new(BTreeMap::new());
    let cell = DERIVED
        .lock()
        .unwrap()
        .entry(kind.to_owned())
        .or_default()
        .clone();
    cell.get_or_init(|| {
        let work = tempfile::tempdir().unwrap();
        model::derive(
            &blender(),
            &made.paths[kind],
            work.path(),
            &RunOptions::default(),
        )
        .unwrap()
        .model
    })
    .clone()
}

fn export_kind(kind: &str) -> Option<(ModelData, Outcome, tempfile::TempDir)> {
    let made = made()?;
    let src = &made.paths[kind];
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join(src.file_name().unwrap());
    std::fs::copy(src, &input).unwrap();
    let hash = InputRecord::from_path(&input).unwrap().hash;

    let derived = derived(made, kind);
    let cache = tempfile::tempdir().unwrap();
    let work = cache.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let out_dir = export::export_dir(cache.path());
    let config = config();
    let outcome = export::export(
        &blender(),
        &Request {
            model: &input,
            derived: &derived,
            config: &config,
            out_dir: &out_dir,
            targets: &[Target::Unity, Target::Resonite],
            additional: &[],
        },
        &work,
        &RunOptions::default(),
    )
    .unwrap();
    // The input is never changed and nothing is written next to it.
    assert_eq!(InputRecord::from_path(&input).unwrap().hash, hash);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    Some((derived, outcome, cache))
}

/// Within `margin` of the source region: the key still moves the same part of the mesh.
fn inside(got: &KeyRegion, want: &Region, margin: f32) -> bool {
    (0..3).all(|i| got.min[i] >= want.min[i] - margin && got.max[i] <= want.max[i] + margin)
}

fn same_direction(mean: &[f32; 3], dir: &[f32; 3]) -> bool {
    let len = mean.iter().map(|c| c * c).sum::<f32>().sqrt();
    len > 0.0 && mean.iter().zip(dir).map(|(a, b)| a * b).sum::<f32>() / len > 0.95
}

fn check_kind(kind: &str) {
    let Some((derived, o, _cache)) = export_kind(kind) else {
        return;
    };
    let made = made().unwrap();
    let errors: Vec<_> = o
        .warnings
        .iter()
        .filter(|w| w.severity != Severity::Info)
        .collect();
    assert!(errors.is_empty(), "{kind}: {errors:#?}");

    // Triangle counts before / after, for every decimated mesh and clone.
    let source = |n: &str| derived.meshes.iter().find(|m| m.name == n).unwrap();
    let body_tris = o.exported.mesh("Body_Copy").unwrap().triangles;
    assert_eq!(body_tris, source("Body").triangles, "{kind}");
    let report: BTreeMap<&str, _> = o.decimation.iter().map(|d| (d.mesh.as_str(), d)).collect();
    assert_eq!(report.len(), 5, "{kind}: {:?}", o.decimation);
    for (mesh, src, ratio) in [
        ("Body", None, 0.5),
        // the two shells of a duplicated surface are not merged (that would lose faces)
        ("Cape", None, 0.5),
        ("Body_Low", Some("Body"), 0.25),
        ("Body_Copy", Some("Body"), 1.0),
        ("Prop", Some("Hat"), 0.5),
    ] {
        let d = report[mesh];
        assert_eq!(d.source.as_deref(), src, "{kind} {mesh}");
        assert_eq!(d.ratio, ratio, "{kind} {mesh}");
        assert_eq!(
            d.triangles_before,
            source(src.unwrap_or(mesh)).triangles,
            "{kind} {mesh}"
        );
        assert_eq!(d.triangles_after, o.exported.mesh(mesh).unwrap().triangles);
        let kept = d.triangles_after as f32 / d.triangles_before as f32;
        assert!(
            (kept - ratio).abs() <= 0.1,
            "{kind} {mesh}: kept {kept}, asked {ratio}"
        );
    }

    for target in [Target::Unity, Target::Resonite] {
        let file = o.file(target).unwrap();
        let back = &file.reimport;
        // The clones are separate meshes with the names from the config.
        let mut names: Vec<&str> = back.meshes.iter().map(|m| m.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["Body", "Body_Copy", "Body_Low", "Cape", "Hat", "Prop"],
            "{kind} {target:?}"
        );
        for name in ["Body", "Body_Low", "Body_Copy"] {
            let m = back.mesh(name).unwrap();
            assert_eq!(m.shape_keys, KEYS, "{kind} {target:?} {name}");
            assert_eq!(
                m.material_slots,
                [Some("Skin".into()), Some("Cloth".into())]
            );
            assert_eq!(m.uv_layers.len(), 2);
            assert!(m.skinned, "{kind} {target:?} {name}");
        }
        assert!(back.mesh("Prop").unwrap().skinned);

        // Each key still moves the same region, in the same direction, and a key that moved nothing still doesn't.
        let ext = target.extension();
        let read = regions(&file.path, ext);
        for name in ["Body", "Body_Low", "Body_Copy"] {
            let mesh = &read[name];
            assert_eq!(
                mesh.triangles,
                o.exported.mesh(name).unwrap().triangles,
                "{kind} {target:?} {name}"
            );
            for key in KEYS {
                let got = &mesh.keys[key];
                match (&made.regions[key], got) {
                    (None, None) => {}
                    (Some(want), Some(got)) => {
                        // An exact copy moves exactly the region; a merged vertex may come from just outside it.
                        let margin = if name == "Body_Copy" { 1e-3 } else { 0.15 };
                        assert!(
                            inside(got, want, margin),
                            "{kind} {target:?} {name} {key}: {got:?}"
                        );
                        assert!(
                            same_direction(&got.mean, &want.direction),
                            "{kind} {target:?} {name} {key}: {got:?}"
                        );
                        assert!(got.moved > 0);
                    }
                    (want, got) => panic!(
                        "{kind} {target:?} {name} {key}: moved {:?}, expected {}",
                        got,
                        want.is_some()
                    ),
                }
            }
        }
    }
}

#[test]
fn blend_decimation_keeps_shape_keys_and_makes_clones() {
    check_kind("blend");
}

#[test]
fn glb_decimation_keeps_shape_keys_and_makes_clones() {
    check_kind("glb");
}

#[test]
fn invalid_settings_are_left_out_with_warnings() {
    let Some(made) = made() else {
        return;
    };
    let input = &made.paths["blend"];
    let derived = derived(made, "blend");
    let config = AvatarConfig {
        name: "Invalid".into(),
        decimation: BTreeMap::from([
            ("Body".into(), Decimation { ratio: 0.0 }),
            ("Prop".into(), Decimation { ratio: 0.5 }),
        ]),
        clones: vec![MeshClone {
            name: "Hat".into(),
            source: "Body".into(),
            decimation: None,
            enabled: false,
        }],
        ..AvatarConfig::default()
    };
    let cache = tempfile::tempdir().unwrap();
    let work = cache.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let o = export::export(
        &blender(),
        &Request {
            model: input,
            derived: &derived,
            config: &config,
            out_dir: &export::export_dir(cache.path()),
            targets: &[Target::Unity],
            additional: &[],
        },
        &work,
        &RunOptions::default(),
    )
    .unwrap();
    let codes: Vec<&str> = o.warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(
        codes,
        [
            model::decimate::WARN_DECIMATION_RATIO,
            model::decimate::WARN_DECIMATION_MESH,
            model::decimate::WARN_CLONE_NAME
        ]
    );
    assert!(o.decimation.is_empty());
    let back = &o.file(Target::Unity).unwrap().reimport;
    assert_eq!(
        back.mesh("Body").unwrap().triangles,
        derived.meshes[0].triangles
    );
    assert_eq!(back.meshes.len(), 3);
}
