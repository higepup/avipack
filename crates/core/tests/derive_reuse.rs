//! Which inputs the derive step reads again: an unchanged Unity project and unchanged texture files keep their
//! earlier results, a change or a derive from another app version reads them again. The model is always the
//! reused stand-in from the previous derive, so no Blender is needed.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use avipack_core::config::{Platform, Targets};
use avipack_core::derive::{self, APP_VERSION, Outcome, Request, Step};
use avipack_core::derived::{DerivedData, ModelData, ModelKind};
use avipack_core::model::wireframe;
use avipack_core::storage::{InputRecord, Inputs};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unity-project")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn png(path: &Path, rgb: [u8; 3]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(4, 4, |x, _| {
        image::Rgb([rgb[0], rgb[1].wrapping_add(x as u8 * 40), rgb[2]])
    })
    .save(path)
    .unwrap();
}

/// The material preview an earlier derive left in the cache for the model input `path` (task 049): without it
/// the model is read again.
fn keep_preview(cache: &Path, inputs: &Inputs, path: &Path) -> PathBuf {
    let file = wireframe::file_path(cache, &inputs.get(path).unwrap().hash);
    wireframe::write(&file, &wireframe::Wireframe::default()).unwrap();
    file
}

struct Setup {
    _tmp: tempfile::TempDir,
    req: Request,
    project: PathBuf,
    textures: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let model = tmp.path().join("user").join("avatar.blend");
    fs::create_dir_all(model.parent().unwrap()).unwrap();
    fs::write(&model, b"not really a blend").unwrap();
    let project = tmp.path().join("user").join("project");
    copy_dir(&fixture(), &project);
    let textures = tmp.path().join("user").join("textures");
    png(&textures.join("Body_BaseColor.png"), [200, 10, 10]);
    png(&textures.join("Body_Normal.png"), [128, 128, 255]);

    let mut previous_inputs = Inputs::default();
    previous_inputs.upsert(InputRecord::from_path(&model).unwrap());
    let previous = DerivedData {
        app_version: APP_VERSION.into(),
        model: Some(ModelData {
            glb: Some(Default::default()),
            kind: ModelKind::Blend,
            armature: None,
            meshes: vec![],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        }),
        ..DerivedData::default()
    };
    keep_preview(&tmp.path().join("cache"), &previous_inputs, &model);
    let req = Request {
        model: Some(model),
        textures: vec![textures.clone()],
        unity_project: Some(project.clone()),
        avatar_name: "Example".into(),
        previous_inputs,
        previous: Some(previous),
        cache_dir: tmp.path().join("cache"),
        ..Request::default()
    };
    Setup {
        _tmp: tmp,
        req,
        project,
        textures,
    }
}

/// Runs the derive and returns its outcome and the steps it reported.
fn run(req: &Request) -> (Outcome, Vec<Step>) {
    let mut steps = Vec::new();
    let out = derive::run(req, &Arc::new(AtomicBool::new(false)), &mut |_, s| {
        steps.push(s)
    })
    .unwrap();
    (out, steps)
}

fn next(req: &mut Request, out: &Outcome) {
    req.previous_inputs = out.inputs.clone();
    req.previous = Some(out.derived.clone());
}

fn unity_read(steps: &[Step]) -> bool {
    steps.iter().any(|s| matches!(s, Step::UnityProject(_)))
}

fn unity_reused(steps: &[Step]) -> bool {
    steps
        .iter()
        .any(|s| matches!(s, Step::UnityProjectUnchanged(_)))
}

