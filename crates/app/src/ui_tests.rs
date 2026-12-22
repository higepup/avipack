//! The whole window driven through egui_kittest: clicks, typing and dropped files go through the real views.
//! Native file dialogs can't be driven here; they hand their paths to the same `AppState::add_inputs`.
//!
//! Set `AVIPACK_UI_SNAPSHOTS=<folder>` to also write PNG renders of each step (needs a GPU / wgpu adapter).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use avipack_core::config::{
    AvatarConfig, ChainOrigin, Decimation, Eyelid, FaceExpression, Platform, ResoniteShader,
    ShapeKeyPurpose, Targets, TextureAssignment, TextureQuality, Toggle, ToggleAction, Viseme,
};
use avipack_core::derived::TextureRole;
use avipack_core::storage::{Folders, Storage};
use eframe::egui;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

use super::AvipackApp;
use crate::derive::StubDeriver;
use crate::generate::StubGenerator;
use crate::state::{AppState, ProjectTab, ResonitePage, SetupTab};
use crate::update::{Phase, StubUpdates};
use crate::views::ViewId;

mod collider_gizmos;
mod curve_editor;
mod find_warnings;
mod hints;
mod link;
mod list_keys;
mod long_lists;
mod preview_lens;
mod preview_width;
mod project_folder;
mod resonite_assets;
mod setup_nav;
mod slot_picker;
mod standard_parts;
mod standard_slots;
mod texture_outputs;
mod toggle_tree;
mod window_frame;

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
    app_with_step(dir, Duration::from_millis(5))
}

/// [`app`] whose pretend derive pauses `tool_step` per step (20 steps).
fn app_with_step(dir: &Path, tool_step: Duration) -> AvipackApp {
    let storage = Storage::with_folders(
        Folders {
            config: dir.join("config"),
            data: dir.join("data"),
            cache: dir.join("cache"),
        },
        None,
    );
    let mut state = AppState::with_storage(Some(storage));
    state.set_deriver(Arc::new(StubDeriver { tool_step }));
    state.set_generator(Arc::new(StubGenerator {
        step: Duration::from_millis(5),
    }));
    // Never the real network: nothing newer by default.
    state.set_updates(Arc::new(StubUpdates::none()));
    AvipackApp::with_state(state)
}

fn harness(app: AvipackApp) -> Harness<'static, AvipackApp> {
    Harness::builder()
        .with_size([1100.0, 760.0])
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

/// Waits for the running update check or download to end.
fn finish_update(h: &mut Harness<'_, AvipackApp>) {
    let start = Instant::now();
    while h.state().state.updates.busy() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(2);
}

/// Clicks the widget labelled `label` (not a plain text with the same words, such as a heading).
fn click(h: &mut Harness<'_, AvipackApp>, label: &str) {
    h.get(by().label(label).predicate(|n| n.role() != Role::Label))
        .click_accesskit();
    h.run_steps(2);
}

/// Clicks the `n`-th widget of `role` labelled `label`.
fn click_nth(h: &mut Harness<'_, AvipackApp>, role: Role, label: &str, n: usize) {
    h.get_all(by().label(label).role(role))
        .nth(n)
        .unwrap_or_else(|| panic!("no {role:?} {n} labelled {label}"))
        .click_accesskit();
    h.run_steps(2);
}

/// Clicks the `n`-th choice (a part of `[ a │ b ]`) labelled `label`.
fn choose(h: &mut Harness<'_, AvipackApp>, label: &str, n: usize) {
    click_nth(h, Role::RadioButton, label, n);
}

/// Clicks the `n`-th checkbox labelled `label` (the platform chips at the top come first).
fn checkbox_nth(h: &mut Harness<'_, AvipackApp>, label: &str, n: usize) {
    click_nth(h, Role::CheckBox, label, n);
}

fn checkboxes(h: &Harness<'_, AvipackApp>, label: &str) -> usize {
    h.query_all(by().label(label).role(Role::CheckBox)).count()
}

/// Clicks the `n`-th dropdown showing `value`, then the option `option` in its menu.
fn pick_nth(h: &mut Harness<'_, AvipackApp>, value: &str, n: usize, option: &str) {
    h.get_all(by().role(Role::ComboBox).value(value))
        .nth(n)
        .unwrap_or_else(|| panic!("no dropdown {n} showing {value}"))
        .click_accesskit();
    h.run_steps(2);
    h.get_all(by().label(option).role(Role::ListBoxOption))
        .last()
        .unwrap_or_else(|| panic!("no option {option}"))
        .click_accesskit();
    h.run_steps(2);
}

fn pick(h: &mut Harness<'_, AvipackApp>, value: &str, option: &str) {
    pick_nth(h, value, 0, option);
}

/// Opens a project tab.
fn tab(h: &mut Harness<'_, AvipackApp>, name: &str) {
    h.get(by().label(name).role(Role::Tab)).click_accesskit();
    h.run_steps(2);
}

/// Opens a part of the Avatar setup from the list on the left.
fn setup(h: &mut Harness<'_, AvipackApp>, name: &str) {
    if h.state().state.tab != ProjectTab::Setup {
        tab(h, "Avatar setup");
    }
    click_nth(h, Role::Button, name, 0);
}

/// Opens or closes the part `name` of the page (its triangle; the last button of that name, after the setup list's).
fn open_part(h: &mut Harness<'_, AvipackApp>, name: &str) {
    let n = h.query_all(by().label(name).role(Role::Button)).count();
    click_nth(h, Role::Button, name, n - 1);
}

/// Whether the setup list has an entry `name`.
fn has_setup(h: &Harness<'_, AvipackApp>, name: &str) -> bool {
    h.query_all(by().label(name).role(Role::Button))
        .next()
        .is_some()
}

/// Types into the text field labelled `label`.
fn type_into(h: &mut Harness<'_, AvipackApp>, label: &str, text: &str) {
    h.get(by().role(Role::TextInput).label(label)).focus();
    h.run_steps(1);
    h.get(by().role(Role::TextInput).label(label))
        .type_text(text);
    h.run_steps(2);
}

/// Opens the project menu and picks `item`.
fn project_menu(h: &mut Harness<'_, AvipackApp>, item: &str) {
    let name = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .project
        .info()
        .name
        .clone();
    pick(h, &name, item);
}

/// Reads the inputs from the Inputs tab and waits for it.
fn read_inputs(h: &mut Harness<'_, AvipackApp>) {
    tab(h, "Inputs");
    let label = if h.query_all_by_label("Read files again").next().is_some() {
        "Read files again"
    } else {
        "Read files"
    };
    // the page's own button, the last one (a preview's placeholder may have one too)
    h.get_all(by().label(label).predicate(|n| n.role() != Role::Label))
        .last()
        .unwrap()
        .click_accesskit();
    h.run_steps(2);
    h.run_steps(1);
    finish_job(h);
}

/// Whether the drawer lists a warning with `text` in it, in view or not.
fn says(h: &Harness<'_, AvipackApp>, text: &str) -> bool {
    let state = &h.state().state;
    let marks = state.marks();
    let mut texts = marks
        .warnings
        .iter()
        .map(|w| crate::views::marks::text(&state.i18n, w));
    texts.any(|t| t.contains(text))
}

fn open_messages(h: &mut Harness<'_, AvipackApp>) {
    if !h.state().state.messages_open {
        click(h, "Show ▴");
    }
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

    // A derive of about 2 s: it must still run while the steps below look at its progress and cancel it (with
    // 5 ms steps it could end between two frames in a busy full run and the test failed now and then).
    let mut h = harness(app_with_step(dir.path(), Duration::from_millis(100)));
    h.run_steps(2);
    snapshot(&mut h, "1-start");
    assert!(h.query_by_label("New avatar").is_some());
    assert!(h.state().state.project.is_none());

    // Dropping without a model and without a project is refused with a hint.
    drop_files(&mut h, std::slice::from_ref(&tex));
    assert_eq!(
        h.state().state.status.as_ref().unwrap().message.key,
        "inputs-error-no-project"
    );

    // A new avatar from the start screen, renamed through the project menu.
    click(&mut h, "New avatar");
    assert_eq!(h.state().state.projects.len(), 1);
    assert_eq!(h.state().state.tab, ProjectTab::Inputs);
    project_menu(&mut h, "Rename…");
    type_into(&mut h, "Name", "Example");
    snapshot(&mut h, "2-rename");
    click(&mut h, "Rename");
    assert_eq!(h.state().state.projects[0].info.name, "Example");
    // The model is required: reading is not possible yet.
    assert!(!h.state().state.can_derive());

    // Drop a model, a texture and an unsupported file.
    drop_files(&mut h, &[model.clone(), tex.clone(), other.clone()]);
    snapshot(&mut h, "3-inputs");
    assert!(h.query_by_label("Avatar.blend").is_some());
    assert!(h.query_by_label("Body_BaseMap.png").is_some());
    assert!(h.query_by_label_contains("readme.txt").is_some());
    assert!(h.state().state.can_derive());

    // Read: the progress bar and Cancel button show, then the setup with the sample warnings.
    click(&mut h, "Read files");
    // the model step comes from the job's own thread: wait for it, not for a number of frames
    let start = Instant::now();
    loop {
        h.step();
        let job = h.state().state.job.as_ref().expect("still reading");
        if job.progress.step.key == "derive-step-model" {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    h.step();
    snapshot(&mut h, "4-running");
    assert!(h.query_by_label("Cancel").is_some());
    // which file of how many, and the file itself
    let (n, total) = h
        .state()
        .state
        .job
        .as_ref()
        .unwrap()
        .progress
        .count
        .expect("a count");
    assert!(h.query_by_label(&format!("{n}/{total}")).is_some());
    let step = {
        let s = &h.state().state;
        s.text(&s.job.as_ref().unwrap().progress.step)
    };
    assert!(step.contains("Avatar.blend"), "{step}");
    assert!(h.query_by_label_contains(&step).is_some());
    finish_job(&mut h);
    assert_eq!(h.state().state.tab, ProjectTab::Setup);
    open_messages(&mut h);
    snapshot(&mut h, "5-read");
    assert!(says(
        &h,
        "Body_BaseMap.png could not be assigned to a material. Assign it by hand if it belongs to one."
    ));
    assert!(h.query_all_by_label("Mesh: Body").count() >= 1);
    // "Done" messages are not shown.
    assert_eq!(
        h.state().state.status.as_ref().unwrap().message.key,
        "derive-done"
    );
    assert!(h.query_by_label_contains("Inputs read").is_none());

    // Read again and cancel; this read is too slow to end before the click on Cancel, however busy the machine is.
    h.state_mut().state.set_deriver(Arc::new(StubDeriver {
        tool_step: Duration::from_millis(500),
    }));
    tab(&mut h, "Inputs");
    click(&mut h, "Read files again");
    h.run_steps(1);
    click(&mut h, "Cancel");
    finish_job(&mut h);
    assert_eq!(
        h.state().state.status.as_ref().unwrap().message.key,
        "job-cancelled"
    );
    // The bar under the window only shows while a step runs.
    assert!(h.query_by_label("Cancel").is_none());

    // Remove the texture.
    click_nth(&mut h, Role::Button, "Remove", 1);
    assert!(h.query_by_label("Body_BaseMap.png").is_none());

    // Settings window: turn the update check off; it is saved.
    click(&mut h, "Settings");
    assert!(h.state().state.open_windows.contains(&ViewId::Settings));
    snapshot(&mut h, "6-settings");
    assert!(h.query_by_label("Language").is_some());
    assert!(h.query_by_label("Blender").is_some());
    click(&mut h, "Check for updates on start");
    assert!(!h.state().state.settings.check_updates_on_start);

    // A new start reopens the project on its setup, with its inputs, derived data and settings.
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    let state = &h.state().state;
    assert!(!state.settings.check_updates_on_start);
    let open = state.project.as_ref().expect("reopened");
    assert_eq!(open.project.info().name, "Example");
    assert_eq!(open.inputs.model.as_deref(), Some(model.as_path()));
    assert!(open.inputs.textures.is_empty());
    assert!(open.derived.is_some());
    assert_eq!(state.tab, ProjectTab::Setup);

    // Close the project: the start screen shows its card.
    project_menu(&mut h, "Close project");
    assert!(h.state().state.project.is_none());
    snapshot(&mut h, "7-start-with-project");
    assert!(h.query_all_by_label("Example").count() >= 1);
    assert!(h.query_by_label_contains("Avatar.blend").is_some());
    // Its card opens it again.
    click_nth(&mut h, Role::Button, "Example", 0);
    assert!(h.state().state.project.is_some());
    // Delete it, after confirming.
    project_menu(&mut h, "Delete project…");
    click(&mut h, "Delete project");
    assert!(h.state().state.project.is_none());
    assert!(h.state().state.projects.is_empty());
}

#[test]
fn dropping_a_model_on_the_start_screen_starts_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("Fox.fbx");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    drop_files(&mut h, std::slice::from_ref(&model));
    let open = h.state().state.project.as_ref().expect("a new project");
    assert_eq!(open.project.info().name, "Fox");
    assert_eq!(open.inputs.model.as_deref(), Some(model.as_path()));
}

/// `avatar.json` as saved on disk.
fn saved_config(h: &Harness<'_, AvipackApp>) -> AvatarConfig {
    let open = h.state().state.project.as_ref().expect("project open");
    let json = std::fs::read_to_string(open.project.avatar_file()).expect("avatar.json written");
    AvatarConfig::from_json(&json).expect("avatar.json valid")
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
    tab(&mut h, "Avatar setup");
    assert!(h.query_by_label_contains("Read the inputs first").is_some());
    drop_files(&mut h, std::slice::from_ref(&model));
    read_inputs(&mut h);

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
    assert_eq!(purpose(&cfg, "Jacket_off"), Some(ShapeKeyPurpose::Toggle));
    assert!(jacket_toggle(&cfg).is_some_and(|t| t.label == "Jacket"));
    assert_eq!(cfg.physbones.chains.len(), 1);
    assert_eq!(cfg.physbones.chains[0].root_bone, "Hair_Root");
    snapshot(&mut h, "config-1-base");

    // Base: Body decimated, Hair off.
    assert_eq!(h.state().state.tab, ProjectTab::Setup);
    choose(&mut h, "Decimated", 0);
    choose(&mut h, "Off", 1);
    let cfg = saved_config(&h);
    assert_eq!(cfg.excluded_meshes, ["Hair"]);
    assert_eq!(cfg.decimation["Body"], Decimation { ratio: 0.5 });
    assert!(h.query_all_by_label("1 000").count() >= 1); // Body's 2000 triangles at 0.5

    // A variant for Resonite only with a decimated Body: a copy shown instead of Body.
    click(&mut h, "Add variant");
    checkbox_nth(&mut h, "VRChat", 1); // the chip at the top is the first
    choose(&mut h, "Decimated", 0); // Hair is off, so Body is the only row
    snapshot(&mut h, "config-2-variant");
    let cfg = saved_config(&h);
    let v = &cfg.variants[0];
    assert_eq!(v.name, "Variant");
    assert!(!v.unity && v.resonite);
    assert_eq!(v.removed.iter().collect::<Vec<_>>(), ["Body"]);
    assert_eq!(cfg.clones.len(), 1);
    assert_eq!(cfg.clones[0].name, "Body_Variant");
    assert_eq!(cfg.clones[0].source, "Body");
    assert!(cfg.clone_shown(&cfg.clones[0], Some(v)));
    // Removed: the copy is no longer needed.
    choose(&mut h, "Removed", 0);
    assert!(saved_config(&h).clones.is_empty());

    // Shape keys: Smile (unassigned) becomes a slider with a Resonite step of 0.25.
    // The groups start closed: nothing of the list is drawn until the user opens one.
    setup(&mut h, "Shape keys");
    assert!(h.query_by_label("Smile").is_none());
    click(&mut h, "Body (3)");
    assert!(h.query_by_label("Smile").is_some());
    assert!(h.query_by_label("Jacket_off").is_none());
    pick(&mut h, "Not set", "Slider");
    h.get(by().role(Role::SpinButton).label("Step"))
        .set_value_accesskit(0.25);
    h.run_steps(2);
    snapshot(&mut h, "config-3-shape-keys");
    let Some(ShapeKeyPurpose::Slider(slider)) = purpose(&saved_config(&h), "Smile") else {
        panic!("Smile is not a slider");
    };
    assert_eq!(slider.resonite_step, 0.25);
    // Its settings show under the table.
    assert!(h.query_all_by_label("Start value").count() >= 1);
    // A filter opens the groups that have matches.
    type_into(&mut h, "Filter", "jack");
    assert!(h.query_by_label("Jacket_off").is_some());
    // fuzzy (task 084): letters in order, not side by side
    retype(&mut h, "Filter", "jkof");
    assert!(h.query_by_label("Jacket_off").is_some());
    retype(&mut h, "Filter", "fojk");
    assert!(h.query_by_label("Jacket_off").is_none());
    retype(&mut h, "Filter", "");

    // Toggles: one in an exclusive group that sets a shape key.
    setup(&mut h, "Toggles");
    click(&mut h, "Add toggle");
    click(&mut h, "Add action");
    type_into(&mut h, "Exclusive groups", "Outfits,");
    // after the guessed toggle on the shape key Jacket_off
    let cfg = saved_config(&h);
    assert_eq!(cfg.toggles.len(), 2);
    assert_eq!(cfg.toggles[1].label, "Toggle");
    assert_eq!(cfg.toggles[1].exclusive_groups, ["Outfits"]);
    assert_eq!(
        cfg.toggles[1].actions,
        [ToggleAction::Mesh {
            mesh: "Body".into(),
            on: true
        }]
    );
    pick(&mut h, "Show / hide mesh", "Set shape key");
    pick(&mut h, "Choose…", "Smile");
    snapshot(&mut h, "config-4-toggles");
    assert!(matches!(
        &saved_config(&h).toggles[1].actions[0],
        ToggleAction::ShapeKey { mesh, key, .. } if mesh == "Body" && key == "Smile"
    ));

    // PhysBones: the guessed chain becomes the user's once edited; Detect puts the guess back.
    setup(&mut h, "Bones");
    assert!(h.query_by_label("guessed from the bone name").is_some());
    // Where the root bone sits: the path down to it.
    assert!(h.query_by_label("Sits under").is_some());
    assert!(h.query_all_by_label("Head").count() >= 1);
    let detect = |h: &Harness<'_, AvipackApp>| {
        !h.get(by().label("Detect").role(Role::Button))
            .accesskit_node()
            .is_disabled()
    };
    assert!(!detect(&h));
    checkbox_nth(&mut h, "Grabbing", 0);
    let chain = &saved_config(&h).physbones.chains[0];
    assert_eq!(chain.origin, ChainOrigin::User);
    assert!(!chain.settings.allow_grabbing);
    assert!(detect(&h));
    snapshot(&mut h, "config-5-physbones");
    click(&mut h, "Detect");
    let chain = &saved_config(&h).physbones.chains[0];
    assert_eq!(chain.origin, ChainOrigin::Guessed);
    assert!(chain.settings.allow_grabbing);
    // A type sets its values.
    choose(&mut h, "Tail", 0);
    assert_eq!(
        saved_config(&h).physbones.chains[0].settings,
        avipack_core::rules::preset(avipack_core::config::ChainKind::Tail)
    );
    // A collider the chain collides with.
    click(&mut h, "Add collider");
    click(&mut h, "Hair_Root");
    checkbox_nth(&mut h, "Collider", 0);
    let cfg = saved_config(&h);
    assert_eq!(cfg.physbones.colliders[0].name, "Collider");
    assert_eq!(cfg.physbones.chains[0].colliders, ["Collider"]);

    // Textures: Skin gets no textures; max size 1024; loose files on.
    setup(&mut h, "Textures");
    choose(&mut h, "None", 0); // Skin, Cloth, Hair
    choose(&mut h, "1024", 0);
    click(
        &mut h,
        "Also write the model (FBX) and textures (PNG) as separate files",
    );
    snapshot(&mut h, "config-6-textures");
    let t = saved_config(&h).textures;
    assert!(t.assignments["Skin"].none);
    assert_eq!(t.output.max_size, 1024);
    assert!(t.output.write_loose_files);

    // Resonite: PBS Metallic for all, PBS Specular for Cloth (Hair's mesh is Off: its material is not listed).
    // Its pages are setup list entries under the Resonite heading (task 091), with no row of tabs.
    setup(&mut h, "Avatar");
    assert_eq!(
        h.state().state.setup_tab,
        SetupTab::Resonite(ResonitePage::Avatar)
    );
    for t in ["Avatar", "Assets", "Avatar Standards"] {
        assert!(has_setup(&h, t), "entry {t}");
        assert!(h.query_all(by().label(t).role(Role::Tab)).next().is_none());
    }
    choose(&mut h, "PBS Metallic", 0);
    choose(&mut h, "PBS Specular", 2); // all, Skin, Cloth
    let r = saved_config(&h).resonite;
    assert_eq!(r.shader, ResoniteShader::PbsMetallic);
    assert_eq!(r.material_shaders["Cloth"], ResoniteShader::PbsSpecular);
    snapshot(&mut h, "config-7-resonite");

    // Avatar Standards (tasks 087, 088): every variable of the standard, by section and context, with its status;
    // switch the meshes' off, Root off on its own (User has no switch here: without the avatar setup it is not
    // supported, a mark says so), give the base a name, put the worn variables on
    // a new slot (task 093: names are fixed, a slot per box), open the proposals, then the whole standard off.
    setup(&mut h, "Avatar Standards");
    snapshot(&mut h, "config-8-avatar-standards");
    assert!(
        h.query_all(by().label("Material.Skin")).next().is_none(),
        "the lists start closed"
    );
    for part in [
        "The wearer",
        "Body parts",
        "Proxies",
        "Tool anchors",
        "Colliders",
        "Meshes",
        "Shape keys",
        "Voice",
        "Materials",
        "Avatar",
    ] {
        open_part(&mut h, part);
    }
    for v in [
        "Root",
        "Name",
        "Systems",
        "Base",
        "Base.Variant",
        "Material.Skin",
        "Material.Skin.Away",
        "Renderer.Body",
        "Renderer.Body.Enabled",
        "Renderers",
        "Visible",
        "User",
        "HasUser",
        "Voice",
        "EyeData",
        "MouthData",
        "Proxy.Head",
        "Anchor.Tool.Left",
        "SimplifiedColliderEnabled",
        "RigCollidersEnabled",
        "VisemeAnalyzer",
        "VisemeAnalyzer.Silence",
        "VisemeAnalyzer.Strength",
        "Volume",
        // never written: the name and why
        "IsAway",
        "BodyNode.<node>.Bone",
        "BodyNode.<node>.Hidden",
        "VisemeAnalyzer.VoiceOverride",
    ] {
        assert!(
            h.query_all(by().label(v)).next().is_some(),
            "variable {v} listed"
        );
    }
    for t in [
        "User-Assigned",
        "Armature",
        "IAssetProvider<Material>",
        "IWorldAudioDataSource",
        // no status column (task 093): a mark in the first column, read out by its status
        "Needs a value",
        "Not supported",
    ] {
        assert!(h.query_all(by().label(t)).next().is_some(), "{t} shown");
    }
    assert!(
        h.query_all(by().role(Role::ComboBox).value("Add a shape key"))
            .next()
            .is_some()
    );
    // the proposals are closed until opened
    assert!(h.query_by_label("Avatar/IsBooped").is_none());
    click_nth(&mut h, Role::Button, "Proposals", 0);
    assert!(h.query_by_label("Avatar/IsBooped").is_some());
    assert!(h.query_by_label("Avatar/Font.Display").is_some());
    checkbox_nth(&mut h, "Write Meshes", 0);
    click_nth(&mut h, Role::CheckBox, "Root", 0);
    // the standard's names can't be edited
    assert!(
        h.query_all(by().label("Material.Skin").role(Role::TextInput))
            .next()
            .is_none()
    );
    type_into(&mut h, "Base value", "Base A");
    // a new slot "Variables" is the default, left out of the file; a changed one is written
    assert!(saved_config(&h).resonite.standard.placement.is_empty());
    pick_nth(&mut h, "Avatar root", 0, "Systems slot");
    let s = saved_config(&h).resonite.standard;
    assert!(s.enabled && s.avatar && s.materials && !s.renderers);
    assert!(s.off.contains("Root"));
    assert!(s.names.is_empty());
    assert_eq!(s.base, "Base A");
    let on_systems = avipack_core::config::SlotPick {
        slot: avipack_core::config::SlotRef::Systems,
        suffix: "Variables".into(),
        color: None,
    };
    assert_eq!(s.placement["user"], on_systems);
    pick_nth(&mut h, "Systems slot", 0, "Avatar root");
    assert!(saved_config(&h).resonite.standard.placement.is_empty());

    // Custom spaces (task 089): none at first; add a space and rename it, add two variables, make the first a
    // whole number, remove it, then remove the space.
    let spaces = |h: &Harness<'_, AvipackApp>| saved_config(h).resonite.custom_spaces;
    assert!(spaces(&h).is_empty());
    assert!(
        h.query_by_label("No custom space. Add one when a system you wear needs it.")
            .is_some()
    );
    click(&mut h, "Add a space");
    assert_eq!(spaces(&h)[0].name, "AvatarExt");
    type_into(&mut h, "Space name", "Main");
    assert!(
        spaces(&h)[0].name.contains("Main"),
        "{:?}",
        spaces(&h)[0].name
    );
    // where its variables go (task 109): a new slot by default, left out of the file; picked like a box's
    assert_eq!(spaces(&h)[0].placement, None);
    let last = h
        .query_all(by().role(Role::ComboBox).value("Avatar root"))
        .count()
        - 1;
    pick_nth(&mut h, "Avatar root", last, "Systems slot");
    assert_eq!(spaces(&h)[0].placement, Some(on_systems));
    click(&mut h, "Add a variable");
    click(&mut h, "Add a variable");
    let vars = &spaces(&h)[0].variables;
    assert_eq!(
        vars.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
        ["Variable", "Variable2"]
    );
    assert!(
        h.query_all(by().role(Role::ComboBox).value("Slot")).count() >= 2,
        "the type dropdowns, by Resonite type"
    );
    pick(&mut h, "Slot", "int");
    assert_eq!(
        spaces(&h)[0].variables[0].value,
        avipack_core::config::CustomValue::Int { value: 0 }
    );
    assert!(
        h.query_all(by().role(Role::ComboBox).value("int"))
            .next()
            .is_some()
    );
    click_nth(&mut h, Role::Button, "Remove", 0);
    assert_eq!(spaces(&h)[0].variables.len(), 1);
    assert_eq!(spaces(&h)[0].variables[0].name, "Variable2");
    click(&mut h, "Remove the space");
    assert!(spaces(&h).is_empty());

    checkbox_nth(&mut h, "Write All", 0);
    assert!(!saved_config(&h).resonite.standard.enabled);

    // Statistics: a box per variant and the texture slots.
    tab(&mut h, "Statistics");
    snapshot(&mut h, "validation");
    assert!(h.query_by_label("Base").is_some());
    assert!(h.query_by_label("Variant").is_some());
    assert!(h.query_by_label("Not made for VRChat").is_some());
    assert!(h.query_by_label("Variant.resonitepackage").is_none());
    assert!(
        h.query_by_label("Example-Variant.resonitepackage")
            .is_some()
    );
    tab(&mut h, "Build");
    snapshot(&mut h, "build");
    assert!(h.query_by_label("Build packages").is_some());

    // Reading the inputs again keeps the user's config.
    let before = saved_config(&h);
    read_inputs(&mut h);
    assert_eq!(saved_config(&h), before);

    // Reset avatar setup: back to the guessed config, after confirming.
    project_menu(&mut h, "Reset avatar setup…");
    click(&mut h, "Yes, start over");
    let cfg = saved_config(&h);
    let guessed: Vec<&str> = cfg.toggles.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(guessed, ["Jacket"], "only the guessed toggle on Jacket_off");
    assert!(cfg.variants.is_empty() && cfg.clones.is_empty());

    // A new start reads the saved config back.
    drop(h);
    let h = harness(app(dir.path()));
    assert_eq!(
        h.state().state.project.as_ref().unwrap().config.as_ref(),
        Some(&cfg)
    );
}

