//! Toggles with several targets, mesh on/off or material swaps, and their exclusive groups (doc/config.md), as a
//! menu tree (task 057, [`menu_tree`]: the top menu, submenus, and on each level its toggles and shape key toggles /
//! sliders) and the picked entry's settings: the top menu's or a submenu's name, icon and colour, or a toggle.
//! Toggles and sliders on a single shape key (often guessed by the default rules) are stored on the key; the tree
//! edits them too, and deleting one sets the key's purpose to `ignored` (task 058).
//! Keys in the tree (while no text field has the keyboard): Delete deletes the picked entry or submenu (an entry
//! after asking), F2 puts the keyboard in its name field, Escape picks the top menu; Ctrl+C / Ctrl+V / Ctrl+D copy,
//! paste and duplicate, Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y undo and redo (task 069). A right-click on a row opens a
//! menu with the same commands, and rows are dragged to move them (into and out of submenus, before and after
//! other rows). Undo covers every change made here; a change made elsewhere starts the history again.
//! Per platform the user can set up the toggles themselves, and per toggle choose the platforms it is built for
//! (doc/config.md, excluding toggles).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use avipack_core::config::{
    AvatarConfig, ListOrder, Platform, ShapeKeyPurpose, Toggle, ToggleAction, parse_rgb,
};
use eframe::egui::{self, RichText};

use super::colour::{self, FORMATS, Format};
use super::menu_tree::{self, Clip, Drop, Item, Pasted, Place, Sections, Target};
use super::{
    Ctx, Side, choice_dropdown, error_line, left_out, made_for, move_buttons, name_dropdown,
    seg_choice, shape_keys, split, unique_name,
};
use crate::widgets::{self, DropMark, Dropdown, Icon, MenuEntry, Section, TreeRowState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionKind {
    Mesh,
    ShapeKey,
    Material,
}

const ACTION_KINDS: [(ActionKind, &str); 3] = [
    (ActionKind::Mesh, "action-mesh"),
    (ActionKind::ShapeKey, "action-shape-key"),
    (ActionKind::Material, "action-material"),
];

fn action_kind(a: &ToggleAction) -> ActionKind {
    match a {
        ToggleAction::Mesh { .. } => ActionKind::Mesh,
        ToggleAction::ShapeKey { .. } => ActionKind::ShapeKey,
        ToggleAction::Material { .. } => ActionKind::Material,
    }
}

fn action_mesh(a: &ToggleAction) -> String {
    match a {
        ToggleAction::Mesh { mesh, .. }
        | ToggleAction::ShapeKey { mesh, .. }
        | ToggleAction::Material { mesh, .. } => mesh.clone(),
    }
}

/// A new action of `kind`, keeping the mesh of the one it replaces.
fn new_action(kind: ActionKind, mesh: String) -> ToggleAction {
    match kind {
        ActionKind::Mesh => ToggleAction::Mesh { mesh, on: true },
        ActionKind::ShapeKey => ToggleAction::ShapeKey {
            mesh,
            key: String::new(),
            off_value: 0.0,
            on_value: 1.0,
            uv_discard: false,
        },
        ActionKind::Material => ToggleAction::Material {
            mesh,
            slot: 0,
            material: String::new(),
        },
    }
}

/// The Fluent key of the "set up toggles myself" switch of a platform.
fn own_key(p: Platform) -> &'static str {
    match p {
        Platform::Unity => "config-own-toggles-unity",
        Platform::Resonite => "config-own-toggles-resonite",
    }
}

/// What is picked in the menu tree: the top menu, a submenu, or an entry (a toggle, or a shape key toggle /
/// slider). The level new submenus and toggles go on is the picked one (an entry's own level).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Pick {
    #[default]
    Top,
    Level(String),
    Item(Item),
}

/// The tree's state: what is picked, the closed submenus, the name typed for the picked submenu, and the entry
/// whose deletion is being asked about.
#[derive(Default)]
pub struct State {
    picked: Pick,
    closed: HashSet<String>,
    /// (submenu path, name typed): applied on Enter, when the field loses the keyboard, or by Rename.
    rename: Option<(String, String)>,
    /// The entry the "Delete …?" question is about, and whether its Delete button has had the keyboard yet.
    confirm: Option<(Item, bool)>,
    /// F2 was pressed: the picked entry's name field takes the keyboard on the next frame it is drawn.
    focus_name: bool,
    /// A text field had the keyboard at the end of the last frame. egui drops the focus on Escape before the
    /// frame starts, so this is how that Escape is known to have only left the field.
    typing: bool,
    /// What Copy took (also on the system clipboard as text, [`Clip::to_text`]).
    clip: Option<Clip>,
    /// The edit history (task 069): configs before each change made here, and the ones undone.
    undo: Vec<AvatarConfig>,
    redo: Vec<AvatarConfig>,
    /// The config as this part left it last frame; another one means it was changed elsewhere.
    last: Option<AvatarConfig>,
    /// What the last recorded change was made with (one field typed in, one drag): later changes with it are the
    /// same undo step.
    group: Option<Group>,
    /// The row being dragged.
    drag: Option<Pick>,
    /// Where it would land as last seen (used when the pointer has left the window as it is let go).
    drop_hint: Option<Drop>,
    /// The colour field's format (not saved: HEX again on the next start).
    colour_format: Format,
}

/// What a run of changes is made with, so that it is undone as one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// Typing in the text field with this id.
    Field(egui::Id),
    /// A pointer held down (a slider or a choice dragged).
    Pointer,
}

/// The most undo steps kept.
const UNDO_STEPS: usize = 200;

/// A change to the tree, made after drawing.
enum Act {
    Pick(Pick),
    Open(String, bool),
    AddToggle,
    AddSubmenu,
    /// Ask before deleting a toggle, shape key toggle or slider (their settings are lost; there is no undo).
    AskDelete(Item),
    DeleteToggle(usize),
    /// A shape key toggle or slider deleted: its key becomes `ignored`, which no re-derive changes.
    DeleteKey(usize),
    DeleteLevel(String),
    MoveLevel(String, String),
    SetLevel(Item, String),
    /// Delete the picked entry (asks) or submenu.
    Delete,
    Copy,
    /// Paste what was copied (this clip from the system clipboard, else the one copied here).
    Paste(Option<Clip>),
    Duplicate,
    Undo,
    Redo,
    /// A row started being dragged.
    Drag(Pick),
    /// The dragged row was let go here (nowhere it can go: nothing changes).
    Drop(Pick, Option<Drop>),
}

