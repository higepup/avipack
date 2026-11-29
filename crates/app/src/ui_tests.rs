//! The whole window driven through egui_kittest: clicks, typing and dropped files go through the real views.
//! Native file dialogs can't be driven here; they hand their paths to the same `AppState::add_inputs`.
//!
//! Set `AVIPACK_UI_SNAPSHOTS=<folder>` to also write PNG renders of each step (needs a GPU / wgpu adapter).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use avipack_core::config::{
    AvatarConfig, ChainOrigin, Platform, ResoniteShader, ShapeKeyPurpose, Targets, ToggleAction,
    Viseme,
};
use avipack_core::storage::{Folders, Storage};
use eframe::egui;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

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
    assert!(h.query_all_by_label("Mesh: Body").count() >= 1);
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

/// Waits for the running job to end.
fn finish_job(h: &mut Harness<'_, AvipackApp>) {
    let start = Instant::now();
    while h.state().state.job.is_some() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(2);
}

/// `avatar.json` as saved on disk.
fn saved_config(h: &Harness<'_, AvipackApp>) -> AvatarConfig {
    let open = h.state().state.project.as_ref().expect("project open");
    let json = std::fs::read_to_string(open.project.avatar_file()).expect("avatar.json written");
    AvatarConfig::from_json(&json).expect("avatar.json valid")
}

/// Clicks the `n`-th combo box showing `value`, then the option `option` in its popup.
fn pick_nth(h: &mut Harness<'_, AvipackApp>, value: &str, n: usize, option: &str) {
    h.get_all(by().role(Role::ComboBox).value(value))
        .nth(n)
        .unwrap_or_else(|| panic!("no combo box {n} showing {value}"))
        .click_accesskit();
    h.run_steps(2);
    h.get_all_by_label(option)
        .last()
        .unwrap_or_else(|| panic!("no option {option}"))
        .click_accesskit();
    h.run_steps(2);
}

fn pick(h: &mut Harness<'_, AvipackApp>, value: &str, option: &str) {
    pick_nth(h, value, 0, option);
}

/// Clicks the widget labelled `label` (not a plain text with the same words, such as a heading).
fn click(h: &mut Harness<'_, AvipackApp>, label: &str) {
    h.get(by().label(label).predicate(|n| n.role() != Role::Label))
        .click_accesskit();
    h.run_steps(2);
}

/// Opens the config tab `name` (the platform switches above have checkboxes with the same names).
fn tab(h: &mut Harness<'_, AvipackApp>, name: &str) {
    h.get(
        by().label(name)
            .predicate(|n| !matches!(n.role(), Role::Label | Role::CheckBox)),
    )
    .click_accesskit();
    h.run_steps(2);
}

/// Types into the text field labelled `label`.
fn type_into(h: &mut Harness<'_, AvipackApp>, label: &str, text: &str) {
    h.get(by().role(Role::TextInput).label(label)).focus();
    h.run_steps(1);
    h.get(by().role(Role::TextInput).label(label))
        .type_text(text);
    h.run_steps(2);
}

