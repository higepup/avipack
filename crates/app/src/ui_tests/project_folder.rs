//! The project folder (doc/storage.md, project folder; task 125): a new project lands next to its model, the menu
//! moves or shows it, a folder that is gone shows as "not found" with Locate, an old project is offered a move, an
//! old project file opens as a folder, and inputs that are not found are located again by their content.

use super::*;
use avipack_core::storage::ProjectFile;

/// Queues the path the next file dialog "picks".
fn queue(h: &mut Harness<'_, AvipackApp>, p: &Path) {
    h.state()
        .state
        .test_picks
        .lock()
        .unwrap()
        .push_back(p.to_path_buf());
}

/// The status message's key when it is a warning or an error.
fn status_key(h: &Harness<'_, AvipackApp>) -> Option<&'static str> {
    h.state()
        .state
        .status
        .as_ref()
        .filter(|s| s.severity != avipack_core::derived::Severity::Info)
        .map(|s| s.message.key)
}

fn project_dir(h: &Harness<'_, AvipackApp>) -> PathBuf {
    h.state()
        .state
        .project
        .as_ref()
        .unwrap()
        .project
        .dir()
        .to_path_buf()
}

fn dialog(h: &Harness<'_, AvipackApp>) -> Option<crate::state::Dialog> {
    h.state().state.dialog.clone()
}

#[test]
fn a_new_project_from_a_model_shows_its_folder_and_moves() {
    let dir = tempfile::tempdir().unwrap();
    let avatar = std::path::absolute(dir.path().join("avatar")).unwrap();
    std::fs::create_dir_all(&avatar).unwrap();
    let model = avatar.join("Fox.fbx");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    drop_files(&mut h, std::slice::from_ref(&model));
    let folder = avatar.join("Fox.avipack");
    assert_eq!(project_dir(&h), folder, "next to the model");
    assert!(folder.join("project.json").is_file());
    assert!(folder.join("inputs.json").is_file());
    let inputs = std::fs::read_to_string(folder.join("inputs.json")).unwrap();
    assert!(inputs.contains("\"relative\": \"../Fox.fbx\""), "{inputs}");
    assert_eq!(status_key(&h), None);
    // showing it does nothing in tests; it is next to the model already
    project_menu(&mut h, "Show project folder");
    assert!(dialog(&h).is_none());
    assert!(h.state().state.is_next_to_model());

    // Move project folder…: a picked folder, asked first
    let elsewhere = std::path::absolute(dir.path().join("projects")).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    queue(&mut h, &elsewhere);
    project_menu(&mut h, "Move project folder…");
    assert_eq!(
        dialog(&h),
        Some(crate::state::Dialog::Move(elsewhere.clone()))
    );
    snapshot(&mut h, "project-folder-1-move");
    click(&mut h, "Move");
    assert_eq!(project_dir(&h), elsewhere.join("Fox.avipack"));
    assert!(!folder.exists());
    assert!(!h.state().state.is_next_to_model());

    // and back next to the model
    project_menu(&mut h, "Move next to the model…");
    click(&mut h, "Move");
    assert_eq!(project_dir(&h), folder);
    assert_eq!(h.state().state.projects.len(), 1);

    // a rename renames the folder
    project_menu(&mut h, "Rename…");
    type_into(&mut h, "Name", "Wolf");
    click(&mut h, "Rename");
    assert_eq!(project_dir(&h), avatar.join("Wolf.avipack"));
}

#[test]
fn a_project_folder_that_is_gone_shows_not_found_with_locate() {
    let dir = tempfile::tempdir().unwrap();
    let avatar = std::path::absolute(dir.path().join("avatar")).unwrap();
    std::fs::create_dir_all(&avatar).unwrap();
    let model = avatar.join("Fox.fbx");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    drop_files(&mut h, std::slice::from_ref(&model));
    let id = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .project
        .id()
        .clone();
    project_menu(&mut h, "Close project");
    drop(h);

    // moved by hand, with its model
    let moved = std::path::absolute(dir.path().join("moved")).unwrap();
    std::fs::rename(&avatar, &moved).unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    assert!(h.query_by_label("Not found").is_some());
    assert!(!h.state().state.cards[0].found);
    snapshot(&mut h, "project-folder-2-not-found");
    queue(&mut h, &moved.join("Fox.avipack").join("project.json"));
    click(&mut h, "Locate…");
    let open = h.state().state.project.as_ref().expect("opened");
    assert_eq!(open.project.id(), &id);
    assert_eq!(
        open.inputs.model.as_deref(),
        Some(moved.join("Fox.fbx").as_path()),
        "the model found relative to the folder"
    );
    assert!(dialog(&h).is_none());

    // gone again and removed from the list: nothing is deleted
    project_menu(&mut h, "Close project");
    std::fs::rename(&moved, &avatar).unwrap();
    h.state_mut().state.refresh_projects();
    h.run_steps(2);
    click(&mut h, "Remove");
    assert!(h.state().state.projects.is_empty());
    assert!(avatar.join("Fox.avipack").join("project.json").is_file());

    // dropping the folder opens it again (the same project)
    drop_files(&mut h, &[avatar.join("Fox.avipack")]);
    assert_eq!(h.state().state.project.as_ref().unwrap().project.id(), &id);
}

#[test]
fn an_old_project_is_offered_a_move_into_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let avatar = std::path::absolute(dir.path().join("avatar")).unwrap();
    std::fs::create_dir_all(&avatar).unwrap();
    let model = avatar.join("Fox.fbx");
    std::fs::write(&model, b"x").unwrap();
    // an old project in the app folders, made before task 125
    let storage = Storage::with_folders(
        Folders {
            config: dir.path().join("config"),
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        },
        None,
    );
    let old = storage.create_project("Fox").unwrap();
    old.write_inputs(&avipack_core::storage::Inputs {
        inputs: vec![avipack_core::storage::InputRecord::from_path(&model).unwrap()],
    })
    .unwrap();

    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    click_nth(&mut h, Role::Button, "Fox", 0);
    assert_eq!(dialog(&h), Some(crate::state::Dialog::MoveOld));
    snapshot(&mut h, "project-folder-3-old");
    // not now: it keeps working where it is, and is not asked again in this run
    click(&mut h, "Not now");
    assert!(dialog(&h).is_none());
    assert!(old.dir().is_dir());
    project_menu(&mut h, "Close project");
    click_nth(&mut h, Role::Button, "Fox", 0);
    assert!(dialog(&h).is_none());
    project_menu(&mut h, "Close project");
    drop(h);

    // the next start asks again: next to the model
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    click_nth(&mut h, Role::Button, "Fox", 0);
    assert_eq!(dialog(&h), Some(crate::state::Dialog::MoveOld));
    click(&mut h, "Next to the model");
    assert_eq!(project_dir(&h), avatar.join("Fox.avipack"));
    assert!(!old.dir().exists());
    assert_eq!(status_key(&h), None);
}