/// Rows of `[ A │ B │ C ]` drawn by the shared widget alone, with `C` disabled in `disabled` rows.
struct SegRows {
    values: Vec<u8>,
    disabled: Vec<usize>,
}

fn seg_rows(values: Vec<u8>, disabled: Vec<usize>) -> Harness<'static, SegRows> {
    Harness::builder().with_size([400.0, 300.0]).build_ui_state(
        |ui, rows: &mut SegRows| {
            for i in 0..rows.values.len() {
                let mut items = vec![
                    crate::widgets::SegItem::new(0u8, "A"),
                    crate::widgets::SegItem::new(1u8, "B"),
                    crate::widgets::SegItem::new(2u8, "C"),
                ];
                if rows.disabled.contains(&i) {
                    items[2].disabled = Some("not here".into());
                }
                crate::widgets::seg(ui, &mut rows.values[i], &items);
            }
        },
        SegRows { values, disabled },
    )
}

/// A dropdown drawn alone over `n` items `Item 0`, `Item 1`, …, item 2 disabled, with a heading before item 3.
fn dropdown(n: usize, value: usize) -> Harness<'static, usize> {
    // the field has no label of its own here (in the app a label next to it names it)
    Harness::builder()
        .with_size([400.0, 500.0])
        .with_accessibility_check(false)
        .build_ui_state(
            move |ui, value: &mut usize| {
                // the app's font (it has the ▾), from the next frame on
                if ui.ctx().cumulative_pass_nr() == 0 {
                    crate::theme::Theme::default().apply(ui.ctx());
                    return;
                }
                let mut entries = Vec::new();
                for i in 0..n {
                    if i == 3 {
                        entries.push(crate::widgets::MenuEntry::Group("Group".into()));
                    }
                    let e = crate::widgets::MenuEntry::item(i, format!("Item {i}"));
                    entries.push(e.disabled((i == 2).then(|| "not here".into())));
                }
                let shown = format!("Item {value}");
                crate::widgets::Dropdown::new("dd", shown).show(ui, value, &entries);
            },
            value,
        )
}

fn press<S>(h: &mut Harness<'_, S>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(2);
}

/// The arrow keys move the marked row of an open dropdown (past disabled rows and headings, around the ends),
/// Enter picks it, Escape closes; Up / Down on the focused field opens it. Long lists (with a search field) too.
#[test]
fn dropdowns_work_with_the_arrow_keys() {
    for n in [5, 20] {
        let mut h = dropdown(n, 1);
        h.run_steps(2);
        h.get(by().role(Role::ComboBox)).click();
        h.run_steps(2);
        // from Item 1, past the disabled Item 2
        press(&mut h, egui::Key::ArrowDown);
        press(&mut h, egui::Key::Enter);
        assert_eq!(*h.state(), 3, "{n} items");
        assert!(h.query(by().label("Item 0")).is_none(), "closed");
        // the field keeps the focus: Down opens, Up from Item 3 wraps past 0 to the last
        press(&mut h, egui::Key::ArrowDown);
        assert!(h.query(by().label("Item 0")).is_some(), "open again");
        // Item 1, Item 0 (Item 2 is greyed), then the last
        for _ in 0..3 {
            press(&mut h, egui::Key::ArrowUp);
        }
        press(&mut h, egui::Key::Enter);
        assert_eq!(*h.state(), n - 1, "{n} items");
        // Escape closes without picking
        press(&mut h, egui::Key::ArrowDown);
        press(&mut h, egui::Key::ArrowDown);
        press(&mut h, egui::Key::Escape);
        assert!(h.query(by().label("Item 0")).is_none(), "closed by Escape");
        assert_eq!(*h.state(), n - 1);
    }
}

/// The centre of the `n`-th part labelled `label` (a part of `[ a │ b ]`).
fn part_at<S>(h: &Harness<'_, S>, label: &str, n: usize) -> egui::Pos2 {
    h.get_all(by().label(label).role(Role::RadioButton))
        .nth(n)
        .unwrap_or_else(|| panic!("no part {n} labelled {label}"))
        .rect()
        .center()
}

/// Presses at `from`, moves the pointer to each of `through` (one frame each) and lets go at the last.
fn paint<S>(h: &mut Harness<'_, S>, from: egui::Pos2, through: &[egui::Pos2]) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for p in through {
        h.hover_at(*p);
        h.run_steps(1);
    }
    h.drop_at(*through.last().unwrap_or(&from));
    h.run_steps(2);
}

#[test]
fn dragging_over_choices_sets_every_row_passed() {
    let mut h = seg_rows(vec![0; 5], vec![]);
    h.run_steps(2);
    // From row 1's C down to row 3's in one move: row 2 in between is set too.
    let from = part_at(&h, "C", 1);
    let to = part_at(&h, "C", 3);
    paint(&mut h, from, &[to]);
    assert_eq!(h.state().values, [0, 2, 2, 2, 0]);
    // Up again from row 4's B, slowly over each row: the value painted is the part first pressed.
    let rows: Vec<_> = (0..4).rev().map(|i| part_at(&h, "A", i)).collect();
    let from = part_at(&h, "B", 4);
    paint(&mut h, from, &rows);
    assert_eq!(h.state().values, [1, 1, 1, 1, 1]);
    assert!(!crate::widgets::painting(&h.ctx));
}

#[test]
fn a_click_on_a_choice_still_sets_one_row() {
    let mut h = seg_rows(vec![0; 3], vec![]);
    h.run_steps(2);
    h.get_all(by().label("B").role(Role::RadioButton))
        .nth(1)
        .unwrap()
        .click();
    h.run_steps(2);
    assert_eq!(h.state().values, [0, 1, 0]);
    // A press and release on the same spot is a click too.
    let at = part_at(&h, "C", 2);
    paint(&mut h, at, &[]);
    assert_eq!(h.state().values, [0, 1, 2]);
}

#[test]
fn painting_skips_a_row_where_the_choice_is_disabled() {
    let mut h = seg_rows(vec![0; 4], vec![2]);
    h.run_steps(2);
    let from = part_at(&h, "C", 0);
    let to = part_at(&h, "A", 3);
    paint(&mut h, from, &[to]);
    assert_eq!(h.state().values, [2, 2, 0, 2]);
}

/// A column of checkboxes labelled "Bake", the one in `disabled` rows greyed out, then one labelled "Other".
fn checkbox_rows(values: Vec<bool>, disabled: Vec<usize>) -> Harness<'static, (Vec<bool>, bool)> {
    Harness::builder().with_size([400.0, 300.0]).build_ui_state(
        move |ui, (rows, other): &mut (Vec<bool>, bool)| {
            for (i, on) in rows.iter_mut().enumerate() {
                crate::widgets::checkbox_enabled(ui, !disabled.contains(&i), on, "Bake");
            }
            crate::widgets::checkbox(ui, other, "Other");
        },
        (values, false),
    )
}

fn checkbox_at<S>(h: &Harness<'_, S>, label: &str, n: usize) -> egui::Pos2 {
    h.get_all(by().label(label).role(Role::CheckBox))
        .nth(n)
        .unwrap_or_else(|| panic!("no checkbox {n} labelled {label}"))
        .rect()
        .center()
}

/// Checkboxes paint like the joined choices: the first box pressed flips, and every box with the same label the
/// pointer passes over takes its new value; a greyed-out one and one with another label are left alone. A plain
/// click (pointer or screen reader) flips one box once.
#[test]
fn dragging_over_checkboxes_sets_every_box_passed() {
    let mut h = checkbox_rows(vec![false, true, false, false, false], vec![3]);
    h.run_steps(2);
    let from = checkbox_at(&h, "Bake", 0);
    let to = checkbox_at(&h, "Other", 0);
    let through = [checkbox_at(&h, "Bake", 4), to];
    paint(&mut h, from, &through);
    assert_eq!(h.state().0, [true, true, true, false, true]);
    assert!(!h.state().1, "another label is not painted");
    assert!(!crate::widgets::painting(&h.ctx));
    // up from the last, which turns off: off everywhere but the greyed one
    let from = checkbox_at(&h, "Bake", 4);
    let to = checkbox_at(&h, "Bake", 0);
    paint(&mut h, from, &[to]);
    assert_eq!(h.state().0, [false, false, false, false, false]);
    // a press and release on one box flips it once
    let at = checkbox_at(&h, "Bake", 2);
    paint(&mut h, at, &[]);
    assert_eq!(h.state().0, [false, false, true, false, false]);
    h.get_all(by().label("Bake").role(Role::CheckBox))
        .nth(1)
        .unwrap()
        .click_accesskit();
    h.run_steps(2);
    assert_eq!(h.state().0, [false, true, true, false, false]);
}

#[test]
fn painting_the_meshes_table_saves_once_when_let_go() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("Avatar.blend");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    h.state_mut().state.create_project("Example");
    h.run_steps(1);
    tab(&mut h, "Avatar setup");
    drop_files(&mut h, std::slice::from_ref(&model));
    read_inputs(&mut h);
    assert!(saved_config(&h).excluded_meshes.is_empty());

    // Off pressed on Body and dragged down to Hair.
    let from = part_at(&h, "Off", 0);
    let to = part_at(&h, "Off", 1);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    h.hover_at(to);
    h.run_steps(2);
    // Both are shown off while the button is held, but nothing is saved yet.
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(
        open.config.as_ref().unwrap().excluded_meshes,
        ["Body", "Hair"]
    );
    assert!(saved_config(&h).excluded_meshes.is_empty());
    h.drop_at(to);
    h.run_steps(2);
    assert_eq!(saved_config(&h).excluded_meshes, ["Body", "Hair"]);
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
    tab(&mut h, "Avatar setup");
    assert!(h.query_all_by_label_contains("could not be read").count() >= 1);
    h.state_mut().state.set_config(AvatarConfig::default());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        r#"{"formatVersion": 1, "typo": true}"#
    );
}

/// A project with a model (and `extra` inputs), not read yet.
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

/// Starts reading from the Inputs tab, without waiting.
fn start_read(h: &mut Harness<'_, AvipackApp>) {
    tab(h, "Inputs");
    let label = if h.query_all_by_label("Read files again").next().is_some() {
        "Read files again"
    } else {
        "Read files"
    };
    // the page's own button, the last one (a preview's placeholder may have one too)
    h.get_all(by().label(label).predicate(|n| n.role() != Role::Label))
        .last()
        .unwrap()
        .click_accesskit();
    h.run_steps(2);
    h.run_steps(1);
}

#[test]
fn painter_notice_continues_or_skips_and_can_be_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let spp = dir.path().join("Avatar.spp");
    std::fs::write(&spp, b"spp").unwrap();
    let mut h = derived_project(dir.path(), std::slice::from_ref(&spp));

    // Skip: the .spp gets an info warning, the rest is read.
    start_read(&mut h);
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
    start_read(&mut h);
    wait_for_question(&mut h);
    click(&mut h, "Open Painter and continue");
    finish_job(&mut h);
    assert!(
        !derived_codes(&h)
            .iter()
            .any(|c| c.starts_with("warn-painter-"))
    );

    // Cancel while asked: the dialog goes away with the job.
    start_read(&mut h);
    wait_for_question(&mut h);
    click(&mut h, "Cancel");
    finish_job(&mut h);
    assert!(h.query_by_label("Substance 3D Painter will open").is_none());

    // "Never open Substance 3D Painter" (in the settings window): not asked, an info warning instead.
    h.state_mut().state.open_windows.insert(ViewId::Settings);
    h.run_steps(2);
    click(&mut h, "Never open Substance 3D Painter");
    assert!(h.state().state.settings.never_launch_painter);
    start_read(&mut h);
    finish_job(&mut h);
    assert!(
        derived_codes(&h)
            .iter()
            .any(|c| c == "warn-painter-disabled")
    );
}

#[test]
fn messages_scroll_in_their_own_drawer() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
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
    // Closed, the drawer is one line with the counts.
    assert_eq!(h.query_all_by_label("Warning").count(), 0);
    open_messages(&mut h);
    h.run_steps(2);
    let shown = h.query_all_by_label("Warning").count();
    assert!((1..100).contains(&shown), "{shown} rows drawn");
    let heading = h.get_by_label("Messages").rect();
    assert!(
        heading.bottom() < 760.0,
        "messages heading off screen: {heading:?}"
    );
    // The tabs stay at the top.
    assert!(h.get(by().label("Inputs").role(Role::Tab)).rect().top() < 100.0);
    click(&mut h, "Hide ▾");
    assert!(!h.state().state.messages_open);
}

/// The text of the copy a click on the `n`-th "copy" put on the clipboard (`None` if nothing was copied).
fn copy_nth(h: &mut Harness<'_, AvipackApp>, n: usize) -> Option<String> {
    h.get_all(by().label("copy").role(Role::Button))
        .nth(n)
        .expect("copy button")
        .click_accesskit();
    let mut copied = None;
    for _ in 0..3 {
        h.run_steps(1);
        for c in &h.output().platform_output.commands {
            if let egui::OutputCommand::CopyText(t) = c {
                copied = Some(t.clone());
            }
        }
    }
    copied
}

#[test]
fn messages_open_copy_and_filter() {
    use avipack_core::derived::{Severity, Subject, Warning};
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    // One message of each kind; the error's mesh name makes it far longer than the drawer is wide.
    let long = "Body".repeat(80);
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let w = |severity, mesh: &str, subject: bool| Warning {
            severity,
            code: "warn-blender-mesh-no-material".to_owned(),
            args: [("mesh".to_owned(), mesh.to_owned())].into_iter().collect(),
            subject: subject.then(|| Subject::Mesh {
                name: "Body".to_owned(),
            }),
        };
        let derived = open.derived.as_mut().unwrap();
        // no model: the setup's own checks have nothing to say
        derived.model = None;
        derived.warnings = vec![
            w(Severity::Error, &long, true),
            w(Severity::Warning, "Hair", false),
            w(Severity::Info, "Eyes", false),
        ];
        open.rule_warnings.clear();
        state.revision += 1;
    }
    h.run_steps(2);
    open_messages(&mut h);
    h.run_steps(2);
    snapshot(&mut h, "messages-1-list");
    let rows = |h: &Harness<'_, AvipackApp>| {
        ["Error", "Warning", "Info"].map(|k| h.query_all(by().label(k).role(Role::Label)).count())
    };
    assert_eq!(rows(&h), [1, 1, 1]);
    let text = |h: &Harness<'_, AvipackApp>, mesh: &str| {
        let mut args = avipack_i18n::FluentArgs::new();
        args.set("mesh", mesh.to_owned());
        h.state()
            .state
            .i18n
            .tr_args("warn-blender-mesh-no-material", &args)
    };
    let error_text = text(&h, &long);
    let hair_text = text(&h, "Hair");
    // Closed, the long message is one line.
    let one_line = h.get_by_label(&error_text).rect().height();
    assert!(one_line < 30.0, "{one_line}");

    // ▸ opens it: subject and text wrapped over several lines.
    click_nth(&mut h, Role::Button, "Show the whole message", 0);
    h.run_steps(1);
    let opened = format!("Mesh: Body {error_text}");
    let height = h.get_by_label(&opened).rect().height();
    assert!(height > 2.0 * one_line, "opened row {height} high");
    snapshot(&mut h, "messages-2-open");
    // ▾ closes it again.
    click(&mut h, "Show one line");
    assert!(h.query_by_label(&opened).is_none());
    assert!(h.query_by_label(&error_text).is_some());
    // Clicking the row itself opens it too, and once more closes it.
    h.get_by_label(&error_text).click();
    h.run_steps(2);
    assert!(h.query_by_label(&opened).is_some());
    h.get_by_label(&opened).click();
    h.run_steps(2);
    assert!(h.query_by_label(&opened).is_none());

    // copy, on the right of each row: the whole message (kind, subject, text), and the row says "copied".
    assert_eq!(
        copy_nth(&mut h, 0).as_deref(),
        Some(format!("Error · Mesh: Body: {error_text}").as_str())
    );
    assert!(h.query_by_label("copied").is_some());
    let copy = h.get_all(by().label("copy").role(Role::Button)).next();
    let hair = h.get_by_label(&hair_text);
    assert!(copy.unwrap().rect().left() > hair.rect().right());
    assert_eq!(
        copy_nth(&mut h, 0).as_deref(),
        Some(format!("Warning: {hair_text}").as_str())
    );
    // Copying doesn't open the row.
    assert!(h.query_by_label(&opened).is_none());

    // Each kind switches on its own; the counts stay.
    let switch = |h: &mut Harness<'_, AvipackApp>, kind: &str| {
        h.get(by().label(kind).role(Role::CheckBox))
            .click_accesskit();
        h.run_steps(2);
    };
    switch(&mut h, "Errors");
    assert!(!h.state().state.messages_filter.errors);
    assert_eq!(rows(&h), [0, 1, 1]);
    snapshot(&mut h, "messages-3-filtered");
    switch(&mut h, "Warnings");
    assert_eq!(rows(&h), [0, 0, 1]);
    switch(&mut h, "Notes");
    assert_eq!(rows(&h), [0, 0, 0]);
    assert!(
        h.query_by_label_contains("The 3 messages are hidden")
            .is_some()
    );
    switch(&mut h, "Errors");
    assert_eq!(rows(&h), [1, 0, 0]);
    switch(&mut h, "Warnings");
    switch(&mut h, "Notes");
    assert_eq!(rows(&h), [1, 1, 1]);
    assert_eq!(
        h.state().state.messages_filter,
        crate::state::MessageFilter::default()
    );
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

/// Task 043: additional models in the Inputs tab (mode, bone, remove), read and merged, then listed with the
/// model's meshes in Meshes & variants.
#[test]
fn additional_models_are_added_attached_and_listed() {
    use avipack_core::derived::AttachMode;
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    // file dialogs can't be driven: "Add models…" hands its files to add_inputs like this
    let jacket = dir.path().join("Jacket.fbx");
    let body = dir.path().join("Body.glb");
    std::fs::write(&jacket, b"j").unwrap();
    std::fs::write(&body, b"b").unwrap();
    h.state_mut().state.add_inputs(
        Some(crate::inputs::Role::AdditionalModel),
        vec![jacket.clone(), body.clone()],
    );
    tab(&mut h, "Inputs");
    assert!(h.query_by_label("Add models…").is_some());
    assert!(h.query_by_label("Jacket.fbx").is_some());
    assert_eq!(
        h.query_all(by().label("Follows the armature").role(Role::RadioButton))
            .count(),
        2
    );
    assert!(h.state().state.project.as_ref().unwrap().needs_derive);

    // the second one is attached to a bone: automatic is the head, the user picks Spine
    choose(&mut h, "Attached to a bone", 1);
    let settings = |h: &Harness<'_, AvipackApp>, i: usize| {
        h.state().state.project.as_ref().unwrap().inputs.additional[i]
            .settings
            .clone()
    };
    assert_eq!(settings(&h, 1).mode, AttachMode::Parented);
    assert_eq!(settings(&h, 0).mode, AttachMode::ArmatureLinked);
    pick(&mut h, "Automatic (Head)", "Spine");
    assert_eq!(settings(&h, 1).bone.as_deref(), Some("Spine"));
    snapshot(&mut h, "additional-models-inputs");

    // read: merged, the clashing Body renamed, shown on the row
    read_inputs(&mut h);
    tab(&mut h, "Inputs");
    let open = h.state().state.project.as_ref().unwrap();
    let derived = open.derived.as_ref().unwrap();
    let meshes: Vec<&str> = derived
        .model
        .as_ref()
        .unwrap()
        .meshes
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(meshes, ["Body", "Hair", "Jacket", "Body_Body"]);
    assert_eq!(
        derived.additional_models[1].attached_to.as_deref(),
        Some("Spine")
    );
    assert!(h.query_by_label("· 1 name changed").is_some());
    assert!(
        h.query_by_label_contains("4 meshes").is_none(),
        "the model's row counts its own meshes"
    );
    assert!(h.query_by_label_contains("1 bone added").is_some());
    // the jacket's `J_Bip_C_Hips` is the model's Hips through the humanoid rig (task 044): matched, not renamed
    assert_eq!(
        derived.additional_models[0].humanoid_bones["J_Bip_C_Hips"],
        "Hips"
    );
    assert!(
        h.query_by_label_contains("1 bone matched, 1 bone added")
            .is_some()
    );
    assert!(h.query_by_label("· 1 through the humanoid rig").is_some());
    // saved in inputs.json with the settings
    let records = open.project.read_inputs().unwrap();
    let rec = records.get(&body).unwrap();
    assert_eq!(
        rec.additional_model.as_ref().unwrap().bone.as_deref(),
        Some("Spine")
    );
    snapshot(&mut h, "additional-models-read");

    // Meshes & variants lists them with the model's meshes, saying where they come from
    setup(&mut h, "Meshes & variants");
    assert!(h.query_by_label("Body_Body").is_some());
    assert!(h.query_by_label("Jacket").is_some());
    assert!(h.query_by_label("Body.glb").is_some());
    snapshot(&mut h, "additional-models-meshes");

    // back to automatic, then switching the mode marks the inputs as changed, also after reopening
    tab(&mut h, "Inputs");
    pick(&mut h, "Spine", "Automatic (Head)");
    assert_eq!(settings(&h, 1).bone, None);
    read_inputs(&mut h);
    assert!(!h.state().state.project.as_ref().unwrap().needs_derive);
    tab(&mut h, "Inputs");
    choose(&mut h, "Attached to a bone", 0);
    let id = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .project
        .id()
        .clone();
    h.state_mut().state.close_project();
    h.state_mut().state.open_project(&id);
    h.run_steps(2);
    assert!(
        h.state().state.project.as_ref().unwrap().needs_derive,
        "the derived data was merged with the old mode"
    );

    // removing one (the model's Remove comes first)
    tab(&mut h, "Inputs");
    click_nth(&mut h, Role::Button, "Remove", 1);
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.inputs.additional.len(), 1);
    assert_eq!(open.inputs.additional[0].path, body);
}

/// Task 045: "Change…" on an additional model replaces its file, keeping its mode, bone and place; the new file is
/// read and merged again, and the config is left as it is (settings of meshes that are gone are listed as stale,
/// like after replacing the main model).
#[test]
fn additional_model_file_is_changed() {
    use avipack_core::derived::AttachMode;
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let jacket = dir.path().join("Jacket.fbx");
    let body = dir.path().join("Body.glb");
    let coat = dir.path().join("Coat.fbx");
    for f in [&jacket, &body, &coat] {
        std::fs::write(f, b"m").unwrap();
    }
    h.state_mut().state.add_inputs(
        Some(crate::inputs::Role::AdditionalModel),
        vec![jacket.clone(), body.clone()],
    );
    tab(&mut h, "Inputs");
    choose(&mut h, "Attached to a bone", 0);
    pick(&mut h, "Automatic (Head)", "Spine");
    read_inputs(&mut h);
    // the user turned the jacket's mesh off before changing the file
    let mut cfg = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .config
        .clone()
        .unwrap();
    cfg.excluded_meshes.push("Jacket".into());
    h.state_mut().state.set_config(cfg);
    tab(&mut h, "Inputs");
    // one Change… per row: the model's first, then each additional model's
    assert_eq!(
        h.query_all(by().label("Change…").role(Role::Button))
            .count(),
        3
    );
    snapshot(&mut h, "additional-change-1-before");

    // the file dialog "picks" Coat.fbx for the jacket's row
    let queue = |h: &mut Harness<'_, AvipackApp>, p: &Path| {
        h.state()
            .state
            .test_picks
            .lock()
            .unwrap()
            .push_back(p.to_path_buf());
    };
    queue(&mut h, &coat);
    click_nth(&mut h, Role::Button, "Change…", 1);
    let open = h.state().state.project.as_ref().unwrap();
    let paths: Vec<&Path> = open
        .inputs
        .additional
        .iter()
        .map(|a| a.path.as_path())
        .collect();
    assert_eq!(paths, [coat.as_path(), body.as_path()], "same place");
    let settings = &open.inputs.additional[0].settings;
    assert_eq!(settings.mode, AttachMode::Parented);
    assert_eq!(settings.bone.as_deref(), Some("Spine"));
    assert!(open.needs_derive);
    // inputs.json: the new file unread with the settings, the old one gone
    let records = open.project.read_inputs().unwrap();
    assert!(records.get(&jacket).is_none());
    let rec = records.get(&coat).unwrap();
    assert!(rec.hash.is_empty());
    assert_eq!(
        rec.additional_model.as_ref().unwrap().bone.as_deref(),
        Some("Spine")
    );
    assert!(h.query_by_label("Coat.fbx").is_some());
    assert!(h.query_by_label("Jacket.fbx").is_none());
    assert!(h.query_all_by_label("Read files again").next().is_some());
    snapshot(&mut h, "additional-change-2-changed");

    // read again: the new file is merged in the old one's place, attached to the same bone
    read_inputs(&mut h);
    let open = h.state().state.project.as_ref().unwrap();
    let derived = open.derived.as_ref().unwrap();
    let meshes: Vec<&str> = derived
        .model
        .as_ref()
        .unwrap()
        .meshes
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(meshes, ["Body", "Hair", "Coat", "Body_Body"]);
    assert_eq!(
        derived.additional_models[0].attached_to.as_deref(),
        Some("Spine")
    );
    // the config is untouched: the jacket's setting stays and is listed as no longer in the model
    let cfg = open.config.as_ref().unwrap();
    assert_eq!(cfg.excluded_meshes, ["Jacket"]);
    setup(&mut h, "Meshes & variants");
    assert!(
        h.query_by_label_contains("no longer in the model")
            .is_some(),
        "the old mesh's setting is listed"
    );
    assert!(h.query_by_label("Coat").is_some());
    snapshot(&mut h, "additional-change-3-meshes");

    // the same file again changes nothing; a file that already is a model is refused with a warning
    tab(&mut h, "Inputs");
    queue(&mut h, &coat);
    click_nth(&mut h, Role::Button, "Change…", 1);
    assert!(!h.state().state.project.as_ref().unwrap().needs_derive);
    queue(&mut h, &body);
    click_nth(&mut h, Role::Button, "Change…", 1);
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.inputs.additional[0].path, coat);
    assert!(!open.needs_derive);
    let status = h.state().state.status.as_ref().unwrap();
    assert_eq!(status.message.key, "inputs-error-already-added");
    snapshot(&mut h, "additional-change-4-refused");
}

fn unity_project(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::create_dir_all(p.join("Assets")).unwrap();
    std::fs::create_dir_all(p.join("ProjectSettings")).unwrap();
    p
}