impl State {
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        // A text field that had the keyboard before this frame keeps its keys (Escape there only leaves the field).
        let typing = std::mem::take(&mut self.typing) || ui.ctx().egui_wants_keyboard_input();
        // Changed elsewhere (another part, reading the files, another project): the history no longer fits it.
        if self.last.as_ref().is_some_and(|l| l != config) {
            self.undo.clear();
            self.redo.clear();
            self.group = None;
            self.last = Some(config.clone());
        }
        // Per platform: the user sets up all toggles there.
        ui.horizontal_wrapped(|ui| {
            for p in c.targets.platforms() {
                let mut own = config.own_toggles.get(p);
                if widgets::checkbox(ui, &mut own, c.tr(own_key(p))).changed() {
                    config.own_toggles.set(p, own);
                }
            }
            widgets::tip(ui, c.tr("config-own-toggles-hint"));
        });
        c.gap(ui);
        // Meshes and clones can be turned on and off; not those that are Off in Meshes & variants (task 072).
        let mut meshes = c.mesh_names();
        meshes.extend(config.clones.iter().map(|k| k.name.clone()));
        meshes.retain(|m| !c.mesh_off(m));
        let materials = c.shown_material_names();
        let groups: BTreeSet<String> = config
            .toggles
            .iter()
            .map(|t| t.exclusive_group.clone())
            .filter(|g| !g.is_empty())
            .collect();
        let labels: Vec<String> = config.toggles.iter().map(|t| t.label.clone()).collect();
        let sections = Sections::of(c.model());
        let levels = menu_tree::levels(config, &sections);
        // Entries that only act on meshes that are Off are hidden, their settings kept (task 072).
        let (all_items, hidden): (Vec<Item>, Vec<Item>) = menu_tree::items(config)
            .into_iter()
            .partition(|i| !menu_tree::item_off(config, *i));
        let shown_levels = menu_tree::shown_levels(config, &sections);
        // A pick that is gone (deleted, renamed elsewhere) falls back to the top.
        let valid = match &self.picked {
            Pick::Top => true,
            Pick::Level(p) => levels.contains(p),
            Pick::Item(i) => all_items.contains(i),
        };
        if !valid {
            self.picked = Pick::Top;
        }
        let level = match &self.picked {
            Pick::Top => String::new(),
            Pick::Level(p) => p.clone(),
            Pick::Item(i) => menu_tree::item_path(config, &sections, *i),
        };
        if self
            .rename
            .as_ref()
            .is_none_or(|(p, _)| Pick::Level(p.clone()) != self.picked)
        {
            self.rename = match &self.picked {
                Pick::Level(p) => Some((p.clone(), menu_tree::name(p).to_owned())),
                _ => None,
            };
        }

        // The entries per level: toggles in the user's order, then shape key toggles and sliders.
        let order = ListOrder::resolve(&config.list_order.toggles, config.toggles.len());
        let mut on_level: HashMap<String, Vec<Item>> = HashMap::new();
        for item in order
            .iter()
            .map(|i| Item::Toggle(*i))
            .filter(|i| all_items.contains(i))
            .chain(
                all_items
                    .iter()
                    .copied()
                    .filter(|i| matches!(i, Item::Key(_))),
            )
        {
            on_level
                .entry(menu_tree::item_path(config, &sections, item))
                .or_default()
                .push(item);
        }
        let top_name = top_name(c, config);