#[test]
fn a_model_in_a_unity_project_asks_for_another_folder() {
    let dir = tempfile::tempdir().unwrap();
    let unity = std::path::absolute(dir.path().join("MyUnity")).unwrap();
    let assets = unity.join("Assets").join("Fox");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(unity.join("ProjectSettings")).unwrap();
    let model = assets.join("Fox.fbx");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    drop_files(&mut h, std::slice::from_ref(&model));
    assert!(matches!(
        dialog(&h),
        Some(crate::state::Dialog::Refused(
            avipack_core::storage::PlaceRefusal::UnityProject { .. }
        ))
    ));
    assert!(
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .project
            .in_app_folders()
    );
    snapshot(&mut h, "project-folder-4-unity");
    assert!(
        h.query_by_label_contains("in the Assets folder of the Unity project")
            .is_some()
    );
    // next to Assets: Unity imports nothing there
    click(&mut h, "Use MyUnity");
    assert_eq!(project_dir(&h), unity.join("Fox.avipack"));
    assert_eq!(
        std::fs::read_dir(&assets).unwrap().count(),
        1,
        "only the model"
    );

    // the Unity project as an input does not block its root, only Unity's own folders in it
    drop_files(&mut h, std::slice::from_ref(&unity));
    let state = &mut h.state_mut().state;
    assert_eq!(
        state.project.as_ref().unwrap().inputs.unity_project,
        Some(unity.clone())
    );
    let elsewhere = unity.join("Avatars");
    std::fs::create_dir(&elsewhere).unwrap();
    state.move_project_to(&elsewhere);
    assert_eq!(state.dialog, None);
    state.move_project_to(&unity);
    assert_eq!(state.dialog, None);
    state.move_project_to(&assets);
    assert!(matches!(
        state.dialog,
        Some(crate::state::Dialog::Refused(_))
    ));
    assert_eq!(project_dir(&h), unity.join("Fox.avipack"));

    // the same for the output folder; the default one is not in Assets
    let state = &mut h.state_mut().state;
    state.dialog = None;
    assert!(!state.output_dir().unwrap().starts_with(&unity));
    for (rel, conflict) in [
        ("", None),
        ("Builds", None),
        ("assets/Fox", Some("build-folder-in-unity")),
        ("LIBRARY", Some("build-folder-in-unity")),
    ] {
        state.set_output_dir(unity.join(rel));
        assert_eq!(state.output_conflict(), conflict, "{rel}");
    }
    // a texture folder stays refused, in the Unity project too
    drop_files(&mut h, std::slice::from_ref(&elsewhere));
    let state = &mut h.state_mut().state;
    state.set_output_dir(elsewhere.join("out"));
    assert_eq!(state.output_conflict(), Some("build-folder-in-inputs"));
    state.move_project_to(&elsewhere);
    assert_eq!(
        state.dialog,
        Some(crate::state::Dialog::Refused(
            avipack_core::storage::PlaceRefusal::InputFolder(elsewhere)
        ))
    );
}