#[test]
fn a_resonite_only_project_hides_unity() {
    let dir = tempfile::tempdir().unwrap();
    let project = unity_project(dir.path(), "UnityProject");
    let mut h = derived_project(dir.path(), std::slice::from_ref(&project));
    assert!(h.query_by_label("Unity project").is_some());
    assert!(h.query_by_label("UnityProject").is_some());
    read_inputs(&mut h);
    open_messages(&mut h);
    let unity_notice = "No avatar named Example was found in the Unity project; its PhysBones and materials are not taken over.";
    assert!(h.query_by_label(unity_notice).is_some());
    // What the rules say about the Avatar Descriptor (one viseme of 15).
    assert!(says(&h, "of the 15 visemes"));
    setup(&mut h, "Textures");
    assert!(h.query_by_label("Max size for all").is_some());
    assert!(h.query_by_label("High quality").is_some());

    // VRChat off: saved, and the inputs count as changed (the Unity project is no longer read).
    checkbox_nth(&mut h, "VRChat", 0);
    snapshot(&mut h, "targets-resonite-only");
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Resonite));
    assert!(h.state().state.project.as_ref().unwrap().needs_derive);
    // The Unity warnings and the Unity editors are gone; the viseme note stays (Resonite's lip sync uses them).
    assert!(h.query_by_label(unity_notice).is_none());
    assert!(says(&h, "of the 15 visemes"));
    assert!(h.query_all_by_label("Mesh: Body").count() >= 1); // the rest stays
    // the size is for every target (task 080); high quality too (task 129: Resonite's BC7)
    assert!(h.query_by_label("Max size for all").is_some());
    assert!(h.query_by_label("High quality").is_some());
    assert!(has_setup(&h, "Assets"));
    // The last platform that is on stays on.
    assert!(
        h.get_all(by().label("Resonite").role(Role::CheckBox))
            .next()
            .unwrap()
            .accesskit_node()
            .is_disabled()
    );

    setup(&mut h, "Shape keys");
    click(&mut h, "Body · Outfit (1)");
    assert!(h.query_by_label("Jacket_off").is_some());
    assert!(h.query_by_label("Hide faces").is_none());
    assert!(h.query_by_label("Saved").is_none());
    // "Made for" offers Resonite only (the chip at the top is the other VRChat checkbox).
    assert_eq!(checkboxes(&h, "VRChat"), 1);
    assert_eq!(checkboxes(&h, "Resonite"), 2);
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    assert_eq!(checkboxes(&h, "VRChat"), 1);
    assert_eq!(checkboxes(&h, "Resonite"), 2);
    // The Unity project input is hidden.
    tab(&mut h, "Inputs");
    assert!(h.query_by_label("Unity project").is_none());
    assert!(h.query_by_label("UnityProject").is_none());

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
    // Another Unity project is refused while VRChat is off.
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
    tab(&mut h, "Inputs");
    assert!(h.query_by_label("UnityProject").is_none());

    // VRChat on again: the input is back and has to be read.
    checkbox_nth(&mut h, "VRChat", 0);
    assert!(h.query_by_label("UnityProject").is_some());
    assert!(h.state().state.project.as_ref().unwrap().needs_derive);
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
    // Chosen before the first read: kept in a file that holds only the targets.
    checkbox_nth(&mut h, "Resonite", 0);
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Unity));
    assert!(h.state().state.project.as_ref().unwrap().config.is_none());
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    let open = h.state().state.project.as_ref().unwrap();
    assert!(open.config.is_none());
    assert_eq!(open.targets(), Targets::only(Platform::Unity));
    assert!(h.query_by_label("Unity project").is_some());

    // The first read fills the config from the default rules and keeps the targets.
    drop_files(&mut h, std::slice::from_ref(&model));
    read_inputs(&mut h);
    let cfg = saved_config(&h);
    assert_eq!(cfg.targets, Targets::only(Platform::Unity));
    assert!(!cfg.shape_keys.is_empty());
    assert!(h.query_by_label("RESONITE").is_none(), "no empty group");
    for page in ["Avatar", "Assets", "Avatar Standards"] {
        assert!(!has_setup(&h, page), "no Resonite page {page}");
    }
    assert!(has_setup(&h, "Textures"));

    // No Resonite step on a slider; the VRChat settings are there.
    setup(&mut h, "Shape keys");
    click(&mut h, "Body (3)");
    pick(&mut h, "Not set", "Slider");
    assert!(h.query_all_by_label("Start value").count() >= 1);
    assert!(h.query_by_label("Step").is_none());
    assert!(h.query_all_by_label("Saved").count() >= 1);
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    assert_eq!(checkboxes(&h, "VRChat"), 2);
    assert_eq!(checkboxes(&h, "Resonite"), 1); // the chip at the top
    // Reset keeps the targets.
    project_menu(&mut h, "Reset avatar setup…");
    click(&mut h, "Yes, start over");
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Unity));
}

/// Task 075: a shape key's value in the table is its default value in the config; a key that is a slider itself
/// gets its value from the slider (the table's value is greyed out).
#[test]
fn shape_key_value_sets_the_default_value() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let key = |h: &Harness<'_, AvipackApp>, key: &str| {
        saved_config(h)
            .shape_keys
            .into_iter()
            .find(|k| k.key == key)
    };
    setup(&mut h, "Shape keys");
    type_into(&mut h, "Filter", "Smile");
    h.get(by().role(Role::SpinButton)).set_value_accesskit(0.4);
    h.run_steps(2);
    let smile = key(&h, "Smile").expect("Smile in the config");
    assert_eq!(smile.default_value, 0.4);
    assert_eq!(smile.purpose, ShapeKeyPurpose::Unassigned);
    h.get(by().role(Role::SpinButton)).set_value_accesskit(0.0);
    h.run_steps(2);
    assert_eq!(key(&h, "Smile").unwrap().default_value, 0.0);
    // As a slider the key's own value is greyed out (the slider's start value decides).
    pick(&mut h, "Not set", "Slider");
    h.run_steps(2);
    let states: Vec<(Option<String>, bool)> = h
        .get_all(by().role(Role::SpinButton))
        .map(|n| (n.accesskit_node().label(), n.accesskit_node().is_disabled()))
        .collect();
    assert!(states.iter().any(|(_, disabled)| *disabled), "{states:?}");
}

/// First person (task 158): a box per mesh and copy; a copy's box shows its original's value until it is changed.
#[test]
fn first_person_boxes() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    choose(&mut h, "Decimated", 1);
    let copy = saved_config(&h).clones[0].name.clone();
    let source = saved_config(&h).clones[0].source.clone();
    let name = |mesh: &str| format!("Show {mesh} on my head in first person");
    let on = |h: &Harness<'_, AvipackApp>, mesh: &str| checkbox_state(h, &name(mesh), 0).0;

    setup(&mut h, "Avatar");
    assert!(!on(&h, &source) && !on(&h, &copy));
    checkbox_nth(&mut h, &name(&source), 0);
    h.get(by().label(&name(&source))).scroll_to_me();
    h.run_steps(3);
    snapshot(&mut h, "first-person-1-copy-follows");
    assert!(on(&h, &source) && on(&h, &copy));
    assert_eq!(saved_config(&h).resonite.first_person.len(), 1);
    checkbox_nth(&mut h, &name(&copy), 0);
    snapshot(&mut h, "first-person-2-copy-off");
    assert!(on(&h, &source) && !on(&h, &copy));
    assert!(!saved_config(&h).shown_in_first_person(&copy));

    // the copy goes, its setting with it
    setup(&mut h, "Meshes & variants");
    choose(&mut h, "Unchanged", 1);
    let c = saved_config(&h);
    assert!(c.clones.is_empty());
    assert_eq!(
        c.resonite.first_person.into_keys().collect::<Vec<_>>(),
        [source]
    );
}

/// The Resonite avatar settings (task 040): face tracking per shape key, protection, eye look, blink keys, and
/// Statistics's wearable status.
#[test]
fn resonite_avatar_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let purpose = |h: &Harness<'_, AvipackApp>, key: &str| {
        saved_config(h)
            .shape_keys
            .iter()
            .find(|k| k.key == key)
            .map(|k| k.purpose.clone())
    };

    // Shape keys: Smile driven by face tracking, its expression picked in the Resonite column.
    setup(&mut h, "Shape keys");
    click(&mut h, "Body (3)");
    // the viseme sits next to the purpose, for both platforms
    assert!(
        h.query_all(by().role(Role::ComboBox).value("Viseme aa"))
            .count()
            == 1
    );
    pick(&mut h, "Not set", "Face tracking");
    assert_eq!(
        purpose(&h, "Smile"),
        Some(ShapeKeyPurpose::Expression {
            expression: FaceExpression::Smile
        })
    );
    pick(&mut h, "Smile", "JawOpen");
    snapshot(&mut h, "resonite-1-shape-keys");
    assert_eq!(
        purpose(&h, "Smile"),
        Some(ShapeKeyPurpose::Expression {
            expression: FaceExpression::JawOpen
        })
    );

    // Resonite: protection off.
    setup(&mut h, "Avatar");
    assert!(saved_config(&h).resonite.avatar_protection);
    click(&mut h, "Avatar protection");
    assert!(!saved_config(&h).resonite.avatar_protection);

    // Blink keys: Blink (both eyes) is the guessed one; Jacket_off becomes the left eye's, Blink none.
    assert_eq!(
        purpose(&h, "Blink"),
        Some(ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::Blink
        })
    );
    pick(&mut h, "None", "Body / Jacket_off");
    pick(&mut h, "Body / Blink", "None");
    assert_eq!(
        purpose(&h, "Jacket_off"),
        Some(ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::BlinkLeft
        })
    );
    assert_eq!(purpose(&h, "Blink"), Some(ShapeKeyPurpose::Unassigned));

    snapshot(&mut h, "resonite-2-avatar");
    h.set_size(egui::vec2(1920.0, 1040.0));
    h.run_steps(3);
    snapshot(&mut h, "resonite-2-avatar-wide");
    // two columns: the materials beside the blink keys, all inside the window
    let blink = h.get(by().label("Blink keys")).rect();
    let materials = h.get(by().label("All materials").role(Role::Label)).rect();
    assert!(materials.left() > blink.right() + 300.0);
    h.set_size(egui::vec2(1100.0, 760.0));
    h.run_steps(3);

    // Statistics: the package can't be worn, and why; a Quest variant gets no Resonite package.
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    checkbox_nth(&mut h, "Quest", 0);
    assert!(saved_config(&h).variants[0].quest);
    tab(&mut h, "Statistics");
    snapshot(&mut h, "resonite-3-validation");
    assert!(h.query_by_label("not wearable").is_some());
    assert!(
        h.query_by_label("the bones don't map to a humanoid")
            .is_some()
    );
    assert!(h.query_by_label("Not made for Resonite").is_some());
    assert!(
        h.query_by_label("A Quest variant is made for VRChat only.")
            .is_some()
    );
}

/// Resonite's pages in the setup list (task 091): each opens its page; a Resonite warning's badge is on the page
/// that fixes it; a project without Resonite has neither.
#[test]
fn resonite_pages_are_setup_list_entries_with_badges() {
    use crate::views::setup_nav::badge_count;
    use avipack_core::derived::{Severity, Warning};
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");

    // Directly under the group's heading, as far in as the avatar's parts; each entry opens its own page.
    assert!(h.query_by_label("RESONITE").is_some());
    assert!(!has_setup(&h, "Resonite"));
    let left = |h: &Harness<'_, AvipackApp>, name| {
        let mut all = h.get_all(by().role(Role::Button).label(name));
        all.next().unwrap().rect().left()
    };
    assert_eq!(left(&h, "Assets"), left(&h, "Toggles"));
    setup(&mut h, "Avatar");
    assert_eq!(
        h.state().state.setup_tab,
        SetupTab::Resonite(ResonitePage::Avatar)
    );
    for (entry, page, shows) in [
        ("Avatar Standards", ResonitePage::Standards, "Armature"),
        ("Assets", ResonitePage::Assets, "Materials"),
        ("Avatar", ResonitePage::Avatar, "Avatar protection"),
    ] {
        setup(&mut h, entry);
        assert_eq!(
            h.state().state.setup_tab,
            SetupTab::Resonite(page),
            "{entry}"
        );
        assert!(
            h.query_all_by_label(shows).next().is_some(),
            "{entry} shows {shows}"
        );
        assert!(
            h.query_all(by().role(Role::Tab).label(entry))
                .next()
                .is_none()
        );
    }

    // What the last build said counts where it is fixed: a plane collider under PhysBones, the rig on Resonite's
    // Avatar page.
    let warning = |code: &str| Warning {
        severity: Severity::Warning,
        code: code.into(),
        args: Default::default(),
        subject: None,
    };
    let set_build = |h: &mut Harness<'_, AvipackApp>, codes: &[&str]| {
        let open = h.state_mut().state.project.as_mut().unwrap();
        open.last_build = Some(crate::generate::GenerateResult {
            out_dir: PathBuf::new(),
            files: Vec::new(),
            warnings: codes.iter().map(|c| warning(c)).collect(),
            decimation: Vec::new(),
            exported_meshes: Vec::new(),
            finished: std::time::SystemTime::now(),
        });
        h.run_steps(2);
    };
    let hint = "Warnings you can fix here";
    let physbones = badge_count(&h.state().state, Some(SetupTab::PhysBones));
    set_build(&mut h, &["warn-resonite-collider-plane"]);
    let st = &h.state().state;
    assert_eq!(badge_count(st, Some(SetupTab::PhysBones)), physbones + 1);
    let badges = h.query_all_by_label(hint).count();
    set_build(
        &mut h,
        &["warn-resonite-collider-plane", "warn-resonite-no-humanoid"],
    );
    let st = &h.state().state;
    assert_eq!(
        badge_count(st, Some(SetupTab::Resonite(ResonitePage::Avatar))),
        1
    );
    assert_eq!(
        badge_count(st, Some(SetupTab::Resonite(ResonitePage::Standards))),
        0
    );
    // one new badge, the Avatar page's (the Avatar setup tab's only counts one more)
    assert_eq!(h.query_all_by_label(hint).count(), badges + 1);
    snapshot(&mut h, "resonite-setup-list");

    // Without Resonite: no heading, no pages, no Resonite warning counted; an open page falls back to the first
    // entry.
    checkbox_nth(&mut h, "Resonite", 0);
    assert!(
        !h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .targets()
            .has(Platform::Resonite)
    );
    assert!(h.query_by_label("RESONITE").is_none(), "no empty group");
    for page in ["Avatar", "Assets", "Avatar Standards"] {
        assert!(!has_setup(&h, page), "no Resonite page {page}");
    }
    assert_eq!(h.state().state.setup_tab, SetupTab::Variants);
    // the Resonite writer's warnings are not counted anywhere (the plane collider's under PhysBones neither)
    assert_eq!(
        badge_count(&h.state().state, Some(SetupTab::PhysBones)),
        physbones
    );
    assert!(h.query_all_by_label(hint).count() < badges);
}

#[test]
fn an_excluded_toggle_keeps_its_start_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let Some(before) = jacket_toggle(&saved_config(&h)) else {
        panic!("Jacket_off has no toggle");
    };
    assert!(before.default_on && before.unity && before.resonite);

    // Jacket_off left out of VRChat: built for Resonite only, its start state is kept for Unity.
    setup(&mut h, "Shape keys");
    click(&mut h, "Body · Outfit (1)");
    checkbox_nth(&mut h, "VRChat", 1);
    h.get_by_label("Jacket_off").click_accesskit();
    h.run_steps(2);
    snapshot(&mut h, "toggle-left-out");
    let cfg = saved_config(&h);
    let Some(after) = jacket_toggle(&cfg) else {
        panic!()
    };
    assert!(!after.unity && after.resonite && after.default_on);
    let built = |cfg: &AvatarConfig, p| -> Vec<String> {
        cfg.built_toggles(p).iter().map(|t| t.id()).collect()
    };
    assert!(!built(&cfg, Platform::Unity).contains(&"Jacket".to_owned()));
    assert!(built(&cfg, Platform::Resonite).contains(&"Jacket".to_owned()));
    // It starts on, i.e. at its on value 0: the key stays as modelled in Unity.
    let unity = cfg.baked(Platform::Unity, None);
    assert_eq!(
        unity.shape_keys.get(&("Body".into(), "Jacket_off".into())),
        Some(&0.0)
    );
    assert!(
        h.query_by_label_contains("Not made for VRChat: it stays as it starts there.")
            .is_some()
    );

    // A toggle that shows Body while on and starts off, left out of Resonite: Body is gone there.
    setup(&mut h, "Toggles");
    click(&mut h, "Add toggle");
    click(&mut h, "Add action");
    checkbox_nth(&mut h, "Resonite", 1);
    let cfg = saved_config(&h);
    let new = cfg.toggles.last().unwrap();
    assert!(new.unity && !new.resonite && !new.default_on);
    assert!(!built(&cfg, Platform::Resonite).contains(&"Toggle".to_owned()));
    assert!(cfg.removed_for(Platform::Resonite, None).contains("Body"));
    assert!(cfg.removed_for(Platform::Unity, None).is_empty());
}

/// The `n`-th checkbox labelled `label`: (checked, enabled) as reported to AccessKit.
fn checkbox_state(h: &Harness<'_, AvipackApp>, label: &str, n: usize) -> (bool, bool) {
    let node = h
        .get_all(by().label(label).role(Role::CheckBox))
        .nth(n)
        .unwrap_or_else(|| panic!("no checkbox {n} labelled {label}"));
    let node = node.accesskit_node();
    (
        node.toggled() == Some(egui::accesskit::Toggled::True),
        !node.is_disabled(),
    )
}

/// A variant's "Made for" shows what it is made for: on, off, and not available (a Quest variant's Resonite) each
/// drawn and reported apart, matching the saved config. The chips at the top come first (index 0).
#[test]
fn a_variants_made_for_shows_its_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    assert_eq!(checkbox_state(&h, "VRChat", 1), (true, true));
    assert_eq!(checkbox_state(&h, "Resonite", 1), (true, true));
    snapshot(&mut h, "made-for-1-both");

    // Resonite off: off and still clickable.
    checkbox_nth(&mut h, "Resonite", 1);
    let v = &saved_config(&h).variants[0];
    assert!(v.unity && !v.resonite);
    assert_eq!(checkbox_state(&h, "VRChat", 1), (true, true));
    assert_eq!(checkbox_state(&h, "Resonite", 1), (false, true));
    snapshot(&mut h, "made-for-2-resonite-off");

    // A Quest variant is not made for Resonite, whatever its own Resonite switch says: shown off and unavailable.
    checkbox_nth(&mut h, "Resonite", 1);
    checkbox_nth(&mut h, "Quest", 0);
    let v = &saved_config(&h).variants[0];
    assert!(v.quest && v.resonite && !v.wants(Platform::Resonite));
    assert_eq!(checkbox_state(&h, "VRChat", 1), (true, true));
    assert_eq!(checkbox_state(&h, "Resonite", 1), (false, false));
    snapshot(&mut h, "made-for-3-quest");
    // Clicking it changes nothing; Quest off gives Resonite back.
    checkbox_nth(&mut h, "Resonite", 1);
    assert!(saved_config(&h).variants[0].resonite);
    checkbox_nth(&mut h, "Quest", 0);
    assert_eq!(checkbox_state(&h, "Resonite", 1), (true, true));

    // VRChat off too: no target left, said under the switch.
    checkbox_nth(&mut h, "VRChat", 1);
    checkbox_nth(&mut h, "Resonite", 1);
    assert_eq!(checkbox_state(&h, "VRChat", 1), (false, true));
    assert_eq!(checkbox_state(&h, "Resonite", 1), (false, true));
    assert!(
        h.query_by_label("This variant is not made for any platform of this project.")
            .is_some()
    );
    snapshot(&mut h, "made-for-4-none");
}

/// Chains on bones with names like the user's (`Breast.R` under `Breast-root`), a long one and two colliders.
const CHAIN_BONES: [(&str, &str); 6] = [
    ("Breast-root", "Spine"),
    ("Breast.L", "Breast-root"),
    ("Breast.R", "Breast-root"),
    ("Ear-root", "Head"),
    ("Hair_Head", "Head"),
    ("Hair_Front_Long_Strand_Left_Side_01", "Hair_Head"),
];

fn physbones_project(dir: &Path) -> Harness<'static, AvipackApp> {
    let mut h = derived_project(dir, &[]);
    read_inputs(&mut h);
    let open = h.state_mut().state.project.as_mut().unwrap();
    let arm = open
        .derived
        .as_mut()
        .and_then(|d| d.model.as_mut())
        .and_then(|m| m.armature.as_mut())
        .unwrap();
    for (name, parent) in CHAIN_BONES {
        arm.bones.push(avipack_core::derived::Bone {
            name: name.into(),
            parent: Some(parent.into()),
            head: [0.0; 3],
            axes: None,
        });
    }
    let mut cfg = open.config.clone().unwrap();
    cfg.physbones.chains = CHAIN_BONES[1..]
        .iter()
        .map(|(bone, _)| avipack_core::config::PhysBoneChain {
            root_bone: (*bone).into(),
            ignored_bones: Vec::new(),
            kind: Default::default(),
            origin: ChainOrigin::User,
            settings: Default::default(),
            colliders: Vec::new(),
            resonite_per_child: false,
            dynamic_bone: None,
            dynamic_bone_off: false,
        })
        .collect();
    cfg.physbones.colliders = ["Hips", "Upper leg"]
        .iter()
        .map(|n| avipack_core::config::PhysBoneCollider {
            name: (*n).into(),
            bone: "Hips".into(),
            shape: avipack_core::config::ColliderShape::Sphere { radius: 0.05 },
            offset: [0.0; 3],
            resonite_spheres: None,
            resonite_spheres_off: false,
        })
        .collect();
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    h
}

/// The list row labelled `label`: its top, and that the whole name fits in it (laid out as `list_item` does at the
/// row's width), with the note (its accessibility description) after it, never over it. Returns the row's top.
fn row_shows_whole_name(h: &Harness<'_, AvipackApp>, label: &str) -> f64 {
    let node = h.get(by().label(label).role(Role::Button));
    let a = node.accesskit_node();
    let rect = a.bounding_box().expect("row on screen");
    let note = a.description().unwrap_or_default();
    let layout = crate::widgets::list_row_layout(
        &h.ctx,
        &h.ctx.global_style(),
        rect.width() as f32,
        label,
        &note,
    );
    assert_eq!(layout.main.text(), label);
    assert!(!layout.main.elided, "{label} cut off");
    let main_right = layout.main_pos.x + layout.main.size().x;
    assert!(
        main_right <= rect.width() as f32,
        "{label} wider than its row"
    );
    if let Some((g, pos)) = &layout.note {
        assert!(main_right < pos.x, "the note of {label} overlaps it");
        assert!(pos.x + g.size().x <= rect.width() as f32);
    }
    rect.y0
}

/// "One chain per child" (Resonite) shows for a Resonite target and sets the flag; a Unity-only project has none.
#[test]
fn a_chain_can_split_per_child_for_resonite() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = physbones_project(dir.path());
    setup(&mut h, "Bones");
    click(&mut h, "Hair_Head");
    assert_eq!(checkboxes(&h, "One chain per child"), 1);
    checkbox_nth(&mut h, "One chain per child", 0);
    let cfg = saved_config(&h);
    let chain = cfg
        .physbones
        .chains
        .iter()
        .find(|c| c.root_bone == "Hair_Head")
        .unwrap();
    assert!(chain.resonite_per_child);
    assert!(
        cfg.physbones
            .chains
            .iter()
            .filter(|c| c.root_bone != "Hair_Head")
            .all(|c| !c.resonite_per_child)
    );
    // Unity only: no checkbox (the flag stays in the file, Unity ignores it).
    let mut unity = cfg.clone();
    unity.targets = Targets::only(Platform::Unity);
    h.state_mut().state.set_config(unity);
    h.run_steps(2);
    assert_eq!(checkboxes(&h, "One chain per child"), 0);
    assert!(h.query_by_label("Pull").is_some(), "the chain still shows");
}

#[test]
fn list_rows_show_whole_names_and_can_be_reordered() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = physbones_project(dir.path());
    setup(&mut h, "Bones");
    snapshot(&mut h, "list-1-physbones");
    let before = saved_config(&h);
    for (bone, _) in &CHAIN_BONES[1..] {
        row_shows_whole_name(&h, bone);
    }
    row_shows_whole_name(&h, "Collider: Upper leg");
    // At the list's width the reported case fits whole, note included.
    let breast = h.get(by().label("Breast.R").role(Role::Button));
    let width = breast.accesskit_node().bounding_box().unwrap().width() as f32;
    let style = h.ctx.global_style();
    let row =
        crate::widgets::list_row_layout(&h.ctx, &style, width, "Breast.R", "under Breast-root");
    assert!(!row.note_cut);
    // The long name wraps onto a second line instead of being cut.
    let long = CHAIN_BONES[5].0;
    let row = crate::widgets::list_row_layout(&h.ctx, &style, width, long, "");
    assert!(row.main.rows.len() > 1 && !row.main.elided);
    // The note is still there for screen readers (and on hover when it is cut).
    assert_eq!(
        breast.accesskit_node().description().as_deref(),
        Some("under Breast-root")
    );

    // Breast.R up with the Up key: only the shown order changes, not the chains.
    click(&mut h, "Breast.R");
    assert!(row_shows_whole_name(&h, "Breast.R") > row_shows_whole_name(&h, "Breast.L"));
    press(&mut h, egui::Key::ArrowUp);
    let cfg = saved_config(&h);
    assert_eq!(cfg.list_order.chains, [1, 0, 2, 3, 4]);
    assert_eq!(cfg.physbones, before.physbones);
    assert!(row_shows_whole_name(&h, "Breast.R") < row_shows_whole_name(&h, "Breast.L"));
    snapshot(&mut h, "list-2-moved");
    // At the top it can't go further up.
    press(&mut h, egui::Key::ArrowUp);
    assert_eq!(saved_config(&h).list_order.chains, [1, 0, 2, 3, 4]);
    // Alt+Down moves it back: the stored order again, so nothing is stored.
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowDown);
    h.run_steps(2);
    assert!(saved_config(&h).list_order.is_empty());
    // Hair_Head to the top with the keyboard (Alt+Up), then deleted: the order closes the gap.
    click(&mut h, "Hair_Head");
    for _ in 0..3 {
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowUp);
        h.run_steps(2);
    }
    assert_eq!(saved_config(&h).list_order.chains, [3, 0, 1, 2, 4]);
    click_nth(&mut h, Role::Button, "Delete", 0);
    let cfg = saved_config(&h);
    assert_eq!(cfg.physbones.chains.len(), 4);
    assert!(cfg.list_order.chains.is_empty(), "back to the stored order");
    // Colliders have their own order.
    click(&mut h, "Collider: Upper leg");
    press(&mut h, egui::Key::ArrowUp);
    assert_eq!(saved_config(&h).list_order.colliders, [1, 0]);
    assert!(
        row_shows_whole_name(&h, "Collider: Upper leg")
            < row_shows_whole_name(&h, "Collider: Hips")
    );

    // Toggles: the second one up; the toggles themselves (and so the menus) stay as they were.
    setup(&mut h, "Toggles");
    click(&mut h, "Add toggle");
    click(&mut h, "Add toggle");
    let toggles = saved_config(&h).toggles;
    assert_eq!(toggles.len(), 3); // the guessed Jacket first
    press(&mut h, egui::Key::ArrowUp); // the new one is picked
    let cfg = saved_config(&h);
    assert_eq!(cfg.list_order.toggles, [0, 2, 1]);
    assert_eq!(cfg.toggles, toggles);
    assert!(row_shows_whole_name(&h, "Toggle 2") < row_shows_whole_name(&h, "Toggle"));
    snapshot(&mut h, "list-3-toggles");

    // Variants: the Base stays first; the second variant up. Statistics lists them in the same order.
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    click(&mut h, "Add variant");
    let variants = saved_config(&h).variants;
    press(&mut h, egui::Key::ArrowUp);
    let cfg = saved_config(&h);
    assert_eq!(cfg.list_order.variants, [1, 0]);
    assert_eq!(cfg.variants, variants);
    assert!(row_shows_whole_name(&h, "Base") < row_shows_whole_name(&h, "Variant 2"));
    assert!(row_shows_whole_name(&h, "Variant 2") < row_shows_whole_name(&h, "Variant"));
    press(&mut h, egui::Key::ArrowUp);
    let still = saved_config(&h).list_order.variants;
    assert_eq!(still, [1, 0], "never above the Base");
    snapshot(&mut h, "list-4-variants");
    let top = |h: &Harness<'_, AvipackApp>, l: &str| {
        h.get_all(by().label(l))
            .filter_map(|n| n.accesskit_node().bounding_box())
            .map(|r| r.y0)
            .fold(f64::MAX, f64::min)
    };
    // Its toggle start states follow the toggles' order.
    assert!(top(&h, "Toggle 2") < top(&h, "Toggle"));
    tab(&mut h, "Statistics");
    assert!(top(&h, "Variant 2") < top(&h, "Variant"));

    // Everything generation reads is as without the moves: the same config but for the list order, which the
    // writers don't read (core tests `the_list_order_changes_nothing`, Unity prefabs and Resonite packages).
    let cfg = saved_config(&h);
    assert!(!cfg.list_order.is_empty());
    let mut unordered = cfg.clone();
    unordered.list_order = Default::default();
    let mut expected = before.clone();
    expected.physbones.chains.remove(3);
    expected.toggles = toggles;
    expected.variants = variants;
    expected.clones = cfg.clones.clone();
    assert_eq!(unordered, expected);
}