        let mut acts = Vec::new();
        split(ui, c, |ui, side| match side {
            Side::List => {
                let ctx = TreeCtx {
                    c,
                    config,
                    on_level: &on_level,
                    levels: &shown_levels,
                    picked: &self.picked,
                    closed: &self.closed,
                    dragged: self.drag.as_ref(),
                    can_paste: self.clip.is_some(),
                    rows: Default::default(),
                };
                ctx.tree(ui, &top_name, &mut acts);
                c.hidden_note(ui, hidden.len());
                if let Some(drag) = &self.drag {
                    ctx.drop_ui(ui, &sections, drag, &mut self.drop_hint, &mut acts);
                }
                ui.horizontal_wrapped(|ui| {
                    if widgets::link(ui, true, c.tr("config-toggle-add")).clicked() {
                        acts.push(Act::AddToggle);
                    }
                    if widgets::link(ui, true, c.tr("config-menu-new-submenu")).clicked() {
                        acts.push(Act::AddSubmenu);
                    }
                })
                .response
                .on_hover_text(c.tr_args(
                    "config-menu-add-where",
                    &[("level", level_text(c, &top_name, &level))],
                ));
                if let Pick::Item(Item::Toggle(i)) = self.picked
                    && config.toggles.len() > 1
                {
                    widgets::rule(ui);
                    let can = menu_tree::can_shift(config, &sections, i);
                    if let Some(down) = move_buttons(ui, c, can) {
                        menu_tree::shift_in_level(config, &sections, i, down);
                    }
                }
            }
            Side::Detail => match self.picked.clone() {
                Pick::Top => top_ui(ui, c, config, &mut self.focus_name, &mut self.colour_format),
                Pick::Level(path) => {
                    let draft = &mut self.rename.get_or_insert_with(Default::default).1;
                    level_ui(
                        ui,
                        c,
                        config,
                        (&levels, &top_name),
                        &path,
                        draft,
                        (&mut self.focus_name, &mut self.colour_format),
                        &mut acts,
                    );
                }
                Pick::Item(Item::Toggle(i)) => {
                    let mut at = level.clone();
                    if toggle_ui(
                        ui,
                        c,
                        &mut config.toggles[i],
                        &groups,
                        &labels,
                        &meshes,
                        &materials,
                        (&levels, &top_name, &mut at),
                        &mut self.focus_name,
                    ) {
                        acts.push(Act::AskDelete(Item::Toggle(i)));
                    }
                    if at != level {
                        acts.push(Act::SetLevel(Item::Toggle(i), at));
                    }
                }
                Pick::Item(Item::Key(i)) => {
                    let mut at = level.clone();
                    let pick = (&levels[..], top_name.as_str(), &mut at);
                    if key_ui(ui, c, config, i, pick, &mut self.focus_name) {
                        acts.push(Act::AskDelete(Item::Key(i)));
                    }
                    if at != level {
                        acts.push(Act::SetLevel(Item::Key(i), at));
                    }
                }
            },
        });
        // A renamed toggle keeps its start states in the variants (they refer to it by label).
        for (old, t) in labels.iter().zip(&config.toggles) {
            if *old != t.label && !labels.contains(&t.label) {
                for v in &mut config.variants {
                    if let Some(on) = v.toggle_defaults.remove(old) {
                        v.toggle_defaults.insert(t.label.clone(), on);
                    }
                }
            }
        }
        if !typing {
            self.keys(ui, &mut acts);
        }
        self.confirm_ui(ui, c, config, &all_items, &mut acts);
        let mut restored = false;
        for act in acts {
            restored |= matches!(act, Act::Undo | Act::Redo);
            self.apply(act, ui.ctx(), c, config, &sections, &level);
        }
        self.typing = ui.ctx().egui_wants_keyboard_input();
        self.record(ui, config, restored);
    }

    /// Keeps the config before a change made this frame as an undo step; changes while typing in one field or
    /// holding the pointer down join the step they started.
    fn record(&mut self, ui: &egui::Ui, config: &AvatarConfig, restored: bool) {
        let ctx = ui.ctx();
        let now = if ctx.input(|i| i.pointer.any_down()) {
            Some(Group::Pointer)
        } else if ctx.egui_wants_keyboard_input() {
            ctx.memory(|m| m.focused()).map(Group::Field)
        } else {
            None
        };
        let changed = self.last.as_ref().is_some_and(|l| l != config);
        if changed && !restored {
            if now.is_none() || self.group != now {
                if let Some(before) = self.last.take() {
                    self.undo.push(before);
                    if self.undo.len() > UNDO_STEPS {
                        self.undo.remove(0);
                    }
                }
                self.redo.clear();
            }
            self.group = now;
        } else if restored || self.group != now {
            self.group = None;
        }
        self.last = Some(config.clone());
    }

    /// Where a paste goes: into the picked submenu or the top menu, or right after the picked entry.
    fn paste_place(&self, config: &AvatarConfig, sections: &Sections) -> Place {
        match &self.picked {
            Pick::Top => Place::default(),
            Pick::Level(p) => Place {
                level: p.clone(),
                ..Default::default()
            },
            Pick::Item(item) => Place {
                level: menu_tree::item_path(config, sections, *item),
                after: match item {
                    Item::Toggle(i) => Some(*i),
                    Item::Key(_) => None,
                },
                after_level: None,
            },
        }
    }

    /// What Copy takes from the picked row (nothing for the top menu or a slider).
    fn copy_picked(&self, config: &AvatarConfig, sections: &Sections) -> Option<Clip> {
        match &self.picked {
            Pick::Top => None,
            Pick::Level(p) => menu_tree::copy_level(config, sections, p),
            Pick::Item(i) => menu_tree::copy_item(config, *i),
        }
    }

    /// The tree's keys, while nothing else wants them (a text field, an open dropdown, the question).
    fn keys(&mut self, ui: &egui::Ui, acts: &mut Vec<Act>) {
        let ctx = ui.ctx();
        if self.confirm.is_some()
            || !ui.is_enabled()
            || ctx.egui_wants_keyboard_input()
            || egui::Popup::is_any_open(ctx)
        {
            return;
        }
        let none = egui::Modifiers::NONE;
        let cmd = egui::Modifiers::COMMAND;
        let cmd_shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        let (delete, rename, escape) = ui.input_mut(|i| {
            (
                i.consume_key(none, egui::Key::Delete),
                i.consume_key(none, egui::Key::F2),
                i.consume_key(none, egui::Key::Escape),
            )
        });
        // Ctrl+C / Ctrl+V arrive as Copy / Paste events from the window (the paste with the clipboard's text),
        // as plain keys from elsewhere (the tests).
        let (copy, paste, duplicate, undo, redo) = ui.input_mut(|i| {
            let copy_event = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            let pasted = i.events.iter().find_map(|e| match e {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            });
            i.events
                .retain(|e| !matches!(e, egui::Event::Copy | egui::Event::Paste(_)));
            let copy = i.consume_key(cmd, egui::Key::C) || copy_event;
            let paste = if i.consume_key(cmd, egui::Key::V) {
                Some(None)
            } else {
                pasted.map(|t| Clip::from_text(&t))
            };
            let duplicate = i.consume_key(cmd, egui::Key::D);
            // Ctrl+Shift+Z before Ctrl+Z: the plain one also matches with Shift held.
            let redo = i.consume_key(cmd_shift, egui::Key::Z) || i.consume_key(cmd, egui::Key::Y);
            let undo = i.consume_key(cmd, egui::Key::Z);
            (copy, paste, duplicate, undo, redo)
        });
        if delete {
            acts.push(Act::Delete);
        }
        if rename {
            self.focus_name = true;
        }
        if escape {
            acts.push(Act::Pick(Pick::Top));
        }
        if copy {
            acts.push(Act::Copy);
        }
        if let Some(clip) = paste {
            acts.push(Act::Paste(clip));
        }
        if duplicate {
            acts.push(Act::Duplicate);
        }
        if undo {
            acts.push(Act::Undo);
        }
        if redo {
            acts.push(Act::Redo);
        }
    }

    /// "Delete …?" over the window for the entry in `confirm`: Delete (has the keyboard, so Enter answers it) or
    /// Cancel; Escape or a click outside cancels.
    fn confirm_ui(
        &mut self,
        ui: &egui::Ui,
        c: &Ctx,
        config: &AvatarConfig,
        all_items: &[Item],
        acts: &mut Vec<Act>,
    ) {
        let Some((item, focused)) = self.confirm else {
            return;
        };
        if !all_items.contains(&item) {
            self.confirm = None;
            return;
        }
        let (name, text) = match item {
            Item::Toggle(i) => (
                config.toggles[i].label.clone(),
                c.tr("config-toggle-delete-text"),
            ),
            Item::Key(i) => {
                let k = &config.shape_keys[i];
                let name = match &k.purpose {
                    ShapeKeyPurpose::Toggle(t) => {
                        label_or(&t.label, shape_keys::auto_label(&k.key))
                    }
                    ShapeKeyPurpose::Slider(s) => label_or(&s.label, &k.key),
                    _ => k.key.clone(),
                };
                let text = c.tr_args("config-key-delete-text", &[("key", k.key.clone())]);
                (name, text)
            }
        };
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("toggle-delete"))
            .frame(
                egui::Frame::window(ui.style())
                    .corner_radius(0.0)
                    .stroke(egui::Stroke::new(1.0, c.palette.line)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_max_width(c.metrics.dialog_width);
                ui.label(
                    RichText::new(c.tr_args("config-toggle-delete-title", &[("name", name)]))
                        .strong(),
                );
                ui.add_space(c.metrics.section_gap / 2.0);
                ui.label(text);
                ui.add_space(c.metrics.section_gap);
                ui.horizontal(|ui| {
                    let yes = widgets::danger(ui, c.tr("config-toggle-delete-ok"));
                    if !focused {
                        yes.request_focus();
                    }
                    if yes.clicked() {
                        answer = Some(true);
                    }
                    if widgets::button(ui, c.tr("dialog-cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if modal.should_close() && answer.is_none() {
            answer = Some(false);
        }
        match answer {
            None => self.confirm = Some((item, true)),
            Some(yes) => {
                self.confirm = None;
                if yes {
                    acts.push(match item {
                        Item::Toggle(i) => Act::DeleteToggle(i),
                        Item::Key(i) => Act::DeleteKey(i),
                    });
                }
            }
        }
    }

    fn apply(
        &mut self,
        act: Act,
        ctx: &egui::Context,
        c: &Ctx,
        config: &mut AvatarConfig,
        sections: &Sections,
        level: &str,
    ) {
        match act {
            Act::Pick(p) => self.picked = p,
            Act::Delete => match &self.picked {
                Pick::Top => {}
                Pick::Level(path) => {
                    let path = path.clone();
                    self.apply(Act::DeleteLevel(path), ctx, c, config, sections, level);
                }
                Pick::Item(item) => self.confirm = Some((*item, false)),
            },
            Act::Copy => {
                if let Some(clip) = self.copy_picked(config, sections) {
                    ctx.copy_text(clip.to_text());
                    self.clip = Some(clip);
                }
            }
            Act::Paste(from_clipboard) => {
                let Some(clip) = from_clipboard.or_else(|| self.clip.clone()) else {
                    return;
                };
                let place = self.paste_place(config, sections);
                let pasted = menu_tree::paste(config, sections, &clip, &place);
                self.picked_pasted(pasted, &place.level);
            }
            Act::Duplicate => {
                let Some(clip) = self.copy_picked(config, sections) else {
                    return;
                };
                let place = match &self.picked {
                    Pick::Level(p) => Place {
                        level: menu_tree::parent(p),
                        after: None,
                        after_level: Some(p.clone()),
                    },
                    _ => self.paste_place(config, sections),
                };
                let pasted = menu_tree::paste(config, sections, &clip, &place);
                self.picked_pasted(pasted, &place.level);
            }
            Act::Undo => {
                if let Some(before) = self.undo.pop() {
                    self.redo.push(std::mem::replace(config, before));
                }
            }
            Act::Redo => {
                if let Some(after) = self.redo.pop() {
                    self.undo.push(std::mem::replace(config, after));
                }
            }
            Act::Drag(p) => {
                self.drag = Some(p);
                self.drop_hint = None;
            }
            Act::Drop(dragged, drop) => {
                self.drag = None;
                let Some(drop) = drop else {
                    return;
                };
                match dragged {
                    Pick::Item(item) => {
                        if menu_tree::drop_item(config, sections, item, &drop) {
                            let at = menu_tree::item_path(config, sections, item);
                            self.open_to(&at);
                            self.picked = Pick::Item(item);
                        }
                    }
                    Pick::Level(path) => {
                        if let Some(new) = menu_tree::drop_level_at(config, sections, &path, &drop)
                        {
                            self.open_to(&menu_tree::parent(&new));
                            self.closed = std::mem::take(&mut self.closed)
                                .into_iter()
                                .map(|p| match menu_tree::is_within(&p, &path) {
                                    true => menu_tree::join(
                                        &new,
                                        p.strip_prefix(&path).unwrap_or_default(),
                                    ),
                                    false => p,
                                })
                                .collect();
                            self.picked = Pick::Level(new);
                        }
                    }
                    Pick::Top => {}
                }
            }
            Act::Open(path, open) => {
                if open {
                    self.closed.remove(&path);
                } else {
                    self.closed.insert(path);
                }
            }
            Act::AddToggle => {
                let label = unique_name(&c.tr("config-toggle-default-label"), |n| {
                    config.toggles.iter().any(|t| t.label == n)
                });
                config.toggles.push(Toggle {
                    label,
                    menu: level.to_owned(),
                    default_on: false,
                    exclusive_group: String::new(),
                    saved: true,
                    unity: true,
                    resonite: true,
                    actions: Vec::new(),
                });
                self.open_to(level);
                self.picked = Pick::Item(Item::Toggle(config.toggles.len() - 1));
            }
            Act::AddSubmenu => {
                let path = menu_tree::add_submenu(
                    config,
                    sections,
                    level,
                    &c.tr("config-menu-submenu-default"),
                );
                self.open_to(level);
                self.picked = Pick::Level(path);
            }
            Act::AskDelete(item) => self.confirm = Some((item, false)),
            Act::DeleteToggle(i) => {
                if i < config.toggles.len() {
                    config.toggles.remove(i);
                    ListOrder::removed(&mut config.list_order.toggles, i);
                }
                self.pick_level(level);
            }
            Act::DeleteKey(i) => {
                if let Some(k) = config.shape_keys.get_mut(i) {
                    k.purpose = ShapeKeyPurpose::Ignored;
                }
                self.pick_level(level);
            }
            Act::DeleteLevel(path) => {
                menu_tree::delete_level(config, sections, &path);
                let up = menu_tree::parent(&path);
                self.picked = if up.is_empty() {
                    Pick::Top
                } else {
                    Pick::Level(up)
                };
            }
            Act::MoveLevel(old, new) => {
                menu_tree::move_level(config, sections, &old, &new);
                let new = menu_tree::norm(&new);
                // Closed submenus inside it stay closed under the new name.
                self.closed = std::mem::take(&mut self.closed)
                    .into_iter()
                    .map(|p| match p.strip_prefix(&old) {
                        Some(rest) if p == old || rest.starts_with('/') => {
                            menu_tree::join(&new, rest)
                        }
                        _ => p,
                    })
                    .collect();
                self.open_to(&menu_tree::parent(&new));
                // A name applied because the user clicked another row keeps that row picked.
                if self.picked == Pick::Level(old) {
                    self.picked = Pick::Level(new);
                }
                self.rename = None;
            }
            Act::SetLevel(item, path) => {
                menu_tree::set_item_path(config, sections, item, &path);
                self.open_to(&path);
            }
        }
    }

    /// Picks what a paste or duplicate made, with its level open.
    fn picked_pasted(&mut self, pasted: Option<Pasted>, level: &str) {
        self.open_to(level);
        match pasted {
            Some(Pasted::Item(i)) => self.picked = Pick::Item(i),
            Some(Pasted::Level(p)) => self.picked = Pick::Level(p),
            None => {}
        }
    }

    /// Picks the level `path` (the top when empty), as after deleting an entry on it.
    fn pick_level(&mut self, path: &str) {
        self.picked = if path.is_empty() {
            Pick::Top
        } else {
            Pick::Level(path.to_owned())
        };
    }

    /// Opens `path` and every submenu above it.
    fn open_to(&mut self, path: &str) {
        self.closed.retain(|c| !menu_tree::is_within(path, c));
    }
}

/// The top menu's name as shown: the one set, else the avatar's name.
fn top_name(c: &Ctx, config: &AvatarConfig) -> String {
    let t = config.menu.top.label.trim();
    if !t.is_empty() {
        t.to_owned()
    } else {
        avatar_name(c, config)
    }
}

/// The avatar's name (the top menu's default name).
fn avatar_name(c: &Ctx, config: &AvatarConfig) -> String {
    if config.name.trim().is_empty() {
        c.project_name.clone()
    } else {
        config.name.clone()
    }
}

/// A level as the level dropdown and hints name it: the top menu's name, or the path as `a / b`.
fn level_text(c: &Ctx, top_name: &str, path: &str) -> String {
    if path.is_empty() {
        c.tr_args("config-menu-top-level", &[("name", top_name.to_owned())])
    } else {
        path.replace('/', " / ")
    }
}

/// What the tree on the left reads.
struct TreeCtx<'a, 'c> {
    c: &'a Ctx<'c>,
    config: &'a AvatarConfig,
    on_level: &'a HashMap<String, Vec<Item>>,
    levels: &'a [String],
    picked: &'a Pick,
    closed: &'a HashSet<String>,
    /// The row being dragged.
    dragged: Option<&'a Pick>,
    /// Something was copied.
    can_paste: bool,
    /// Every row drawn, for finding where a dragged row is dropped.
    rows: std::cell::RefCell<Vec<(egui::Rect, Pick)>>,
}

impl TreeCtx<'_, '_> {
    /// Indent per level of the tree.
    const INDENT: f32 = 12.0;

    /// The top menu, its entries, then each submenu with its entries (parents before children), skipping what a
    /// closed submenu holds.
    fn tree(&self, ui: &mut egui::Ui, top_name: &str, acts: &mut Vec<Act>) {
        self.level_row(ui, "", top_name, acts);
        self.entries(ui, "", acts);
        for path in self.levels {
            let hidden = self
                .closed
                .iter()
                .any(|c| c != path && menu_tree::is_within(path, c));
            if hidden {
                continue;
            }
            self.level_row(ui, path, menu_tree::name(path), acts);
            if !self.closed.contains(path) {
                self.entries(ui, path, acts);
            }
        }
    }

    fn level_row(&self, ui: &mut egui::Ui, path: &str, text: &str, acts: &mut Vec<Act>) {
        let c = self.c;
        let children = menu_tree::children(self.levels, path).len();
        let entries = self.on_level.get(path).map_or(0, Vec::len);
        let note = if path.is_empty() {
            c.tr("config-menu-top-note")
        } else {
            String::new()
        };
        let pick = if path.is_empty() {
            Pick::Top
        } else {
            Pick::Level(path.to_owned())
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(Self::INDENT * menu_tree::depth(path).saturating_sub(1) as f32);
            if path.is_empty() {
                // The top is always open.
            } else if children + entries > 0 {
                let open = !self.closed.contains(path);
                let name = [("name", text.to_owned())];
                let label = if open {
                    c.tr_args("config-menu-close", &name)
                } else {
                    c.tr_args("config-menu-open", &name)
                };
                if widgets::chevron(ui, open, &label).clicked() {
                    acts.push(Act::Open(path.to_owned(), !open));
                }
            } else {
                ui.add_space(14.0);
            }
            let r = ui
                .push_id(("level", path), |ui| {
                    widgets::tree_row(
                        ui,
                        Icon::Folder,
                        text,
                        Some(children + entries),
                        &note,
                        self.row_state(&pick),
                    )
                })
                .inner;
            self.row_events(&r, pick, acts);
        });
    }

    fn entries(&self, ui: &mut egui::Ui, path: &str, acts: &mut Vec<Act>) {
        let c = self.c;
        for &item in self.on_level.get(path).into_iter().flatten() {
            let (salt, icon, text, note) = match item {
                Item::Toggle(i) => {
                    let t = &self.config.toggles[i];
                    let note = c.tr_count("config-toggle-actions", t.actions.len());
                    (("toggle", i), Icon::Toggle, t.label.clone(), note)
                }
                Item::Key(i) => {
                    let k = &self.config.shape_keys[i];
                    let (icon, label, what) = match &k.purpose {
                        ShapeKeyPurpose::Toggle(t) => (
                            Icon::ShapeKey,
                            label_or(&t.label, shape_keys::auto_label(&k.key)),
                            "config-menu-key-toggle",
                        ),
                        ShapeKeyPurpose::Slider(s) => {
                            (Icon::Slider, label_or(&s.label, &k.key), "purpose-slider")
                        }
                        _ => continue,
                    };
                    (("key", i), icon, label, c.tr(what).to_lowercase())
                }
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(Self::INDENT * menu_tree::depth(path) as f32 + 14.0);
                let pick = Pick::Item(item);
                let r = ui
                    .push_id(salt, |ui| {
                        widgets::tree_row(ui, icon, &text, None, &note, self.row_state(&pick))
                    })
                    .inner;
                self.row_events(&r, pick, acts);
            });
        }
    }

    fn row_state(&self, pick: &Pick) -> TreeRowState {
        TreeRowState {
            current: self.picked == pick,
            dragged: self.dragged == Some(pick),
        }
    }

    /// A row's click (pick), right-click (pick and the menu) and drag; notes where it is for dropping.
    fn row_events(&self, r: &egui::Response, pick: Pick, acts: &mut Vec<Act>) {
        self.rows.borrow_mut().push((r.rect, pick.clone()));
        if r.clicked() || r.secondary_clicked() {
            acts.push(Act::Pick(pick.clone()));
        }
        if r.drag_started() && pick != Pick::Top {
            acts.push(Act::Drag(pick.clone()));
        }
        r.context_menu(|ui| {
            if let Some(act) = self.row_menu(ui, &pick) {
                acts.push(act);
                ui.close();
            }
        });
    }

    /// The right-click menu of a row: Copy, Paste, Duplicate, Delete, then New submenu and Add toggle. The row is
    /// picked by the right-click, so every command acts on it as its key does.
    fn row_menu(&self, ui: &mut egui::Ui, pick: &Pick) -> Option<Act> {
        let c = self.c;
        ui.set_min_width(220.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        let key = |m: egui::Modifiers, k: egui::Key| {
            ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(m, k))
        };
        let cmd = egui::Modifiers::COMMAND;
        let why_not = match pick {
            Pick::Top => Some(c.tr("config-menu-cmd-top")),
            Pick::Item(i) if !menu_tree::can_copy(self.config, *i) => {
                Some(c.tr("config-menu-cmd-slider"))
            }
            _ => None,
        };
        let nothing = (!self.can_paste).then(|| c.tr("config-menu-cmd-nothing-copied"));
        let top = (*pick == Pick::Top).then(|| c.tr("config-menu-cmd-top"));
        let rows: [(Icon, &str, String, Option<String>, Act); 4] = [
            (
                Icon::Copy,
                "config-menu-cmd-copy",
                key(cmd, egui::Key::C),
                why_not.clone(),
                Act::Copy,
            ),
            (
                Icon::Paste,
                "config-menu-cmd-paste",
                key(cmd, egui::Key::V),
                nothing,
                Act::Paste(None),
            ),
            (
                Icon::Duplicate,
                "config-menu-cmd-duplicate",
                key(cmd, egui::Key::D),
                why_not,
                Act::Duplicate,
            ),
            (
                Icon::Delete,
                "config-delete",
                key(egui::Modifiers::NONE, egui::Key::Delete),
                top,
                Act::Delete,
            ),
        ];
        let mut out = None;
        for (icon, text, keys, disabled, act) in rows {
            if widgets::command_row(ui, icon, &c.tr(text), &keys, disabled.as_deref()).clicked() {
                out = Some(act);
            }
        }
        widgets::rule(ui);
        if widgets::command_row(
            ui,
            Icon::AddFolder,
            &c.tr("config-menu-new-submenu"),
            "",
            None,
        )
        .clicked()
        {
            out = Some(Act::AddSubmenu);
        }
        if widgets::command_row(ui, Icon::AddToggle, &c.tr("config-toggle-add"), "", None).clicked()
        {
            out = Some(Act::AddToggle);
        }
        out
    }

    /// While a row is dragged: where it would land under the pointer (shown), and the drop when it is let go.
    fn drop_ui(
        &self,
        ui: &egui::Ui,
        sections: &Sections,
        dragged: &Pick,
        hint: &mut Option<Drop>,
        acts: &mut Vec<Act>,
    ) {
        let found = match ui.ctx().pointer_latest_pos() {
            Some(p) => self.drop_at(p, sections, dragged),
            None => None,
        };
        if ui.ctx().pointer_latest_pos().is_some() {
            *hint = found.as_ref().map(|f| f.0.clone());
        }
        let text = match dragged {
            Pick::Item(Item::Toggle(i)) => self.config.toggles.get(*i).map(|t| t.label.clone()),
            Pick::Item(Item::Key(i)) => self.config.shape_keys.get(*i).map(|k| k.key.clone()),
            Pick::Level(p) => Some(menu_tree::name(p).to_owned()),
            Pick::Top => None,
        };
        widgets::paint_drop(ui, found.as_ref().map(|f| f.1), &text.unwrap_or_default());
        if !ui.input(|i| i.pointer.any_down()) {
            acts.push(Act::Drop(dragged.clone(), hint.take()));
        }
    }

    /// The drop under pointer position `p`, and how to show it: on the top menu's row into it; on a submenu's
    /// row before it (its upper third) or into it; on an entry's row before or after it (by half).
    fn drop_at(
        &self,
        p: egui::Pos2,
        sections: &Sections,
        dragged: &Pick,
    ) -> Option<(Drop, DropMark)> {
        let rows = self.rows.borrow();
        let (rect, row) = rows.iter().find(|(r, _)| {
            p.y >= r.top() && p.y < r.bottom() && p.x >= r.left() - 40.0 && p.x <= r.right()
        })?;
        let frac = (p.y - rect.top()) / rect.height().max(1.0);
        let line = |y: f32| DropMark::Line {
            y,
            left: rect.left(),
            right: rect.right(),
        };
        let (drop, mark) = match row {
            Pick::Top => (Drop::Into(String::new()), DropMark::Into(*rect)),
            Pick::Level(l) if frac < 0.3 => {
                (Drop::Before(Target::Level(l.clone())), line(rect.top()))
            }
            Pick::Level(l) => (Drop::Into(l.clone()), DropMark::Into(*rect)),
            Pick::Item(i) if frac < 0.5 => (Drop::Before(Target::Item(*i)), line(rect.top())),
            Pick::Item(i) => (Drop::After(Target::Item(*i)), line(rect.bottom())),
        };
        let ok = match dragged {
            Pick::Level(path) => menu_tree::can_drop_level(self.config, sections, path, &drop),
            Pick::Item(_) => row != dragged,
            Pick::Top => false,
        };
        ok.then_some((drop, mark))
    }
}

/// `label`, or `default` when it is empty.
fn label_or(label: &str, default: &str) -> String {
    if label.trim().is_empty() {
        default.to_owned()
    } else {
        label.to_owned()
    }
}

/// The level dropdown: the top and every submenu (as `a / b`). Changes `current` to the one picked.
fn level_dropdown(ui: &mut egui::Ui, c: &Ctx, (levels, top_name, current): LevelPick<'_>) {
    let entries: Vec<MenuEntry<String>> = std::iter::once(String::new())
        .chain(levels.iter().cloned())
        .map(|p| {
            let text = level_text(c, top_name, &p);
            MenuEntry::item(p, text)
        })
        .collect();
    Dropdown::new("level", level_text(c, top_name, current))
        .width(c.metrics.field_width)
        .search_hint(c.tr("config-search"))
        .show(ui, current, &entries);
}

/// The levels, the top menu's name, and the level picked: what [`level_dropdown`] needs.
type LevelPick<'a> = (&'a [String], &'a str, &'a mut String);