#[test]
fn an_old_project_file_opens_as_a_folder_and_missing_inputs_are_located() {
    let dir = tempfile::tempdir().unwrap();
    // made on "another computer": a project file saved next to its model
    let sent = std::path::absolute(dir.path().join("sent")).unwrap();
    std::fs::create_dir_all(&sent).unwrap();
    let file = sent.join("Fox.avipack.json");
    let elsewhere = if cfg!(windows) {
        r"Z:\nowhere\fox_tex"
    } else {
        "/nowhere/fox_tex"
    };
    let content = serde_json::json!({
        "projectFileVersion": 1,
        "name": "Fox",
        "inputs": [
            {"path": "Fox.fbx", "kind": "file"},
            {"path": elsewhere, "kind": "directory"}
        ],
    });
    std::fs::write(&file, content.to_string()).unwrap();
    std::fs::write(sent.join("Fox.fbx"), b"x").unwrap();
    // the texture folder is on this computer, somewhere else
    let here = std::path::absolute(dir.path().join("downloads")).unwrap();
    std::fs::create_dir_all(here.join("fox_tex")).unwrap();
    image::RgbaImage::new(4, 4)
        .save(here.join("fox_tex").join("Body_BaseColor.png"))
        .unwrap();

    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    queue(&mut h, &file);
    click(&mut h, "Open project…");
    let open = h.state().state.project.as_ref().expect("opened");
    assert_eq!(open.project.info().name, "Fox");
    assert_eq!(open.project.dir(), sent.join("Fox.avipack"));
    assert_eq!(
        open.inputs.model.as_deref(),
        Some(sent.join("Fox.fbx").as_path())
    );
    assert!(open.needs_derive, "not read on this computer yet");
    assert_eq!(
        dialog(&h),
        Some(crate::state::Dialog::Missing(vec![PathBuf::from(
            elsewhere
        )]))
    );
    snapshot(&mut h, "project-folder-5-missing");
    queue(&mut h, &here);
    click(&mut h, "Locate…");
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.inputs.textures, [here.join("fox_tex")]);
    assert!(dialog(&h).is_none());
    assert_eq!(status_key(&h), None);

    // the old file is left as it was; opening it again opens the same project folder
    assert_eq!(
        ProjectFile::read(&file).unwrap().unwrap().inputs[1].path,
        elsewhere
    );
    project_menu(&mut h, "Close project");
    drop_files(&mut h, std::slice::from_ref(&file));
    assert_eq!(h.state().state.projects.len(), 1);
    assert!(h.state().state.project.is_some());

    // a file that is not a project file is refused
    let other = sent.join("other.avipack.json");
    std::fs::write(&other, "{}").unwrap();
    project_menu(&mut h, "Close project");
    drop_files(&mut h, std::slice::from_ref(&other));
    assert_eq!(status_key(&h), Some("project-open-failed"));
    assert_eq!(h.state().state.projects.len(), 1);
}