/// The chains' root bones as saved, in stored order.
fn chain_roots(h: &Harness<'_, AvipackApp>) -> Vec<String> {
    saved_config(h)
        .physbones
        .chains
        .iter()
        .map(|c| c.root_bone.clone())
        .collect()
}

/// Whether the list row labelled `label` is the picked one.
fn row_picked(h: &Harness<'_, AvipackApp>, label: &str) -> bool {
    picked_node(&h.get(by().label(label).role(Role::Button)))
}

/// Whether a list row's node is the picked row (reported as toggled on).
fn picked_node(n: &egui_kittest::Node<'_>) -> bool {
    n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// Right-clicks the row labelled `label` and picks `item` in its menu.
fn row_command(h: &mut Harness<'_, AvipackApp>, label: &str, item: &str) {
    h.get(by().label(label).role(Role::Button))
        .click_secondary();
    h.run_steps(2);
    h.get(by().label(item).role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
}

/// Task 077: in PhysBones, Del deletes the picked chain or collider (not while typing) and picks a neighbour; a
/// row's right-click menu (also Shift+F10) copies and pastes settings, duplicates and deletes; Ctrl+Z undoes.
#[test]
fn physbones_delete_key_and_row_menu() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = physbones_project(dir.path());
    // Ear-root with its own type and values to copy; Hair_Head with a collider that a paste keeps.
    let mut cfg = saved_config(&h);
    cfg.physbones.chains[2].kind = avipack_core::config::ChainKind::Ear;
    cfg.physbones.chains[2].settings.pull = 0.9;
    cfg.physbones.chains[3].colliders = vec!["Hips".into()];
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    setup(&mut h, "Bones");
    let long = CHAIN_BONES[5].0;
    assert_eq!(
        chain_roots(&h),
        ["Breast.L", "Breast.R", "Ear-root", "Hair_Head", long]
    );

    // Del on the picked chain deletes it and picks the one after it.
    click(&mut h, "Breast.R");
    assert!(row_picked(&h, "Breast.R"));
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert_eq!(chain_roots(&h), ["Breast.L", "Ear-root", "Hair_Head", long]);
    assert!(row_picked(&h, "Ear-root"));
    // The last one: the one before it.
    click(&mut h, long);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert_eq!(chain_roots(&h), ["Breast.L", "Ear-root", "Hair_Head"]);
    assert!(row_picked(&h, "Hair_Head"));
    // Ctrl+Z brings it back, Ctrl+Y deletes it again.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(chain_roots(&h), ["Breast.L", "Ear-root", "Hair_Head", long]);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Y);
    h.run_steps(2);
    assert_eq!(chain_roots(&h), ["Breast.L", "Ear-root", "Hair_Head"]);

    // Del while typing in a field stays in the field.
    click(&mut h, "Collider: Upper leg");
    let name = h.state().state.i18n.tr("config-collider-name");
    h.get(by().role(Role::TextInput).label(&name)).focus();
    h.run_steps(1);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert_eq!(saved_config(&h).physbones.colliders.len(), 2);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // Copy settings from Ear-root, paste onto Hair_Head: its type and values, its root bone and collider kept.
    row_command(&mut h, "Ear-root", "Copy settings");
    snapshot(&mut h, "physbones-menu");
    row_command(&mut h, "Hair_Head", "Paste settings");
    let cfg = saved_config(&h);
    let (ear, hair) = (&cfg.physbones.chains[1], &cfg.physbones.chains[2]);
    assert_eq!(hair.root_bone, "Hair_Head");
    assert_eq!(hair.kind, avipack_core::config::ChainKind::Ear);
    assert_eq!(hair.settings, ear.settings);
    assert_eq!(hair.colliders, ["Hips"]);
    assert_eq!(hair.origin, ChainOrigin::User);

    // Duplicate: a copy shown right after it, picked; Delete in the menu removes it again.
    row_command(&mut h, "Ear-root", "Duplicate");
    let cfg = saved_config(&h);
    assert_eq!(
        chain_roots(&h),
        ["Breast.L", "Ear-root", "Hair_Head", "Ear-root"]
    );
    assert_eq!(cfg.physbones.chains[3].settings, ear.settings);
    assert_eq!(cfg.list_order.chains, [0, 1, 3, 2]);
    assert!(
        h.get_all(by().label("Ear-root").role(Role::Button))
            .nth(1)
            .is_some_and(|n| picked_node(&n)),
        "the copy is picked"
    );
    h.get_all(by().label("Ear-root").role(Role::Button))
        .nth(1)
        .unwrap()
        .click_secondary();
    h.run_steps(2);
    h.get(by().label("Delete").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    assert_eq!(chain_roots(&h), ["Breast.L", "Ear-root", "Hair_Head"]);
    assert!(saved_config(&h).list_order.chains.is_empty());

    // A chain's settings don't paste onto a collider; a collider duplicates under a free name.
    h.get(by().label("Collider: Hips").role(Role::Button))
        .click_secondary();
    h.run_steps(2);
    assert!(
        h.get(by().label("Paste settings").role(Role::MenuItem))
            .accesskit_node()
            .is_disabled()
    );
    h.get(by().label("Duplicate").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    let names: Vec<String> = saved_config(&h)
        .physbones
        .colliders
        .iter()
        .map(|k| k.name.clone())
        .collect();
    assert_eq!(names, ["Hips", "Upper leg", "Hips 2"]);
    assert!(row_picked(&h, "Collider: Hips 2"));
    // Del on a collider: gone from the chains too; the collider shown after it (its copy) is picked.
    click(&mut h, "Collider: Hips");
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    let cfg = saved_config(&h);
    assert_eq!(cfg.physbones.colliders.len(), 2);
    assert!(cfg.physbones.chains[2].colliders.is_empty());
    assert!(row_picked(&h, "Collider: Hips 2"));

    // Shift+F10 opens the picked row's menu from the keyboard; Escape closes it.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run_steps(2);
    assert!(
        h.query(by().label("Copy settings").role(Role::MenuItem))
            .is_some()
    );
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(
        h.query(by().label("Copy settings").role(Role::MenuItem))
            .is_none()
    );
}

#[test]
fn build_tab_writes_the_packages_and_asks_before_replacing() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mut h = derived_project(dir.path(), &[]);
    // Not read yet: nothing to build.
    tab(&mut h, "Build");
    assert!(!h.state().state.can_build());
    read_inputs(&mut h);
    h.state_mut().state.set_output_dir(out.clone());
    tab(&mut h, "Build");
    h.run_steps(2);
    assert!(h.query_by_label(&out.display().to_string()).is_some());
    for f in ["Example.unitypackage", "Example.resonitepackage"] {
        assert!(h.query_by_label(f).is_some(), "{f} listed");
    }
    assert!(h.query_by_label("Choose folder…").is_some());
    snapshot(&mut h, "build-1-ready");

    click(&mut h, "Build packages");
    assert!(h.state().state.job.is_some());
    finish_job(&mut h);
    assert!(out.join("Example.unitypackage").is_file());
    assert!(out.join("Example.resonitepackage").is_file());
    // "Last build" with when it finished, in local time.
    let finished = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .last_build
        .as_ref()
        .unwrap()
        .finished;
    let (date, time) = crate::views::build::local_date_time(finished);
    assert_eq!(date, jiff::Zoned::now().strftime("%Y-%m-%d").to_string());
    assert_eq!(time.len(), 5, "HH:MM");
    assert!(
        h.query_by_label(&format!("Last build · {date} {time}"))
            .is_some()
    );
    assert!(h.query_by_label("√ Example.unitypackage").is_some());
    // The export's counts are saved with the derived data; the build's warnings join the messages.
    let open = h.state().state.project.as_ref().unwrap();
    assert!(!open.derived.as_ref().unwrap().exported_meshes.is_empty());
    // in the project folder next to the model (doc/storage.md, project folder)
    assert_eq!(
        open.project.derived_file(),
        std::path::absolute(dir.path())
            .unwrap()
            .join("Example.avipack")
            .join("derived.json")
    );
    let json = std::fs::read_to_string(open.project.derived_file()).unwrap();
    assert!(json.contains("exportedMeshes"));
    open_messages(&mut h);
    assert!(
        says(&h, "The bones don't map to a humanoid"),
        "the build's warning is listed"
    );
    // Both files are there now: marked, and the next build asks first.
    assert_eq!(h.query_all_by_label("replaced").count(), 2);
    snapshot(&mut h, "build-2-done");
    let before = std::fs::metadata(out.join("Example.unitypackage"))
        .unwrap()
        .modified()
        .unwrap();
    click(&mut h, "Build packages");
    assert!(h.state().state.job.is_none());
    assert!(h.query_by_label("Replace 2 files?").is_some());
    snapshot(&mut h, "build-3-replace");
    click(&mut h, "Cancel");
    assert!(h.state().state.dialog.is_none());
    assert!(h.state().state.job.is_none());
    std::thread::sleep(Duration::from_millis(20));
    click(&mut h, "Build packages");
    click(&mut h, "Replace and build");
    finish_job(&mut h);
    let after = std::fs::metadata(out.join("Example.unitypackage"))
        .unwrap()
        .modified()
        .unwrap();
    assert!(after > before, "replaced after the yes");

    // Statistics shows what the build comes out as.
    tab(&mut h, "Statistics");
    for l in ["Hierarchy", "Context menu", "Dependencies", "Meshes"] {
        assert!(h.query_all_by_label(l).count() >= 1, "{l}");
    }
    assert!(h.query_by_label("not built yet").is_none());
    snapshot(&mut h, "build-4-validation");

    // Changed inputs: read them again before building.
    let tex = dir.path().join("Body_BaseColor.png");
    image::RgbaImage::new(4, 4).save(&tex).unwrap();
    drop_files(&mut h, &[tex]);
    tab(&mut h, "Build");
    assert!(!h.state().state.can_build());
    assert!(
        h.query_by_label("The inputs changed: read the files again first.")
            .is_some()
    );
}

/// The output folder: the model's folder by default; the one the user picks once they picked one (kept for the
/// project). Never a folder among the inputs.
#[test]
fn the_output_folder_defaults_to_the_models_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let model_dir = std::path::absolute(dir.path()).unwrap();
    assert_eq!(
        h.state().state.output_dir().as_deref(),
        Some(model_dir.as_path())
    );
    tab(&mut h, "Build");
    assert!(h.query_by_label(&model_dir.display().to_string()).is_some());
    snapshot(&mut h, "output-1-model-folder");
    click(&mut h, "Build packages");
    finish_job(&mut h);
    // Only the packages land next to the model: no cache, no temp files (the test's app folders aside); the
    // project folder is there since task 125.
    let mut names: Vec<_> = std::fs::read_dir(&model_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !["config", "data", "cache"].contains(&n.as_str()))
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Avatar.blend",
            "Example.avipack",
            "Example.resonitepackage",
            "Example.unitypackage"
        ]
    );
    snapshot(&mut h, "output-2-built");

    // A picked folder wins, also after a restart.
    let picked = dir.path().join("picked");
    h.state_mut().state.set_output_dir(picked.clone());
    h.run_steps(2);
    assert_eq!(h.state().state.output_dir(), Some(picked.clone()));
    assert!(h.query_by_label(&picked.display().to_string()).is_some());
    drop(h);
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    assert_eq!(h.state().state.output_dir(), Some(picked));

    // A folder among the inputs (here a texture folder) is refused, with the reason.
    let textures = dir.path().join("textures");
    std::fs::create_dir(&textures).unwrap();
    image::RgbaImage::new(4, 4)
        .save(textures.join("Body_BaseColor.png"))
        .unwrap();
    drop_files(&mut h, std::slice::from_ref(&textures));
    read_inputs(&mut h);
    h.state_mut().state.set_output_dir(textures.join("out"));
    tab(&mut h, "Build");
    assert!(!h.state().state.can_build());
    assert!(
        h.query_by_label(
            "The output folder is in a texture folder or the Unity project you gave: choose another folder."
        )
        .is_some()
    );
}

/// The default output folder is not the model's when that folder is a texture input (a build there would change
/// the input); a loose model file is never written over the model.
#[test]
fn the_output_folder_never_changes_an_input() {
    let dir = tempfile::tempdir().unwrap();
    let files = dir.path().join("files");
    std::fs::create_dir(&files).unwrap();
    // The loose FBX of the avatar "Example" would be this very file.
    let model = files.join("Example.fbx");
    std::fs::write(&model, b"x").unwrap();
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    h.state_mut().state.create_project("Example");
    h.run_steps(1);
    drop_files(&mut h, std::slice::from_ref(&model));
    read_inputs(&mut h);
    let files = std::path::absolute(&files).unwrap();
    assert_eq!(
        h.state().state.output_dir().as_deref(),
        Some(files.as_path())
    );
    assert!(h.state().state.can_build());
    let mut cfg = saved_config(&h);
    cfg.textures.output.write_loose_files = true;
    h.state_mut().state.set_config(cfg);
    tab(&mut h, "Build");
    assert!(!h.state().state.can_build());
    assert!(
        h.query_by_label(
            "A file the build writes would replace one of your input files: choose another folder."
        )
        .is_some()
    );
    snapshot(&mut h, "output-3-over-input");

    // The model's folder given as a texture folder too: the default moves away from it, to Documents/<app>.
    drop_files(&mut h, std::slice::from_ref(&files));
    let out = h.state().state.output_dir().expect("a Documents folder");
    assert!(!out.starts_with(&files) && out.ends_with("Example"));
}

/// The whole run on a real model through the window, with the real derive and generation (Blender, no
/// Painter): `AVIPACK_LIVE_MODEL=<model> [AVIPACK_LIVE_TEXTURES=<file or folder>]
/// cargo test -p avipack live_full_run -- --ignored --nocapture`. Storage and output in a temp folder; the inputs
/// are only read.
#[test]
#[ignore = "needs Blender and a model (AVIPACK_LIVE_MODEL)"]
fn live_full_run() {
    let Some(model) = std::env::var_os("AVIPACK_LIVE_MODEL").map(PathBuf::from) else {
        eprintln!("skipped: AVIPACK_LIVE_MODEL not set");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mut app = app(dir.path());
    app.state.set_deriver(crate::derive::default_deriver());
    app.state
        .set_generator(crate::generate::default_generator());
    app.state.settings.never_launch_painter = true;
    let mut h = harness(app);
    h.run_steps(2);
    h.state_mut().state.create_project("Live test");
    h.run_steps(1);
    let mut files = vec![model];
    files.extend(std::env::var_os("AVIPACK_LIVE_TEXTURES").map(PathBuf::from));
    drop_files(&mut h, &files);
    let read = |h: &mut Harness<'_, AvipackApp>| {
        tab(h, "Inputs");
        click(h, "Read files");
        let start = Instant::now();
        while h.state().state.job.is_some() {
            assert!(start.elapsed() < Duration::from_secs(1800));
            std::thread::sleep(Duration::from_millis(100));
            h.step();
        }
        h.run_steps(2);
    };
    let started = Instant::now();
    read(&mut h);
    eprintln!("derive: {:?}", started.elapsed());
    if let Some(s) = &h.state().state.status {
        eprintln!("status: {:?}", s.message);
    }
    h.state_mut().state.set_output_dir(out.clone());
    tab(&mut h, "Build");
    let started = Instant::now();
    click(&mut h, "Build packages");
    let mut last = String::new();
    while h.state().state.job.is_some() {
        assert!(started.elapsed() < Duration::from_secs(3600));
        std::thread::sleep(Duration::from_millis(200));
        h.step();
        if let Some(j) = &h.state().state.job {
            let t = h.state().state.text(&j.progress.step);
            if t != last {
                eprintln!("  {:?} {t}", started.elapsed());
                last = t;
            }
        }
    }
    h.run_steps(2);
    eprintln!("build: {:?}", started.elapsed());
    let state = &h.state().state;
    if let Some(s) = &state.status {
        eprintln!("status: {}", state.text(&s.message));
    }
    let r = state
        .project
        .as_ref()
        .unwrap()
        .last_build
        .clone()
        .expect("the build finished");
    for f in &r.files {
        eprintln!("{} {}", f.path.display(), f.size);
    }
    for w in &r.warnings {
        eprintln!("warning: {} {:?}", w.code, w.args);
    }
    assert!(r.files.iter().all(|f| f.path.is_file() && f.size > 0));
    let planned = state.build_outputs();
    assert_eq!(r.files.len(), planned.len());
    tab(&mut h, "Statistics");
    snapshot(&mut h, "live-validation");
    tab(&mut h, "Build");
    snapshot(&mut h, "live-build");
}

#[test]
fn an_update_found_on_start_shows_its_notes_and_installs() {
    let dir = tempfile::tempdir().unwrap();
    let stub = Arc::new(StubUpdates {
        newer: Some("9.1.0"),
        // Slow enough that Cancel comes before the end, also while snapshots are rendered.
        step: Duration::from_millis(200),
        ..StubUpdates::none()
    });
    let mut app = app(dir.path());
    app.state.set_updates(stub.clone());
    let mut h = harness(app);
    h.run_steps(1);
    // The check on start runs off the UI thread; a found release shows in the top bar only.
    finish_update(&mut h);
    assert!(matches!(h.state().state.updates.phase, Phase::Found));
    assert!(!h.state().state.updates.dialog_open);
    snapshot(&mut h, "update-1-found");
    click(&mut h, "Update to 9.1.0");
    assert!(h.state().state.updates.dialog_open);
    snapshot(&mut h, "update-2-notes");
    assert!(h.query_by_label_contains("9.1.0 is available").is_some());
    assert!(h.query_by_label_contains("faster export").is_some());
    assert!(h.query_by_label("Release page").is_some());

    // "Later" closes it; nothing is installed without the click.
    click(&mut h, "Later");
    assert!(!h.state().state.updates.dialog_open);
    assert!(!stub.installed.load(Ordering::Relaxed));

    // Install: the download shows its progress and can be cancelled.
    click(&mut h, "Update to 9.1.0");
    click(&mut h, "Install and restart");
    assert!(matches!(h.state().state.updates.phase, Phase::Downloading));
    let start = Instant::now();
    while h
        .state()
        .state
        .updates
        .job
        .as_ref()
        .map(|j| j.progress.step.key)
        != Some("update-downloading")
    {
        assert!(start.elapsed() < Duration::from_secs(10), "no progress");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    h.run_steps(2);
    snapshot(&mut h, "update-3-downloading");
    assert!(h.query_by_label_contains("Downloading").is_some());
    click(&mut h, "Cancel");
    finish_update(&mut h);
    assert!(matches!(h.state().state.updates.phase, Phase::Found));
    assert!(!stub.installed.load(Ordering::Relaxed));

    // Again, to the end: installed, then the app restarts.
    click(&mut h, "Install and restart");
    finish_update(&mut h);
    assert!(matches!(h.state().state.updates.phase, Phase::Restarting));
    assert!(stub.installed.load(Ordering::Relaxed));
    // The download went to the app cache.
    assert!(
        h.state()
            .state
            .update_dir()
            .starts_with(dir.path().join("cache"))
    );
}

#[test]
fn checking_for_updates_from_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    // No release key built in (the private phase): a quiet note in the settings, nothing in the messages.
    let mut first = app(dir.path());
    first.state.set_updates(Arc::new(StubUpdates {
        fail: Some(|| avipack_core::update::UpdateError::NoReleaseKey),
        ..StubUpdates::none()
    }));
    let mut h = harness(first);
    h.run_steps(1);
    finish_update(&mut h);
    assert!(matches!(
        h.state().state.updates.phase,
        Phase::Unavailable(_)
    ));
    assert!(h.state().state.status.is_none());
    click(&mut h, "Settings");
    h.run_steps(4);
    snapshot(&mut h, "update-4-settings");
    assert!(
        h.query_by_label_contains("not published for this build")
            .is_some()
    );

    // Turned off: the next start does not check; "Check now" still does, and a found release opens its notes.
    click(&mut h, "Check for updates on start");
    assert!(!h.state().state.settings.check_updates_on_start);
    drop(h);
    let mut second = app(dir.path());
    second.state.set_updates(Arc::new(StubUpdates {
        newer: Some("9.2.0"),
        ..StubUpdates::none()
    }));
    let mut h = harness(second);
    h.run_steps(2);
    assert!(!h.state().state.updates.busy());
    assert!(matches!(h.state().state.updates.phase, Phase::Idle));
    click(&mut h, "Settings");
    click(&mut h, "Check now");
    finish_update(&mut h);
    assert!(h.state().state.updates.dialog_open);
    let title = format!(
        "{} 9.2.0 is available",
        avipack_core::identity::DISPLAY_NAME
    );
    assert!(h.query_by_label(&title).is_some());
}

/// A project whose textures are read by the real ingest: the sets `Eyesteethtonguewingsantennae` and `Hair`, and
/// loose files with names the ingest can't group (as in a user's report). Returns the paths, in that order.
fn textures_project(dir: &Path) -> (Harness<'static, AvipackApp>, Vec<String>) {
    let names = [
        "Eyesteethtonguewingsantennae_baseColor_1.png",
        "Hair_BaseColor.png",
        "Mane_SSP_Hair_Mane_BaseMap_sRGB.png",
        "Material.002_2D_View.png",
        "body_2D_View.png",
    ];
    let paths: Vec<PathBuf> = names
        .iter()
        .map(|n| {
            let p = dir.join(n);
            image::RgbaImage::from_fn(16, 16, |x, y| {
                image::Rgba([(x * 16) as u8, (y * 16) as u8, 90, 255])
            })
            .save(&p)
            .unwrap();
            p
        })
        .collect();
    let mut h = derived_project(dir, &paths);
    read_inputs(&mut h);
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let d = open.derived.as_mut().unwrap();
        let ing = avipack_core::textures::ingest::ingest(&paths);
        d.texture_sets = ing.texture_sets;
        d.texture_files = ing.texture_files;
        avipack_core::textures::assign::apply(d, &Default::default());
        state.revision += 1;
    }
    h.run_steps(3);
    let paths = paths.iter().map(|p| p.display().to_string()).collect();
    (h, paths)
}

/// A material's name in the Textures page's materials table (the first label with it: the size table's "Material"
/// names materials too).
fn material_name<'a>(h: &'a Harness<'_, AvipackApp>, material: &'a str) -> egui_kittest::Node<'a> {
    h.get_all(by().label(material).role(Role::Label))
        .next()
        .unwrap_or_else(|| panic!("no material {material}"))
}

/// A material's texture choice in the saved `avatar.json`.
fn texture_choice(h: &Harness<'_, AvipackApp>, material: &str) -> Option<TextureAssignment> {
    saved_config(h).textures.assignments.get(material).cloned()
}

/// Clicks the option `label` of the open menu.
fn menu_option(h: &mut Harness<'_, AvipackApp>, label: &str) {
    h.get_all(by().label(label).role(Role::ListBoxOption))
        .last()
        .unwrap_or_else(|| panic!("no option {label}"))
        .click_accesskit();
    h.run_steps(2);
}

/// The label of the menu row that has the keyboard focus.
fn focused_option(h: &Harness<'_, AvipackApp>) -> Option<String> {
    h.query_all(by().role(Role::ListBoxOption))
        .find(|n| n.is_focused())
        .and_then(|n| n.accesskit_node().label())
}

/// The material preview's 3D view (task 049): what it says to screen readers ("turned …, tilted …, zoom …").
fn preview_value(h: &Harness<'_, AvipackApp>, material: &str) -> String {
    h.get(by().label(&format!("Preview of {material}")))
        .value()
        .unwrap_or_default()
}

/// Drags over the material preview with the primary button, Shift held when `shift`.
fn drag_preview(h: &mut Harness<'_, AvipackApp>, material: &str, by_: egui::Vec2, shift: bool) {
    let start = h
        .get(by().label(&format!("Preview of {material}")))
        .rect()
        .center();
    let modifiers = if shift {
        egui::Modifiers::SHIFT
    } else {
        egui::Modifiers::NONE
    };
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(modifiers));
    h.input_mut().events.push(egui::Event::PointerMoved(start));
    h.input_mut().events.push(button(start, true));
    h.step();
    for i in 1..=4 {
        let p = start + by_ * (i as f32 / 4.0);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.step();
    }
    h.input_mut().events.push(button(start + by_, false));
    h.step();
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
}

#[test]
fn material_preview_fills_the_right_of_a_wide_page() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Textures");
    h.run_steps(2);
    let view = h.get(by().label("Preview of Skin")).rect();
    let table = material_name(&h, "Skin").rect();
    // a column on the right, beside the materials, about as tall as the page
    assert!(view.left() > table.right() + 400.0, "{view:?} {table:?}");
    assert!(view.right() > 1850.0, "{view:?}");
    assert!(view.width() > 300.0, "{view:?}");
    assert!(view.height() > 700.0, "{view:?}");
    snapshot(&mut h, "material-preview-wide");

    // on a narrow window it stays on the right, smaller, and doesn't cover the content
    h.set_size(egui::vec2(1100.0, 760.0));
    h.run_steps(2);
    let view = h.get(by().label("Preview of Skin")).rect();
    let table = material_name(&h, "Skin").rect();
    assert!(view.left() > table.right(), "{view:?} {table:?}");
    assert!(view.right() < 1100.0 && view.width() > 200.0, "{view:?}");
    assert!(view.height() > 450.0, "{view:?}");
    snapshot(&mut h, "material-preview-narrow");
}

#[test]
fn material_preview_shows_the_picked_material() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    setup(&mut h, "Textures");
    h.run_steps(2);
    // The first material is shown at first, framed, from a little to the side and above.
    assert!(h.query_by_label("Preview · Skin").is_some());
    let start = preview_value(&h, "Skin");
    assert_eq!(start, "turned -26°, tilted 14°, zoom 100 %");
    snapshot(&mut h, "material-preview-skin");

    // A click on another material's name shows that one, with a fresh view.
    material_name(&h, "Hair").click();
    h.run_steps(2);
    assert!(h.query_by_label("Preview of Skin").is_none());
    assert_eq!(preview_value(&h, "Hair"), start);
    snapshot(&mut h, "material-preview-hair");

    // Dragging turns it, Shift+drag moves it (the angles stay), scrolling over it zooms.
    drag_preview(&mut h, "Hair", egui::vec2(60.0, 20.0), false);
    let turned = preview_value(&h, "Hair");
    assert_ne!(turned, start);
    assert!(turned.ends_with("zoom 100 %"), "{turned}");
    drag_preview(&mut h, "Hair", egui::vec2(30.0, 0.0), true);
    assert_eq!(preview_value(&h, "Hair"), turned);
    let pos = h.get(by().label("Preview of Hair")).rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(12);
    let zoomed = preview_value(&h, "Hair");
    assert!(!zoomed.ends_with("zoom 100 %"), "{zoomed}");
    snapshot(&mut h, "material-preview-turned");

    // From the keyboard: an arrow key turns it (the focus stays), Home frames it again.
    h.get(by().label("Preview of Hair")).focus();
    // the frame the focus arrives in and the one the preview asks for (egui locks the arrow keys from then on)
    h.run_steps(2);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    assert_ne!(preview_value(&h, "Hair"), zoomed);
    assert!(h.get(by().label("Preview of Hair")).is_focused());
    h.key_press(egui::Key::Home);
    h.run_steps(2);
    assert_eq!(preview_value(&h, "Hair"), start);

    // Without the cache's file (cleared), the preview says how to get it back.
    let cache = h
        .state()
        .state
        .storage
        .as_ref()
        .unwrap()
        .project_cache_dir(h.state().state.project.as_ref().unwrap().project.id());
    std::fs::remove_dir_all(cache.join(avipack_core::model::wireframe::FOLDER)).unwrap();
    h.state_mut().state.revision += 1;
    h.run_steps(2);
    assert!(
        h.query_by_label("No preview yet. Read the files again to make it.")
            .is_some()
    );
    // Its "Read files again" button makes it again (the picked material stays picked).
    click(&mut h, "Read files again");
    h.run_steps(1);
    finish_job(&mut h);
    assert!(h.query_by_label("Preview of Hair").is_some());
}

