//! Right-click menus that assign textures (doc/ui/textures.md, textures: right-click menus). A texture file, a texture set
//! or a group of them (a `.spp` or folder input), a material row or a map slot is a target: right-click it, or
//! focus it and press the menu key or Shift+F10, and a menu asks for what is missing (material, map role, file)
//! one step at a time, with "◂ Back" to the step before. Arrow keys / Tab move between the rows, Enter picks,
//! Escape closes.
//!
//! What a pick writes goes through the same functions as the Textures editor's controls
//! ([`super::textures::choose_mode`], [`super::textures::use_set`], [`super::textures::use_map`]), so the menu is
//! no second way into the data model and those controls show the result at once.

use crate::widgets::{HintExt as _, ScrollAreaExt as _};
use avipack_core::config::AvatarConfig;
use avipack_core::derived::{MaterialAssignment, TextureRole};
use eframe::egui::{self, Id, Key, Modifiers, Popup, PopupCloseBehavior, Response, SetOpenCommand};

use super::Ctx;
use super::labels::ROLES;
use super::textures::{Mode, choose_mode, file_name, role_key, use_map, use_set};
use crate::widgets;

/// What was right-clicked.
#[derive(Clone, Debug)]
pub(crate) enum Subject {
    /// A texture file. `material` and `slot`: the material and role it is shown for (a material row's map).
    File {
        path: String,
        material: Option<String>,
        slot: Option<TextureRole>,
    },
    /// A texture set.
    Set(String),
    /// The texture sets and loose files of one input (a `.spp` file or a folder).
    Group {
        sets: Vec<String>,
        files: Vec<String>,
    },
    /// A material.
    Material(String),
}

/// What the textures editor knows about textures, for the menus (made only while a menu is open).
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    /// The model's materials, in model order.
    pub materials: Vec<String>,
    /// Texture sets: name and the heading they are listed under (the `.spp` file, or "Texture files").
    pub sets: Vec<(String, String)>,
    /// Loose texture files (in no set) with the role their name suggests.
    pub files: Vec<(String, Option<TextureRole>)>,
    /// Every image: set maps and loose files, sorted.
    pub images: Vec<String>,
    /// The assignment with the user's choices (what each material uses now).
    pub used: Vec<MaterialAssignment>,
    /// The automatic assignment (what "Chosen" starts from).
    pub auto: Vec<MaterialAssignment>,
}

impl Lists {
    fn used(&self, material: &str) -> Option<&MaterialAssignment> {
        self.used.iter().find(|a| a.material == material)
    }

    fn auto(&self, material: &str) -> Option<&MaterialAssignment> {
        self.auto.iter().find(|a| a.material == material)
    }

    /// The role a file's name suggests.
    fn role_of(&self, path: &str) -> Option<TextureRole> {
        self.files
            .iter()
            .find(|(p, _)| p == path)
            .and_then(|(_, r)| *r)
    }
}

/// Something chosen in a step that needs a material next.
#[derive(Clone, Debug, PartialEq)]
enum Pending {
    Set(String),
    File(String),
}

/// The step the menu is at.
#[derive(Clone, Debug, PartialEq, Default)]
enum Step {
    #[default]
    Root,
    /// Which material `Pending` is for.
    Materials(Pending),
    /// Which role the file is for, in the material.
    Roles(String, String),
    /// Which role of the material gets a file (then [`Step::Files`]).
    MapRoles(String),
    /// Which file the material's role gets.
    Files(String, TextureRole),
}

/// What happened in a menu this frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Picked {
    /// A material's texture choice changed.
    Changed,
    /// A single map was set on this material (its maps editor can open).
    Map(String),
}

/// Per-menu memory in egui's temp data.
#[derive(Clone, Default)]
struct Memory {
    step: Step,
    /// Opened from the keyboard: anchored under the target, focus goes into the menu and back afterwards.
    keyboard: bool,
    /// Move the focus to the first row on the next frame.
    focus_first: bool,
    /// The step changed: measure the menu again (it fits its rows, not the last step's).
    resize: bool,
    open: bool,
}

/// Whether the target was asked for its menu by keyboard: the menu key or Shift+F10 while it has the focus.
fn keyboard_open(ui: &egui::Ui, target: &Response) -> bool {
    target.has_focus()
        && ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Menu) || i.consume_key(Modifiers::SHIFT, Key::F10)
        })
}

