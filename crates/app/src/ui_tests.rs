//! The whole window driven through egui_kittest: clicks, typing and dropped files go through the real views.
//! Native file dialogs can't be driven here; they hand their paths to the same `AppState::add_inputs`.
//!
//! Set `AVIPACK_UI_SNAPSHOTS=<folder>` to also write PNG renders of each step (needs a GPU / wgpu adapter).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use avipack_core::storage::{Folders, Storage};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::AvipackApp;
use crate::derive::StubDeriver;
use crate::state::AppState;
use crate::views::ViewId;

#[derive(Debug)]
struct TestFile(PathBuf);

impl egui::DroppedFile for TestFile {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn app(dir: &Path) -> AvipackApp {
    let storage = Storage::with_folders(
        Folders {
            config: dir.join("config"),
            data: dir.join("data"),
            cache: dir.join("cache"),
        },
        None,
    );
    let mut state = AppState::with_storage(Some(storage));
    state.set_deriver(Arc::new(StubDeriver {
        tool_step: Duration::from_millis(5),
    }));
    AvipackApp::with_state(state)
}

fn harness(app: AvipackApp) -> Harness<'static, AvipackApp> {
    Harness::builder()
        .with_size([1000.0, 700.0])
        .build_ui_state(|ui, app: &mut AvipackApp| app.frame(ui), app)
}

fn snapshot(h: &mut Harness<'_, AvipackApp>, name: &str) {
    let Some(dir) = std::env::var_os("AVIPACK_UI_SNAPSHOTS") else {
        return;
    };
    let image = h.render().expect("render (wgpu)");
    std::fs::create_dir_all(&dir).unwrap();
    image
        .save(Path::new(&dir).join(format!("{name}.png")))
        .unwrap();
}

fn drop_files(h: &mut Harness<'_, AvipackApp>, paths: &[PathBuf]) {
    for p in paths {
        h.input_mut()
            .dropped_files
            .push(Arc::new(TestFile(p.clone())));
    }
    h.step();
    h.run_steps(2);
}

#[test]
fn inputs_derive_and_settings_through_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let files = dir.path().join("files");
    std::fs::create_dir(&files).unwrap();
    let model = files.join("Avatar.blend");
    let tex = files.join("Body_BaseMap.png");
    let other = files.join("readme.txt");
    for f in [&model, &tex, &other] {
        std::fs::write(f, b"x").unwrap();
    }

    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    snapshot(&mut h, "1-start");
    assert!(h.query_by_label("Projects").is_some());
    assert!(h.query_by_label("No projects yet.").is_some());

    // Dropping without a project is refused with a hint.
    drop_files(&mut h, std::slice::from_ref(&model));
    assert_eq!(
        h.state().state.status.as_ref().unwrap().message.key,
        "inputs-error-no-project"
    );

    // Create a project with a name.
    h.get_by_role(egui::accesskit::Role::TextInput).focus();
    h.run_steps(1);
    h.get_by_role(egui::accesskit::Role::TextInput)
        .type_text("Example");
    h.run_steps(1);
    h.get_by_label("Create project").click();
    h.run_steps(2);
    assert_eq!(h.state().state.projects.len(), 1);
    assert_eq!(h.state().state.projects[0].name, "Example");
    assert!(h.query_by_label("Inputs").is_some());
    // The model is required: derive is disabled.
    assert!(!h.state().state.can_derive());

    // Drop a model, a texture and an unsupported file.
    drop_files(&mut h, &[model.clone(), tex.clone(), other.clone()]);
    snapshot(&mut h, "2-dropped");
    assert!(h.query_by_label("Avatar.blend").is_some());
    assert!(h.query_by_label("Body_BaseMap.png").is_some());
    assert!(h.query_by_label_contains("readme.txt").is_some());
    assert!(h.state().state.can_derive());

    // Derive: the progress bar and Cancel button show, then the sample warnings.
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    assert!(h.state().state.job.is_some());
    h.run_steps(1);
    snapshot(&mut h, "3-running");
    assert!(h.query_by_label("Cancel").is_some());
    let start = Instant::now();
    while h.state().state.job.is_some() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(2);
    snapshot(&mut h, "4-derived");
    assert!(
        h.query_by_label("Body_BaseMap.png could not be assigned to a material. Assign it by hand if it belongs to one.")
            .is_some()
    );
    assert!(h.query_by_label("Mesh: Body").is_some());
    assert!(h.query_by_label_contains("Inputs read").is_some());

    // Derive again and cancel.
    h.get_by_label("Read inputs").click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    let start = Instant::now();
    while h.state().state.job.is_some() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(2);
    assert!(
        h.query_by_label("Cancelled. Nothing was changed.")
            .is_some()
    );

    // Remove the texture.
    h.get_all_by_label("Remove").nth(1).unwrap().click();
    h.run_steps(2);
    assert!(h.query_by_label("Body_BaseMap.png").is_none());

    // Settings window: turn the update check off; it is saved.
    h.get_by_label("Settings").click();
    h.run_steps(2);
    assert!(h.state().state.open_windows.contains(&ViewId::Settings));
    snapshot(&mut h, "5-settings");
    assert!(h.query_by_label("Language").is_some());
    assert!(h.query_by_label("Blender").is_some());
    h.get_by_label("Check for updates on start").click();
    h.run_steps(2);
    assert!(!h.state().state.settings.check_updates_on_start);

    // A new start reopens the project with its inputs, derived data and settings.
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    snapshot(&mut h, "6-reopened");
    let state = &h.state().state;
    assert!(!state.settings.check_updates_on_start);
    let open = state.project.as_ref().expect("reopened");
    assert_eq!(open.project.info().name, "Example");
    assert_eq!(open.inputs.model.as_deref(), Some(model.as_path()));
    assert!(open.inputs.textures.is_empty());
    assert!(open.derived.is_some());
    assert_eq!(h.get_all_by_label("Example").count(), 2); // toolbar and project list

    // Close the project.
    h.get_by_label("Close project").click();
    h.run_steps(2);
    assert!(h.state().state.project.is_none());
    assert!(h.query_by_label("No project open").is_some());
}