#[test]
fn config_editors_save_avatar_json() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("Avatar.blend");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    h.state_mut().state.create_project("Example");
    h.run_steps(1);
    assert!(h.query_by_label_contains("Read the inputs first").is_some());
    drop_files(&mut h, std::slice::from_ref(&model));
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    finish_job(&mut h);

    // There was no avatar.json: the default rules filled it.
    let cfg = saved_config(&h);
    assert_eq!(cfg.name, "Example");
    let purpose = |cfg: &AvatarConfig, key: &str| {
        cfg.shape_keys
            .iter()
            .find(|k| k.key == key)
            .map(|k| k.purpose.clone())
    };
    assert_eq!(
        purpose(&cfg, "vrc.v_aa"),
        Some(ShapeKeyPurpose::Viseme { viseme: Viseme::Aa })
    );
    assert!(matches!(
        purpose(&cfg, "Jacket_off"),
        Some(ShapeKeyPurpose::Toggle(_))
    ));
    assert_eq!(cfg.physbones.chains.len(), 1);
    assert_eq!(cfg.physbones.chains[0].root_bone, "Hair_Root");
    snapshot(&mut h, "config-1-meshes");

    // Meshes: leave out Hair, decimate Body, add a decimated copy.
    click(&mut h, "Hair");
    h.get_all_by_label("Decimate")
        .next()
        .unwrap()
        .click_accesskit();
    h.run_steps(2);
    click(&mut h, "Add mesh copy");
    let cfg = saved_config(&h);
    assert_eq!(cfg.excluded_meshes, ["Hair"]);
    assert_eq!(cfg.decimation["Body"].ratio, 0.5);
    assert_eq!(cfg.clones.len(), 1);
    assert_eq!(cfg.clones[0].source, "Body");
    assert_eq!(cfg.clones[0].name, "Body low");

    // Shape keys: Smile (the only unassigned key) becomes a slider with a Resonite step of 0.25.
    // The groups start closed: nothing of the list is drawn until the user opens a mesh and a section.
    tab(&mut h, "Shape keys");
    assert!(h.query_by_label_contains("Section: Outfit").is_none());
    assert!(h.query_by_label("Smile").is_none());
    click(&mut h, "Body (4)");
    assert!(h.query_by_label("Section: Outfit (1)").is_some());
    assert!(h.query_by_label("Smile").is_none());
    click(&mut h, "No section (3)");
    assert!(h.query_by_label("Smile").is_some());
    assert!(h.query_by_label("Jacket_off").is_none());
    pick(&mut h, "Not set", "Slider");
    h.get(by().role(Role::SpinButton).label("Resonite step"))
        .set_value_accesskit(0.25);
    h.run_steps(2);
    snapshot(&mut h, "config-2-shape-keys");
    let Some(ShapeKeyPurpose::Slider(slider)) = purpose(&saved_config(&h), "Smile") else {
        panic!("Smile is not a slider");
    };
    assert_eq!(slider.resonite_step, 0.25);
    // A filter opens the groups that have matches.
    type_into(&mut h, "Filter", "jack");
    assert!(h.query_by_label("Jacket_off").is_some());

    // Toggles: one in an exclusive group that sets a shape key.
    tab(&mut h, "Toggles");
    click(&mut h, "Add toggle");
    click(&mut h, "Add change");
    type_into(&mut h, "Exclusive group", "Outfits");
    let cfg = saved_config(&h);
    assert_eq!(cfg.toggles.len(), 1);
    assert_eq!(cfg.toggles[0].label, "Toggle");
    assert_eq!(cfg.toggles[0].exclusive_group, "Outfits");
    assert_eq!(
        cfg.toggles[0].actions,
        [ToggleAction::Mesh {
            mesh: "Body".into(),
            on: true
        }]
    );
    pick(&mut h, "Show / hide mesh", "Set shape key");
    pick(&mut h, "Choose…", "Smile");
    assert!(matches!(
        &saved_config(&h).toggles[0].actions[0],
        ToggleAction::ShapeKey { mesh, key, .. } if mesh == "Body" && key == "Smile"
    ));

    // Variants: removes Body (so the copy shows in its place) and is built for Resonite only.
    tab(&mut h, "Variants");
    click(&mut h, "Add variant");
    click(&mut h, "Unity");
    click(&mut h, "Removed meshes (0)");
    h.get_all(by().label("Remove").role(Role::CheckBox))
        .next() // Body, Hair, Body low
        .unwrap()
        .click_accesskit();
    h.run_steps(2);
    let v = &saved_config(&h).variants[0];
    assert_eq!(v.name, "Variant");
    assert!(!v.unity && v.resonite);
    assert_eq!(v.removed.iter().collect::<Vec<_>>(), ["Body"]);
    assert!(h.query_by_label("shown instead of Body").is_some());
    assert!(h.query_by_label("Removed meshes (1)").is_some());

    // PhysBones: the guessed chain becomes the user's once edited; add a collider and use it.
    tab(&mut h, "PhysBones");
    assert!(h.query_by_label("guessed from the bone name").is_some());
    click(&mut h, "Can be grabbed");
    click(&mut h, "Add collider");
    click(&mut h, "Collider");
    let cfg = saved_config(&h);
    let chain = &cfg.physbones.chains[0];
    assert_eq!(chain.origin, ChainOrigin::User);
    assert!(!chain.settings.allow_grabbing);
    assert_eq!(cfg.physbones.colliders[0].name, "Collider");
    assert_eq!(chain.colliders, ["Collider"]);
    snapshot(&mut h, "config-3-physbones");

    // Textures: Skin gets no textures; max size 1024; loose files on.
    tab(&mut h, "Textures");
    pick(&mut h, "Automatic", "No textures");
    pick(&mut h, "2048 px", "1024 px");
    click(&mut h, "Also save the loose textures and FBX");
    let t = saved_config(&h).textures;
    assert!(t.assignments["Skin"].none);
    assert_eq!(t.output.unity_max_size, 1024);
    assert!(t.output.write_loose_files);

    // Resonite: PBS Metallic for all, PBS Specular for Hair.
    tab(&mut h, "Resonite");
    pick(&mut h, "XiexeToon", "PBS Metallic");
    pick_nth(&mut h, "Same as all", 2, "PBS Specular"); // Skin, Cloth, Hair
    let r = saved_config(&h).resonite;
    assert_eq!(r.shader, ResoniteShader::PbsMetallic);
    assert_eq!(r.material_shaders["Hair"], ResoniteShader::PbsSpecular);
    snapshot(&mut h, "config-4-resonite");

    // Reading the inputs again keeps the user's config.
    let before = saved_config(&h);
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    finish_job(&mut h);
    assert_eq!(saved_config(&h), before);

    // Start over: back to the guessed config, after confirming.
    click(&mut h, "Start over");
    click(&mut h, "Yes, start over");
    let cfg = saved_config(&h);
    assert!(cfg.toggles.is_empty() && cfg.variants.is_empty() && cfg.clones.is_empty());

    // A new start reads the saved config back.
    drop(h);
    let h = harness(app(dir.path()));
    assert_eq!(
        h.state().state.project.as_ref().unwrap().config.as_ref(),
        Some(&cfg)
    );
}

