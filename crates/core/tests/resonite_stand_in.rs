//! The live comparison's stand-in GLB (task 134, `resonite::stand_in`): for Blender's test models, the expected
//! tree built from the read data alone equals the one built from the real export's GLB, key for key and value for
//! value (floats within 1e-4). Only `StaticMesh.URL` is left out: the hash of the mesh geometry, which the stand-in
//! does not have (and ResoniteLink can't read). Skipped (passes with a note) when no supported Blender is
//! installed; `AVIPACK_BLENDER` picks one. The humanoid with additional models (merged bones and meshes) is checked
//! in `blender_additional`, on its export.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use avipack_core::config::{
    AvatarConfig, Decimation, MeshClone, ShapeKeyConfig, ShapeKeyPurpose, Variant,
};
use avipack_core::derived::DerivedData;
use avipack_core::model::export::{self, Request, Target};
use avipack_core::model::{self};
use avipack_core::resonite::expected::{Key, KeyedTree, Ty, Typed, Val};
use avipack_core::resonite::glb;
use avipack_core::resonite::stand_in::Project;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use serde::Deserialize;
use serde_json::json;

const EXPORT_MODEL: Script<'static> = Script {
    name: "make_export_model.py",
    code: include_str!("blender/make_export_model.py"),
};
const STAND_IN_MODEL: Script<'static> = Script {
    name: "make_stand_in_model.py",
    code: include_str!("blender/make_stand_in_model.py"),
};

/// What the stand-in can't know: the geometry's hash.
const GEOMETRY_ONLY: &[&str] = &["StaticMesh.URL"];

#[derive(Deserialize)]
struct Made {
    paths: BTreeMap<String, PathBuf>,
}

fn blender() -> Option<Blender> {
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
    exe.map(Blender::new)
}

fn make(blender: &Blender, script: &Script<'_>, args: serde_json::Value, dir: &Path) -> Made {
    let work = dir.join(format!("work-{}", script.name));
    std::fs::create_dir_all(&work).unwrap();
    let mut args = args;
    args["dir"] = json!(dir);
    blender
        .run(script, None, &args, &work, &RunOptions::default())
        .unwrap()
        .result
}

/// The rigged model's config: a decimated clone of the body and an exact one of the hat, the hidden mesh
/// decimated, a baked key, a variant without the body.
fn rigged_config() -> AvatarConfig {
    AvatarConfig {
        name: "Rigged Avatar".into(),
        excluded_meshes: vec!["Excluded".into()],
        clones: vec![
            MeshClone {
                name: "Body Light".into(),
                source: "Body".into(),
                decimation: Some(Decimation { ratio: 0.5 }),
                enabled: false,
            },
            MeshClone {
                name: "aaa Hat".into(),
                source: "Hat".into(),
                decimation: None,
                enabled: true,
            },
        ],
        decimation: [("Hidden".to_owned(), Decimation { ratio: 0.5 })].into(),
        shape_keys: vec![ShapeKeyConfig {
            mesh: "Body".into(),
            key: "smile".into(),
            purpose: ShapeKeyPurpose::Unassigned,
            default_value: 0.5,
            bake: true,
        }],
        variants: vec![Variant {
            name: "Light".into(),
            removed: ["Body".to_owned()].into(),
            toggle_defaults: Default::default(),
            unity: true,
            resonite: true,
            quest: false,
        }],
        ..AvatarConfig::default()
    }
}

