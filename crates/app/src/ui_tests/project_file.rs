//! The project file (doc/storage.md, project file): saved from the project menu into a folder of the user's, kept
//! up to date, read again when it changed, and opened from the start screen or by dropping it.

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

#[test]
fn a_project_is_saved_to_a_project_file_and_follows_it() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let mut h = derived_project(&repo, &[]);
    read_inputs(&mut h);
    let model = repo.join("Avatar.blend");

    // Save project file… into the user's own folder
    let file = repo.join("Example.avipack.json");
    queue(&mut h, &file);
    project_menu(&mut h, "Save project file…");
    assert_eq!(status_key(&h), None, "no error");
    let saved = ProjectFile::read(&file).unwrap().expect("file written");
    assert_eq!(saved.name, "Example");
    assert_eq!(saved.inputs[0].path, "Avatar.blend", "relative to the file");
    assert!(saved.avatar.is_some(), "the config is in it");
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.project.file(), Some(file.as_path()));

    // a change in the app is written to the file
    let mut cfg = saved_config(&h);
    cfg.excluded_meshes.push("Body".into());
    h.state_mut().state.set_config(cfg);
    let f = ProjectFile::read(&file).unwrap().unwrap();
    let avatar = AvatarConfig::from_json(&f.avatar.unwrap().to_string()).unwrap();
    assert_eq!(avatar.excluded_meshes, ["Body"]);

    // the menu now offers to show it and to stop saving it (opening a folder does nothing in tests)
    project_menu(&mut h, "Show project file");
    let show_data = format!(
        "Show {}'s files for this project",
        avipack_core::identity::DISPLAY_NAME
    );
    project_menu(&mut h, &show_data);
    assert!(h.state().state.project_data_dir().unwrap().is_dir());

    // changed elsewhere (a pull): opened again, the app has the file's content; the model is not read again
    project_menu(&mut h, "Close project");
    let mut f = ProjectFile::read(&file).unwrap().unwrap();
    let mut avatar = AvatarConfig::from_json(&f.avatar.unwrap().to_string()).unwrap();
    avatar.excluded_meshes.clear();
    f.avatar = Some(serde_json::from_str(&avatar.to_json()).unwrap());
    std::fs::write(&file, serde_json::to_vec_pretty(&f).unwrap()).unwrap();
    click_nth(&mut h, Role::Button, "Example", 0);
    let open = h.state().state.project.as_ref().unwrap();
    assert!(open.config.as_ref().unwrap().excluded_meshes.is_empty());
    assert!(!open.needs_derive, "the model's hash is kept");
    assert_eq!(open.inputs.model.as_deref(), Some(model.as_path()));
    assert_eq!(status_key(&h), None);

    // stop saving it: later changes stay in the app only
    project_menu(&mut h, "Stop saving the project file");
    assert!(
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .project
            .file()
            .is_none()
    );
    let mut cfg = saved_config(&h);
    cfg.excluded_meshes.push("Body".into());
    h.state_mut().state.set_config(cfg);
    let f = ProjectFile::read(&file).unwrap().unwrap();
    let avatar = AvatarConfig::from_json(&f.avatar.unwrap().to_string()).unwrap();
    assert!(avatar.excluded_meshes.is_empty());
}

#[test]
fn a_sent_project_file_opens_and_reports_missing_inputs() {
    let dir = tempfile::tempdir().unwrap();
    // made on "another computer": a project saved next to its model
    let sent = dir.path().join("sent");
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

    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    queue(&mut h, &file);
    click(&mut h, "Open project file…");
    let state = &h.state().state;
    let open = state.project.as_ref().expect("opened");
    assert_eq!(open.project.info().name, "Fox");
    assert_eq!(open.project.file(), Some(file.as_path()));
    assert_eq!(
        open.inputs.model.as_deref(),
        Some(sent.join("Fox.fbx").as_path())
    );
    assert!(open.needs_derive, "not read on this computer yet");
    let status = state.status.as_ref().expect("missing inputs reported");
    assert_eq!(status.message.key, "project-file-inputs-missing");
    assert!(status.message.args[0].1.contains("fox_tex"));
    assert!(!status.message.args[0].1.contains("Fox.fbx"));

    // dropping the same file again opens the same project, not a copy
    project_menu(&mut h, "Close project");
    drop_files(&mut h, std::slice::from_ref(&file));
    assert_eq!(h.state().state.projects.len(), 1);
    assert!(h.state().state.project.is_some());

    // the missing folder taken out (the Inputs tab's remove) and the rest read: the file follows
    h.state_mut().state.remove_input(Path::new(elsewhere));
    read_inputs(&mut h);
    assert_eq!(status_key(&h), None);
    let f = ProjectFile::read(&file).unwrap().unwrap();
    assert_eq!(f.inputs.len(), 1);
    assert_eq!(f.inputs[0].path, "Fox.fbx");
    assert!(f.avatar.is_some(), "the first read's config is saved");

    // a file that is not a project file is refused
    let other = sent.join("other.avipack.json");
    std::fs::write(&other, "{}").unwrap();
    project_menu(&mut h, "Close project");
    drop_files(&mut h, std::slice::from_ref(&other));
    assert_eq!(status_key(&h), Some("project-file-open-failed"));
    assert_eq!(h.state().state.projects.len(), 1);
}