#[test]
fn a_broken_avatar_json_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(app(dir.path()));
    h.state_mut().state.create_project("Broken");
    let file = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .project
        .avatar_file();
    std::fs::write(&file, r#"{"formatVersion": 1, "typo": true}"#).unwrap();
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    let open = h.state().state.project.as_ref().unwrap();
    assert!(open.config.is_none() && open.config_error.is_some());
    assert!(h.query_all_by_label_contains("could not be read").count() >= 1);
    h.state_mut().state.set_config(AvatarConfig::default());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        r#"{"formatVersion": 1, "typo": true}"#
    );
}

/// A project with a model (and `extra` inputs), read once.
fn derived_project(dir: &Path, extra: &[PathBuf]) -> Harness<'static, AvipackApp> {
    let model = dir.join("Avatar.blend");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir));
    h.run_steps(2);
    h.state_mut().state.create_project("Example");
    h.run_steps(1);
    let mut files = vec![model];
    files.extend_from_slice(extra);
    drop_files(&mut h, &files);
    h
}

fn derived_codes(h: &Harness<'_, AvipackApp>) -> Vec<String> {
    let open = h.state().state.project.as_ref().unwrap();
    let d = open.derived.as_ref().expect("derived");
    d.warnings.iter().map(|w| w.code.clone()).collect()
}

/// Steps the window until the running job asks its question.
fn wait_for_question(h: &mut Harness<'_, AvipackApp>) {
    let start = Instant::now();
    while h
        .state()
        .state
        .job
        .as_ref()
        .is_none_or(|j| j.question.is_none())
    {
        assert!(start.elapsed() < Duration::from_secs(10), "no question");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(2);
}

#[test]
fn painter_notice_continues_or_skips_and_can_be_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let spp = dir.path().join("Avatar.spp");
    std::fs::write(&spp, b"spp").unwrap();
    let mut h = derived_project(dir.path(), std::slice::from_ref(&spp));

    // Skip: the .spp gets an info warning, the rest is read.
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    wait_for_question(&mut h);
    assert!(h.query_by_label("Substance 3D Painter will open").is_some());
    assert!(
        h.query_by_label_contains("works on a copy of the project")
            .is_some()
    );
    snapshot(&mut h, "painter-notice");
    click(&mut h, "Skip the .spp files this time");
    finish_job(&mut h);
    assert!(
        derived_codes(&h)
            .iter()
            .any(|c| c == "warn-painter-skipped")
    );

    // Continue: no skip warning.
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    wait_for_question(&mut h);
    click(&mut h, "Open Painter and continue");
    finish_job(&mut h);
    assert!(
        !derived_codes(&h)
            .iter()
            .any(|c| c.starts_with("warn-painter-"))
    );

    // Cancel while asked: the dialog goes away with the job.
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    wait_for_question(&mut h);
    click(&mut h, "Cancel");
    finish_job(&mut h);
    assert!(h.query_by_label("Substance 3D Painter will open").is_none());

    // "Never open Substance 3D Painter" (in the settings window): not asked, an info warning instead.
    h.state_mut().state.open_windows.insert(ViewId::Settings);
    h.run_steps(2);
    click(&mut h, "Never open Substance 3D Painter");
    assert!(h.state().state.settings.never_launch_painter);
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    finish_job(&mut h);
    assert!(
        derived_codes(&h)
            .iter()
            .any(|c| c == "warn-painter-disabled")
    );
}