/// A 3D preview drawn alone (task 118): a square's edges, framed on `frame`, turning about `focus`.
struct CameraView {
    view: crate::views::wire_view::WireView,
    wire: avipack_core::model::wireframe::MaterialWire,
    frame: avipack_core::model::wireframe::Bounds,
    focus: avipack_core::model::wireframe::Bounds,
}

fn camera_view() -> Harness<'static, CameraView> {
    use avipack_core::model::wireframe::{Bounds, MaterialWire};
    let wire = MaterialWire {
        name: "A".into(),
        positions: vec![
            [-1.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
            [1.0, 0.0, 1.0],
            [-1.0, 0.0, 1.0],
        ],
        edges: vec![[0, 1], [1, 2], [2, 3], [3, 0]],
        ..Default::default()
    };
    let frame = Bounds {
        min: [-1.0; 3],
        max: [1.0; 3],
    };
    Harness::builder().with_size([500.0, 400.0]).build_ui_state(
        |ui, s: &mut CameraView| {
            crate::theme::Theme::default().apply(ui.ctx());
            let (p, m) = (crate::theme::palette(ui), crate::theme::metrics(ui.ctx()));
            let layers = [crate::views::wire_view::Layer {
                wire: &s.wire,
                color: p.accent,
                offset: [0.0; 3],
            }];
            let scene = crate::views::wire_view::Scene {
                subject: "square",
                content: 0,
                frame: s.frame,
                focus: Some(s.focus),
                layers: &layers,
                surfaces: &[],
                label: "Preview of the square",
                hint: "Drag to turn",
            };
            s.view
                .show(ui, &p, &m, egui::vec2(400.0, 300.0), &scene, |v| {
                    format!("{} {}", v.yaw, v.zoom)
                });
        },
        CameraView {
            view: Default::default(),
            wire,
            frame,
            focus: frame,
        },
    )
}

/// Task 118: scrolling zooms toward the pointer (the point under it stays), a new focus moves the pivot there with
/// the zoom kept, and F and a double-click frame the focus again.
#[test]
fn preview_camera_zooms_toward_the_pointer_and_frames_the_focus() {
    use avipack_core::model::wireframe::{Bounds, View};
    let mut h = camera_view();
    h.run_steps(2);
    let rect = h.get(by().label("Preview of the square")).rect();
    let view = |h: &Harness<'_, CameraView>| *h.state().view.view().unwrap().1;
    let on_screen = |v: &View, p: [f32; 3]| {
        let q = v.project(p, [rect.width(), rect.height()]);
        rect.min + egui::vec2(q.x, q.y)
    };
    assert_eq!(view(&h).lens, Default::default());
    // a point off the middle at the centre's depth
    let corner = view(&h).projector([1.0, 1.0]).across(1.0, 1.0);
    let at = on_screen(&view(&h), corner);
    assert!((at - rect.center()).length() > 50.0, "{at:?} {rect:?}");
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 200.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(12);
    let zoomed = view(&h);
    assert!(zoomed.zoom > 1.5, "{zoomed:?}");
    let still = on_screen(&zoomed, corner);
    assert!((still - at).length() < 0.5, "{still:?} {at:?}");

    // another focus of the same subject: the pivot glides to its centre, the zoom and angles stay
    let focus = Bounds {
        min: [0.5, -0.5, 0.5],
        max: [1.0, 0.5, 1.0],
    };
    h.state_mut().focus = focus;
    h.run_steps(3);
    let moved = view(&h);
    assert_eq!(moved.center, focus.center());
    assert_eq!(
        (moved.zoom, moved.yaw, moved.pitch),
        (zoomed.zoom, zoomed.yaw, zoomed.pitch)
    );
    // turning now keeps the focus where it is on the screen
    let pivot = on_screen(&moved, focus.center());
    h.get(by().label("Preview of the square")).focus();
    h.run_steps(2);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    let turned = view(&h);
    assert_ne!(turned.yaw, moved.yaw);
    assert!((on_screen(&turned, focus.center()) - pivot).length() < 0.5);

    // F frames the focus again (after a short glide)
    h.key_press(egui::Key::F);
    h.run_steps(3);
    assert_eq!(view(&h), View::framed(focus));

    // a double-click too, after zooming away
    h.key_press(egui::Key::Minus);
    h.run_steps(3);
    assert!(view(&h).zoom < 1.0);
    let middle = rect.center();
    let click = |pressed| egui::Event::PointerButton {
        pos: middle,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(middle));
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(click(pressed));
    }
    h.run_steps(3);
    assert_eq!(view(&h), View::framed(focus));

    // F without the keyboard focus on the preview (e.g. after picking a row in a list) frames too
    h.key_press(egui::Key::Minus);
    h.run_steps(3);
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(rect.max + egui::vec2(50.0, 50.0)));
    h.run_steps(2);
    h.key_press(egui::Key::Minus); // not focused: no zoom
    h.run_steps(3);
    let away = view(&h);
    assert!(away.zoom < 1.0, "{away:?}");
    h.key_press(egui::Key::F);
    h.run_steps(3);
    assert_eq!(view(&h), View::framed(focus));
}
#[test]
fn every_loaded_texture_is_in_the_source_dropdown() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, paths) = textures_project(dir.path());
    {
        let d = h.state().state.project.as_ref().unwrap().derived.clone();
        let d = d.unwrap();
        let sets: Vec<&str> = d.texture_sets.iter().map(|s| s.name.as_str()).collect();
        assert!(sets.contains(&"Eyesteethtonguewingsantennae"), "{sets:?}");
        // The three files the ingest can't group stay loose files.
        assert_eq!(d.texture_files.len(), 3, "{:?}", d.texture_files);
    }
    setup(&mut h, "Textures");
    choose(&mut h, "Chosen", 0); // Skin
    h.get(by().role(Role::ComboBox).value("As found"))
        .click_accesskit();
    h.run_steps(2);
    // Every set and every loose file can be picked.
    for name in [
        "Eyesteethtonguewingsantennae",
        "Hair",
        "Mane_SSP_Hair_Mane_BaseMap_sRGB.png",
        "Material.002_2D_View.png",
        "body_2D_View.png",
    ] {
        assert!(
            h.query(by().label(name).role(Role::ListBoxOption))
                .is_some(),
            "{name} missing from the source dropdown"
        );
    }
    snapshot(&mut h, "texture-source-dropdown");
    // A file becomes a single map, in the role its name suggests (base colour when unknown).
    menu_option(&mut h, "Material.002_2D_View.png");
    let a = texture_choice(&h, "Skin").unwrap();
    assert_eq!(a.texture_set, "");
    assert_eq!(a.maps[&TextureRole::BaseColor], paths[3]);
    assert!(!a.none);
    // Its single maps are open, so the role can be changed.
    assert!(
        h.query(by().role(Role::ComboBox).value("Base colour"))
            .is_some()
    );
}

#[test]
fn textures_assign_by_right_click_and_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, paths) = textures_project(dir.path());
    setup(&mut h, "Textures");

    // Cloth: body_2D_View.png as its normal map, with the controls...
    choose(&mut h, "Chosen", 1); // Skin, Cloth, Hair
    click(&mut h, "Single maps (0)…");
    click(&mut h, "Add a map");
    pick(&mut h, "Base colour", "Normal");
    pick(&mut h, "Choose…", "body_2D_View.png");
    let by_controls = texture_choice(&h, "Cloth").unwrap();
    assert_eq!(by_controls.maps[&TextureRole::Normal], paths[4]);
    choose(&mut h, "Automatic", 1);
    assert_eq!(texture_choice(&h, "Cloth"), None);

    // ... and with a right-click on the unused file: material, then role.
    click(&mut h, "Show the unused files");
    h.get(by().label("body_2D_View.png").role(Role::Label))
        .click_secondary();
    h.run_steps(2);
    assert!(h.query_by_label("USE BODY_2D_VIEW.PNG FOR").is_some());
    snapshot(&mut h, "texture-menu-file");
    menu_option(&mut h, "Cloth");
    snapshot(&mut h, "texture-menu-roles");
    menu_option(&mut h, "Normal");
    assert_eq!(texture_choice(&h, "Cloth").as_ref(), Some(&by_controls));
    // The controls show it at once: its single maps are open with the file.
    assert!(
        h.query(by().role(Role::ComboBox).value("body_2D_View.png"))
            .is_some()
    );

    // Hair: the set Eyesteethtonguewingsantennae, with the controls...
    choose(&mut h, "Chosen", 2);
    pick(&mut h, "Hair", "Eyesteethtonguewingsantennae");
    let set_by_controls = texture_choice(&h, "Hair").unwrap();
    assert_eq!(set_by_controls.texture_set, "Eyesteethtonguewingsantennae");
    choose(&mut h, "Automatic", 2);

    // ... and from the keyboard: focus the material's name, Shift+F10, Enter on the set.
    material_name(&h, "Hair").focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run_steps(3);
    // The focus is in the menu, on the current choice.
    assert_eq!(focused_option(&h).as_deref(), Some("Automatic"));
    snapshot(&mut h, "texture-menu-keyboard");
    h.get(
        by().label("Eyesteethtonguewingsantennae")
            .role(Role::ListBoxOption),
    )
    .focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(texture_choice(&h, "Hair").as_ref(), Some(&set_by_controls));
    // The menu closed and the focus is back on the material.
    assert!(h.query(by().role(Role::ListBoxOption)).is_none());
    assert!(material_name(&h, "Hair").is_focused());

    // The menu key on a material's map: another file as that map.
    choose(&mut h, "Automatic", 2);
    // the materials table's thumbnail (the size table shows the file too)
    h.get_all(by().label(paths[1].as_str()).role(Role::Image))
        .next()
        .unwrap()
        .focus();
    h.run_steps(1);
    h.key_press(egui::Key::Menu);
    h.run_steps(3);
    assert!(focused_option(&h).is_some());
    menu_option(&mut h, "Another file as Base colour…");
    menu_option(&mut h, "Mane_SSP_Hair_Mane_BaseMap_sRGB.png");
    let a = texture_choice(&h, "Hair").unwrap();
    assert_eq!(a.maps[&TextureRole::BaseColor], paths[2]);
    assert_eq!(a.texture_set, "Hair");

    // Escape closes a menu without a change.
    let before = saved_config(&h);
    material_name(&h, "Skin").focus();
    h.run_steps(1);
    h.key_press(egui::Key::Menu);
    h.run_steps(2);
    assert!(h.query_all(by().role(Role::ListBoxOption)).next().is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.query(by().role(Role::ListBoxOption)).is_none());
    assert_eq!(saved_config(&h), before);

    // The Inputs tab's texture files have the same menu.
    tab(&mut h, "Inputs");
    h.get(by().label("Material.002_2D_View.png").role(Role::Label))
        .click_secondary();
    h.run_steps(2);
    snapshot(&mut h, "texture-menu-inputs");
    menu_option(&mut h, "Skin");
    menu_option(&mut h, "Emission");
    let a = texture_choice(&h, "Skin").unwrap();
    assert_eq!(a.maps[&TextureRole::Emission], paths[3]);
}

/// Steps the harness until `done` holds (images decode on worker threads), failing after a while.
fn step_until(
    h: &mut Harness<'_, AvipackApp>,
    what: &str,
    done: impl Fn(&Harness<'_, AvipackApp>) -> bool,
) {
    let start = Instant::now();
    while !done(h) {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
}

/// Task 074: a texture thumbnail shows the texture larger on hover, opens it in the lightbox on a left-click
/// (closed by Escape, the close button or a click outside) and keeps its texture menu on a right-click.
#[test]
fn texture_thumbnails_preview_on_hover_and_open_the_lightbox() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, paths) = textures_project(dir.path());
    setup(&mut h, "Textures");
    let unused = paths[4].clone(); // body_2D_View.png, under Unused files
    click(&mut h, "Show the unused files");
    let thumb = || by().label(unused.as_str()).role(Role::Image);
    step_until(&mut h, "thumbnail loaded", |h| h.query(thumb()).is_some());
    let preview = "Preview of body_2D_View.png";
    let open = |h: &Harness<'_, AvipackApp>| crate::thumbnails::lightbox(&h.ctx).is_some();

    // Hover: the tooltip shows a larger preview once it is decoded.
    let at = h.get(thumb()).rect().center();
    h.hover_at(at);
    step_until(&mut h, "hover preview", |h| {
        h.query_by_label(preview).is_some()
    });
    let big = h.get_by_label(preview).rect();
    assert!(big.width() > h.get(thumb()).rect().width() * 4.0);
    snapshot(&mut h, "texture-hover-preview");

    // Left-click: the lightbox with name, size and the close button; Escape closes it.
    h.get(thumb()).click();
    h.run_steps(2);
    assert!(open(&h));
    step_until(&mut h, "lightbox image", |h| {
        h.query_by_label("16 × 16 px").is_some()
            && h.query_all_by_label(preview)
                .any(|n| n.rect().width() > big.width())
    });
    assert!(h.query_by_label("Close the preview").is_some());
    snapshot(&mut h, "texture-lightbox");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!open(&h));
    assert!(h.query_by_label("Close the preview").is_none());

    // The close button and a click outside close it too.
    h.get(thumb()).click();
    h.run_steps(2);
    h.get_by_label("Close the preview").click();
    h.run_steps(2);
    assert!(!open(&h));
    h.get(thumb()).click();
    h.run_steps(2);
    assert!(open(&h));
    // beside it, under the title bar and off the window's edge, which stay usable over a dialog
    let corner = egui::pos2(8.0, 100.0);
    h.hover_at(corner);
    h.run_steps(1);
    h.drag_at(corner);
    h.run_steps(1);
    h.drop_at(corner);
    h.run_steps(2);
    assert!(!open(&h));

    // Right-click still opens the texture menu, not the lightbox.
    h.get(thumb()).click_secondary();
    h.run_steps(2);
    assert!(h.query_by_label("USE BODY_2D_VIEW.PNG FOR").is_some());
    assert!(!open(&h));
}

/// Task 149: the lightbox's channel switch.
#[test]
fn the_lightbox_switches_channels() {
    use crate::thumbnails::Channels;
    let dir = tempfile::tempdir().unwrap();
    let (mut h, paths) = textures_project(dir.path());
    // A metallic + smoothness map with smoothness 0 on its left half, and a file without alpha.
    let [no_alpha, map] = [paths[3].clone(), paths[4].clone()];
    image::RgbaImage::from_fn(64, 64, |x, y| {
        let alpha = if x < 32 { 0 } else { 200 };
        image::Rgba([(x * 4) as u8, (y * 4) as u8, 90, alpha])
    })
    .save(&map)
    .unwrap();
    image::RgbImage::from_pixel(16, 16, image::Rgb([200, 100, 50]))
        .save(&no_alpha)
        .unwrap();
    setup(&mut h, "Textures");
    click(&mut h, "Show the unused files");
    let shown =
        |h: &Harness<'_, AvipackApp>| crate::thumbnails::lightbox(&h.ctx).map(|l| l.channels);
    let part = |name: &'static str| by().label(name).role(Role::RadioButton);
    let open = |h: &mut Harness<'_, AvipackApp>, path: &str| {
        let thumb = || by().label(path).role(Role::Image);
        step_until(h, "thumbnail loaded", |h| h.query(thumb()).is_some());
        h.get(thumb()).click();
        h.run_steps(2);
        let name = Path::new(path).file_name().unwrap().to_str().unwrap();
        let preview = format!("Preview of {name}");
        step_until(h, "lightbox image", |h| {
            h.query_by_label(&preview).is_some()
        });
        h.run_steps(2);
    };

    open(&mut h, &map);
    assert_eq!(shown(&h), Some(Channels::Rgba));
    snapshot(&mut h, "lightbox-rgba");
    for (name, channels) in [("RGB", Channels::Rgb), ("A", Channels::A)] {
        h.get(part(name)).click();
        h.run_steps(2);
        assert_eq!(shown(&h), Some(channels), "still open, switched");
        // the conversion runs on a worker
        std::thread::sleep(Duration::from_millis(200));
        h.run_steps(2);
        snapshot(&mut h, &format!("lightbox-{}", name.to_lowercase()));
    }
    // By keyboard, and Escape closes with the switch focused.
    h.get(part("G")).focus();
    h.run_steps(1);
    h.key_press(egui::Key::Space);
    h.run_steps(2);
    assert_eq!(shown(&h), Some(Channels::G));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(shown(&h), None);

    // Opened again it starts at RGBA; in a narrow window the whole switch stays inside.
    open(&mut h, &map);
    assert_eq!(shown(&h), Some(Channels::Rgba));
    for width in [640.0, 480.0, 320.0] {
        h.set_size(egui::vec2(width, 500.0));
        h.run_steps(4);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 500.0));
        for name in ["RGBA", "A"] {
            let rect = h.get(part(name)).rect();
            assert!(window.contains_rect(rect), "{name} at {width}: {rect:?}");
        }
        let close = h.get_by_label("Close the preview").rect();
        assert!(window.contains_rect(close), "close at {width}: {close:?}");
        snapshot(&mut h, &format!("lightbox-{width}"));
    }
    h.set_size(egui::vec2(1100.0, 760.0));
    h.run_steps(4);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // Without an alpha channel A can't be picked, and says why.
    open(&mut h, &no_alpha);
    h.get(part("A")).click();
    h.run_steps(2);
    assert_eq!(shown(&h), Some(Channels::Rgba));
    let at = h.get(part("A")).rect().center();
    h.hover_at(at);
    step_until(&mut h, "hint", |h| {
        h.query_by_label("This file has no alpha channel.")
            .is_some()
    });
    snapshot(&mut h, "lightbox-no-alpha");
    // the window is no wider than the picture
    let name = Path::new(&no_alpha).file_name().unwrap().to_str().unwrap();
    let picture = h.get(by().label(&format!("Preview of {name}"))).rect();
    let close = h.get_by_label("Close the preview").rect();
    assert!(
        (close.right() - picture.right()).abs() < 4.0,
        "{close:?} {picture:?}"
    );
}

#[test]
fn a_new_toggle_is_named_after_its_action() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    // the sample's guessed toggle on the shape key Jacket_off left out
    let labels = |h: &Harness<'_, AvipackApp>| -> Vec<String> {
        saved_config(h)
            .toggles
            .iter()
            .filter(|t| !t.only_moves_key("Body", "Jacket_off"))
            .map(|t| t.label.clone())
            .collect()
    };

    // A new action alone keeps the default label; picking its mesh names the toggle after the mesh.
    click(&mut h, "Add toggle");
    click(&mut h, "Add action");
    assert_eq!(labels(&h), ["Toggle"]);
    pick(&mut h, "Body", "Hair");
    assert_eq!(labels(&h), ["Hair"]);

    // A numbered default label too, and a shape key names it after the key.
    click(&mut h, "Add toggle");
    click(&mut h, "Add toggle");
    assert_eq!(labels(&h), ["Hair", "Toggle", "Toggle 2"]);
    click(&mut h, "Add action");
    pick(&mut h, "Show / hide mesh", "Set shape key");
    assert_eq!(labels(&h)[2], "Toggle 2");
    pick(&mut h, "Choose…", "Smile");
    snapshot(&mut h, "toggle-named-after-action");
    assert_eq!(labels(&h), ["Hair", "Toggle", "Smile"]);
    // Once named, the label stays when the target changes.
    pick(&mut h, "Smile", "Blink");
    assert_eq!(labels(&h)[2], "Smile");

    // A name another toggle has is numbered.
    click(&mut h, "Toggle");
    click(&mut h, "Add action");
    pick(&mut h, "Body", "Hair");
    assert_eq!(labels(&h), ["Hair", "Hair 2", "Smile"]);

    // A label the user typed is never overwritten.
    click(&mut h, "Add toggle");
    type_into(&mut h, "Label", " outfit");
    click(&mut h, "Add action");
    pick(&mut h, "Body", "Hair");
    assert_eq!(labels(&h)[3], "Toggle outfit");
}

/// Task 050: the additional models are spaced, each has an offset, and the placement preview shows the picked one
/// moved by it, on the right of the page.
#[test]
fn additional_models_are_placed_with_an_offset() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    let hat = dir.path().join("Hat.fbx");
    let bag = dir.path().join("Bag.fbx");
    std::fs::write(&hat, b"h").unwrap();
    std::fs::write(&bag, b"b").unwrap();
    h.state_mut().state.add_inputs(
        Some(crate::inputs::Role::AdditionalModel),
        vec![hat.clone(), bag.clone()],
    );
    read_inputs(&mut h);
    tab(&mut h, "Inputs");
    h.set_size(egui::vec2(1100.0, 900.0));
    h.run_steps(2);

    // the first is shown, on the right; the rows have room between them
    assert!(h.query_by_label("Placement · Hat.fbx").is_some());
    let view = h.get(by().label("Placement of Hat.fbx")).rect();
    assert!(view.height() > 500.0, "{view:?}");
    let z = h
        .get_all(by().role(Role::SpinButton).label("Z"))
        .next()
        .unwrap()
        .rect();
    let second = h.get(by().label("Bag.fbx").role(Role::Label)).rect();
    assert!(second.top() > z.bottom() + 8.0, "{z:?} {second:?}");
    assert!(view.left() > second.right(), "{view:?} {second:?}");
    assert_eq!(
        h.get(by().label("Placement of Hat.fbx"))
            .value()
            .unwrap_or_default(),
        "turned -26°, tilted 14°, zoom 100 %"
    );
    snapshot(&mut h, "placement-narrow");

    // the offset: centimetres on screen, metres saved; the inputs are to be read again
    h.get_all(by().role(Role::SpinButton).label("Z"))
        .next()
        .unwrap()
        .set_value_accesskit(-15.0);
    h.run_steps(2);
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.inputs.additional[0].settings.offset, [0.0, 0.0, -0.15]);
    assert!(open.needs_derive);
    let records = open.project.read_inputs().unwrap();
    let rec = records.get(&hat).unwrap();
    assert_eq!(
        rec.additional_model.as_ref().unwrap().offset,
        [0.0, 0.0, -0.15]
    );
    // still the hat, framed as before (the view follows the offset, it does not jump)
    assert!(h.query_by_label("Placement of Hat.fbx").is_some());
    assert!(h.query_by_label("Reset").is_some());
    snapshot(&mut h, "placement-offset");

    // clicking the other model's name shows it
    h.get(by().label("Bag.fbx").role(Role::Label)).click();
    h.run_steps(2);
    assert!(h.query_by_label("Placement of Bag.fbx").is_some());
    assert!(h.query_by_label("Placement of Hat.fbx").is_none());

    // a wide window: a column on the right, about as tall as the page
    h.set_size(egui::vec2(1920.0, 1040.0));
    h.run_steps(2);
    let view = h.get(by().label("Placement of Bag.fbx")).rect();
    let name = h.get(by().label("Bag.fbx").role(Role::Label)).rect();
    assert!(view.left() > name.right() + 200.0, "{view:?} {name:?}");
    assert!(view.right() > 1850.0, "{view:?}");
    assert!(view.height() > 600.0, "{view:?}");
    snapshot(&mut h, "placement-wide");

    // a model not read yet says so
    let cape = dir.path().join("Cape.fbx");
    std::fs::write(&cape, b"c").unwrap();
    h.state_mut()
        .state
        .add_inputs(Some(crate::inputs::Role::AdditionalModel), vec![cape]);
    h.run_steps(2);
    h.get(by().label("Cape.fbx").role(Role::Label)).click();
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("Cape.fbx was not read yet")
            .is_some()
    );

    // reading again merges the hat moved
    read_inputs(&mut h);
    let open = h.state().state.project.as_ref().unwrap();
    let derived = open.derived.as_ref().unwrap();
    assert_eq!(derived.additional_models[0].offset, [0.0, 0.0, -0.15]);
    assert_eq!(derived.additional_models[1].offset, [0.0; 3]);

    // Reset puts it back
    tab(&mut h, "Inputs");
    click(&mut h, "Reset");
    let open = h.state().state.project.as_ref().unwrap();
    assert_eq!(open.inputs.additional[0].settings.offset, [0.0; 3]);
}

/// Task 051: the material preview's switch fills the material's faces with its base colour texture.
#[test]
fn material_preview_shows_the_texture() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    h.set_size(egui::vec2(1600.0, 1000.0));
    setup(&mut h, "Textures");
    h.run_steps(2);
    assert!(h.query_by_label("Wireframe").is_some());
    let wire_rect = h.get(by().label("Preview of Skin")).rect();
    choose(&mut h, "Texture", 0);
    // the note goes over the view's corner: the view keeps its place and size
    let note = h
        .get(by().label("no base colour texture: shaded only"))
        .rect();
    assert_eq!(h.get(by().label("Preview of Skin")).rect(), wire_rect);
    assert!(wire_rect.contains_rect(note), "{note:?} {wire_rect:?}");
    let base = |h: &Harness<'_, AvipackApp>, m: &str| {
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .derived
            .as_ref()
            .unwrap()
            .assignments
            .iter()
            .find(|a| a.material == m)
            .and_then(|a| {
                a.maps
                    .get(&avipack_core::derived::TextureRole::BaseColor)
                    .cloned()
            })
    };
    // a material with a base colour texture: loaded off the UI thread, then shown without a note
    let textured = ["Skin", "Cloth", "Hair"]
        .into_iter()
        .find(|m| base(&h, m).is_some())
        .expect("a material with a base colour");
    material_name(&h, textured).click();
    for _ in 0..200 {
        h.run_steps(1);
        if h.query_by_label("loading the texture…").is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(2);
    assert!(
        h.query_by_label(&format!("Preview of {textured}"))
            .is_some()
    );
    assert!(h.query_by_label_contains("no base colour").is_none());
    assert!(h.query_by_label_contains("could not be read").is_none());
    snapshot(&mut h, "material-preview-texture");
    choose(&mut h, "Orthographic", 0);
    snapshot(&mut h, "material-preview-texture-orthographic");
    // one without: shaded only, said over the view
    if let Some(plain) = ["Skin", "Cloth", "Hair"]
        .into_iter()
        .find(|m| base(&h, m).is_none())
    {
        h.get(by().label(plain).role(Role::Label)).click();
        h.run_steps(2);
        assert!(
            h.query_by_label("no base colour texture: shaded only")
                .is_some()
        );
        snapshot(&mut h, "material-preview-shaded");
    }
    // and back
    choose(&mut h, "Wireframe", 0);
    assert!(h.query_by_label_contains("no base colour").is_none());
}