/// Every value by key, the geometry-only members left out.
fn values(tree: &KeyedTree) -> BTreeMap<String, Typed> {
    tree.entries()
        .into_iter()
        .filter(|(k, _)| !geometry_only(k))
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn geometry_only(k: &Key) -> bool {
    k.component.as_ref().is_some_and(|c| {
        GEOMETRY_ONLY
            .iter()
            .any(|g| *g == format!("{}.{}", c.short_type(), k.member))
    })
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-4 * a.abs().max(b.abs()).max(1.0)
}

/// Values within 1e-4 (relative above 1); a rotation the same as its negation, as the comparison has it (a half
/// turn's `w` is near 0 and its sign float noise).
fn same(a: &Val, b: &Val, rotation: bool) -> bool {
    match (a, b) {
        (Val::Float(x), Val::Float(y)) => close(*x, *y),
        (Val::Floats(x), Val::Floats(y)) => {
            x.len() == y.len()
                && (x.iter().zip(y).all(|(x, y)| close(*x, *y))
                    || rotation && x.iter().zip(y).all(|(x, y)| close(*x, -*y)))
        }
        (Val::Color(x, p), Val::Color(y, q)) => {
            p == q && x.iter().zip(y).all(|(x, y)| close(*x, *y))
        }
        (Val::Struct(x), Val::Struct(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((n, x), (m, y))| n == m && same(x, y, rotation))
        }
        _ => a == b,
    }
}

fn is_rotation(ty: &Option<Ty>) -> bool {
    matches!(ty, Some(Ty::FloatQ)) || matches!(ty, Some(Ty::Array(t)) if **t == Ty::FloatQ)
}

/// The trees of the stand-in and of the real GLB for the base avatar and every variant, compared (also used by
/// `blender_additional`, which exports the humanoid with additional models).
pub fn assert_same(case: &str, derived: &DerivedData, config: &AvatarConfig, glb_path: &Path) {
    let started = std::time::Instant::now();
    let stand_in = Project::new(derived, config).unwrap();
    drop(stand_in.expected(config, None));
    eprintln!("{case}: the stand-in's tree in {:?}", started.elapsed());
    let real = Project::with_model(derived, config, glb::Model::read(glb_path).unwrap()).unwrap();
    let variants =
        std::iter::once(None).chain(config.variants.iter().map(|v| Some(v.name.as_str())));
    for variant in variants {
        let ours = values(&stand_in.expected(config, variant).unwrap());
        let theirs = values(&real.expected(config, variant).unwrap());
        let only_ours: Vec<&String> = ours.keys().filter(|k| !theirs.contains_key(*k)).collect();
        let only_theirs: Vec<&String> = theirs.keys().filter(|k| !ours.contains_key(*k)).collect();
        assert!(
            only_ours.is_empty() && only_theirs.is_empty(),
            "{case} {variant:?}: only in the stand-in {only_ours:#?}, only in the export {only_theirs:#?}"
        );
        let differ: Vec<String> = ours
            .iter()
            .filter(|(k, v)| {
                v.ty != theirs[*k].ty || !same(&v.value, &theirs[*k].value, is_rotation(&v.ty))
            })
            .map(|(k, v)| format!("{k}: {:?} vs {:?}", v, theirs[k]))
            .collect();
        assert!(differ.is_empty(), "{case} {variant:?}: {differ:#?}");
        assert!(ours.len() > 50, "{case}: {} values", ours.len());
    }
}

/// Derives and exports `input` (Resonite only) and compares the trees.
fn check(blender: &Blender, dir: &Path, case: &str, input: &Path, config: &AvatarConfig) {
    let work = dir.join(case);
    std::fs::create_dir_all(work.join("derive")).unwrap();
    let data = model::derive(blender, input, &work.join("derive"), &RunOptions::default())
        .unwrap()
        .model;
    assert!(data.glb.is_some(), "{case}: the read gives the GLB's shape");
    let cache = work.join("cache");
    std::fs::create_dir_all(cache.join("work")).unwrap();
    let started = std::time::Instant::now();
    let outcome = export::export(
        blender,
        &Request {
            model: input,
            derived: &data,
            config,
            out_dir: &export::export_dir(&cache),
            targets: &[Target::Resonite],
            additional: &[],
        },
        &cache.join("work"),
        &RunOptions::default(),
    )
    .unwrap();
    eprintln!("{case}: the export in {:?}", started.elapsed());
    let derived = DerivedData {
        model: Some(data),
        ..Default::default()
    };
    assert_same(
        case,
        &derived,
        config,
        &outcome.file(Target::Resonite).unwrap().path,
    );
}

#[test]
fn the_stand_in_builds_the_exports_tree() {
    let Some(blender) = blender() else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let rigged = make(&blender, &EXPORT_MODEL, json!({}), dir);
    let config = rigged_config();
    // the .blend, and the same scene as FBX and GLB (other names, no modifiers, other bone axes)
    for kind in ["blend", "fbx", "glb"] {
        check(&blender, dir, kind, &rigged.paths[kind], &config);
    }
    // a model facing +Y: turned around
    let backwards = make(&blender, &EXPORT_MODEL, json!({"backwards": true}), dir);
    let plain = AvatarConfig {
        name: "Backwards".into(),
        ..AvatarConfig::default()
    };
    check(
        &blender,
        dir,
        "backwards",
        &backwards.paths["blend"],
        &plain,
    );
    // names, slots, keys and weights
    let scene = make(&blender, &STAND_IN_MODEL, json!({}), dir);
    check(&blender, dir, "scene", &scene.paths["blend"], &plain);
}