/// The top menu: its name, icon and colour.
fn top_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    focus: &mut bool,
    format: &mut Format,
) {
    let hint = avatar_name(c, config);
    let top = &mut config.menu.top;
    Section::new(c.tr("config-menu-top-title"))
        .tip(c.tr("config-menu-top-hint"))
        .show(ui, |ui| {
            egui::Grid::new("top-menu")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-menu-name");
                    let r = widgets::text_field(
                        ui,
                        &mut top.label,
                        &hint,
                        c.metrics.field_width,
                        false,
                    )
                    .labelled_by(l.id);
                    take_focus(&r, focus);
                    ui.end_row();
                    look_rows(ui, c, &mut top.icon, &mut top.color, format);
                });
        });
}

/// A submenu: its name (renaming moves everything in it), the level it is in, its icon and colour.
#[allow(clippy::too_many_arguments)]
fn level_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    (levels, top_name): (&[String], &str),
    path: &str,
    draft: &mut String,
    (focus, format): (&mut bool, &mut Format),
    acts: &mut Vec<Act>,
) {
    let parent = menu_tree::parent(path);
    let parent_text = level_text(c, top_name, &parent);
    let new_path = menu_tree::join(&parent, draft);
    let empty = menu_tree::norm(draft).is_empty();
    let merges = !empty && new_path != path && levels.contains(&new_path);
    let (mut icon, mut color) = menu_tree::submenu(config, path)
        .map(|s| (s.icon.clone(), s.color.clone()))
        .unwrap_or_default();
    let delete = Section::new(menu_tree::name(path).to_owned())
        .tip(c.tr_args("config-menu-submenu-hint", &[("parent", parent_text)]))
        .delete(c.tr("config-delete"))
        .show(ui, |ui| {
            egui::Grid::new("submenu")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-menu-name");
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let r = widgets::text_field(
                                ui,
                                draft,
                                menu_tree::name(path),
                                c.metrics.field_width,
                                merges,
                            )
                            .labelled_by(l.id);
                            take_focus(&r, focus);
                            let changed = !empty && new_path != path;
                            let clicked =
                                widgets::button_enabled(ui, changed, c.tr("config-menu-rename"))
                                    .clicked();
                            if changed && (r.lost_focus() || clicked) {
                                acts.push(Act::MoveLevel(path.to_owned(), new_path.clone()));
                            }
                            widgets::tip(ui, c.tr("config-menu-rename-hint"));
                        });
                        if empty {
                            error_line(ui, c, "config-menu-name-empty");
                        } else if merges {
                            ui.colored_label(
                                c.palette.warning,
                                c.tr_args(
                                    "config-menu-rename-merge",
                                    &[("name", new_path.replace('/', " / "))],
                                ),
                            );
                        }
                    });
                    ui.end_row();
                    // Another parent: not itself or a submenu inside it.
                    c.label(ui, "config-menu-in");
                    let others: Vec<String> = levels
                        .iter()
                        .filter(|p| !menu_tree::is_within(p, path))
                        .cloned()
                        .collect();
                    let mut at = parent.clone();
                    level_dropdown(ui, c, (&others, top_name, &mut at));
                    if at != parent {
                        acts.push(Act::MoveLevel(
                            path.to_owned(),
                            menu_tree::join(&at, menu_tree::name(path)),
                        ));
                    }
                    ui.end_row();
                    look_rows(ui, c, &mut icon, &mut color, format);
                });
        })
        .delete_clicked;
    let stored = menu_tree::submenu(config, path).map(|s| (s.icon.as_str(), s.color.as_str()));
    if stored.unwrap_or(("", "")) != (icon.as_str(), color.as_str()) {
        let s = menu_tree::submenu_mut(config, path);
        s.icon = icon;
        s.color = color;
    }
    if delete {
        acts.push(Act::DeleteLevel(path.to_owned()));
    }
}