/// The narrowest a menu is; it grows for long names.
const MENU_WIDTH: f32 = 240.0;

fn popup_id(target: &Response) -> Id {
    target.id.with("texture-menu")
}

/// Whether `target`'s menu is open or asked for this frame (then [`attach`] needs the config).
pub(crate) fn active(ui: &egui::Ui, target: &Response) -> bool {
    Popup::is_id_open(ui.ctx(), popup_id(target))
        || target.secondary_clicked()
        || (target.has_focus()
            && ui.input(|i| {
                i.key_pressed(Key::Menu) || (i.modifiers.shift && i.key_pressed(Key::F10))
            }))
}

/// What every target shows: the hint on hover and as its description for screen readers, and an outline while
/// it has the keyboard focus.
pub(crate) fn decorate(ui: &mut egui::Ui, c: &Ctx, target: &Response) {
    let hint = c.tr("texture-menu-hint");
    ui.ctx().accesskit_node_builder(target.id, |b| {
        b.set_description(hint.clone());
    });
    if target.has_focus() {
        ui.painter().rect_stroke(
            target.rect,
            0.0,
            egui::Stroke::new(1.0, c.palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    target.clone().on_hover_hint(hint);
}

/// Makes `target` (it must sense clicks) a texture menu target: [`decorate`], and the menu while it is open.
/// Picks are written into `config`.
pub(crate) fn attach(
    ui: &mut egui::Ui,
    c: &Ctx,
    target: &Response,
    subject: &Subject,
    config: &mut AvatarConfig,
    lists: impl FnOnce() -> Lists,
) -> Option<Picked> {
    decorate(ui, c, target);
    let target = target.clone();
    let popup_id = popup_id(&target);
    let mem_id = popup_id.with("memory");
    let by_key = keyboard_open(ui, &target);
    let by_mouse = target.secondary_clicked();
    let mut mem: Memory = ui.data(|d| d.get_temp(mem_id)).unwrap_or_default();
    if by_key || by_mouse {
        mem = Memory {
            step: Step::Root,
            keyboard: by_key,
            focus_first: by_key,
            resize: false,
            open: true,
        };
    }
    if mem.resize {
        // The measuring frame draws nothing: run it again at once.
        ui.ctx().request_discard("texture menu step");
    }
    let mut popup = Popup::menu(&target)
        .id(popup_id)
        .open_memory((by_key || by_mouse).then_some(SetOpenCommand::Bool(true)))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(MENU_WIDTH)
        .sizing_pass(std::mem::take(&mut mem.resize));
    if !mem.keyboard {
        popup = popup.at_pointer_fixed();
    }
    let mut picked = None;
    if Popup::is_id_open(ui.ctx(), popup_id) || by_key || by_mouse {
        let lists = lists();
        popup.show(|ui| {
            ui.set_min_width(MENU_WIDTH);
            ui.spacing_mut().item_spacing.y = 1.0;
            picked = menu(ui, c, subject, &mut mem, &lists, config);
            if picked.is_some() {
                ui.close();
            }
        });
    }
    let open = Popup::is_id_open(ui.ctx(), popup_id);
    if mem.open && !open {
        // Closed (picked, Escape or a click outside): the focus goes back to the target.
        if mem.keyboard {
            target.request_focus();
        }
        mem = Memory::default();
    }
    if mem.open {
        ui.data_mut(|d| d.insert_temp(mem_id, mem));
    } else {
        ui.data_mut(|d| d.remove::<Memory>(mem_id));
    }
    picked
}

/// One menu row; returns true when picked.
fn row(
    ui: &mut egui::Ui,
    c: &Ctx,
    text: &str,
    note: Option<&str>,
    selected: bool,
    focus: &mut Option<(Id, bool)>,
) -> bool {
    let r = widgets::menu_row(ui, &c.palette, text, note, selected, None);
    // The first row, or the selected one, gets the focus when the menu opens from the keyboard.
    match focus {
        None => *focus = Some((r.id, selected)),
        Some((_, false)) if selected => *focus = Some((r.id, true)),
        _ => {}
    }
    r.clicked()
}

/// The menu's rows for the current step.
fn menu(
    ui: &mut egui::Ui,
    c: &Ctx,
    subject: &Subject,
    mem: &mut Memory,
    lists: &Lists,
    config: &mut AvatarConfig,
) -> Option<Picked> {
    let mut next = None;
    let mut picked = None;
    let mut focus: Option<(Id, bool)> = None;
    let assignments = &mut config.textures.assignments;
    if mem.step != Step::Root
        && widgets::menu_row(
            ui,
            &c.palette,
            &c.tr("texture-menu-back"),
            None,
            false,
            None,
        )
        .clicked()
    {
        next = Some(Step::Root);
    }
    // Root steps that are another step's list.
    let step = match (&mem.step, subject) {
        (
            Step::Root,
            Subject::File {
                path,
                material: None,
                ..
            },
        ) => Step::Materials(Pending::File(path.clone())),
        (Step::Root, Subject::Set(s)) => Step::Materials(Pending::Set(s.clone())),
        (s, _) => s.clone(),
    };
    egui::ScrollArea::vertical()
        .max_height(c.metrics.row_height * 16.0)
        .show_in(ui, "scroll_area", |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            match &step {
                Step::Root => match subject {
                    Subject::File {
                        path,
                        material: Some(m),
                        slot,
                    } => {
                        let file = file_name(path);
                        widgets::menu_heading(
                            ui,
                            &c.tr_args(
                                "texture-menu-file-as",
                                &[("file", file.clone()), ("material", m.clone())],
                            ),
                        );
                        if let Some(role) = roles(ui, c, lists, m, Some(path), *slot, &mut focus) {
                            use_map(assignments, lists.auto(m), m, role, path);
                            picked = Some(Picked::Map(m.clone()));
                        }
                        widgets::menu_heading(ui, &c.tr("texture-menu-more"));
                        if row(
                            ui,
                            c,
                            &c.tr("texture-menu-other-material"),
                            None,
                            false,
                            &mut focus,
                        ) {
                            next = Some(Step::Materials(Pending::File(path.clone())));
                        }
                        if let Some(role) = slot {
                            let text = c.tr_args(
                                "texture-menu-other-file",
                                &[("role", c.tr(role_key(*role)))],
                            );
                            if row(ui, c, &text, None, false, &mut focus) {
                                next = Some(Step::Files(m.clone(), *role));
                            }
                        }
                    }
                    Subject::Group { sets, files } => {
                        if !sets.is_empty() {
                            widgets::menu_heading(ui, &c.tr("texture-menu-sets"));
                        }
                        for s in sets {
                            if row(ui, c, s, None, false, &mut focus) {
                                next = Some(Step::Materials(Pending::Set(s.clone())));
                            }
                        }
                        if !files.is_empty() {
                            widgets::menu_heading(ui, &c.tr("config-texture-single-files"));
                        }
                        for f in files {
                            if row(ui, c, &file_name(f), None, false, &mut focus) {
                                next = Some(Step::Materials(Pending::File(f.clone())));
                            }
                        }
                    }
                    Subject::Material(m) => {
                        let current = assignments.get(m.as_str());
                        let mode = match current {
                            None => Mode::Automatic,
                            Some(a) if a.none => Mode::None,
                            Some(_) => Mode::Chosen,
                        };
                        let chosen_set = current
                            .filter(|a| !a.none)
                            .map(|a| a.texture_set.clone())
                            .unwrap_or_default();
                        widgets::menu_heading(ui, m);
                        for (value, key) in [
                            (Mode::Automatic, "texture-mode-automatic"),
                            (Mode::None, "texture-menu-no-textures"),
                        ] {
                            if row(ui, c, &c.tr(key), None, mode == value, &mut focus)
                                && mode != value
                            {
                                choose_mode(assignments, lists.auto(m), m, value);
                                picked = Some(Picked::Changed);
                            }
                        }
                        let mut group = None;
                        for (s, g) in &lists.sets {
                            if group != Some(g) {
                                widgets::menu_heading(ui, g);
                                group = Some(g);
                            }
                            if row(ui, c, s, None, chosen_set == *s, &mut focus) {
                                use_set(assignments, lists.auto(m), m, s);
                                picked = Some(Picked::Changed);
                            }
                        }
                        if !lists.files.is_empty() {
                            widgets::menu_heading(ui, &c.tr("config-texture-single-files"));
                        }
                        for (f, _) in &lists.files {
                            let text = format!("{}…", file_name(f));
                            if row(ui, c, &text, None, false, &mut focus) {
                                next = Some(Step::Roles(m.clone(), f.clone()));
                            }
                        }
                        widgets::menu_heading(ui, &c.tr("texture-menu-more"));
                        if row(
                            ui,
                            c,
                            &c.tr("texture-menu-set-map"),
                            None,
                            false,
                            &mut focus,
                        ) {
                            next = Some(Step::MapRoles(m.clone()));
                        }
                    }
                    // Handled as `Step::Materials` above.
                    Subject::File { .. } | Subject::Set(_) => {}
                },
                Step::Materials(pending) => {
                    let (key, name) = match pending {
                        Pending::Set(s) => ("texture-menu-use-set", s.clone()),
                        Pending::File(f) => ("texture-menu-use-file", file_name(f)),
                    };
                    widgets::menu_heading(ui, &c.tr_args(key, &[("name", name)]));
                    for m in &lists.materials {
                        let used = lists.used(m);
                        let note = used.and_then(|a| a.texture_set.clone());
                        let selected = match pending {
                            Pending::Set(s) => used.and_then(|a| a.texture_set.as_ref()) == Some(s),
                            Pending::File(f) => {
                                used.is_some_and(|a| a.maps.values().any(|p| p == f))
                            }
                        };
                        if row(ui, c, m, note.as_deref(), selected, &mut focus) {
                            match pending {
                                Pending::Set(s) => {
                                    use_set(assignments, lists.auto(m), m, s);
                                    picked = Some(Picked::Changed);
                                }
                                Pending::File(f) => next = Some(Step::Roles(m.clone(), f.clone())),
                            }
                        }
                    }
                }
                Step::Roles(m, path) => {
                    widgets::menu_heading(
                        ui,
                        &c.tr_args(
                            "texture-menu-file-as",
                            &[("file", file_name(path)), ("material", m.clone())],
                        ),
                    );
                    let slot = match subject {
                        Subject::File {
                            material: Some(sm),
                            slot,
                            ..
                        } if sm == m => *slot,
                        _ => None,
                    };
                    if let Some(role) = roles(ui, c, lists, m, Some(path), slot, &mut focus) {
                        use_map(assignments, lists.auto(m), m, role, path);
                        picked = Some(Picked::Map(m.clone()));
                    }
                }
                Step::MapRoles(m) => {
                    widgets::menu_heading(
                        ui,
                        &c.tr_args("texture-menu-which-map", &[("material", m.clone())]),
                    );
                    if let Some(role) = roles(ui, c, lists, m, None, None, &mut focus) {
                        next = Some(Step::Files(m.clone(), role));
                    }
                }
                Step::Files(m, role) => {
                    widgets::menu_heading(
                        ui,
                        &c.tr_args(
                            "texture-menu-which-file",
                            &[("material", m.clone()), ("role", c.tr(role_key(*role)))],
                        ),
                    );
                    let current = lists.used(m).and_then(|a| a.maps.get(role));
                    for img in &lists.images {
                        if row(
                            ui,
                            c,
                            &file_name(img),
                            None,
                            current == Some(img),
                            &mut focus,
                        ) {
                            use_map(assignments, lists.auto(m), m, *role, img);
                            picked = Some(Picked::Map(m.clone()));
                        }
                    }
                }
            }
        });
    if mem.focus_first
        && !ui.is_sizing_pass()
        && let Some((id, _)) = focus
    {
        ui.memory_mut(|mm| mm.request_focus(id));
        mem.focus_first = false;
    }
    if let Some(s) = next {
        // Into the next step: from the keyboard the focus moves to its first row.
        mem.focus_first = !ui.input(|i| i.pointer.any_click());
        mem.resize = true;
        mem.step = s;
    }
    picked
}

/// The map roles as rows: the file each role of `material` uses now as a note; the role `file` is shown for
/// (`slot`), else the one its name suggests, selected. Returns the picked role.
fn roles(
    ui: &mut egui::Ui,
    c: &Ctx,
    lists: &Lists,
    material: &str,
    file: Option<&String>,
    slot: Option<TextureRole>,
    focus: &mut Option<(Id, bool)>,
) -> Option<TextureRole> {
    let used = lists.used(material);
    let marked = slot.or_else(|| file.and_then(|f| lists.role_of(f)));
    let mut picked = None;
    for (role, key) in ROLES {
        let note = used.and_then(|a| a.maps.get(&role)).map(|p| file_name(p));
        if row(
            ui,
            c,
            &c.tr(key),
            note.as_deref(),
            marked == Some(role),
            focus,
        ) {
            picked = Some(role);
        }
    }
    picked
}