#[test]
fn warnings_scroll_in_their_own_panel() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    finish_job(&mut h);
    // Many warnings: only those in view are drawn, and the page does not grow.
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let d = open.derived.as_mut().unwrap();
        let w = d.warnings[0].clone();
        d.warnings = vec![w; 500];
        state.revision += 1;
    }
    h.run_steps(3);
    let shown = h.query_all_by_label("Warning").count();
    assert!((1..100).contains(&shown), "{shown} rows drawn");
    let heading = h.get_by_label("Messages").rect();
    assert!(
        heading.bottom() < 700.0,
        "warnings heading off screen: {heading:?}"
    );
    // The config above still starts at the top of its own scroll area.
    assert!(h.get_by_label("Inputs").rect().top() < 200.0);
}

#[test]
fn texture_inputs_show_thumbnails() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("Body_BaseColor.png");
    image::RgbaImage::from_pixel(64, 32, image::Rgba([200, 100, 50, 255]))
        .save(&good)
        .unwrap();
    let broken = dir.path().join("Hair_BaseColor.png");
    std::fs::write(&broken, b"not a png").unwrap();
    let mut h = derived_project(dir.path(), &[good, broken]);
    let start = Instant::now();
    while h.state().state.thumbnails.finished() < 2 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "thumbnails never loaded"
        );
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(2);
    // Both are drawn as images; the broken one is labelled with its error.
    assert_eq!(h.query_all(by().role(Role::Image)).count(), 2);
    assert_eq!(
        h.query_all_by_label_contains("could not be read").count(),
        1
    );
    snapshot(&mut h, "thumbnails");
}

/// The `n`-th checkbox labelled `label` (the platform switches at the top come first).
fn checkbox_nth(h: &mut Harness<'_, AvipackApp>, label: &str, n: usize) {
    h.get_all(by().label(label).role(Role::CheckBox))
        .nth(n)
        .unwrap_or_else(|| panic!("no checkbox {n} labelled {label}"))
        .click_accesskit();
    h.run_steps(2);
}

fn checkboxes(h: &Harness<'_, AvipackApp>, label: &str) -> usize {
    h.query_all(by().label(label).role(Role::CheckBox)).count()
}

/// Whether a config tab (not a checkbox or text with the same name) is shown.
fn has_tab(h: &Harness<'_, AvipackApp>, name: &str) -> bool {
    h.query_all(
        by().label(name)
            .predicate(|n| !matches!(n.role(), Role::Label | Role::CheckBox)),
    )
    .next()
    .is_some()
}

fn unity_project(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::create_dir_all(p.join("Assets")).unwrap();
    std::fs::create_dir_all(p.join("ProjectSettings")).unwrap();
    p
}

fn read_inputs(h: &mut Harness<'_, AvipackApp>) {
    h.get_by_label("Read inputs").click();
    h.run_steps(1);
    finish_job(h);
}