/// The icon and colour rows of a menu's grid.
fn look_rows(
    ui: &mut egui::Ui,
    c: &Ctx,
    icon: &mut String,
    color: &mut String,
    format: &mut Format,
) {
    let l = c.label(ui, "config-menu-icon");
    ui.horizontal(|ui| {
        if !icon.is_empty() {
            crate::thumbnails::show(
                ui,
                c.thumbs,
                Path::new(icon.as_str()),
                c.metrics.thumbnail_size,
                &c.palette,
                c.i18n,
            );
        }
        widgets::text_field(
            ui,
            icon,
            &c.tr("config-menu-icon-none"),
            c.metrics.field_width,
            false,
        )
        .labelled_by(l.id);
        if widgets::button(ui, c.tr("config-texture-browse")).clicked() {
            let mut dialog =
                rfd::FileDialog::new().add_filter(c.tr("filter-images"), ICON_EXTENSIONS);
            if let Some(dir) = Path::new(icon.as_str()).parent()
                && dir.is_dir()
            {
                dialog = dialog.set_directory(dir);
            }
            if let Some(p) = dialog.pick_file() {
                *icon = p.display().to_string();
            }
        }
        if !icon.is_empty() {
            if widgets::close_button(ui, &c.tr("config-menu-icon-clear")).clicked() {
                icon.clear();
            } else if !Path::new(icon.as_str()).is_file() {
                ui.colored_label(c.palette.error, c.tr("inputs-missing"));
            }
        }
        widgets::tip(ui, c.tr("config-menu-icon-hint"));
    });
    ui.end_row();
    let l = c.label(ui, "config-menu-color");
    ui.horizontal(|ui| {
        let mut rgb = parse_rgb(color).unwrap_or(DEFAULT_SWATCH);
        if egui::color_picker::color_edit_button_srgb(ui, &mut rgb)
            .on_hover_text(c.tr("config-menu-color-pick"))
            .changed()
        {
            *color = colour::to_hex(rgb);
        }
        colour_field(ui, c, color, *format, l.id);
        if !color.is_empty()
            && widgets::close_button(ui, &c.tr("config-menu-color-clear")).clicked()
        {
            color.clear();
        }
        let mut f = *format;
        if seg_choice(ui, c, &mut f, &FORMATS) {
            *format = f;
        }
        widgets::tip(ui, c.tr("config-menu-color-hint"));
    });
    ui.end_row();
}