/// Task 053: the preview frames the whole avatar: the material's edges on the whole model, or every material with
/// its own texture.
#[test]
fn material_preview_shows_the_whole_avatar() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    h.set_size(egui::vec2(1600.0, 1000.0));
    setup(&mut h, "Textures");
    h.run_steps(2);
    let material_rect = h.get(by().label("Preview of Skin")).rect();
    choose(&mut h, "Whole avatar", 0);
    let view = h.get(by().label("Preview of the whole avatar"));
    assert!((view.rect().top() - material_rect.top()).abs() < 1.0);
    assert!(h.query_by_label("Preview · whole avatar").is_some());
    assert!(h.query_by_label("Preview of Skin").is_none());
    snapshot(&mut h, "material-preview-whole-wireframe");
    // another material: still the whole avatar
    material_name(&h, "Cloth").click();
    h.run_steps(2);
    assert!(h.query_by_label("Preview of the whole avatar").is_some());
    // with the textures: loaded off the UI thread
    choose(&mut h, "Texture", 0);
    for _ in 0..200 {
        h.run_steps(1);
        if h.query_by_label("loading the textures…").is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(2);
    assert!(h.query_by_label("Preview of the whole avatar").is_some());
    assert!(h.query_by_label_contains("could not be read").is_none());
    snapshot(&mut h, "material-preview-whole-texture");
    // back to the material
    choose(&mut h, "Material", 0);
    assert!(h.query_by_label("Preview of Cloth").is_some());
    // Solid (task 054): the material's faces in one colour, no note
    choose(&mut h, "Solid", 0);
    assert!(h.query_by_label("Preview of Cloth").is_some());
    assert!(h.query_by_label_contains("no base colour").is_none());
    snapshot(&mut h, "material-preview-solid");
}

/// Task 062: the Meshes & variants page has the Textures page's preview: the picked mesh, or what the Base or a
/// variant keeps.
#[test]
fn mesh_preview_shows_the_picked_mesh_and_what_a_variant_keeps() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    // the first mesh at first, in a column on the right of the page
    let view = h.get(by().label("Preview of Body")).rect();
    let name = material_name(&h, "Body").rect();
    assert!(view.left() > name.right() + 300.0, "{view:?} {name:?}");
    assert!(view.height() > 600.0, "{view:?}");
    assert!(h.query_by_label("Preview · Body").is_some());
    snapshot(&mut h, "mesh-preview-wide");

    // a click on a mesh's name shows it
    material_name(&h, "Hair").click();
    h.run_steps(2);
    assert!(h.query_by_label("Preview of Hair").is_some());
    assert!(h.query_by_label("Preview of Body").is_none());
    choose(&mut h, "Solid", 0);
    assert!(h.query_by_label("Preview of Hair").is_some());
    assert!(h.query_by_label_contains("no faces").is_none());

    // the whole avatar as the Base has it
    choose(&mut h, "Whole avatar", 0);
    assert!(h.query_by_label("Preview of Base as a whole").is_some());
    assert!(h.query_by_label("Preview · Base").is_some());
    snapshot(&mut h, "mesh-preview-base-whole");

    // a variant without the hair: the preview says so, the hair stays picked
    click(&mut h, "Add variant");
    choose(&mut h, "Removed", 1);
    h.run_steps(2);
    assert!(saved_config(&h).variants[0].removed.contains("Hair"));
    assert!(h.query_by_label("Preview of Variant as a whole").is_some());
    assert!(h.query_by_label("not in Variant").is_some());
    snapshot(&mut h, "mesh-preview-variant-whole");
    // back on the mesh: the hair alone, still with the note
    choose(&mut h, "Mesh", 0);
    assert!(h.query_by_label("Preview of Hair").is_some());
    assert!(h.query_by_label("not in Variant").is_some());
    // a kept mesh has no note
    material_name(&h, "Body").click();
    h.run_steps(2);
    assert!(h.query_by_label("Preview of Body").is_some());
    assert!(h.query_by_label("not in Variant").is_none());

    // a narrow page keeps it on the right
    h.set_size(egui::vec2(1100.0, 900.0));
    h.run_steps(2);
    let view = h.get(by().label("Preview of Body")).rect();
    let name = material_name(&h, "Hair").rect();
    assert!(view.left() > name.right(), "{view:?} {name:?}");
    snapshot(&mut h, "mesh-preview-narrow");
}

/// Task 137: a texture size table wider than its part scrolls sideways; the preview is inside the window whatever
/// its width.
#[test]
fn a_wide_table_never_pushes_the_preview_out() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = sizes_project(dir.path());
    setup(&mut h, "Textures");
    for width in [1600.0, 1280.0, 800.0] {
        h.set_size(egui::vec2(width, 900.0));
        h.run_steps(3);
        let view = h.get(by().label("Preview of Skin")).rect();
        assert!(view.right() < width - 12.0, "{width}: {view:?}");
        assert!(view.width() > 200.0, "{width}: {view:?}");
        let name = material_name(&h, "Skin").rect();
        assert!(view.left() > name.right(), "{width}: {view:?} {name:?}");
        snapshot(&mut h, &format!("textures-{width}"));
    }
    // wider than its part: Shift + wheel shows the rest
    let name = material_name(&h, "Skin").rect();
    let view = h.get(by().label("Preview of Skin")).rect();
    h.hover_at(name.center());
    h.run_steps(1);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-150.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(20);
    let moved = material_name(&h, "Skin").rect();
    assert!(moved.left() < name.left() - 50.0, "{name:?} {moved:?}");
    assert_eq!(h.get(by().label("Preview of Skin")).rect(), view);
}

/// Task 137: the left side of a page with a preview scrolls on its own; the preview stays where it is, with its
/// whole height in the window.
#[test]
fn the_preview_stays_while_the_left_side_scrolls() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    h.set_size(egui::vec2(1100.0, 500.0));
    setup(&mut h, "Textures");
    h.run_steps(2);
    let view = h.get(by().label("Preview of Skin")).rect();
    let table = material_name(&h, "Skin").rect();
    assert!(view.bottom() < 500.0, "{view:?}");
    h.hover_at(table.center());
    h.run_steps(1);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(20);
    let moved = material_name(&h, "Skin").rect();
    assert!(moved.top() < table.top() - 50.0, "{table:?} {moved:?}");
    assert_eq!(h.get(by().label("Preview of Skin")).rect(), view);
}

/// A mesh that is Off is left out of every preview at once (doc/ui/previews.md, previews leave Off meshes out): the whole
/// avatar, the faint model, the Textures and PhysBones previews' wireframe; picked, it still shows on its own.
#[test]
fn off_meshes_are_left_out_of_the_previews() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    choose(&mut h, "Whole avatar", 0);
    choose(&mut h, "Solid", 0);
    let kept = |h: &Harness<'_, AvipackApp>| h.state().views.config.mesh_preview_kept_triangles();
    let context = |h: &mut Harness<'_, AvipackApp>| {
        h.state_mut()
            .state
            .shown_wireframe()
            .unwrap()
            .context
            .edges
            .len()
    };
    let all = kept(&h);
    let all_context = context(&mut h);
    assert!(all > 0);
    // Hair Off: gone from the whole avatar and the faint model
    choose(&mut h, "Off", 1);
    assert_eq!(saved_config(&h).excluded_meshes, ["Hair"]);
    let without = kept(&h);
    assert!(without > 0 && without < all, "{without} of {all}");
    assert!(context(&mut h) < all_context);
    snapshot(&mut h, "mesh-preview-off");
    // picked, it still shows on its own, with the note
    material_name(&h, "Hair").click();
    choose(&mut h, "Mesh", 0);
    assert!(h.state().views.config.mesh_preview_triangles() > 0);
    assert!(h.query_by_label("not in Base").is_some());
    // On again: back at once
    choose(&mut h, "On", 1);
    choose(&mut h, "Whole avatar", 0);
    assert_eq!(kept(&h), all);
    assert_eq!(context(&mut h), all_context);
}

/// Task 079: a decimated row shows the original triangles in brackets after the count it keeps, and the preview's
/// Decimated switch (off at first) shows the mesh with its faces simplified to that share.
#[test]
fn decimated_rows_show_the_original_count_and_the_preview_can_show_them_decimated() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    let full = h.state().views.config.mesh_preview_triangles();
    assert!(full > 0);
    assert!(h.query_by_label("(2 000)").is_none());
    choose(&mut h, "Decimated", 0);
    assert_eq!(
        saved_config(&h).decimation["Body"],
        Decimation { ratio: 0.5 }
    );
    assert!(h.query_by_label("1 000").is_some()); // Body's 2000 triangles at 0.5
    assert!(h.query_by_label("(2 000)").is_some());
    // the preview shows every face until the switch is on
    assert_eq!(h.state().views.config.mesh_preview_triangles(), full);
    checkbox_nth(&mut h, "Decimated", 0);
    h.run_steps(2);
    let fewer = h.state().views.config.mesh_preview_triangles();
    assert!(fewer < full * 3 / 4 && fewer > 0, "{fewer} of {full}");
    snapshot(&mut h, "mesh-preview-decimated");
    // the whole avatar too
    choose(&mut h, "Whole avatar", 0);
    assert!(h.query_by_label("Preview of Base as a whole").is_some());
    // a variant's decimated copy: the original count of the full mesh
    click(&mut h, "Add variant");
    choose(&mut h, "Decimated", 1);
    h.run_steps(2);
    assert!(h.query_all_by_label("(2 000)").count() >= 1);
}

/// Task 081: the PhysBones page has a preview of the picked chain or collider, its colliders drawn as Unity or
/// Resonite gets them.
#[test]
fn physbone_preview_shows_the_chain_and_colliders_per_platform() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    h.run_steps(2);
    let edges = |h: &Harness<'_, AvipackApp>| h.state().views.config.physbone_preview_edges();
    // the guessed hair chain: its bones highlighted, no colliders yet
    assert!(h.query_by_label("Preview of Hair_Root").is_some());
    let [_, lit, colliders] = edges(&h);
    assert!(lit >= 2, "{lit}");
    assert_eq!(colliders, 0);
    snapshot(&mut h, "physbone-preview-chain");

    // a collider on the head: a sphere, the same on both platforms
    click(&mut h, "Add collider");
    pick(&mut h, "Choose…", "Head");
    snapshot(&mut h, "physbone-preview-collider");
    assert!(h.query_by_label("Preview of Collider").is_some());
    let sphere = edges(&h)[2];
    assert!(sphere > 0);
    choose(&mut h, "Resonite", 0);
    assert_eq!(edges(&h)[2], sphere);
    // a capsule: Resonite's row of spheres, Unity's capsule
    choose(&mut h, "Capsule", 0);
    let spheres = edges(&h)[2];
    choose(&mut h, "VRChat", 0);
    let capsule = edges(&h)[2];
    assert!(
        spheres > sphere && capsule > 0 && capsule != spheres,
        "{spheres} {capsule}"
    );
    snapshot(&mut h, "physbone-preview-capsule");
    // a plane: Unity only, Resonite says it is left out
    choose(&mut h, "Plane", 0);
    assert!(edges(&h)[2] > 0);
    assert!(h.query_by_label_contains("left out for Resonite").is_none());
    choose(&mut h, "Resonite", 0);
    assert_eq!(edges(&h)[2], 0);
    assert!(
        h.query_by_label("left out for Resonite: Collider")
            .is_some()
    );
}

/// Tasks 114, 115 and 117: a picked chain's preview has a depth slider that colours the model by the weight paint of
/// the bones at that depth; a slow dance plays on the avatar and the model moves with it; on Resonite the chain is
/// simulated.
#[test]
fn physbone_preview_weight_paint_dance_and_resonite_simulation() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    h.run_steps(2);
    let weights = |h: &Harness<'_, AvipackApp>| h.state().views.config.physbone_preview_weights();
    // the hair chain at depth 0: Hair_Root's paint, full weight on the top of the hair, half lower down
    assert!(h.query(by().role(Role::Slider).label("Depth")).is_some());
    let root = weights(&h);
    assert_eq!(root.len(), 8);
    assert!(
        root[7] > 0 && root.iter().sum::<usize>() > root[7],
        "{root:?}"
    );
    snapshot(&mut h, "physbone-preview-weights");
    // one deeper: Hair_1's
    h.get(by().role(Role::Slider).label("Depth")).focus();
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    let one = weights(&h);
    assert_ne!(one, root);
    assert!(one[7] > 0, "{one:?}");
    // the whole model is drawn (every edge, not the faint thinned copy)
    let all: usize = h
        .state()
        .views
        .config
        .physbone_preview_weights()
        .iter()
        .sum();
    assert!(all > 0);
    // VRChat: a dance plays, the model moves with the bones, nothing is simulated
    let rest_point = h
        .state()
        .views
        .config
        .physbone_preview_first_point()
        .unwrap();
    pick(&mut h, "Sway", "Twist");
    click(&mut h, "Play");
    for _ in 0..40 {
        h.step();
    }
    assert!(
        h.state()
            .views
            .config
            .physbone_preview_simulated()
            .is_none()
    );
    let danced = h
        .state()
        .views
        .config
        .physbone_preview_first_point()
        .unwrap();
    assert_ne!(danced, rest_point);
    snapshot(&mut h, "physbone-preview-dance");
    click(&mut h, "Pause");
    click(&mut h, "Rest pose");
    h.run_steps(2);
    assert_eq!(
        h.state().views.config.physbone_preview_first_point(),
        Some(rest_point)
    );
    // Resonite: the chain is simulated; standing, without gravity, it stays at rest; dancing, it moves
    choose(&mut h, "Resonite", 0);
    let rest = h
        .state()
        .views
        .config
        .physbone_preview_simulated()
        .expect("simulated");
    assert!(rest.len() >= 3, "{rest:?}");
    click(&mut h, "Play");
    for _ in 0..40 {
        h.step();
    }
    let moved = h.state().views.config.physbone_preview_simulated().unwrap();
    assert!(
        moved
            .iter()
            .zip(&rest)
            .any(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 1e-3)),
        "{moved:?}"
    );
    snapshot(&mut h, "physbone-preview-resonite-dance");
}

/// Task 120: the dance dropdown also lists the motion-capture clips; a clip plays like the procedural dances (the
/// model moves with the bones, Rest pose puts it back) and Resonite's chain is simulated on it.
#[test]
fn physbone_preview_plays_a_motion_capture_clip() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    h.run_steps(2);
    let first = |h: &Harness<'_, AvipackApp>| {
        h.state()
            .views
            .config
            .physbone_preview_first_point()
            .unwrap()
    };
    let rest_point = first(&h);
    pick(&mut h, "Sway", "Salsa");
    assert!(h.query(by().role(Role::ComboBox).value("Salsa")).is_some());
    click(&mut h, "Play");
    let mut points = Vec::new();
    for _ in 0..30 {
        h.step();
        points.push(first(&h));
    }
    assert!(points.iter().any(|p| *p != rest_point));
    // it keeps moving, not one jump
    assert!(points.windows(2).filter(|w| w[0] != w[1]).count() > 10);
    snapshot(&mut h, "physbone-preview-clip");
    click(&mut h, "Pause");
    click(&mut h, "Rest pose");
    h.run_steps(2);
    assert_eq!(first(&h), rest_point);
    // Resonite: the chain is simulated while the clip plays
    choose(&mut h, "Resonite", 0);
    let rest = h
        .state()
        .views
        .config
        .physbone_preview_simulated()
        .expect("simulated");
    click(&mut h, "Play");
    for _ in 0..40 {
        h.step();
    }
    let moved = h.state().views.config.physbone_preview_simulated().unwrap();
    assert!(
        moved
            .iter()
            .zip(&rest)
            .any(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 1e-3)),
        "{moved:?}"
    );
}

/// Task 110: the Bones page sets a chain up in the default system's terms (VRChat's PhysBone while VRChat is a
/// target, else Resonite's Dynamic Bone); with both, a closed "Dynamic Bone override" opens with its checkbox and
/// starts from the worked-out values. A changed value makes the type Custom; a type picked on a Custom chain asks
/// which platform's values it replaces. A capsule collider offers its Resonite spheres as an override.
#[test]
fn bones_default_system_override_and_presets() {
    use avipack_core::config::{ChainKind, ColliderShape};
    use avipack_core::resonite::bones::{mapped, mapped_spheres};
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    let chain = |h: &Harness<'_, AvipackApp>| saved_config(h).physbones.chains[0].clone();
    assert_eq!(chain(&h).kind, ChainKind::Hair);
    assert!(h.query_by_label("PhysBone").is_some());
    assert!(
        h.query_by_label("Gravity falloff").is_some(),
        "the granular fields"
    );
    // the override: closed, its fields not drawn
    assert!(h.query_by_label("Elasticity").is_none());
    snapshot(&mut h, "bones-chain");
    checkbox_nth(&mut h, "Dynamic Bone override", 0);
    let c = chain(&h);
    assert_eq!(c.dynamic_bone, Some(mapped(&c.settings)));
    assert_eq!(c.kind, ChainKind::Hair, "opening it changes no value");
    assert!(h.query_by_label("Elasticity").is_some());
    let note = h
        .get(by().label("Hair_Root").role(Role::Button))
        .accesskit_node()
        .description()
        .unwrap_or_default();
    assert!(note.ends_with("· override"), "marked in the list: {note}");
    snapshot(&mut h, "bones-override");
    // a changed override value, then off: kept in the config but not used; on again: the same values
    checkbox_nth(&mut h, "Simulate end bones", 0);
    let kept = chain(&h).dynamic_bone.clone().unwrap();
    assert!(!kept.simulate_terminal_bones);
    checkbox_nth(&mut h, "Dynamic Bone override", 0);
    let c = chain(&h);
    assert!(c.dynamic_bone_off);
    assert_eq!(c.dynamic_bone.as_ref(), Some(&kept));
    assert_eq!(c.dynamic_bone_used(), None);
    assert!(h.query_by_label("Elasticity").is_none(), "closed");
    checkbox_nth(&mut h, "Dynamic Bone override", 0);
    assert_eq!(chain(&h).dynamic_bone_used(), Some(&kept));
    checkbox_nth(&mut h, "Dynamic Bone override", 0);

    // Task 113: Resonite's per bone table, a bone's collide switched off
    checkbox_nth(&mut h, "Dynamic Bone override", 0);
    checkbox_nth(&mut h, "Hair_1 collides", 0);
    let b = chain(&h).dynamic_bone.unwrap().bones["Hair_1"];
    assert!(!b.collide);
    assert_eq!(b.radius_modifier, 1.0, "no Radius curve: 1");
    checkbox_nth(&mut h, "Dynamic Bone override", 0);
    // a curve on Pull: flat at first, a preset changes it, off keeps it
    use avipack_core::config::{PbCurve, PbCurveField, TangentMode};
    let pull =
        |h: &Harness<'_, AvipackApp>| chain(h).settings.curves.get(PbCurveField::Pull).cloned();
    checkbox_nth(&mut h, "Pull curve", 0);
    assert_eq!(pull(&h), Some(PbCurve::flat()));
    assert!(h.query_by_label("Pull curve along the chain").is_some());
    snapshot(&mut h, "bones-curve");
    click(&mut h, "Ramp down");
    assert_eq!(
        pull(&h).unwrap().keys,
        PbCurve::of(&[(0.0, 1.0), (1.0, 0.0)]).keys
    );
    checkbox_nth(&mut h, "Pull curve", 0);
    assert!(pull(&h).unwrap().off, "kept, switched off");
    assert!(h.query_by_label("Pull curve along the chain").is_none());
    checkbox_nth(&mut h, "Pull curve", 0);
    assert!(!pull(&h).unwrap().off);
    assert!(
        h.query_by_label("Remove curve").is_none(),
        "the ∿ toggle switches a curve off (task 116)"
    );
    // Task 116: Unity's key menu. A right-click on empty space adds a key there (the middle, on the ramp)
    let graph = |h: &mut Harness<'_, AvipackApp>| {
        h.get(by().label("Pull curve along the chain"))
            .click_secondary();
        h.run_steps(2);
    };
    graph(&mut h);
    h.get(by().label("Add key").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    let keys = pull(&h).unwrap().keys;
    assert_eq!(keys.len(), 3);
    assert_eq!(
        (keys[1].left, keys[1].right),
        (TangentMode::ClampedAuto, TangentMode::ClampedAuto),
        "a new key is Clamped Auto, as in Unity"
    );
    assert!((keys[1].time - 0.5).abs() < 0.02 && (keys[1].value - 0.5).abs() < 0.05);
    // a right-click on the key: its menu; Both tangents > Constant
    graph(&mut h);
    assert!(h.query_by_label("Delete key").is_some());
    assert!(h.query_by_label("Clamped Auto").is_some());
    snapshot(&mut h, "bones-curve-key-menu");
    h.get(by().label("Both tangents").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    h.get(by().label("Constant").role(Role::MenuItemCheckBox))
        .click_accesskit();
    h.run_steps(2);
    let k = pull(&h).unwrap().keys[1];
    assert_eq!(
        (k.left, k.right),
        (TangentMode::Constant, TangentMode::Constant)
    );
    assert_eq!(pull(&h).unwrap().eval(0.75), 0.5, "a step");
    // Free Smooth, then Delete key
    graph(&mut h);
    h.get(by().label("Free Smooth").role(Role::MenuItemCheckBox))
        .click_accesskit();
    h.run_steps(2);
    let k = pull(&h).unwrap().keys[1];
    assert_eq!(
        (k.left, k.right, k.broken),
        (TangentMode::Free, TangentMode::Free, false)
    );
    snapshot(&mut h, "bones-curve-handles");
    graph(&mut h);
    h.get(by().label("Delete key").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    assert_eq!(
        pull(&h).unwrap().keys,
        PbCurve::of(&[(0.0, 1.0), (1.0, 0.0)]).keys
    );

    // a changed value: Custom
    checkbox_nth(&mut h, "Posing", 0);
    assert_eq!(chain(&h).kind, ChainKind::Custom);
    assert!(!chain(&h).settings.allow_posing);
    // a type on a Custom chain asks; Cancel changes nothing
    choose(&mut h, "Tail", 0);
    assert!(h.query_by_label("Use the Tail preset?").is_some());
    snapshot(&mut h, "bones-preset-question");
    click(&mut h, "Cancel");
    assert_eq!(chain(&h).kind, ChainKind::Custom);
    choose(&mut h, "Tail", 0);
    click(&mut h, "Override both");
    let c = chain(&h);
    assert_eq!(c.kind, ChainKind::Tail);
    assert_eq!(c.settings, avipack_core::rules::preset(ChainKind::Tail));
    // a type on a preset chain: no question
    choose(&mut h, "Ears", 0);
    assert!(h.query_by_label("Use the Ears preset?").is_none());
    assert_eq!(chain(&h).kind, ChainKind::Ear);

    // a capsule collider: its Resonite spheres can be overridden; a sphere offers none
    click(&mut h, "Add collider");
    pick(&mut h, "Choose…", "Head");
    assert!(h.query_by_label("Dynamic Bone collider override").is_none());
    choose(&mut h, "Capsule", 0);
    checkbox_nth(&mut h, "Dynamic Bone collider override", 0);
    let k = saved_config(&h).physbones.colliders[0].clone();
    assert!(matches!(k.shape, ColliderShape::Capsule { .. }));
    assert_eq!(k.resonite_spheres, Some(mapped_spheres(&k)));
    click(&mut h, "Add sphere");
    let n = saved_config(&h).physbones.colliders[0]
        .resonite_spheres
        .as_ref()
        .map(Vec::len);
    assert_eq!(n, Some(mapped_spheres(&k).len() + 1));
    snapshot(&mut h, "bones-collider-override");

    // only Resonite: the chain is a Dynamic Bone, no PhysBone, no override
    checkbox_nth(&mut h, "VRChat", 0);
    h.run_steps(2);
    click(&mut h, "Hair_Root");
    assert!(h.query_by_label("Dynamic Bone").is_some());
    assert!(h.query_by_label("PhysBone").is_none());
    assert!(h.query_by_label("Dynamic Bone override").is_none());
    snapshot(&mut h, "bones-resonite-only");
    // the switched-off override is kept but not used: worked out until changed
    assert_eq!(
        chain(&h).dynamic_bone_used(),
        None,
        "worked out until changed"
    );
    checkbox_nth(&mut h, "Grabbable", 0);
    let c = chain(&h);
    let d = c
        .dynamic_bone_used()
        .cloned()
        .expect("converted on the first change");
    assert_eq!(d.is_grabbable, !mapped(&c.settings).is_grabbable);
    assert_eq!(c.kind, ChainKind::Custom);
}

/// Task 054: the placement preview on the Inputs page draws the models as a wireframe, filled in one colour (the
/// picked additional model in the accent colour), or with each material's base colour texture; the look is kept.
#[test]
fn placement_preview_is_solid_or_textured() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    let hat = dir.path().join("Hat.fbx");
    std::fs::write(&hat, b"h").unwrap();
    h.state_mut()
        .state
        .add_inputs(Some(crate::inputs::Role::AdditionalModel), vec![hat]);
    read_inputs(&mut h);
    // two textures: a checker for the skin, stripes for the hat, chosen by the user
    let skin = dir.path().join("skin_tex.png");
    let hat_tex = dir.path().join("hat_tex.png");
    image::RgbaImage::from_fn(64, 64, |x, y| {
        if (x / 8 + y / 8) % 2 == 0 {
            image::Rgba([230, 180, 150, 255])
        } else {
            image::Rgba([170, 110, 90, 255])
        }
    })
    .save(&skin)
    .unwrap();
    image::RgbaImage::from_fn(64, 64, |_, y| {
        if (y / 6) % 2 == 0 {
            image::Rgba([40, 160, 70, 255])
        } else {
            image::Rgba([230, 220, 60, 255])
        }
    })
    .save(&hat_tex)
    .unwrap();
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let d = open.derived.as_mut().unwrap();
        let ing = avipack_core::textures::ingest::ingest(&[skin.clone(), hat_tex.clone()]);
        d.texture_sets = ing.texture_sets;
        d.texture_files = ing.texture_files;
        avipack_core::textures::assign::apply(d, &Default::default());
        let mut config = open.config.clone().unwrap();
        for (material, path) in [("Skin", &skin), ("HatMat", &hat_tex)] {
            config.textures.assignments.insert(
                material.into(),
                TextureAssignment {
                    maps: [(TextureRole::BaseColor, path.display().to_string())].into(),
                    ..Default::default()
                },
            );
        }
        state.set_config(config);
        state.revision += 1;
    }
    tab(&mut h, "Inputs");
    h.set_size(egui::vec2(1600.0, 1000.0));
    h.run_steps(2);
    let wire_rect = h.get(by().label("Placement of Hat.fbx")).rect();
    let selected = |h: &Harness<'_, AvipackApp>, label: &str| {
        h.get(by().label(label).role(Role::RadioButton))
            .accesskit_node()
            .toggled()
            == Some(egui::accesskit::Toggled::True)
    };
    assert!(selected(&h, "Wireframe"));

    // Solid: no note, the view stays where it was
    choose(&mut h, "Solid", 0);
    let view = h.get(by().label("Placement of Hat.fbx")).rect();
    assert!((view.top() - wire_rect.top()).abs() < 1.0, "{view:?}");
    assert!(h.query_by_label_contains("loading the").is_none());
    assert!(h.query_by_label_contains("no base colour").is_none());
    snapshot(&mut h, "placement-solid");

    // Texture: loaded off the UI thread, then shown without a note
    choose(&mut h, "Texture", 0);
    for _ in 0..200 {
        h.run_steps(1);
        if h.query_by_label("loading the textures…").is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    h.run_steps(2);
    let view = h.get(by().label("Placement of Hat.fbx")).rect();
    assert!((view.top() - wire_rect.top()).abs() < 1.0, "{view:?}");
    assert!(h.query_by_label_contains("could not be read").is_none());
    assert!(h.query_by_label_contains("no base colour").is_none());
    snapshot(&mut h, "placement-texture");

    // the look is kept while the app runs
    tab(&mut h, "Avatar setup");
    tab(&mut h, "Inputs");
    assert!(selected(&h, "Texture"));

    // a preview file from before the faces were written: asks to read the files again
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_ref().unwrap();
        let cache = state
            .storage
            .as_ref()
            .unwrap()
            .project_cache_dir(open.project.id());
        let model = open.inputs.model.clone().unwrap();
        let hash = open.records.get(&model).unwrap().hash.clone();
        let file = avipack_core::model::wireframe::file_path(&cache, &hash);
        let mut w = crate::derive::sample_wireframe();
        for m in &mut w.materials {
            m.surface = Default::default();
        }
        avipack_core::model::wireframe::write(&file, &w).unwrap();
        state.revision += 1;
    }
    h.run_steps(2);
    assert!(h.query_by_label_contains("No faces to fill yet").is_some());
    choose(&mut h, "Wireframe", 0);
    assert!(h.query_by_label_contains("No faces to fill yet").is_none());
    assert!(h.query_by_label("Placement of Hat.fbx").is_some());
}

