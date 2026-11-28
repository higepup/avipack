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
            kind: ModelKind::Blend,
            armature: None,
            meshes: vec![],
            materials: vec![],
            skipped_objects: vec![],
        }),
        ..DerivedData::default()
    };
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
            .any(|st| matches!(st, Step::Hashing(p) if *p == s.project)),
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