/// The colour as text in `format`: shows the stored `#rrggbb` that way and stores what is typed when it reads as
/// a colour (empty: the default colour). While the field has the keyboard the typed text stays as typed; text
/// that is no colour gets an error line and leaves the stored colour as it was.
fn colour_field(ui: &mut egui::Ui, c: &Ctx, color: &mut String, format: Format, label: egui::Id) {
    let id = ui.scope_id().with(("colour-text", label));
    let stored_text = || match parse_rgb(color) {
        Some(rgb) => colour::format(rgb, format),
        None => color.clone(),
    };
    let draft: Option<(Format, String)> = ui.data(|d| d.get_temp(id));
    let mut text = match draft {
        Some((f, t)) if f == format => t,
        _ => stored_text(),
    };
    let wrong = |t: &str| !t.trim().is_empty() && colour::parse(t, format).is_none();
    let invalid = wrong(&text);
    let r = widgets::text_field(
        ui,
        &mut text,
        &c.tr(format.placeholder_key()),
        c.metrics.field_width * 0.5,
        invalid,
    )
    .labelled_by(label);
    if r.changed() {
        if text.trim().is_empty() {
            color.clear();
        } else if let Some(rgb) = colour::parse(&text, format) {
            *color = colour::to_hex(rgb);
        }
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, (format, text.clone())));
    } else {
        ui.data_mut(|d| d.remove::<(Format, String)>(id));
    }
    if wrong(&text) {
        ui.colored_label(c.palette.error, c.tr(format.invalid_key()));
    }
}

/// Image files a menu icon can be.
const ICON_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

/// The swatch's colour while none is set.
const DEFAULT_SWATCH: [u8; 3] = [0x80, 0x80, 0x80];