/// Wherever a message asks to read the files (again), the button that does it is next to it.
#[test]
fn read_files_buttons_sit_where_they_are_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    // never read: Statistics, Avatar setup and Build say so, with "Read files"
    tab(&mut h, "Statistics");
    assert!(h.query_by_label_contains("Read the inputs first").is_some());
    assert!(h.query_by_label("Read files").is_some());
    tab(&mut h, "Avatar setup");
    assert!(h.query_by_label("Read files").is_some());
    tab(&mut h, "Build");
    assert!(h.query_by_label_contains("Read the inputs first").is_some());
    click(&mut h, "Read files");
    h.run_steps(1);
    finish_job(&mut h);
    assert!(h.state().state.project.as_ref().unwrap().derived.is_some());

    // the placement preview of a model not read yet
    let hat = dir.path().join("Hat.fbx");
    std::fs::write(&hat, b"h").unwrap();
    h.state_mut()
        .state
        .add_inputs(Some(crate::inputs::Role::AdditionalModel), vec![hat]);
    tab(&mut h, "Inputs");
    assert!(
        h.query_by_label_contains("Hat.fbx was not read yet")
            .is_some()
    );
    // the placeholder's button and the one at the bottom of the page
    assert_eq!(h.query_all_by_label("Read files again").count(), 2);
    h.get_all_by_label("Read files again")
        .next()
        .unwrap()
        .click_accesskit();
    h.run_steps(1);
    finish_job(&mut h);
    assert!(h.query_by_label("Placement of Hat.fbx").is_some());

    // Build tab, inputs changed: "The inputs changed: read the files again first." with the button
    h.state_mut()
        .state
        .set_additional_offset(&dir.path().join("Hat.fbx"), [0.0, 0.0, 0.1]);
    tab(&mut h, "Build");
    assert!(
        h.query_by_label("The inputs changed: read the files again first.")
            .is_some()
    );
    click(&mut h, "Read files again");
    h.run_steps(1);
    finish_job(&mut h);
    assert!(!h.state().state.project.as_ref().unwrap().needs_derive);

    // a drawer row whose warning says to read the inputs again
    {
        let state = &mut h.state_mut().state;
        let d = state.project.as_mut().unwrap().derived.as_mut().unwrap();
        // first, so its row is in view (the drawer draws only those)
        d.warnings.insert(
            0,
            avipack_core::derived::Warning {
                severity: avipack_core::derived::Severity::Warning,
                code: "warn-blender-file-open".into(),
                args: [("file".to_owned(), "Avatar.blend".to_owned())].into(),
                subject: None,
            },
        );
        state.revision += 1;
    }
    h.run_steps(2);
    open_messages(&mut h);
    let rows = h.query_all_by_label("Read files again").count();
    assert_eq!(rows, 1, "only that row has it (the Build tab's is gone)");
    snapshot(&mut h, "read-again-message");
    h.get_all_by_label("Read files again")
        .next()
        .unwrap()
        .click_accesskit();
    h.run_steps(1);
    assert!(h.state().state.job.is_some(), "reading started");
    finish_job(&mut h);
}

/// Replaces the text of the field labelled `label` with `text` and presses Enter.
fn retype(h: &mut Harness<'_, AvipackApp>, label: &str, text: &str) {
    h.get(by().role(Role::TextInput).label(label)).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get(by().role(Role::TextInput).label(label))
        .type_text(text);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

/// Clicks the menu tree's row labelled `label`.
fn tree_row(h: &mut Harness<'_, AvipackApp>, label: &str) {
    click_nth(h, Role::Button, label, 0);
}

/// Task 057: the Toggles part is the menu as a tree: the top menu's name, icon and colour, submenus made, nested,
/// renamed and deleted there, and toggles added on the picked level or moved to another one.
#[test]
fn toggles_menu_is_a_tree() {
    let dir = tempfile::tempdir().unwrap();
    let icon = dir.path().join("menu_icon.png");
    image::RgbaImage::from_pixel(32, 32, image::Rgba([60, 180, 120, 255]))
        .save(&icon)
        .unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    let menu_of = |h: &Harness<'_, AvipackApp>, label: &str| -> String {
        saved_config(h)
            .toggles
            .iter()
            .find(|t| t.label == label)
            .map(|t| t.menu.clone())
            .unwrap_or_else(|| panic!("no toggle {label}"))
    };
    let submenus = |h: &Harness<'_, AvipackApp>| -> Vec<String> {
        saved_config(h)
            .menu
            .submenus
            .iter()
            .map(|s| s.path.clone())
            .collect()
    };
    let key_menu = |h: &Harness<'_, AvipackApp>| -> String {
        jacket_toggle(&saved_config(h))
            .expect("Jacket_off has a toggle")
            .menu
    };

    // The top menu is picked first: its name (the avatar's name until set), icon and colour.
    assert!(h.query_by_label("Top menu").is_some());
    // The shape key toggle in the Blender section "Outfit" is listed in that submenu.
    assert!(h.query_by_label("Outfit").is_some());
    assert!(h.query_by_label("Jacket").is_some());
    type_into(&mut h, "Name", "Example menu");
    type_into(&mut h, "Icon", &icon.display().to_string());
    type_into(&mut h, "Colour", "#ff8800");
    let top = saved_config(&h).menu.top;
    assert_eq!(top.label, "Example menu");
    assert_eq!(top.icon, icon.display().to_string());
    assert_eq!(top.rgb(), Some([0xff, 0x88, 0x00]));
    h.run_steps(4);
    snapshot(&mut h, "menu-1-top");
    // A colour that is no #rrggbb says so; the clear button puts the default back.
    type_into(&mut h, "Colour", "x");
    assert!(
        h.query_by_label("Write the colour as #rrggbb, e.g. #a259f0.")
            .is_some()
    );
    click(&mut h, "Back to the default colour");
    assert_eq!(saved_config(&h).menu.top.color, "");

    // A submenu on the top, renamed; a nested one in it; a toggle added on the picked level.
    click(&mut h, "New submenu");
    assert_eq!(submenus(&h), ["Submenu"]);
    retype(&mut h, "Name", "Outfits");
    assert_eq!(submenus(&h), ["Outfits"]);
    click(&mut h, "New submenu");
    retype(&mut h, "Name", "Winter");
    assert_eq!(submenus(&h), ["Outfits", "Outfits/Winter"]);
    click(&mut h, "Add toggle");
    assert_eq!(menu_of(&h, "Toggle"), "Outfits/Winter");
    // A new toggle with its own level picked goes next to it.
    click(&mut h, "Add toggle");
    assert_eq!(menu_of(&h, "Toggle 2"), "Outfits/Winter");
    tree_row(&mut h, "Outfits");
    click(&mut h, "Add toggle");
    assert_eq!(menu_of(&h, "Toggle 3"), "Outfits");
    tree_row(&mut h, "Winter");
    type_into(&mut h, "Colour", "#3366cc");
    assert_eq!(saved_config(&h).menu.submenus[1].color, "#3366cc");
    snapshot(&mut h, "menu-2-nested");

    // Renaming a submenu rewrites the path of everything in it.
    tree_row(&mut h, "Outfits");
    retype(&mut h, "Name", "Clothes");
    assert_eq!(submenus(&h), ["Clothes", "Clothes/Winter"]);
    assert_eq!(menu_of(&h, "Toggle"), "Clothes/Winter");
    assert_eq!(menu_of(&h, "Toggle 3"), "Clothes");
    assert_eq!(saved_config(&h).menu.submenus[1].color, "#3366cc");
    // Onto a name that is there already: it says it merges before it does.
    h.get(by().role(Role::TextInput).label("Name")).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get(by().role(Role::TextInput).label("Name"))
        .type_text("Outfit");
    h.run_steps(2);
    assert!(
        h.query_by_label("Outfit is here already: renaming merges the two submenus.")
            .is_some()
    );
    snapshot(&mut h, "menu-3-merge-note");
    // Typing the old name back changes nothing.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get(by().role(Role::TextInput).label("Name"))
        .type_text("Clothes");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(submenus(&h), ["Clothes", "Clothes/Winter"]);

    // The shape key toggle (made in its Blender section) moved into another submenu.
    tree_row(&mut h, "Jacket");
    assert_eq!(key_menu(&h), "Outfit");
    pick(&mut h, "Outfit", "Clothes");
    assert_eq!(key_menu(&h), "Clothes");

    // Deleting a submenu moves what is in it up a level.
    tree_row(&mut h, "Winter");
    click(&mut h, "Delete Winter");
    assert_eq!(menu_of(&h, "Toggle"), "Clothes");
    assert_eq!(menu_of(&h, "Toggle 2"), "Clothes");
    assert!(!submenus(&h).contains(&"Clothes/Winter".to_owned()));

    // A toggle moved to another level by its Menu dropdown, here to the top.
    tree_row(&mut h, "Toggle 2");
    pick(&mut h, "Clothes", "Example menu (top)");
    assert_eq!(menu_of(&h, "Toggle 2"), "");
    snapshot(&mut h, "menu-4-moved");
}

/// The purpose of the sample's guessed toggle `Jacket_off` as saved.
fn jacket_purpose(h: &Harness<'_, AvipackApp>) -> ShapeKeyPurpose {
    saved_config(h)
        .shape_keys
        .iter()
        .find(|k| k.key == "Jacket_off")
        .map(|k| k.purpose.clone())
        .expect("Jacket_off is in the setup")
}

/// The toggle that only moves the shape key `Jacket_off` (the default rules make one), if any.
fn jacket_toggle(cfg: &AvatarConfig) -> Option<avipack_core::config::Toggle> {
    cfg.toggles
        .iter()
        .find(|t| t.only_moves_key("Body", "Jacket_off"))
        .cloned()
}

/// The screen rectangle of the node labelled `label` with `role`.
fn rect_of(h: &Harness<'_, AvipackApp>, label: &str, role: Role) -> egui::Rect {
    let r = h
        .get(by().label(label).role(role))
        .accesskit_node()
        .bounding_box()
        .unwrap_or_else(|| panic!("{label} not on screen"));
    egui::Rect::from_min_max(
        egui::pos2(r.x0 as f32, r.y0 as f32),
        egui::pos2(r.x1 as f32, r.y1 as f32),
    )
}

/// Clicks the Delete of the picked entry `name`; the question shows a frame later (egui lays a new window out unseen first).
fn click_delete(h: &mut Harness<'_, AvipackApp>, name: &str) {
    click(h, &format!("Delete {name}"));
    h.run_steps(1);
}

/// Task 058: a toggle the default rules guessed (the shape key `Jacket_off`) is edited and deleted in the Toggles
/// part; the delete asks first, sets the key to ignored, and reading the files again does not bring it back.
#[test]
fn a_guessed_toggle_is_edited_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let Some(t) = jacket_toggle(&saved_config(&h)) else {
        panic!("Jacket_off has no guessed toggle");
    };
    assert!(t.default_on && t.unity && t.resonite && t.saved);
    setup(&mut h, "Toggles");
    tree_row(&mut h, "Jacket");

    // Its settings, not only label and menu: start state, made for, VRChat's saved.
    retype(&mut h, "Label", "Coat");
    choose(&mut h, "Off", 0);
    checkbox_nth(&mut h, "Resonite", 1);
    checkbox_nth(&mut h, "Saved between worlds", 0);
    let Some(t) = jacket_toggle(&saved_config(&h)) else {
        panic!("Jacket_off has no toggle any more");
    };
    assert_eq!(t.label, "Coat");
    assert!(!t.default_on && t.unity && !t.resonite && !t.saved);
    snapshot(&mut h, "guessed-toggle-edited");

    // The red Delete sits on the title row right after the ⓘ.
    let tip = rect_of(
        &h,
        &h.state().state.i18n.tr("config-toggles-hint"),
        Role::Label,
    );
    let delete = rect_of(&h, "Delete Coat", Role::Button);
    assert!(delete.left() >= tip.right(), "{delete:?} not after {tip:?}");
    assert!(
        delete.left() - tip.right() < 12.0,
        "{delete:?} far from {tip:?}"
    );
    assert!((delete.center().y - tip.center().y).abs() < 4.0);

    // Delete asks first; Cancel keeps it.
    click_delete(&mut h, "Coat");
    assert!(h.query_by_label("Delete Coat?").is_some());
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Delete Coat?").is_none());
    assert_eq!(jacket_purpose(&h), ShapeKeyPurpose::Toggle);
    click_delete(&mut h, "Coat");
    click(&mut h, "Delete toggle");
    assert_eq!(jacket_purpose(&h), ShapeKeyPurpose::Ignored);
    assert!(h.query_by_label("Coat").is_none());

    // Reading the files again keeps it deleted.
    read_inputs(&mut h);
    assert_eq!(jacket_purpose(&h), ShapeKeyPurpose::Ignored);
    setup(&mut h, "Toggles");
    assert!(h.query_by_label("Jacket").is_none());
}

/// A shape key's Toggle (picked in Shape keys or guessed) is an ordinary toggle: the Toggles page lists it like any
/// other, its values come from the key's name ("…_off": off 1, on 0, starts on), and picking another purpose
/// deletes it.
#[test]
fn a_shape_key_toggle_is_an_ordinary_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Shape keys");
    click(&mut h, "Body · Outfit (1)");

    // another purpose: the guessed toggle is gone, the key is not a toggle
    pick(&mut h, "Toggle", "Not used");
    assert!(jacket_toggle(&saved_config(&h)).is_none());
    assert_eq!(jacket_purpose(&h), ShapeKeyPurpose::Ignored);

    // Toggle again: a toggle in `toggles`, named after the key, in its section, the values from "off"
    pick(&mut h, "Not used", "Toggle");
    let cfg = saved_config(&h);
    assert_eq!(jacket_purpose(&h), ShapeKeyPurpose::Toggle);
    let t = jacket_toggle(&cfg).expect("Jacket_off has a toggle");
    assert_eq!((t.label.as_str(), t.menu.as_str()), ("Jacket", "Outfit"));
    assert!(t.default_on && !t.is_cycler());
    assert!(matches!(
        t.actions.as_slice(),
        [ToggleAction::ShapeKey { off_value, on_value, .. }] if *off_value == 1.0 && *on_value == 0.0
    ));
    assert_eq!(cfg.toggles.len(), 1);
    // its settings under the table are the toggle's
    retype(&mut h, "Label", "Coat");
    assert_eq!(jacket_toggle(&saved_config(&h)).unwrap().label, "Coat");

    // the Toggles page has it as a toggle, with its action
    setup(&mut h, "Toggles");
    tree_row(&mut h, "Coat");
    assert!(h.query_by_label("Add action").is_some());
}

/// Task 086: a key's Bake is greyed out while the key is used (here its guessed toggle); once it is not used, Bake
/// is saved and the key is baked at its value.
#[test]
fn a_shape_key_is_baked_only_when_not_used() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Shape keys");
    click(&mut h, "Body · Outfit (1)");
    let bake = |h: &Harness<'_, AvipackApp>| {
        h.get(by().label("Bake").role(Role::CheckBox))
            .accesskit_node()
            .is_disabled()
    };
    assert!(bake(&h), "a toggle's key can't be baked");
    pick(&mut h, "Toggle", "Not used");
    assert!(!bake(&h));
    checkbox_nth(&mut h, "Bake", 0);
    let cfg = saved_config(&h);
    let k = cfg
        .shape_keys
        .iter()
        .find(|k| k.key == "Jacket_off")
        .unwrap();
    assert!(k.bake);
    assert_eq!(cfg.baked_keys().len(), 1);
    // used again: Bake is kept in the file but greyed out and not applied
    pick(&mut h, "Not used", "Toggle");
    assert!(bake(&h));
    let cfg = saved_config(&h);
    assert!(
        cfg.shape_keys
            .iter()
            .any(|k| k.key == "Jacket_off" && k.bake)
    );
    assert!(cfg.baked_keys().is_empty());
}

/// Task 058: keys in the menu tree. Delete asks and deletes the picked toggle (Enter answers), deletes a picked
/// submenu at once; F2 puts the keyboard in the name field; Escape picks the top menu.
#[test]
fn toggles_tree_keys() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    // the sample's guessed toggle on the shape key Jacket_off left out
    let labels = |h: &Harness<'_, AvipackApp>| -> Vec<String> {
        saved_config(h)
            .toggles
            .iter()
            .filter(|t| !t.only_moves_key("Body", "Jacket_off"))
            .map(|t| t.label.clone())
            .collect()
    };
    click(&mut h, "Add toggle");
    click(&mut h, "Add toggle");
    assert_eq!(labels(&h), ["Toggle", "Toggle 2"]);

    // Delete on the picked toggle asks; Escape keeps it, Enter deletes it.
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert!(h.query_by_label("Delete Toggle 2?").is_some());
    snapshot(&mut h, "tree-delete-asks");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.query_by_label("Delete Toggle 2?").is_none());
    assert_eq!(labels(&h), ["Toggle", "Toggle 2"]);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(labels(&h), ["Toggle"]);

    // F2 puts the keyboard in the picked toggle's label.
    tree_row(&mut h, "Toggle");
    h.key_press(egui::Key::F2);
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("Hat".into()));
    h.run_steps(2);
    assert_eq!(labels(&h), ["ToggleHat"]);
    // Escape leaves the field first, then picks the top menu.
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.query_by_label("Top menu").is_none());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.query_by_label("Top menu").is_some());

    // Delete on a picked submenu deletes it at once (nothing is lost).
    click(&mut h, "New submenu");
    assert_eq!(saved_config(&h).menu.submenus.len(), 1);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert!(saved_config(&h).menu.submenus.is_empty());
    assert_eq!(labels(&h), ["ToggleHat"]);

    // Shift+F10 opens the picked row's menu (task 077, shared with PhysBones); its rows work from there.
    tree_row(&mut h, "ToggleHat");
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run_steps(2);
    h.get(by().label("Duplicate").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    assert_eq!(labels(&h), ["ToggleHat", "ToggleHat 2"]);
}

/// A deriver that notes which inputs each read asked for, then reads like the stub.
struct RecordingDeriver {
    inner: StubDeriver,
    only: Arc<std::sync::Mutex<Vec<Option<Vec<PathBuf>>>>>,
}

impl crate::derive::Deriver for RecordingDeriver {
    fn derive(
        &self,
        req: &crate::derive::DeriveRequest,
        ctx: &crate::jobs::JobContext,
    ) -> Result<crate::derive::DeriveResult, crate::jobs::JobError> {
        self.only.lock().unwrap().push(req.only.clone());
        self.inner.derive(req, ctx)
    }
}

/// Task 060: each input's row reads that input again on its own (its button and its right-click menu), "Read
/// textures again" every texture input; none of it before the first read.
#[test]
fn single_inputs_are_read_again_on_their_own() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("Body_BaseColor.png");
    let b = dir.path().join("Hair_BaseColor.png");
    for p in [&a, &b] {
        image::RgbImage::new(4, 4).save(p).unwrap();
    }
    let only = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut h = derived_project(dir.path(), &[a.clone(), b.clone()]);
    h.state_mut().state.set_deriver(Arc::new(RecordingDeriver {
        inner: StubDeriver {
            tool_step: Duration::ZERO,
        },
        only: only.clone(),
    }));
    tab(&mut h, "Inputs");
    // not read yet: nothing to read again
    assert!(h.query_by_label("Read again").is_none());
    assert!(h.query_by_label("Read textures again").is_none());
    click(&mut h, "Read files");
    finish_job(&mut h);
    assert_eq!(only.lock().unwrap().pop(), Some(None));

    // model, two textures
    tab(&mut h, "Inputs");
    snapshot(&mut h, "060-inputs-read-again");
    assert_eq!(h.query_all_by_label("Read again").count(), 3);
    let model = std::path::absolute(dir.path().join("Avatar.blend")).unwrap();
    // the button on the model's row
    let y = h
        .get_all_by_label("Avatar.blend")
        .next()
        .unwrap()
        .rect()
        .center()
        .y;
    h.get_all(by().label("Read again").role(Role::Button))
        .find(|n| (n.rect().center().y - y).abs() < 6.0)
        .expect("the model's Read again")
        .click_accesskit();
    h.run_steps(2);
    finish_job(&mut h);
    let asked = only.lock().unwrap().pop().unwrap().unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(std::path::absolute(&asked[0]).unwrap(), model);

    click(&mut h, "Read textures again");
    finish_job(&mut h);
    let asked = only.lock().unwrap().pop().unwrap().unwrap();
    assert_eq!(asked.len(), 2);

    // right-click the model's name: its menu reads it again too
    h.get_all_by_label("Avatar.blend")
        .next()
        .unwrap()
        .click_secondary();
    h.run_steps(2);
    snapshot(&mut h, "060-inputs-read-again-menu");
    h.get(by().label("Read again").role(Role::ListBoxOption))
        .click();
    h.run_steps(2);
    finish_job(&mut h);
    let asked = only.lock().unwrap().pop().unwrap().unwrap();
    assert_eq!(std::path::absolute(&asked[0]).unwrap(), model);
    assert!(!h.state().state.project.as_ref().unwrap().needs_derive);

    // a texture's name keeps its texture menu; the empty part of its row has "Read again"
    let row = h
        .get_all_by_label("Hair_BaseColor.png")
        .next()
        .unwrap()
        .rect();
    let at = egui::pos2(row.right() + 300.0, row.center().y);
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        });
        h.step();
    }
    h.run_steps(2);
    h.get(by().label("Read again").role(Role::ListBoxOption))
        .click();
    h.run_steps(2);
    finish_job(&mut h);
    let asked = only.lock().unwrap().pop().unwrap().unwrap();
    assert_eq!(asked, [b]);
}

/// Task 061: a read after which the merge names an additional model's bone differently moves the PhysBone set on
/// it to the new name, and says so in the messages.
#[test]
fn settings_follow_a_merge_rename_after_a_read() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    tab(&mut h, "Inputs");
    click(&mut h, "Read files");
    finish_job(&mut h);
    let hat = dir.path().join("Hat.fbx");
    std::fs::write(&hat, b"h").unwrap();
    h.state_mut()
        .state
        .add_inputs(Some(crate::inputs::Role::AdditionalModel), vec![hat]);
    h.state_mut().state.start_derive(None);
    finish_job(&mut h);

    // As if the last read had renamed the hat's bone for a clash, and a chain was set on it then.
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let d = open.derived.as_mut().unwrap();
        let piece = &mut d.additional_models[0];
        assert!(piece.added_bones.contains(&"Hat_Bone".to_owned()));
        piece.bones.insert("Hat_Bone".into(), "Hat_Bone_Hat".into());
        let mut config = open.config.clone().unwrap();
        config
            .physbones
            .chains
            .push(serde_json::from_value(serde_json::json!({"rootBone": "Hat_Bone_Hat"})).unwrap());
        state.set_config(config);
    }
    h.state_mut().state.start_derive(None);
    finish_job(&mut h);
    let open = h.state().state.project.as_ref().unwrap();
    let chains = &open.config.as_ref().unwrap().physbones.chains;
    assert_eq!(chains.last().unwrap().root_bone, "Hat_Bone");
    let codes = derived_codes(&h);
    assert!(codes.iter().any(|c| c == "warn-read-renamed"), "{codes:?}");
    assert!(
        codes.iter().any(|c| c == "warn-read-settings-moved"),
        "{codes:?}"
    );
    // saved too
    let id = open.project.id().clone();
    let saved = h
        .state()
        .state
        .storage
        .as_ref()
        .unwrap()
        .open_project(&id)
        .unwrap()
        .read_avatar()
        .unwrap()
        .unwrap();
    assert!(saved.to_string().contains("\"rootBone\":\"Hat_Bone\""));
    open_messages(&mut h);
    snapshot(&mut h, "061-read-changes");
    assert!(
        h.query_by_label_contains("is now called Hat_Bone")
            .is_some()
    );
}

/// Task 071: a `.blend` with two or more collections holding meshes or armatures shows "Collections: n of m" on its
/// row; its tree has a checkbox per collection (a left-out parent greys out its children), and a changed pick marks
/// the inputs to be read again. An additional model keeps its own pick; a file without collections shows nothing.
#[test]
fn model_collections_are_picked_on_the_inputs_tab() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    // before the first read nothing is known about the collections
    assert!(h.query_by_label_contains("Collections:").is_none());
    click(&mut h, "Read files");
    h.run_steps(1);
    finish_job(&mut h);
    tab(&mut h, "Inputs");
    // Refs is excluded in Blender: left out by default
    assert!(h.query_by_label("Collections: 2 of 3 ▸").is_some());
    click(&mut h, "Collections: 2 of 3 ▸");
    assert!(h.query_by_label("Collections: 2 of 3 ▾").is_some());
    assert!(h.query_by_label("excluded in Blender").is_some());
    let model = dir.path().join("Avatar.blend");
    let model = std::path::absolute(&model).unwrap();

    click_nth(&mut h, Role::CheckBox, "Refs", 0);
    {
        let open = h.state().state.project.as_ref().unwrap();
        assert!(open.needs_derive, "a changed pick reads the files again");
        assert_eq!(
            open.inputs.picks(&model),
            &[("Refs".to_owned(), true)].into()
        );
        assert_eq!(
            open.records.get(&model).unwrap().collections,
            [("Refs".to_owned(), true)].into(),
            "saved in inputs.json"
        );
    }
    // a parent left out greys out its child
    click_nth(&mut h, Role::CheckBox, "Avatar", 0);
    let outfit = h.get(by().role(Role::CheckBox).label("Outfit"));
    assert!(outfit.accesskit_node().is_disabled());
    // back to the default: no override kept for it
    click_nth(&mut h, Role::CheckBox, "Avatar", 0);
    assert_eq!(
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .inputs
            .picks(&model),
        &[("Refs".to_owned(), true)].into()
    );

    h.get_all_by_label("Read files again")
        .last()
        .unwrap()
        .click_accesskit();
    h.run_steps(1);
    finish_job(&mut h);
    let open = h.state().state.project.as_ref().unwrap();
    assert!(!open.needs_derive);
    let tree = &open
        .derived
        .as_ref()
        .unwrap()
        .model
        .as_ref()
        .unwrap()
        .collections;
    assert!(tree.iter().all(|c| c.picked), "{tree:?}");
    assert!(h.query_by_label("Collections: 3 of 3 ▾").is_some());

    // an additional .blend has its own pick; an FBX has no collections
    let hair = dir.path().join("Hair.blend");
    let hat = dir.path().join("Hat.fbx");
    std::fs::write(&hair, b"h").unwrap();
    std::fs::write(&hat, b"h").unwrap();
    h.state_mut().state.add_inputs(
        Some(crate::inputs::Role::AdditionalModel),
        vec![hair.clone(), hat],
    );
    h.run_steps(2);
    h.get_all_by_label("Read files again")
        .last()
        .unwrap()
        .click_accesskit();
    h.run_steps(1);
    finish_job(&mut h);
    let hair = std::path::absolute(&hair).unwrap();
    assert_eq!(h.query_all_by_label_contains("Collections:").count(), 2);
    h.state_mut()
        .state
        .set_collection_pick(&hair, "Outfit", false);
    h.run_steps(2);
    let open = h.state().state.project.as_ref().unwrap();
    assert!(open.needs_derive);
    assert_eq!(
        open.inputs.picks(&hair),
        &[("Outfit".to_owned(), false)].into()
    );
    assert_eq!(
        open.inputs.picks(&model),
        &[("Refs".to_owned(), true)].into(),
        "the main model keeps its own pick"
    );
    snapshot(&mut h, "model-collections");
}