#[test]
fn a_resonite_only_project_hides_unity() {
    let dir = tempfile::tempdir().unwrap();
    let project = unity_project(dir.path(), "UnityProject");
    let mut h = derived_project(dir.path(), std::slice::from_ref(&project));
    assert!(h.query_by_label("Unity project").is_some());
    assert!(h.query_by_label("UnityProject").is_some());
    read_inputs(&mut h);
    let unity_notice = "No avatar named Example was found in the Unity project; its PhysBones and materials are not taken over.";
    assert!(h.query_by_label(unity_notice).is_some());
    // What the rules say about the Avatar Descriptor (one viseme of 15).
    assert!(h.query_by_label_contains("of the 15 visemes").is_some());
    tab(&mut h, "Textures");
    assert!(h.query_by_label("Unity max size").is_some());

    // Unity off: saved, and the inputs count as changed (the Unity project is no longer read).
    checkbox_nth(&mut h, "VRChat (Unity)", 0);
    snapshot(&mut h, "targets-resonite-only");
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Resonite));
    assert!(h.state().state.project.as_ref().unwrap().needs_derive);
    // The Unity project input, the Unity warnings and the Unity editors are gone.
    assert!(h.query_by_label("Unity project").is_none());
    assert!(h.query_by_label("UnityProject").is_none());
    assert!(h.query_by_label(unity_notice).is_none());
    assert!(h.query_by_label_contains("of the 15 visemes").is_none());
    assert!(h.query_by_label("Mesh: Body").is_some()); // the rest stays
    assert!(h.query_by_label("Unity max size").is_none());
    assert!(has_tab(&h, "Resonite"));
    // The last platform that is on stays on.
    checkbox_nth(&mut h, "Resonite", 0);
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Resonite));

    tab(&mut h, "Shape keys");
    click(&mut h, "Body (4)");
    click(&mut h, "Section: Outfit (1)");
    assert!(h.query_by_label("Jacket_off").is_some());
    assert!(h.query_by_label("Also hide with UV tile discard").is_none());
    assert!(h.query_by_label("Remembered").is_none());
    // "Made for" offers Resonite only (the switch at the top is the other VRChat checkbox).
    assert_eq!(checkboxes(&h, "VRChat (Unity)"), 1);
    assert_eq!(checkboxes(&h, "Resonite"), 2);
    tab(&mut h, "Toggles");
    assert!(
        h.query_by_label("I set up the toggles in Unity myself")
            .is_none()
    );
    assert!(
        h.query_by_label("I set up the toggles in Resonite myself")
            .is_some()
    );
    tab(&mut h, "Variants");
    click(&mut h, "Add variant");
    assert_eq!(checkboxes(&h, "Unity"), 0);
    assert_eq!(checkboxes(&h, "Resonite"), 2);

    // Reading again skips the Unity project; its input is kept, with the hash of the last read.
    let hash = |h: &Harness<'_, AvipackApp>| {
        let open = h.state().state.project.as_ref().unwrap();
        open.records.get(&project).map(|r| r.hash.clone())
    };
    let before = hash(&h).expect("Unity project recorded");
    read_inputs(&mut h);
    assert!(
        derived_codes(&h)
            .iter()
            .all(|c| !c.starts_with("warn-unity-") && c != "warn-no-unity-project")
    );
    assert_eq!(hash(&h), Some(before));
    // Another Unity project is refused while Unity is off.
    let other = unity_project(dir.path(), "Other");
    drop_files(&mut h, std::slice::from_ref(&other));
    assert_eq!(
        h.state().state.status.as_ref().unwrap().message.key,
        "inputs-error-unity-off"
    );

    // A new start keeps the targets and the hidden input, and nothing is left to read.
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.targets(), Targets::only(Platform::Resonite));
    assert_eq!(
        open.inputs.unity_project.as_deref(),
        Some(project.as_path())
    );
    assert!(!open.needs_derive);
    assert!(h.query_by_label("UnityProject").is_none());

    // Unity on again: the input is back and has to be read.
    checkbox_nth(&mut h, "VRChat (Unity)", 0);
    assert!(h.query_by_label("UnityProject").is_some());
    assert!(h.state().state.project.as_ref().unwrap().needs_derive);
    // The last read had no Unity data; the next one reads the project again.
}

#[test]
fn a_unity_only_project_hides_resonite() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("Avatar.blend");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    h.state_mut().state.create_project("Example");
    h.run_steps(1);
    // Chosen before the first derive: kept in a file that holds only the targets.
    checkbox_nth(&mut h, "Resonite", 0);
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Unity));
    assert!(h.state().state.project.as_ref().unwrap().config.is_none());
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    let open = h.state().state.project.as_ref().unwrap();
    assert!(open.config.is_none());
    assert_eq!(open.targets(), Targets::only(Platform::Unity));
    assert!(h.query_by_label_contains("Read the inputs first").is_some());
    assert!(h.query_by_label("Unity project").is_some());

    // The first derive fills the config from the default rules and keeps the targets.
    drop_files(&mut h, std::slice::from_ref(&model));
    read_inputs(&mut h);
    let cfg = saved_config(&h);
    assert_eq!(cfg.targets, Targets::only(Platform::Unity));
    assert!(!cfg.shape_keys.is_empty());
    assert!(!has_tab(&h, "Resonite"));
    assert!(has_tab(&h, "Textures"));

    // No Resonite step on a slider; the Unity settings are there.
    tab(&mut h, "Shape keys");
    click(&mut h, "Body (4)");
    click(&mut h, "No section (3)");
    pick(&mut h, "Not set", "Slider");
    assert!(h.query_all_by_label("Start value").count() >= 1);
    assert!(h.query_by_label("Resonite step").is_none());
    assert!(h.query_all_by_label("Remembered").count() >= 1);
    tab(&mut h, "Toggles");
    assert!(
        h.query_by_label("I set up the toggles in Unity myself")
            .is_some()
    );
    assert!(
        h.query_by_label("I set up the toggles in Resonite myself")
            .is_none()
    );
    tab(&mut h, "Variants");
    click(&mut h, "Add variant");
    assert_eq!(checkboxes(&h, "Unity"), 1);
    assert_eq!(checkboxes(&h, "Resonite"), 1); // the switch at the top
    // Start over keeps the targets.
    click(&mut h, "Start over");
    click(&mut h, "Yes, start over");
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Unity));
}