/// Puts the keyboard in `r` when F2 asked for it.
fn take_focus(r: &egui::Response, focus: &mut bool) {
    if std::mem::take(focus) {
        r.request_focus();
    }
}

/// A shape key toggle or slider picked in the tree (often one the default rules guessed): all its settings, as in
/// Shape keys, and a delete button. Returns true when it is to be deleted.
fn key_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    i: usize,
    level: LevelPick<'_>,
    focus: &mut bool,
) -> bool {
    let k = &mut config.shape_keys[i];
    let key = k.key.clone();
    let (label, hint, what, unity, resonite) = match &mut k.purpose {
        ShapeKeyPurpose::Toggle(t) => (
            t.label.clone(),
            shape_keys::auto_label(&key).to_owned(),
            "config-menu-key-toggle",
            t.unity,
            t.resonite,
        ),
        ShapeKeyPurpose::Slider(s) => (
            s.label.clone(),
            key.clone(),
            "purpose-slider",
            s.unity,
            s.resonite,
        ),
        _ => return false,
    };
    let out = left_out(c, unity, resonite);
    let mut note = format!("{} · {} · {}", c.tr(what).to_lowercase(), k.mesh, key);
    if !out.is_empty() {
        note = format!(
            "{note} · {}",
            c.tr_args("config-left-out", &[("platforms", out)])
        );
    }
    Section::new(label_or(&label, &hint))
        .tip(c.tr("config-menu-key-hint"))
        .delete(c.tr("config-delete"))
        .note(RichText::new(note).color(c.palette.muted))
        .show(ui, |ui| {
            egui::Grid::new("key-entry")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let (label, unity, resonite) = match &mut k.purpose {
                        ShapeKeyPurpose::Toggle(t) => (&mut t.label, &mut t.unity, &mut t.resonite),
                        ShapeKeyPurpose::Slider(s) => (&mut s.label, &mut s.unity, &mut s.resonite),
                        _ => return,
                    };
                    let l = c.label(ui, "config-label");
                    let r = widgets::text_field(ui, label, &hint, c.metrics.field_width, false)
                        .labelled_by(l.id);
                    take_focus(&r, focus);
                    ui.end_row();
                    c.label(ui, "config-menu");
                    level_dropdown(ui, c, level);
                    ui.end_row();
                    c.label(ui, "config-built-for");
                    made_for(ui, c, unity, resonite, true, [None, None]);
                    ui.end_row();
                    match &mut k.purpose {
                        ShapeKeyPurpose::Toggle(t) => {
                            c.label(ui, "config-starts");
                            seg_choice(
                                ui,
                                c,
                                &mut t.default_on,
                                &[(false, "config-off"), (true, "config-on")],
                            );
                            ui.end_row();
                            c.label(ui, "config-off-on-values");
                            ui.horizontal(|ui| {
                                widgets::unit_slider(ui, &mut t.off_value, c.tr("config-off"));
                                widgets::unit_slider(ui, &mut t.on_value, c.tr("config-on"));
                            });
                            ui.end_row();
                            if c.unity() {
                                c.label(ui, "platform-unity");
                                ui.horizontal(|ui| {
                                    widgets::checkbox(ui, &mut t.saved, c.tr("config-saved"))
                                        .on_hover_text(c.tr("config-saved-hint"));
                                    widgets::checkbox(
                                        ui,
                                        &mut t.uv_discard,
                                        c.tr("config-uv-discard"),
                                    );
                                    widgets::tip(ui, c.tr("config-uv-discard-hint"));
                                });
                                ui.end_row();
                            }
                        }
                        ShapeKeyPurpose::Slider(s) => {
                            c.label(ui, "config-default-value");
                            widgets::unit_slider(ui, &mut s.default_value, "");
                            ui.end_row();
                            if c.unity() {
                                c.label(ui, "platform-unity");
                                widgets::checkbox(ui, &mut s.saved, c.tr("config-saved"))
                                    .on_hover_text(c.tr("config-saved-hint"));
                                ui.end_row();
                            }
                            if c.resonite() {
                                c.label(ui, "platform-resonite");
                                widgets::Slider::new(&mut s.resonite_step, 0.01..=1.0)
                                    .label(c.tr("config-resonite-step"))
                                    .show(ui)
                                    .on_hover_text(c.tr("config-resonite-step-hint"));
                                ui.end_row();
                            }
                        }
                        _ => {}
                    }
                });
        })
        .delete_clicked
}

/// The picked toggle; `level` is the level it is on, changed by its Menu dropdown. Returns true when it is to be
/// deleted.
#[allow(clippy::too_many_arguments)]
fn toggle_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    groups: &BTreeSet<String>,
    labels: &[String],
    meshes: &[String],
    materials: &[String],
    level: LevelPick<'_>,
    focus: &mut bool,
) -> bool {
    let out = left_out(c, toggle.unity, toggle.resonite);
    let mut s = Section::new(toggle.label.clone())
        .tip(c.tr("config-toggles-hint"))
        .delete(c.tr("config-delete"));
    if !out.is_empty() {
        s = s.note(
            RichText::new(c.tr_args("config-left-out", &[("platforms", out)]))
                .color(c.palette.muted),
        );
    }
    let delete = s
        .show(ui, |ui| {
            egui::Grid::new("toggle")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-label");
                    ui.vertical(|ui| {
                        let r = widgets::text_field(
                            ui,
                            &mut toggle.label,
                            "",
                            c.metrics.field_width,
                            false,
                        )
                        .labelled_by(l.id);
                        take_focus(&r, focus);
                        if toggle.label.trim().is_empty()
                            || labels.iter().filter(|l| **l == toggle.label).count() > 1
                        {
                            error_line(ui, c, "config-toggle-label-taken");
                        }
                    });
                    ui.end_row();
                    c.label(ui, "config-menu");
                    level_dropdown(ui, c, level);
                    ui.end_row();
                    let l = c.label(ui, "config-exclusive-group");
                    ui.horizontal(|ui| {
                        widgets::text_field(
                            ui,
                            &mut toggle.exclusive_group,
                            &c.tr("config-exclusive-none"),
                            c.metrics.field_width * 0.7,
                            false,
                        )
                        .labelled_by(l.id);
                        // Pick an existing group instead of typing it again.
                        let others: Vec<MenuEntry<String>> = groups
                            .iter()
                            .filter(|g| **g != toggle.exclusive_group)
                            .map(|g| MenuEntry::item(g.clone(), g.clone()))
                            .collect();
                        if !others.is_empty() {
                            Dropdown::new("groups", c.tr("config-exclusive-pick"))
                                .width(100.0)
                                .show(ui, &mut toggle.exclusive_group, &others);
                        }
                        widgets::tip(ui, c.tr("config-exclusive-group-hint"));
                    });
                    ui.end_row();
                    c.label(ui, "config-starts");
                    seg_choice(
                        ui,
                        c,
                        &mut toggle.default_on,
                        &[(false, "config-off"), (true, "config-on")],
                    );
                    ui.end_row();
                    c.label(ui, "config-built-for");
                    made_for(
                        ui,
                        c,
                        &mut toggle.unity,
                        &mut toggle.resonite,
                        true,
                        [None, None],
                    );
                    ui.end_row();
                });
        })
        .delete_clicked;
    c.gap(ui);
    // What only one platform uses.
    let platforms: Vec<Platform> = c.targets.platforms().collect();
    let column = |ui: &mut egui::Ui, p: Platform, toggle: &mut Toggle| {
        Section::untitled().show(ui, |ui| {
            widgets::heading(ui, c.tr(super::platform_key(p)));
            match p {
                Platform::Unity => {
                    widgets::checkbox(ui, &mut toggle.saved, c.tr("config-saved-worlds"))
                        .on_hover_text(c.tr("config-saved-hint"));
                }
                Platform::Resonite => {
                    ui.label(RichText::new("—").color(c.palette.disabled));
                }
            }
        });
    };
    if platforms.len() == 2 {
        let t = std::cell::RefCell::new(&mut *toggle);
        widgets::columns2(
            ui,
            false,
            |ui| column(ui, Platform::Unity, &mut t.borrow_mut()),
            |ui| column(ui, Platform::Resonite, &mut t.borrow_mut()),
        );
    } else {
        column(ui, platforms[0], toggle);
    }
    c.gap(ui);
    Section::new(c.tr("config-actions"))
        .tip(c.tr("config-actions-hint"))
        .show(ui, |ui| {
            actions_ui(ui, c, toggle, labels, meshes, materials)
        });
    delete
}