#[test]
fn unchanged_unity_project_is_not_read_again() {
    let mut s = setup();
    let (first, steps) = run(&s.req);
    assert!(unity_read(&steps));
    assert!(first.derived.unity_project.is_some());
    assert_eq!(first.derived.app_version, APP_VERSION);

    // What an open editor writes does not count as a change.
    fs::create_dir_all(s.project.join("Temp")).unwrap();
    fs::write(s.project.join("Temp/UnityLockfile"), b"lock").unwrap();
    next(&mut s.req, &first);
    let (second, steps) = run(&s.req);
    assert!(unity_reused(&steps) && !unity_read(&steps), "{steps:?}");
    assert_eq!(second.derived.unity_project, first.derived.unity_project);
    let unity_codes = |d: &DerivedData| {
        d.warnings
            .iter()
            .filter(|w| w.code.starts_with("warn-unity-"))
            .map(|w| w.code.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(unity_codes(&second.derived), unity_codes(&first.derived));

    // A changed `.meta` is read again.
    let meta = s.project.join("Assets/Avipack/Example/Example.fbx.meta");
    let text = fs::read_to_string(&meta).unwrap();
    fs::write(&meta, format!("{text}\n")).unwrap();
    next(&mut s.req, &second);
    let (_, steps) = run(&s.req);
    assert!(unity_read(&steps), "{steps:?}");
}

#[test]
fn unchanged_texture_files_keep_their_results() {
    let mut s = setup();
    let (first, _) = run(&s.req);
    assert!(!first.derived.texture_sets.is_empty());

    next(&mut s.req, &first);
    let (second, _) = run(&s.req);
    assert_eq!(second.derived.texture_sets, first.derived.texture_sets);
    assert_eq!(second.derived.texture_files, first.derived.texture_files);
    assert_eq!(second.derived.warnings, first.derived.warnings);

    // A changed image is read again: a new map shows up in the set.
    png(&s.textures.join("Body_Emission.png"), [0, 0, 200]);
    next(&mut s.req, &second);
    let (third, _) = run(&s.req);
    let maps = |d: &DerivedData| d.texture_sets.iter().map(|t| t.maps.len()).sum::<usize>();
    assert_eq!(maps(&third.derived), maps(&first.derived) + 1);

    // A removed texture input is not kept from the earlier results.
    s.req.textures.clear();
    next(&mut s.req, &third);
    let (fourth, _) = run(&s.req);
    assert!(fourth.derived.texture_sets.is_empty());
}

#[test]
fn results_of_another_app_version_are_not_reused() {
    let mut s = setup();
    let (first, _) = run(&s.req);
    next(&mut s.req, &first);
    let mut previous = first.derived.clone();
    previous.app_version = "0.0.0-older".into();
    // Even the unchanged model is not reused from an older app's results, so it goes to Blender.
    s.req.previous = Some(previous);
    let steps = std::cell::RefCell::new(Vec::new());
    let result = derive::run(&s.req, &Arc::new(AtomicBool::new(false)), &mut |_, st| {
        steps.borrow_mut().push(st)
    });
    // With nothing reusable the model goes to Blender: either it is not installed or it can't read the stand-in.
    assert!(result.is_err());
    assert!(
        steps
            .borrow()
            .iter()
            .any(|st| matches!(st, Step::FindingBlender))
    );
}

#[test]
fn without_unity_the_unity_project_is_not_read() {
    let mut s = setup();
    s.req.targets = Targets::only(Platform::Resonite);
    let (first, steps) = run(&s.req);
    // Neither hashed nor read, and no notice about it; the input stays listed, without a hash.
    assert!(!unity_read(&steps) && !unity_reused(&steps), "{steps:?}");
    assert!(
        !steps
            .iter()
            .any(|st| matches!(st, Step::Hashing(p, _) if *p == s.project)),
        "{steps:?}"
    );
    assert!(first.derived.unity_project.is_none());
    assert!(
        first
            .derived
            .warnings
            .iter()
            .all(|w| !w.code.starts_with("warn-unity-") && w.code != derive::WARN_NO_UNITY_PROJECT)
    );
    let record = first
        .inputs
        .get(&s.project)
        .expect("Unity project still listed");
    assert!(record.hash.is_empty());

    // Unity on: read and hashed.
    s.req.targets = Targets::BOTH;
    next(&mut s.req, &first);
    let (second, steps) = run(&s.req);
    assert!(unity_read(&steps), "{steps:?}");
    let hash = second.inputs.get(&s.project).unwrap().hash.clone();
    assert!(hash.starts_with("blake3:"));

    // Off again: the earlier record is kept as it was, the textures are still reused.
    s.req.targets = Targets::only(Platform::Resonite);
    next(&mut s.req, &second);
    let (third, steps) = run(&s.req);
    assert!(!unity_read(&steps) && !unity_reused(&steps), "{steps:?}");
    assert_eq!(third.inputs.get(&s.project).unwrap().hash, hash);
    assert!(third.derived.unity_project.is_none());
    assert_eq!(third.derived.texture_sets, second.derived.texture_sets);

    // On again: the last derive has no Unity data to reuse, so it is read again.
    s.req.targets = Targets::BOTH;
    next(&mut s.req, &third);
    let (fourth, steps) = run(&s.req);
    assert!(unity_read(&steps), "{steps:?}");
    assert_eq!(fourth.derived.unity_project, second.derived.unity_project);
}

/// Task 043: unchanged additional models keep their data and are merged again with the user's current settings;
/// one taken out leaves the main model alone. No Blender: every model is unchanged.
#[test]
fn unchanged_additional_models_are_merged_again_without_blender() {
    use avipack_core::derive::AdditionalRequest;
    use avipack_core::derived::{AdditionalModel, Armature, AttachMode, Bone, Mesh};
    use avipack_core::storage::AdditionalModelInput;
    let mut s = setup();
    let bone = |n: &str, p: Option<&str>| Bone {
        name: n.into(),
        parent: p.map(Into::into),
        head: [0.0; 3],
        axes: None,
    };
    let mesh = |n: &str| Mesh {
        name: n.into(),
        parent: None,
        hidden: false,
        material_slots: vec![],
        shape_keys: vec![],
        uv_layers: vec![],
        vertices: 3,
        triangles: 1,
    };
    let main = ModelData {
        glb: Some(Default::default()),
        kind: ModelKind::Blend,
        armature: Some(Armature {
            name: "Armature".into(),
            bones: vec![bone("Hips", None), bone("Head", Some("Hips"))],
            added_bones: Default::default(),
        }),
        meshes: vec![mesh("Body")],
        materials: vec![],
        skipped_objects: vec![],
        collections: Vec::new(),
    };
    let hair_path = s.textures.parent().unwrap().join("hair.fbx");
    fs::write(&hair_path, b"not really an fbx").unwrap();
    let hair = ModelData {
        glb: Some(Default::default()),
        kind: ModelKind::Fbx,
        armature: Some(Armature {
            name: "Rig".into(),
            bones: vec![bone("HairRoot", None)],
            added_bones: Default::default(),
        }),
        meshes: vec![mesh("Body")],
        materials: vec![],
        skipped_objects: vec![],
        collections: Vec::new(),
    };
    s.req.unity_project = None;
    s.req.textures.clear();
    s.req.additional_models = vec![AdditionalRequest {
        path: hair_path.clone(),
        settings: AdditionalModelInput {
            mode: AttachMode::Parented,
            bone: None,
            ..Default::default()
        },
        collections: Default::default(),
    }];
    s.req
        .previous_inputs
        .upsert(InputRecord::from_path(&hair_path).unwrap());
    let hair_preview = keep_preview(&s.req.cache_dir, &s.req.previous_inputs, &hair_path);
    let prev = s.req.previous.as_mut().unwrap();
    prev.model = Some(main.clone());
    prev.additional_models = vec![AdditionalModel {
        path: std::path::absolute(&hair_path)
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        mode: AttachMode::ArmatureLinked,
        bone: None,
        attached_to: None,
        offset: [0.0; 3],
        scene: None,
        data: hair,
        warnings: vec![],
        meshes: Default::default(),
        materials: Default::default(),
        bones: Default::default(),
        added_bones: vec![],
        humanoid_bones: Default::default(),
        placed_bones: Default::default(),
    }];
    // a Blender that doesn't exist: nothing may need it
    s.req.blender = Some(PathBuf::from("/no/blender"));
    let (out, steps) = run(&s.req);
    assert!(
        !steps.iter().any(|s| matches!(s, Step::Model(..))),
        "{steps:?}"
    );
    let d = &out.derived;
    let model = d.model.as_ref().unwrap();
    let names: Vec<&str> = model.meshes.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Body", "Body_hair"]);
    assert_eq!(d.main_model.as_ref(), Some(&main));
    assert_eq!(d.additional_models[0].mode, AttachMode::Parented);
    assert_eq!(d.additional_models[0].attached_to.as_deref(), Some("Head"));
    let arm = model.armature.as_ref().unwrap();
    assert_eq!(arm.added_bones["HairRoot"], d.additional_models[0].path);
    let rec = out.inputs.get(&hair_path).unwrap();
    assert_eq!(
        rec.additional_model.as_ref().unwrap().mode,
        AttachMode::Parented
    );

    // taken out again: the main model alone, from the merged derive's main_model
    next(&mut s.req, &out);
    s.req.additional_models.clear();
    let (alone, steps) = run(&s.req);
    assert!(steps.iter().any(|s| matches!(s, Step::ModelUnchanged(..))));
    assert_eq!(alone.derived.model.as_ref(), Some(&main));
    assert!(alone.derived.main_model.is_none());
    assert!(alone.derived.additional_models.is_empty());
    // the file that is no input any more has no preview left in the cache
    assert!(!hair_preview.exists());
}

/// Task 049: the material preview is part of the model's result. With its file gone from the cache (cleared), an
/// unchanged model is read again; an unchanged additional model too.
#[test]
fn a_missing_material_preview_reads_the_model_again() {
    let s = setup();
    let model = s.req.model.clone().unwrap();
    let preview = wireframe::file_path(
        &s.req.cache_dir,
        &s.req.previous_inputs.get(&model).unwrap().hash,
    );
    let (_, steps) = run(&s.req);
    assert!(
        steps
            .iter()
            .any(|st| matches!(st, Step::ModelUnchanged(..)))
    );
    assert!(preview.is_file(), "kept while the model is an input");

    fs::remove_file(&preview).unwrap();
    let steps = std::cell::RefCell::new(Vec::new());
    let result = derive::run(&s.req, &Arc::new(AtomicBool::new(false)), &mut |_, st| {
        steps.borrow_mut().push(st)
    });
    // The stand-in model goes to Blender: either it is not installed or it can't read it.
    assert!(result.is_err());
    assert!(
        steps
            .borrow()
            .iter()
            .any(|st| matches!(st, Step::FindingBlender))
    );
}

/// Task 051: a material preview of an older format (edges only, no faces for the textured view) counts as missing:
/// the unchanged model is read again. So does model data read before the GLB's shape (task 134).
#[test]
fn an_old_material_preview_reads_the_model_again() {
    let mut s = setup();
    let reads_blender = |req: &Request| {
        let steps = std::cell::RefCell::new(Vec::new());
        let result = derive::run(req, &Arc::new(AtomicBool::new(false)), &mut |_, st| {
            steps.borrow_mut().push(st)
        });
        result.is_err()
            && steps
                .borrow()
                .iter()
                .any(|st| matches!(st, Step::FindingBlender))
    };
    let previous = s.req.previous.clone();
    s.req.previous.as_mut().unwrap().model.as_mut().unwrap().glb = None;
    assert!(reads_blender(&s.req));
    s.req.previous = previous;
    let model = s.req.model.clone().unwrap();
    let preview = wireframe::file_path(
        &s.req.cache_dir,
        &s.req.previous_inputs.get(&model).unwrap().hash,
    );
    // version 1, no materials
    let mut old = wireframe::MAGIC.to_vec();
    old.extend_from_slice(&1u32.to_le_bytes());
    old.extend_from_slice(&0u32.to_le_bytes());
    fs::write(&preview, old).unwrap();
    assert!(reads_blender(&s.req));
}

fn read_too(d: &DerivedData) -> Vec<String> {
    d.warnings
        .iter()
        .filter(|w| w.code == derive::WARN_READ_TOO)
        .map(|w| w.args["file"].clone())
        .collect()
}

fn maps(d: &DerivedData) -> usize {
    d.texture_sets.iter().map(|t| t.maps.len()).sum()
}

/// Task 060: an input named in `only` is read although unchanged; every other input keeps its earlier result and
/// its earlier record, also when its file changed, so the next plain read still reads it.
#[test]
fn only_reads_the_named_inputs_and_keeps_the_rest() {
    let mut s = setup();
    s.req.blender = Some(PathBuf::from("/no/blender"));
    let (first, _) = run(&s.req);
    next(&mut s.req, &first);

    // The model and the textures change; only the (unchanged) Unity project is asked for.
    let model = s.req.model.clone().unwrap();
    fs::write(&model, b"a changed blend").unwrap();
    png(&s.textures.join("Body_Emission.png"), [0, 0, 200]);
    s.req.only = Some(vec![s.project.clone()]);
    let (second, steps) = run(&s.req);
    assert!(unity_read(&steps) && !unity_reused(&steps), "{steps:?}");
    assert!(
        steps
            .iter()
            .any(|st| matches!(st, Step::ModelUnchanged(..))),
        "{steps:?}"
    );
    assert!(
        !steps
            .iter()
            .any(|st| matches!(st, Step::Hashing(p, _) if *p == model))
    );
    assert_eq!(second.derived.texture_sets, first.derived.texture_sets);
    assert_eq!(second.inputs.get(&model), first.inputs.get(&model));
    assert_eq!(
        second.inputs.get(&s.textures),
        first.inputs.get(&s.textures)
    );
    assert!(read_too(&second.derived).is_empty());

    // A plain read then sees the changed textures (and would read the model in Blender).
    s.req.only = None;
    next(&mut s.req, &second);
    let result = derive::run(&s.req, &Arc::new(AtomicBool::new(false)), &mut |_, _| {});
    assert!(result.is_err(), "the changed model goes to Blender");
    // Reading the textures alone sees their change and still keeps the model.
    s.req.only = Some(vec![s.textures.clone()]);
    let (third, steps) = run(&s.req);
    assert!(unity_reused(&steps), "{steps:?}");
    assert_eq!(maps(&third.derived), maps(&first.derived) + 1);
    assert_ne!(third.inputs.get(&s.textures), first.inputs.get(&s.textures));
    // the model still kept with its old record
    assert_eq!(third.inputs.get(&model), first.inputs.get(&model));
}

/// Task 060: ingest groups across the loose texture inputs, so asking for one reads them all.
#[test]
fn one_loose_texture_input_reads_them_all() {
    let mut s = setup();
    let single = s.textures.parent().unwrap().join("Hair_BaseColor.png");
    png(&single, [10, 200, 10]);
    s.req.textures.push(single.clone());
    let (first, _) = run(&s.req);
    next(&mut s.req, &first);

    png(&s.textures.join("Body_Emission.png"), [0, 0, 200]);
    s.req.only = Some(vec![single]);
    let (second, _) = run(&s.req);
    assert_eq!(maps(&second.derived), maps(&first.derived) + 1);
    assert_ne!(
        second.inputs.get(&s.textures),
        first.inputs.get(&s.textures)
    );
}

/// Task 060: an input with no earlier result to keep is read too, and the user is told.
#[test]
fn an_input_with_nothing_to_keep_is_read_too() {
    let mut s = setup();
    let textures = std::mem::take(&mut s.req.textures);
    let (first, _) = run(&s.req);
    next(&mut s.req, &first);

    s.req.textures = textures;
    s.req.only = Some(vec![s.project.clone()]);
    let (second, _) = run(&s.req);
    assert!(!second.derived.texture_sets.is_empty());
    assert_eq!(read_too(&second.derived), ["textures"]);
    assert!(
        second
            .inputs
            .get(&s.textures)
            .unwrap()
            .hash
            .starts_with("blake3:")
    );
}

/// Task 060: reading only the Unity project keeps a changed additional model's earlier data and merges it again
/// with the main model, without Blender.
#[test]
fn kept_additional_models_are_merged_again() {
    use avipack_core::derive::AdditionalRequest;
    use avipack_core::derived::{AdditionalModel, AttachMode, Mesh};
    let mut s = setup();
    let hair_path = s.textures.parent().unwrap().join("hair.fbx");
    fs::write(&hair_path, b"not really an fbx").unwrap();
    let mesh = |n: &str| Mesh {
        name: n.into(),
        parent: None,
        hidden: false,
        material_slots: vec![],
        shape_keys: vec![],
        uv_layers: vec![],
        vertices: 3,
        triangles: 1,
    };
    s.req.additional_models = vec![AdditionalRequest {
        path: hair_path.clone(),
        settings: Default::default(),
        collections: Default::default(),
    }];
    s.req
        .previous_inputs
        .upsert(InputRecord::from_path(&hair_path).unwrap());
    keep_preview(&s.req.cache_dir, &s.req.previous_inputs, &hair_path);
    s.req.previous.as_mut().unwrap().additional_models = vec![AdditionalModel {
        path: std::path::absolute(&hair_path)
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        mode: AttachMode::ArmatureLinked,
        bone: None,
        attached_to: None,
        offset: [0.0; 3],
        scene: None,
        data: ModelData {
            glb: Some(Default::default()),
            kind: ModelKind::Fbx,
            armature: None,
            meshes: vec![mesh("Hair")],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        },
        warnings: vec![],
        meshes: Default::default(),
        materials: Default::default(),
        bones: Default::default(),
        added_bones: vec![],
        humanoid_bones: Default::default(),
        placed_bones: Default::default(),
    }];
    s.req.blender = Some(PathBuf::from("/no/blender"));
    fs::write(&hair_path, b"a changed fbx").unwrap();
    s.req.only = Some(vec![s.project.clone()]);
    let (out, steps) = run(&s.req);
    assert!(
        !steps.iter().any(|st| matches!(st, Step::Model(..))),
        "{steps:?}"
    );
    let names: Vec<&str> = out
        .derived
        .model
        .as_ref()
        .unwrap()
        .meshes
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(names, ["Hair"]);
    assert_eq!(
        out.inputs.get(&hair_path).map(|r| &r.hash),
        s.req.previous_inputs.get(&hair_path).map(|r| &r.hash)
    );
}

fn collection(
    name: &str,
    parent: Option<&str>,
    picked: bool,
) -> avipack_core::derived::ModelCollection {
    avipack_core::derived::ModelCollection {
        name: name.into(),
        parent: parent.map(Into::into),
        meshes: 1,
        armatures: 0,
        excluded: false,
        picked,
    }
}

/// Task 071: a model read with the same collection picks is kept; a changed pick reads it again (Blender), and picks
/// of collections the model no longer has are dropped with an info message.
#[test]
fn changed_collection_picks_read_the_model_again() {
    let mut s = setup();
    let model = s.req.model.clone().unwrap();
    let tree = vec![
        collection("Avatar", None, true),
        collection("Old", Some("Avatar"), false),
    ];
    s.req
        .previous
        .as_mut()
        .unwrap()
        .model
        .as_mut()
        .unwrap()
        .collections = tree;
    s.req.model_collections = [("Old".to_owned(), false), ("Gone".to_owned(), true)].into();

    let (out, steps) = run(&s.req);
    assert!(
        steps
            .iter()
            .any(|st| matches!(st, Step::ModelUnchanged(..)))
    );
    // the pick of a collection that is gone is dropped, the other kept
    let record = out.inputs.get(&model).unwrap();
    assert_eq!(
        record.collections,
        [("Old".to_owned(), false)].into(),
        "{:?}",
        record.collections
    );
    let gone: Vec<_> = out
        .derived
        .warnings
        .iter()
        .filter(|w| w.code == derive::WARN_COLLECTIONS_GONE)
        .collect();
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].args["names"], "Gone");

    // picking "Old" now: the model was read without it, so it goes to Blender again
    s.req.model_collections = [("Old".to_owned(), true)].into();
    let steps = std::cell::RefCell::new(Vec::new());
    let result = derive::run(&s.req, &Arc::new(AtomicBool::new(false)), &mut |_, st| {
        steps.borrow_mut().push(st)
    });
    assert!(result.is_err());
    assert!(
        steps
            .borrow()
            .iter()
            .any(|st| matches!(st, Step::FindingBlender))
    );
}