#[test]
fn an_excluded_toggle_keeps_its_start_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let jacket = |cfg: &AvatarConfig| {
        cfg.shape_keys
            .iter()
            .find(|k| k.key == "Jacket_off")
            .map(|k| k.purpose.clone())
    };
    let Some(ShapeKeyPurpose::Toggle(before)) = jacket(&saved_config(&h)) else {
        panic!("Jacket_off is not a toggle");
    };
    assert!(before.default_on && before.unity && before.resonite);

    // Jacket_off left out of VRChat: built for Resonite only, its start state is kept for Unity.
    tab(&mut h, "Shape keys");
    click(&mut h, "Body (4)");
    click(&mut h, "Section: Outfit (1)");
    checkbox_nth(&mut h, "VRChat (Unity)", 1);
    snapshot(&mut h, "toggle-left-out");
    let cfg = saved_config(&h);
    let Some(ShapeKeyPurpose::Toggle(after)) = jacket(&cfg) else {
        panic!()
    };
    assert!(!after.unity && after.resonite && after.default_on);
    let built = |cfg: &AvatarConfig, p| -> Vec<String> {
        cfg.built_toggles(p).iter().map(|t| t.id()).collect()
    };
    assert!(!built(&cfg, Platform::Unity).contains(&"Body/Jacket_off".to_owned()));
    assert!(built(&cfg, Platform::Resonite).contains(&"Body/Jacket_off".to_owned()));
    // It starts on, i.e. at its on value 0: the key stays as modelled in Unity.
    let unity = cfg.baked(Platform::Unity, None);
    assert_eq!(
        unity.shape_keys.get(&("Body".into(), "Jacket_off".into())),
        Some(&0.0)
    );
    assert!(
        h.query_by_label("Not made for VRChat (Unity): it stays as it starts there.")
            .is_some()
    );

    // A toggle that shows Body while on and starts off, left out of Resonite: Body is gone there.
    tab(&mut h, "Toggles");
    click(&mut h, "Add toggle");
    click(&mut h, "Add change");
    checkbox_nth(&mut h, "Resonite", 1);
    let cfg = saved_config(&h);
    assert!(cfg.toggles[0].unity && !cfg.toggles[0].resonite && !cfg.toggles[0].default_on);
    assert!(!built(&cfg, Platform::Resonite).contains(&"Toggle".to_owned()));
    assert!(cfg.removed_for(Platform::Resonite, None).contains("Body"));
    assert!(cfg.removed_for(Platform::Unity, None).is_empty());

    // "I set up the toggles in Resonite myself": nothing is built for Resonite, every start state is kept.
    click(&mut h, "I set up the toggles in Resonite myself");
    let cfg = saved_config(&h);
    assert!(cfg.own_toggles.resonite);
    assert!(cfg.built_toggles(Platform::Resonite).is_empty());
    assert_eq!(built(&cfg, Platform::Unity), ["Toggle"]);
    assert_eq!(
        cfg.baked(Platform::Resonite, None)
            .shape_keys
            .get(&("Body".into(), "Jacket_off".into())),
        Some(&0.0)
    );
    // The toggle's own Resonite choice is locked meanwhile.
    let resonite = h
        .get_all(by().label("Resonite").role(Role::CheckBox))
        .nth(1)
        .unwrap();
    assert!(resonite.accesskit_node().is_disabled());

    // Start over keeps who sets up the toggles.
    click(&mut h, "Start over");
    click(&mut h, "Yes, start over");
    assert!(saved_config(&h).own_toggles.resonite);
}