/// Whether `label` is one a new toggle gets: `base` (the default label), or `base` numbered by `unique_name`
/// (`Toggle 2`, `Toggle 3`, ...). Any other label was typed by the user.
fn is_default_label(label: &str, base: &str) -> bool {
    if label == base {
        return true;
    }
    label
        .strip_prefix(base)
        .and_then(|rest| rest.strip_prefix(' '))
        .is_some_and(|n| {
            !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && !n.starts_with('0')
                && n != "1"
        })
}

/// The label a toggle gets when the user picks `target` (a mesh or shape key name) for one of its actions:
/// the target's name, numbered if another toggle has it, while the label is still the default one; `None`
/// keeps the label (one the user typed, or no target).
fn label_from_target(
    label: &str,
    base: &str,
    target: &str,
    taken: impl Fn(&str) -> bool,
) -> Option<String> {
    if target.is_empty() || !is_default_label(label, base) {
        return None;
    }
    Some(unique_name(target, |n| n != label && taken(n)))
}

fn actions_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    labels: &[String],
    meshes: &[String],
    materials: &[String],
) {
    if toggle.actions.is_empty() {
        ui.colored_label(c.palette.warning, c.tr("config-actions-none"));
    }
    let mut remove = None;
    // The mesh or shape key the user just picked: a toggle with the default label is named after it.
    let mut picked: Option<String> = None;
    let mut models = c.mesh_names();
    models.retain(|m| !c.mesh_off(m));
    // An action on a mesh that is Off (in a toggle that also acts on others) keeps its mesh, listed as a choice
    // and marked (task 072).
    let choices = |names: &[String], current: &str| -> Vec<String> {
        let mut out = names.to_vec();
        if !current.is_empty() && c.mesh_off(current) && !out.iter().any(|n| n == current) {
            out.push(current.to_owned());
        }
        out
    };
    let w = c.metrics.dropdown_width;
    for (i, action) in toggle.actions.iter_mut().enumerate() {
        ui.push_id(("action", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut kind = action_kind(action);
                if choice_dropdown(ui, c, "kind", &mut kind, &ACTION_KINDS, w) {
                    *action = new_action(kind, action_mesh(action));
                }
                match action {
                    ToggleAction::Mesh { mesh, on } => {
                        if name_dropdown(ui, c, "mesh", mesh, &choices(meshes, mesh), w) {
                            picked = Some(mesh.clone());
                        }
                        widgets::checkbox(ui, on, c.tr("config-action-mesh-on"))
                            .on_hover_text(c.tr("config-action-mesh-on-hint"));
                    }
                    ToggleAction::ShapeKey {
                        mesh,
                        key,
                        off_value,
                        on_value,
                        uv_discard,
                    } => {
                        if name_dropdown(ui, c, "mesh", mesh, &choices(&models, mesh), w) {
                            key.clear();
                        }
                        if name_dropdown(ui, c, "key", key, &c.shape_key_names(mesh), w) {
                            picked = Some(key.clone());
                        }
                        widgets::unit_slider(ui, off_value, c.tr("config-off"));
                        widgets::unit_slider(ui, on_value, c.tr("config-on"));
                        if c.unity() {
                            widgets::checkbox(ui, uv_discard, c.tr("config-uv-discard"))
                                .on_hover_text(c.tr("config-uv-discard-hint"));
                        }
                    }
                    ToggleAction::Material {
                        mesh,
                        slot,
                        material,
                    } => {
                        if name_dropdown(ui, c, "mesh", mesh, &choices(&models, mesh), w) {
                            *slot = 0;
                        }
                        slot_dropdown(ui, c, mesh, slot);
                        c.label(ui, "config-action-material-to");
                        name_dropdown(ui, c, "material", material, materials, w);
                    }
                }
                if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
                    remove = Some(i);
                }
                if c.mesh_off(&action_mesh(action)) {
                    c.muted(ui, c.tr("config-mesh-off-note"));
                }
            });
        });
    }
    if let Some(i) = remove {
        toggle.actions.remove(i);
    }
    if let Some(label) = picked.and_then(|target| {
        label_from_target(
            &toggle.label,
            &c.tr("config-toggle-default-label"),
            &target,
            |n| labels.iter().any(|l| l == n),
        )
    }) {
        toggle.label = label;
    }
    if widgets::link(ui, true, c.tr("config-action-add")).clicked() {
        let mesh = meshes.first().cloned().unwrap_or_default();
        toggle.actions.push(new_action(ActionKind::Mesh, mesh));
    }
}

/// The material slots of a mesh, shown with the material in each.
fn slot_dropdown(ui: &mut egui::Ui, c: &Ctx, mesh: &str, slot: &mut u32) {
    let slots: Vec<Option<String>> = c
        .model()
        .and_then(|m| m.meshes.iter().find(|m| m.name == mesh))
        .map(|m| m.material_slots.clone())
        .unwrap_or_default();
    let text = |i: usize| {
        let material = slots
            .get(i)
            .cloned()
            .flatten()
            .unwrap_or_else(|| c.tr("config-slot-empty"));
        c.tr_args(
            "config-slot",
            &[("index", i.to_string()), ("material", material)],
        )
    };
    let entries: Vec<MenuEntry<u32>> = (0..slots.len())
        .map(|i| MenuEntry::item(i as u32, text(i)))
        .collect();
    Dropdown::new("slot", text(*slot as usize))
        .width(c.metrics.dropdown_width)
        .show(ui, slot, &entries);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_labels_are_the_base_and_its_numbers() {
        for l in ["Toggle", "Toggle 2", "Toggle 10"] {
            assert!(is_default_label(l, "Toggle"), "{l}");
        }
        for l in [
            "Jacket",
            "Toggle 1",
            "Toggle 0",
            "Toggle 02",
            "Toggle +2",
            "Toggle x",
            "Toggle ",
            "Toggle2",
            "Toggles",
            "toggle",
            " Toggle",
        ] {
            assert!(!is_default_label(l, "Toggle"), "{l}");
        }
    }

    #[test]
    fn a_default_label_takes_the_target_name() {
        let none = |_: &str| false;
        assert_eq!(
            label_from_target("Toggle", "Toggle", "Smile", none).as_deref(),
            Some("Smile")
        );
        assert_eq!(
            label_from_target("Toggle 3", "Toggle", "Hair", none).as_deref(),
            Some("Hair")
        );
        // A label the user typed, or no target, is kept.
        assert_eq!(label_from_target("Jacket", "Toggle", "Smile", none), None);
        assert_eq!(label_from_target("Toggle", "Toggle", "", none), None);
        // Another toggle has the name: numbered like a new toggle.
        let taken = ["Toggle".to_owned(), "Smile".to_owned()];
        assert_eq!(
            label_from_target("Toggle", "Toggle", "Smile", |n| taken
                .iter()
                .any(|t| t == n))
            .as_deref(),
            Some("Smile 2")
        );
        // A toggle already named after the target by an earlier pick is not a default label any more.
        assert_eq!(label_from_target("Smile", "Toggle", "Blink", none), None);
    }
}