/// Task 072: a mesh turned Off in Meshes & variants hides what only belongs to it in the other parts, and keeps
/// every setting made for it; turning it on again shows them unchanged.
/// Statistics's meshes table lists only the meshes in the avatar; those that are Off are folded away under it
/// ("1 mesh that is Off"), shown when it is opened.
#[test]
fn validation_folds_away_the_off_meshes() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    // Hair off
    choose(&mut h, "Off", 1);
    tab(&mut h, "Statistics");
    let fold = "1 mesh that is Off";
    let open_fold = |h: &mut Harness<'_, AvipackApp>| {
        h.get(by().label(fold).role(Role::Button)).click();
        h.run_steps(2);
    };
    assert!(h.query(by().label(fold).role(Role::Button)).is_some());
    let rows = |h: &Harness<'_, AvipackApp>| h.query_all_by_label("Hair").count();
    snapshot(&mut h, "validation-off-closed");
    // Hair may be named further down (the Resonite package), not in the meshes table
    let closed = rows(&h);
    assert!(h.query_all_by_label("Body").next().is_some());
    open_fold(&mut h);
    snapshot(&mut h, "validation-off-meshes");
    assert_eq!(rows(&h), closed + 1, "shown once opened");
    open_fold(&mut h);
    assert_eq!(rows(&h), closed, "folded again");
}

#[test]
fn an_off_mesh_hides_its_setup_and_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    // settings for Body (shape keys, a toggle, its materials) and Hair (a toggle, its material)
    let mut cfg = saved_config(&h);
    for k in &mut cfg.shape_keys {
        if k.key == "Smile" {
            k.purpose = ShapeKeyPurpose::Slider(Default::default());
        }
    }
    let show = |mesh: &str| ToggleAction::Mesh {
        mesh: mesh.into(),
        on: true,
    };
    let toggle = |label: &str, actions| avipack_core::config::Toggle {
        label: label.into(),
        menu: "Outfit".into(),
        default_on: false,
        exclusive_groups: Vec::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions,
    };
    // after the guessed Jacket toggle on Body's Jacket_off
    cfg.toggles.extend([
        toggle("Body only", vec![show("Body")]),
        toggle("Hair only", vec![show("Hair")]),
        toggle("Both", vec![show("Body"), show("Hair")]),
    ]);
    cfg.textures.assignments.insert(
        "Skin".into(),
        TextureAssignment {
            none: true,
            ..Default::default()
        },
    );
    cfg.resonite
        .material_shaders
        .insert("Cloth".into(), ResoniteShader::PbsMetallic);
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    let before = saved_config(&h);

    // Body off: nothing else in the config changes
    setup(&mut h, "Meshes & variants");
    choose(&mut h, "Off", 0);
    let mut expected = before.clone();
    expected.excluded_meshes = vec!["Body".into()];
    assert_eq!(saved_config(&h), expected);

    // Shape keys: Body's are hidden, with a note
    setup(&mut h, "Shape keys");
    assert!(h.query_by_label("Body (3)").is_none());
    assert!(h.query_by_label("Body · Outfit (1)").is_none());
    // the note is short, the reason is in its ⓘ (task 073)
    assert!(h.query_by_label("4 entries hidden").is_some());
    assert!(
        h.query(
            by().label_contains("only belong to meshes that are Off")
                .role(Role::Label)
        )
        .is_some()
    );
    // Toggles: "Body only" and Body's Jacket_off and Smile are hidden; Hair's and the mixed one stay
    setup(&mut h, "Toggles");
    assert!(h.query_by_label_contains("Body only").is_none());
    // (each also names its start checkbox, "… starts on")
    assert!(h.query_all_by_label_contains("Hair only").next().is_some());
    assert!(h.query_all_by_label_contains("Both").next().is_some());
    assert!(h.query_by_label_contains("3 entries hidden").is_some());
    // Textures and the Resonite shaders: only Hair's material
    setup(&mut h, "Textures");
    assert!(h.query_by_label("Skin").is_none());
    assert!(h.query_by_label("Cloth").is_none());
    assert!(h.query_all_by_label("Hair").next().is_some());
    assert!(
        h.query_by_label_contains("no longer in the model")
            .is_none()
    );
    assert!(h.query_by_label_contains("2 entries hidden").is_some());
    setup(&mut h, "Avatar");
    assert!(h.query_by_label("Cloth").is_none());
    assert!(
        h.query_by_label_contains("no longer in the model")
            .is_none()
    );
    // the outputs leave them out: no toggle on Body only is built, Body's materials are not in use
    let cfg = saved_config(&h);
    let built: Vec<String> = cfg
        .built_toggles(Platform::Unity)
        .iter()
        .map(|t| t.id())
        .collect();
    assert_eq!(built, ["Hair only", "Both"]);
    // reading the files again changes nothing either
    read_inputs(&mut h);
    assert_eq!(saved_config(&h), expected);

    // Body on again: everything shows as it was, its start state too (Off keeps it, task 083)
    setup(&mut h, "Meshes & variants");
    choose(&mut h, "On", 0);
    assert_eq!(saved_config(&h), before);
    setup(&mut h, "Shape keys");
    assert!(h.query_by_label("Body (3)").is_some());
    assert!(h.query_by_label_contains("entries hidden").is_none());
    setup(&mut h, "Toggles");
    assert!(h.query_all_by_label_contains("Body only").next().is_some());
    setup(&mut h, "Textures");
    assert!(h.query_all_by_label("Skin").next().is_some());
}

#[test]
fn unused_files_are_closed_with_their_count() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    setup(&mut h, "Textures");
    // closed by default: the title, none of the files
    assert!(h.query_by_label("Unused files").is_some());
    assert!(h.query_by_label("Hide the unused files").is_none());
    assert!(
        h.query_by_label_contains("not used by any material")
            .is_none()
    );
    snapshot(&mut h, "unused-files-closed");
    // opened: every unused file with its note
    click(&mut h, "Show the unused files");
    let files = h.query_all_by_label("not used by any material").count();
    assert!(files > 0);
    // the unused sets are listed with them (task 160)
    let sets = by()
        .label_contains("is not used by any material")
        .role(Role::Label);
    let count = files + h.query_all(sets).count();
    assert!(
        h.query(by().label("body_2D_View.png").role(Role::Label))
            .is_some()
    );
    snapshot(&mut h, "unused-files-open");
    // and closed again, with the count in its title line
    click(&mut h, "Hide the unused files");
    assert!(
        h.query_by_label_contains("not used by any material")
            .is_none()
    );
    assert!(h.query_by_label("Show the unused files").is_some());
    assert!(
        h.query(by().label(&count.to_string()).role(Role::Label))
            .is_some(),
        "the count {count} is shown"
    );
}

#[test]
fn settings_of_a_material_no_longer_in_the_model_are_kept_unlisted() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let mut cfg = saved_config(&h);
    cfg.textures.assignments.insert(
        "Gone".into(),
        TextureAssignment {
            none: true,
            ..Default::default()
        },
    );
    cfg.resonite
        .material_shaders
        .insert("Gone".into(), ResoniteShader::PbsMetallic);
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    let before = saved_config(&h);
    for part in ["Textures", "Avatar"] {
        setup(&mut h, part);
        assert!(
            h.query_by_label_contains("no longer in the model")
                .is_none(),
            "{part} lists no stale materials"
        );
        assert!(h.query_by_label("Gone").is_none(), "{part}");
    }
    // the settings stay in the config
    assert_eq!(saved_config(&h), before);
    assert!(before.textures.assignments.contains_key("Gone"));
    assert!(before.resonite.material_shaders.contains_key("Gone"));
}

/// Task 080: a project whose materials Skin and Cloth have textures large enough for the memory to show (512 px),
/// read by the real ingest and matched by name.
fn sizes_project(dir: &Path) -> Harness<'static, AvipackApp> {
    let paths: Vec<PathBuf> = [
        "Skin_BaseColor.png",
        "Skin_Normal.png",
        "Cloth_BaseColor.png",
    ]
    .iter()
    .map(|n| {
        let p = dir.join(n);
        image::RgbImage::from_fn(512, 512, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, 90])
        })
        .save(&p)
        .unwrap();
        p
    })
    .collect();
    let mut h = derived_project(dir, &paths);
    read_inputs(&mut h);
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let d = open.derived.as_mut().unwrap();
        let ing = avipack_core::textures::ingest::ingest(&paths);
        d.texture_sets = ing.texture_sets;
        d.texture_files = ing.texture_files;
        avipack_core::textures::assign::apply(d, &Default::default());
        state.revision += 1;
    }
    h.run_steps(3);
    h
}

/// The label of the first node whose label contains `text`.
fn label_with(h: &Harness<'_, AvipackApp>, text: &str) -> String {
    h.query_by_label_contains(text)
        .and_then(|n| node_text(&n))
        .unwrap_or_else(|| panic!("nothing says {text}"))
}

/// A node's text: its label, else its value (egui gives a plain label its text as the value).
fn node_text(n: &egui_kittest::Node<'_>) -> Option<String> {
    let n = n.accesskit_node();
    n.label().or_else(|| n.value())
}

/// Every texture memory Statistics shows (one per variant box), as text.
fn validation_memory(h: &mut Harness<'_, AvipackApp>) -> Vec<String> {
    tab(h, "Statistics");
    let mb: Vec<String> = h
        .query_all(by().predicate(|n| {
            n.label()
                .or_else(|| n.value())
                .is_some_and(|l| l.starts_with('≈') && l.ends_with(" MB"))
        }))
        .filter_map(|n| node_text(&n))
        .collect();
    assert!(!mb.is_empty(), "Statistics shows the texture memory");
    mb
}

#[test]
fn texture_sizes_edit_one_row_and_many() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = sizes_project(dir.path());
    let validation_before = validation_memory(&mut h);
    setup(&mut h, "Textures");
    h.set_size(egui::vec2(1600.0, 1200.0));
    h.run_steps(2);
    // the used textures, one row each, with their size
    for file in [
        "Skin_BaseColor.png",
        "Skin_Normal.png",
        "Cloth_BaseColor.png",
    ] {
        assert_eq!(checkboxes(&h, file), 1, "{file} listed");
    }
    let totals_before = label_with(&h, "in VRChat (PC)");
    assert!(
        totals_before.starts_with("3 textures · ≈"),
        "{totals_before}"
    );
    snapshot(&mut h, "texture-sizes");

    // one row: Skin's base colour gets 256 px (the first row)
    pick_nth(&mut h, "For all (2048 px)", 0, "256 px");
    let out = saved_config(&h).textures.output;
    assert_eq!(out.max_size_per_texture.len(), 1);
    assert_eq!(out.max_size_per_texture["Skin_BaseColor.png"], 256);
    assert!(h.query_by_label("256 × 256").is_some());
    let totals_one = label_with(&h, "in VRChat (PC)");
    assert_ne!(totals_one, totals_before);

    // several rows: the normal map and Cloth's base colour, uncompressed and 1024 px together
    checkbox_nth(&mut h, "Skin_Normal.png", 0);
    checkbox_nth(&mut h, "Cloth_BaseColor.png", 0);
    assert!(h.query_by_label("2 selected:").is_some());
    pick(&mut h, "Set the compression…", "Uncompressed");
    pick(&mut h, "Set the size…", "1024 px");
    let out = saved_config(&h).textures.output;
    for file in ["Skin_Normal.png", "Cloth_BaseColor.png"] {
        assert_eq!(
            out.compression_per_texture[file],
            TextureQuality::Uncompressed
        );
        assert_eq!(out.max_size_per_texture[file], 1024);
    }
    assert!(
        !out.compression_per_texture
            .contains_key("Skin_BaseColor.png")
    );
    assert_eq!(out.max_size_per_texture["Skin_BaseColor.png"], 256);
    // uncompressed takes more memory: the totals and Statistics follow
    let totals_many = label_with(&h, "in VRChat (PC)");
    let mb = |t: &str| -> f64 {
        t.split('≈')
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    assert!(
        mb(&totals_many) > mb(&totals_one),
        "{totals_many} / {totals_one}"
    );
    let validation_after = validation_memory(&mut h);
    assert_eq!(validation_after.len(), validation_before.len());
    assert!(
        mb(&validation_after[0]) > mb(&validation_before[0]),
        "{validation_after:?} / {validation_before:?}"
    );

    // all rows back to the values for all
    setup(&mut h, "Textures");
    checkbox_nth(&mut h, "Select all", 0);
    assert!(h.query_by_label("3 selected:").is_some());
    pick(&mut h, "Set the size…", "For all (2048 px)");
    pick(&mut h, "Set the compression…", "For all (Auto)");
    let out = saved_config(&h).textures.output;
    assert!(out.max_size_per_texture.is_empty());
    assert!(out.compression_per_texture.is_empty());
    assert_eq!(label_with(&h, "in VRChat (PC)"), totals_before);
    // and the value for all moves every row
    choose(&mut h, "512", 0);
    assert_eq!(saved_config(&h).textures.output.max_size, 512);
    assert_eq!(h.query_all_by_label("512 × 512").count(), 6);
    assert_eq!(
        h.query_all(by().role(Role::ComboBox).value("For all (512 px)"))
            .count(),
        3
    );
}

/// Task 129: each row's compression shows the concrete format in parentheses (one name when both platforms agree,
/// both when they differ, only its own on a one-platform project), for all and per texture; the crunch option and
/// mass edit; an old project's legacy entries show while used and are replaced by a pick.
#[test]
fn texture_compression_shows_the_concrete_format() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = sizes_project(dir.path());
    setup(&mut h, "Textures");
    h.set_size(egui::vec2(1800.0, 1200.0));
    h.run_steps(2);
    let combo = |h: &Harness<'_, AvipackApp>, v: &str| {
        h.query_all(by().role(Role::ComboBox).value(v)).count()
    };
    // both platforms agree: one name; every row follows the value for all
    assert_eq!(
        combo(&h, "For all: Auto (DXT1 / BC1)"),
        2,
        "the base colours"
    );
    assert_eq!(
        combo(&h, "For all: Auto (DXT5nm / BC3nm)"),
        1,
        "the normal map"
    );
    // the normal map at high quality: the platforms differ
    pick(
        &mut h,
        "For all: Auto (DXT5nm / BC3nm)",
        "High quality (Unity BC5 · Resonite BC3nm)",
    );
    let out = saved_config(&h).textures.output;
    assert_eq!(
        out.compression_per_texture["Skin_Normal.png"],
        TextureQuality::HighQuality
    );
    assert_eq!(combo(&h, "High quality (Unity BC5 · Resonite BC3nm)"), 1);
    // the value for all: Small crunches, and the rows show it
    choose(&mut h, "Small", 0);
    assert_eq!(
        saved_config(&h).textures.output.compression,
        TextureQuality::Small
    );
    assert_eq!(combo(&h, "For all: Small (DXT1 / BC1 crunched)"), 2);
    choose(&mut h, "Auto", 0);
    // crunch for all
    checkbox_nth(&mut h, "Crunch for smaller downloads", 0);
    assert!(saved_config(&h).textures.output.crunch);
    assert_eq!(combo(&h, "For all: Auto (DXT1 / BC1 crunched)"), 2);
    checkbox_nth(&mut h, "Crunch for smaller downloads", 0);
    // mass edit
    checkbox_nth(&mut h, "Select all", 0);
    pick(&mut h, "Set the compression…", "Balanced");
    let out = saved_config(&h).textures.output;
    assert_eq!(out.compression_per_texture.len(), 3);
    assert!(
        out.compression_per_texture
            .values()
            .all(|q| *q == TextureQuality::Balanced)
    );
    assert_eq!(combo(&h, "Balanced (DXT1 / BC1)"), 2);
    pick(&mut h, "Set the compression…", "For all (Auto)");
    assert!(
        saved_config(&h)
            .textures
            .output
            .compression_per_texture
            .is_empty()
    );
    checkbox_nth(&mut h, "Select all", 0);
    // a Unity-only project shows only Unity's format
    checkbox_nth(&mut h, "Resonite", 0);
    assert_eq!(saved_config(&h).targets, Targets::only(Platform::Unity));
    setup(&mut h, "Textures");
    assert_eq!(combo(&h, "For all: Auto (DXT1)"), 2);
    checkbox_nth(&mut h, "Resonite", 0);
    setup(&mut h, "Textures");

    // an old project (task 080's formats): the legacy entries show while used
    {
        let state = &mut h.state_mut().state;
        let open = state.project.as_mut().unwrap();
        let cfg = open.config.as_mut().unwrap();
        cfg.textures.output =
            serde_json::from_str(r#"{"formatPerTexture": {"Skin_Normal.png": "highQuality"}}"#)
                .unwrap();
        state.revision += 1;
    }
    h.run_steps(3);
    assert!(
        h.query_by_label("Compressed (as before)").is_some(),
        "in the value for all"
    );
    assert_eq!(
        combo(
            &h,
            "High quality (as before) (Unity BC5 · Resonite automatic, crunched)"
        ),
        1
    );
    assert_eq!(
        combo(
            &h,
            "For all: Compressed (as before) (Unity DXT1 · Resonite automatic, crunched)"
        ),
        2
    );
    // picking intents replaces them, and they are no longer offered
    choose(&mut h, "Auto", 0);
    pick(
        &mut h,
        "High quality (as before) (Unity BC5 · Resonite automatic, crunched)",
        "For all: Auto (DXT5nm / BC3nm)",
    );
    let out = saved_config(&h).textures.output;
    assert!(!out.has_legacy());
    assert!(h.query_by_label("Compressed (as before)").is_none());
}

/// Task 082: Hidden on Meshes & variants keeps the mesh in the avatar and starts its toggle off, in the Base or a
/// variant; a mesh without a toggle gets one.
#[test]
fn hidden_meshes_start_their_toggle_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    let toggles = saved_config(&h).toggles.len();
    choose(&mut h, "Hidden", 1); // Hair
    let cfg = saved_config(&h);
    assert_eq!(cfg.toggles.len(), toggles + 1);
    let t = cfg.toggles.last().unwrap();
    assert_eq!(t.label, "Hair");
    assert!(!t.default_on);
    assert!(cfg.excluded_meshes.is_empty());
    // a variant shows the hair: an override on
    click(&mut h, "Add variant");
    choose(&mut h, "Visible", 1);
    let cfg = saved_config(&h);
    assert!(cfg.variants[0].toggle_defaults["Hair"]);
    // and hides the body
    choose(&mut h, "Hidden", 0);
    let cfg = saved_config(&h);
    let body = cfg.toggles.iter().find(|t| t.label == "Body").unwrap();
    assert!(body.default_on);
    assert!(!cfg.variants[0].toggle_defaults["Body"]);
}

/// Task 095: "Add toggle" in a mesh's and a shape key's right-click menu makes a toggle already set up, named after
/// it, in the top menu; once it exists the row is greyed.
#[test]
fn add_toggle_from_a_mesh_or_shape_key_menu() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    let toggles = saved_config(&h).toggles.len();
    let add = |h: &mut Harness<'_, AvipackApp>, name: &str| {
        h.get_all(by().label(name).role(Role::Label))
            .next()
            .unwrap_or_else(|| panic!("no {name}"))
            .click_secondary();
        h.run_steps(2);
    };
    let item = |h: &Harness<'_, AvipackApp>| {
        h.get(by().label("Add toggle").role(Role::MenuItem))
            .accesskit_node()
            .is_disabled()
    };

    // a mesh: shows it while on, starts on as the mesh does now
    add(&mut h, "Hair");
    assert!(!item(&h));
    h.get(by().label("Add toggle").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    let cfg = saved_config(&h);
    assert_eq!(cfg.toggles.len(), toggles + 1);
    let t = cfg.toggles.last().unwrap();
    assert_eq!(t.label, "Hair");
    assert_eq!(t.menu, "");
    assert!(t.default_on && t.saved && t.unity && t.resonite);
    assert_eq!(
        t.actions,
        [ToggleAction::Mesh {
            mesh: "Hair".into(),
            on: true
        }]
    );
    // made once: greyed, saying which toggle
    add(&mut h, "Hair");
    assert!(item(&h));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // a shape key: moved between 0 and 1, the purpose Toggle
    setup(&mut h, "Shape keys");
    click(&mut h, "Body (3)");
    add(&mut h, "Smile");
    h.get(by().label("Add toggle").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(2);
    let cfg = saved_config(&h);
    assert_eq!(cfg.toggles.len(), toggles + 2);
    let t = cfg.toggles.last().unwrap();
    assert_eq!(t.label, "Smile");
    assert_eq!(t.menu, "");
    assert!(!t.default_on);
    assert!(matches!(
        t.actions.as_slice(),
        [ToggleAction::ShapeKey { mesh, key, off_value, on_value, .. }]
            if mesh == "Body" && key == "Smile" && *off_value == 0.0 && *on_value == 1.0
    ));
    let smile = cfg.shape_keys.iter().find(|k| k.key == "Smile").unwrap();
    assert_eq!(smile.purpose, ShapeKeyPurpose::Toggle);
    add(&mut h, "Smile");
    assert!(item(&h));
}

/// Task 096: a mesh some toggles show or hide has a toggle icon after its name; a click opens the Toggles page with
/// the toggle picked (with several, a menu of them first). A mesh no toggle acts on has none.
#[test]
fn a_mesh_toggle_icon_opens_its_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let mut cfg = saved_config(&h);
    cfg.toggles.clear();
    let toggle = |label: &str, menu: &str, meshes: &[&str]| Toggle {
        label: label.into(),
        menu: menu.into(),
        default_on: true,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: meshes
            .iter()
            .map(|m| ToggleAction::Mesh {
                mesh: (*m).into(),
                on: true,
            })
            .collect(),
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    };
    cfg.toggles
        .push(toggle("Outfit", "Clothes/Tops", &["Body", "Hair"]));
    cfg.toggles.push(toggle("Hair only", "", &["Hair"]));
    h.state_mut().state.set_config(cfg);
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    let one = "Edit the toggle Outfit on the Toggles page";
    let two = "2 toggles show or hide this mesh: Outfit, Hair only. Pick one to edit it on the Toggles page";
    assert!(h.query_by_label(one).is_some());
    assert!(h.query_by_label(two).is_some());

    // one toggle: straight to it, its submenu open
    h.get(by().label(one).role(Role::Button)).click_accesskit();
    h.run_steps(3);
    assert_eq!(h.state().state.setup_tab, SetupTab::Toggles);
    assert!(row_picked(&h, "Outfit"));

    // several: a menu of them, then the one picked
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    h.get(by().label(two).role(Role::Button)).click_accesskit();
    h.run_steps(2);
    h.get(by().label("Hair only").role(Role::MenuItem))
        .click_accesskit();
    h.run_steps(3);
    assert_eq!(h.state().state.setup_tab, SetupTab::Toggles);
    assert!(row_picked(&h, "Hair only"));
    assert!(!row_picked(&h, "Outfit"));
}

/// Tasks 097, 099: a toggle's row in the toggles tree shows what it changes in grey after its name: per action the
/// mesh, shape key or material, each with its type's icon (no action count); also in its description.
#[test]
fn toggle_rows_show_what_they_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let mut cfg = saved_config(&h);
    cfg.toggles.clear();
    let toggle = |label: &str, actions: Vec<ToggleAction>| Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: true,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions,
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    };
    let mesh = |m: &str| ToggleAction::Mesh {
        mesh: m.into(),
        on: true,
    };
    cfg.toggles
        .push(toggle("Two meshes", vec![mesh("Hair"), mesh("Body")]));
    cfg.toggles.push(toggle(
        "Mixed",
        vec![
            ToggleAction::Material {
                mesh: "Body".into(),
                slot: 0,
                material: "Skin".into(),
            },
            ToggleAction::ShapeKey {
                mesh: "Body".into(),
                key: "Smile".into(),
                off_value: 0.0,
                on_value: 1.0,
                uv_discard: false,
            },
            mesh("Hair"),
        ],
    ));
    h.state_mut().state.set_config(cfg);
    setup(&mut h, "Toggles");
    h.run_steps(2);
    let description = |h: &Harness<'_, AvipackApp>, label: &str| {
        h.get(by().label(label).role(Role::Button))
            .accesskit_node()
            .description()
            .unwrap_or_default()
    };
    assert_eq!(description(&h, "Two meshes"), "Hair (mesh), Body (mesh)");
    assert_eq!(
        description(&h, "Mixed"),
        "Skin (material), Body.Smile (shape key), Hair (mesh)"
    );
    snapshot(&mut h, "toggle-kinds");
}

/// Task 098: a click on a sortable column's header sorts the table by it ascending, the next descending, the next
/// puts the rows back in the model's order.
#[test]
fn a_header_click_cycles_the_table_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    let model: Vec<String> = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .derived
        .as_ref()
        .unwrap()
        .model
        .as_ref()
        .unwrap()
        .meshes
        .iter()
        .map(|m| m.name.clone())
        .collect();
    assert!(model.len() >= 2, "{model:?}");
    // the mesh names top to bottom in the Base's table
    let order = |h: &Harness<'_, AvipackApp>| {
        let mut rows: Vec<(f64, String)> = model
            .iter()
            .map(|m| {
                let y = h
                    .get_all(by().label(m).role(Role::Label))
                    .next()
                    .unwrap_or_else(|| panic!("no {m}"))
                    .accesskit_node()
                    .bounding_box()
                    .unwrap()
                    .y0;
                (y, m.clone())
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, m)| m).collect::<Vec<_>>()
    };
    let header = |h: &mut Harness<'_, AvipackApp>, name: &str| {
        h.get_all(by().role(Role::ColumnHeader).label(name))
            .next()
            .unwrap_or_else(|| panic!("no header {name}"))
            .click_accesskit();
        h.run_steps(2);
    };
    assert_eq!(order(&h), model);
    let mut asc = model.clone();
    asc.sort_by_key(|m| m.to_lowercase());
    let desc: Vec<String> = asc.iter().rev().cloned().collect();
    header(&mut h, "Mesh");
    assert_eq!(order(&h), asc);
    header(&mut h, "Mesh");
    assert_eq!(order(&h), desc);
    header(&mut h, "Mesh");
    assert_eq!(order(&h), model);
    // by triangles, fewest first
    let mut by_tris: Vec<(u32, String)> = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .derived
        .as_ref()
        .unwrap()
        .model
        .as_ref()
        .unwrap()
        .meshes
        .iter()
        .map(|m| (m.triangles, m.name.clone()))
        .collect();
    by_tris.sort_by_key(|(t, _)| *t);
    header(&mut h, "Triangles");
    assert_eq!(
        order(&h),
        by_tris.into_iter().map(|(_, m)| m).collect::<Vec<_>>()
    );
    snapshot(&mut h, "table-sorted");
}

/// Task 083: a mesh row is On / Off, then Full / Decimated and Visible / Hidden. Off greys the other two out and
/// keeps them; Hidden and Decimated go together.
#[test]
fn mesh_rows_are_three_switches() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    // Body decimated and hidden
    choose(&mut h, "Decimated", 0);
    choose(&mut h, "Hidden", 0);
    let cfg = saved_config(&h);
    assert_eq!(cfg.decimation["Body"], Decimation { ratio: 0.5 });
    assert!(
        !cfg.toggles
            .iter()
            .find(|t| t.label == "Body")
            .unwrap()
            .default_on
    );
    // Off: both kept, both greyed out
    choose(&mut h, "Off", 0);
    let off = saved_config(&h);
    assert_eq!(off.excluded_meshes, ["Body"]);
    assert_eq!(off.decimation, cfg.decimation);
    assert_eq!(off.toggles, cfg.toggles);
    for label in ["Full", "Decimated", "Visible", "Hidden"] {
        let first = h.query_all_by_label(label).next().unwrap();
        assert!(first.accesskit_node().is_disabled(), "{label}");
    }
    // Hair is on: its switches work
    let hair = h.query_all_by_label("Hidden").nth(1).unwrap();
    assert!(!hair.accesskit_node().is_disabled());
    // On again: as before
    choose(&mut h, "On", 0);
    assert_eq!(saved_config(&h), cfg);
}
