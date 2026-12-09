//! Which collections of a `.blend` are read (task 071), through the real Blender. Skipped (passes with a note) when
//! no supported Blender is installed; `AVIPACK_BLENDER` points the tests at a specific executable.
//!
//! The model is made once per test run by `tests/blender/make_collections_model.py` in Cargo's test temp folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use avipack_core::config::AvatarConfig;
use avipack_core::derived::{ModelData, SkipReason};
use avipack_core::model::export::{self, Request, Target};
use avipack_core::model::{self, ModelDerive, collections, wireframe};
use avipack_core::storage::CollectionPicks;
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use serde_json::json;

const MAKE_MODEL: Script<'static> = Script {
    name: "make_collections_model.py",
    code: include_str!("blender/make_collections_model.py"),
};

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

/// The generated `.blend`, made once.
fn model_path() -> Option<&'static PathBuf> {
    static MODEL: OnceLock<PathBuf> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    blender_exe()?;
    let _guard = LOCK.lock().unwrap();
    Some(MODEL.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blender_collections");
        let _ = std::fs::remove_dir_all(&root);
        let (out, work) = (root.join("models"), root.join("work"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        let made: BTreeMap<String, PathBuf> = blender()
            .run(
                &MAKE_MODEL,
                None,
                &json!({"dir": out}),
                &work,
                &RunOptions::default(),
            )
            .unwrap()
            .result;
        made["blend"].clone()
    }))
}

/// Reads the model with `picks`, writing its material preview to `preview`.
fn derive(picks: &CollectionPicks, preview: &Path) -> ModelDerive {
    let work = tempfile::tempdir().unwrap();
    model::derive_with_preview(
        &blender(),
        model_path().unwrap(),
        work.path(),
        &RunOptions::default(),
        Some(preview),
        picks,
    )
    .unwrap()
}

fn mesh_names(m: &ModelData) -> Vec<&str> {
    let mut v: Vec<&str> = m.meshes.iter().map(|x| x.name.as_str()).collect();
    v.sort();
    v
}

fn skipped(m: &ModelData, name: &str) -> Option<SkipReason> {
    m.skipped_objects
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.reason)
}

fn wire_materials(preview: &Path) -> Vec<String> {
    let w = wireframe::read(preview).unwrap();
    let mut names: Vec<String> = w.materials.iter().map(|m| m.name.clone()).collect();
    names.sort();
    names
}

#[test]
fn the_tree_and_the_default_pick() {
    if model_path().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let preview = dir.path().join("x.wire");
    let d = derive(&CollectionPicks::new(), &preview);
    let m = &d.model;
    // name, parent, meshes, armatures, excluded, picked
    type Row<'a> = (&'a str, Option<&'a str>, u32, u32, bool, bool);
    let tree: Vec<Row> = m
        .collections
        .iter()
        .map(|c| {
            (
                c.name.as_str(),
                c.parent.as_deref(),
                c.meshes,
                c.armatures,
                c.excluded,
                c.picked,
            )
        })
        .collect();
    assert_eq!(
        tree,
        [
            ("Avatar", None, 2, 1, false, true),
            ("Outfit", Some("Avatar"), 1, 0, false, true),
            ("Old outfit", Some("Outfit"), 1, 0, false, true),
            ("Refs", None, 1, 0, true, false),
            ("Spare rig", None, 0, 1, false, true),
        ]
    );
    assert!(collections::offered(&m.collections));
    assert!(collections::same_picks(
        &m.collections,
        &CollectionPicks::new()
    ));
    // the excluded collection is left out by default; the scene's own collection is always read
    assert_eq!(mesh_names(m), ["Body", "OldShirt", "Root", "Shirt"]);
    assert_eq!(skipped(m, "RefBody"), Some(SkipReason::CollectionNotPicked));
    assert_eq!(skipped(m, "Cape"), Some(SkipReason::UnrelatedMesh));
    assert_eq!(skipped(m, "Armature2"), Some(SkipReason::OtherArmature));
    assert_eq!(m.armature.as_ref().unwrap().name, "Armature");
    assert_eq!(
        wire_materials(&preview),
        ["Body", "OldShirt", "Root", "Shirt"]
    );
}

#[test]
fn picks_leave_collections_out_of_derive_preview_and_export() {
    if model_path().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let preview = dir.path().join("x.wire");
    let picks: CollectionPicks = [
        // a parent left out: its child "Old outfit" goes with it
        ("Outfit".to_owned(), false),
        ("Refs".to_owned(), true),
        ("Spare rig".to_owned(), false),
    ]
    .into();
    let d = derive(&picks, &preview);
    let m = &d.model;
    let picked: Vec<(&str, bool)> = m
        .collections
        .iter()
        .map(|c| (c.name.as_str(), c.picked))
        .collect();
    assert_eq!(
        picked,
        [
            ("Avatar", true),
            ("Outfit", false),
            ("Old outfit", false),
            ("Refs", true),
            ("Spare rig", false),
        ]
    );
    assert!(collections::same_picks(&m.collections, &picks));
    assert!(!collections::same_picks(
        &m.collections,
        &CollectionPicks::new()
    ));
    assert_eq!(mesh_names(m), ["Body", "RefBody", "Root"]);
    for name in ["Shirt", "OldShirt", "Armature2"] {
        assert_eq!(
            skipped(m, name),
            Some(SkipReason::CollectionNotPicked),
            "{name}"
        );
    }
    // Cape's armature is left out: a warning, and it is read like a mesh without one
    let warned: Vec<_> = d
        .warnings
        .iter()
        .filter(|w| w.code == "warn-blender-armature-not-read")
        .collect();
    assert_eq!(warned.len(), 1, "{:?}", d.warnings);
    assert_eq!(warned[0].args["mesh"], "Cape");
    assert_eq!(warned[0].args["armature"], "Armature2");
    assert_eq!(skipped(m, "Cape"), Some(SkipReason::UnrelatedMesh));
    assert!(
        !d.warnings
            .iter()
            .any(|w| w.code == "warn-blender-several-armatures")
    );
    assert_eq!(wire_materials(&preview), ["Body", "RefBody", "Root"]);

    // the export has what derive read, the picked excluded collection included
    let cache = dir.path().join("cache");
    let work = cache.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let out_dir = export::export_dir(&cache);
    let config = AvatarConfig {
        name: "Collections".into(),
        ..AvatarConfig::default()
    };
    let o = export::export(
        &blender(),
        &Request {
            model: model_path().unwrap(),
            derived: m,
            config: &config,
            out_dir: &out_dir,
            targets: &[Target::Unity],
            additional: &[],
        },
        &work,
        &RunOptions::default(),
    )
    .unwrap();
    for file in &o.files {
        let mut names: Vec<&str> = file
            .reimport
            .meshes
            .iter()
            .map(|x| x.name.as_str())
            .collect();
        names.sort();
        assert_eq!(names, ["Body", "RefBody", "Root"], "{:?}", file.target);
    }
}
