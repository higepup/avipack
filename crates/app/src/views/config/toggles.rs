//! Toggles with several targets, mesh on/off or material swaps, and their exclusive groups (doc/config/toggles.md), as a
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
//! (doc/config/targets_variants.md, excluding toggles).

mod takeover;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use avipack_core::config::{
    AvatarConfig, CyclerAction, CyclerOption, ListOrder, Platform, ShapeKeyPurpose, TakeTarget,
    Takeover, Toggle, ToggleAction, key_toggles, parse_rgb,
};
use eframe::egui::{self, RichText};

use super::colour::{self, FORMATS, Format};
use super::list_edit::{self, History};
use super::menu_tree::{self, Clip, Drop, Item, Pasted, Place, Sections, Target};
use super::{
    Ctx, Side, choice_dropdown, error_line, left_out, made_for, move_keys, name_dropdown,
    seg_choice, split, unique_name,
};
use crate::widgets::{self, Detail, DropMark, Dropdown, Icon, MenuEntry, Section, TreeRowState};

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

/// A shape key as a tree row's detail names it: `mesh.key` (empty while no key is picked).
pub(super) fn key_name(mesh: &str, key: &str) -> String {
    if key.is_empty() {
        String::new()
    } else {
        format!("{mesh}.{key}")
    }
}

/// What a toggle changes, as the tree row's details (task 099): per action the mesh it shows or hides, the shape key
/// (`mesh.key`) it moves or the material it puts in a slot, each with its type's icon; the same one once. A cycler's from its
/// options' actions. Actions not set up yet (no mesh, key or material) have none.
pub(super) fn details(c: &Ctx, t: &Toggle) -> Vec<Detail> {
    let mut out: Vec<Detail> = Vec::new();
    let mut push = |name: String, icon: Icon, key: &str| {
        if !name.is_empty() && !out.iter().any(|d| d.name == name && d.icon == icon) {
            out.push(Detail {
                name,
                icon,
                kind: c.tr(key),
            });
        }
    };
    let mesh = (Icon::Mesh, "config-detail-mesh");
    let shape_key = (Icon::ShapeKey, "config-detail-shape-key");
    let material = (Icon::Material, "config-detail-material");
    let mut add = |name: String, (icon, key): (Icon, &str)| push(name, icon, key);
    for a in &t.actions {
        match a {
            ToggleAction::Mesh { mesh: m, .. } => add(m.clone(), mesh),
            ToggleAction::ShapeKey { mesh: m, key, .. } => add(key_name(m, key), shape_key),
            ToggleAction::Material { material: x, .. } => add(x.clone(), material),
        }
    }
    for a in t.options.iter().flat_map(|o| &o.actions) {
        match a {
            CyclerAction::Mesh { mesh: m, .. } => add(m.clone(), mesh),
            CyclerAction::ShapeKey { mesh: m, key, .. } => add(key_name(m, key), shape_key),
            CyclerAction::Material { material: x, .. } => add(x.clone(), material),
        }
    }
    // a takeover's targets (task 128): the groups and toggles it forces, the meshes, keys and materials it sets
    for target in t.takeover.iter().flat_map(|x| &x.takes) {
        match target {
            TakeTarget::Group { group, .. } if !group.is_empty() => add(
                c.tr_args("config-detail-group-name", &[("group", group.clone())]),
                (Icon::Toggle, "config-detail-group"),
            ),
            TakeTarget::Group { .. } => {}
            TakeTarget::Toggle { toggle, .. } => {
                add(toggle.clone(), (Icon::Toggle, "config-detail-toggle"))
            }
            TakeTarget::Mesh { mesh: m, .. } => add(m.clone(), mesh),
            TakeTarget::ShapeKey { mesh: m, key, .. } => add(key_name(m, key), shape_key),
            TakeTarget::Material { material: x, .. } => add(x.clone(), material),
        }
    }
    out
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
    /// The edit history (task 069).
    history: History,
    /// The row being dragged.
    drag: Option<Pick>,
    /// Where it would land as last seen (used when the pointer has left the window as it is let go).
    drop_hint: Option<Drop>,
    /// The colour field's format (not saved: HEX again on the next start).
    colour_format: Format,
    /// The picked row is scrolled into view when next drawn (opened from a mesh's toggle icon, task 096).
    reveal: bool,
    /// The picked row was moved with the keys: kept in view, the list not scrolled further than that.
    moved: bool,
    /// Entries picked together (task 101): Ctrl+click adds or takes away one, Shift+click picks the rows from the
    /// picked one to it. Holds the picked entry too; empty while one row is picked. Dragging one of them moves all.
    selected: Vec<Item>,
    /// The entries in the order the tree last showed them (for Shift+click).
    shown_order: Vec<Item>,
    /// The picked toggle's preview (task 103).
    preview: super::toggle_preview::Preview,
}

/// A change to the tree, made after drawing.
enum Act {
    /// Pick a row; the entries picked together stay so when it is one of them (a right-click), else they go.
    Pick(Pick),
    /// A plain click: only this row is picked.
    PickOnly(Pick),
    /// Ctrl+click: an entry added to or taken from the ones picked together.
    SelectToggle(Item),
    /// Shift+click: the entries from the picked one to this one.
    SelectRange(Item),
    Open(String, bool),
    AddToggle,
    /// A new cycler (task 078): a toggle with an empty "Off" option and two more.
    AddCycler,
    /// A new takeover (task 128): a toggle with `takeover`, nothing taken yet, last in the takeovers' order.
    AddTakeover,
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
    /// A toggle's Starts switch in the tree: it starts on (true) or off.
    SetStarts(usize, bool),
    /// A row started being dragged.
    Drag(Pick),
    /// The dragged row was let go here (nowhere it can go: nothing changes).
    Drop(Pick, Option<Drop>),
}

impl State {
    #[cfg(test)]
    pub fn preview_meshes(&self) -> [Vec<egui::Pos2>; 2] {
        self.preview.meshes()
    }

    /// Picks toggle `i`, opens the submenus it is in and scrolls it into view when the page is next drawn: a
    /// mesh's toggle icon in Meshes & variants (task 096).
    pub fn reveal(&mut self, config: &AvatarConfig, i: usize) {
        let Some(t) = config.toggles.get(i) else {
            return;
        };
        let path = menu_tree::norm(&t.menu);
        self.closed.retain(|c| !menu_tree::is_within(&path, c));
        self.picked = Pick::Item(Item::Toggle(i));
        self.confirm = None;
        self.reveal = true;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        // A text field that had the keyboard before this frame keeps its keys (Escape there only leaves the field).
        let typing = std::mem::take(&mut self.typing) || ui.ctx().egui_wants_keyboard_input();
        // Changed elsewhere (another part, reading the files, another project): the history no longer fits it.
        self.history.begin(config);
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
        // Entries that only act on meshes that are Off are hidden (task 072), and so are those that act on what is no
        // longer in the model (archived, task 107); their settings are kept.
        let (all_items, hidden): (Vec<Item>, Vec<Item>) = menu_tree::items(config)
            .into_iter()
            .partition(|i| !menu_tree::item_hidden(config, &sections, *i));
        let archived = hidden
            .iter()
            .filter(|i| menu_tree::item_archived(config, &sections, **i))
            .count();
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
        self.selected.retain(|i| all_items.contains(i));
        if self.selected.len() <= 1 {
            self.selected.clear();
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
                    reveal: std::mem::take(&mut self.reveal),
                    moved: std::mem::take(&mut self.moved),
                    selected: &self.selected,
                    detail_col: widgets::tree_detail_column(
                        ui.max_rect().left(),
                        ui.max_rect().width() - starts_width(ui, c),
                        detail_column(ui, config, &sections, &on_level),
                    ),
                    rows: Default::default(),
                };
                ctx.tree(ui, &top_name, &mut acts);
                self.shown_order = ctx
                    .rows
                    .borrow()
                    .iter()
                    .filter_map(|(_, p)| match p {
                        Pick::Item(i) => Some(*i),
                        _ => None,
                    })
                    .collect();
                if self.selected.len() > 1 {
                    c.muted(
                        ui,
                        c.tr_count("config-toggles-selected", self.selected.len()),
                    );
                }
                c.hidden_note(ui, hidden.len() - archived);
                c.archived_note(ui, archived);
                if let Some(drag) = &self.drag {
                    ctx.drop_ui(ui, &sections, drag, &mut self.drop_hint, &mut acts);
                }
                ui.horizontal_wrapped(|ui| {
                    if widgets::link(ui, true, c.tr("config-toggle-add")).clicked() {
                        acts.push(Act::AddToggle);
                    }
                    if widgets::link(ui, true, c.tr("config-cycler-add")).clicked() {
                        acts.push(Act::AddCycler);
                    }
                    if widgets::link(ui, true, c.tr("config-takeover-add")).clicked() {
                        acts.push(Act::AddTakeover);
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
                Pick::Item(Item::Toggle(i)) if config.toggles[i].is_takeover() => {
                    let mut at = level.clone();
                    let lists = takeover::Lists {
                        labels: &labels,
                        groups: &groups,
                        meshes: &meshes,
                        materials: &materials,
                    };
                    if takeover::takeover_ui(
                        ui,
                        c,
                        config,
                        i,
                        &lists,
                        (&levels, &top_name, &mut at),
                        &mut self.focus_name,
                    ) {
                        acts.push(Act::AskDelete(Item::Toggle(i)));
                    }
                    if at != level {
                        acts.push(Act::SetLevel(Item::Toggle(i), at));
                    }
                    c.gap(ui);
                    let width = ui.available_width();
                    let shown = takeover::preview_toggle(config, &config.toggles[i]);
                    self.preview.ui(ui, c, &shown, width);
                }
                Pick::Item(Item::Toggle(i)) if config.toggles[i].is_cycler() => {
                    let mut at = level.clone();
                    if cycler_ui(
                        ui,
                        c,
                        &mut config.toggles[i],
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
                    c.gap(ui);
                    let width = ui.available_width();
                    self.preview.ui(ui, c, &config.toggles[i], width);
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
                    c.gap(ui);
                    let width = ui.available_width();
                    self.preview.ui(ui, c, &config.toggles[i], width);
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
        // A renamed toggle keeps its start states in the variants and stays taken by the takeovers that force it
        // (both refer to it by label).
        let renamed: Vec<(String, String)> = labels
            .iter()
            .zip(&config.toggles)
            .filter(|(old, t)| **old != t.label && !labels.contains(&t.label))
            .map(|(old, t)| (old.clone(), t.label.clone()))
            .collect();
        for (old, new) in renamed {
            for v in &mut config.variants {
                if let Some(on) = v.toggle_defaults.remove(&old) {
                    v.toggle_defaults.insert(new.clone(), on);
                }
            }
            for target in config
                .toggles
                .iter_mut()
                .filter_map(|t| t.takeover.as_mut())
                .flat_map(|t| t.takes.iter_mut())
            {
                if let TakeTarget::Toggle { toggle, .. } = target
                    && *toggle == old
                {
                    *toggle = new.clone();
                }
            }
        }
        if !typing {
            self.keys(ui, &mut acts);
        }
        // Up / Down move the picked toggle, or the ones picked together (a slider and a submenu have no order)
        if self.confirm.is_none()
            && let Pick::Item(item) = self.picked
            && let Some(down) = move_keys(ui)
        {
            let group: Vec<usize> = self
                .group(item)
                .into_iter()
                .filter_map(|i| match i {
                    Item::Toggle(i) => Some(i),
                    Item::Key(_) => None,
                })
                .collect();
            self.moved = menu_tree::shift_group(config, &sections, &group, down);
        }
        self.confirm_ui(ui, c, config, &all_items, &mut acts);
        let mut restored = false;
        let counts = (config.toggles.len(), config.shape_keys.len());
        for act in acts {
            restored |= matches!(act, Act::Undo | Act::Redo);
            self.apply(act, ui.ctx(), c, config, &sections, &level);
        }
        // entries added or deleted: the indices the selection holds may point elsewhere now
        if restored || counts != (config.toggles.len(), config.shape_keys.len()) {
            self.selected.clear();
        }
        self.typing = ui.ctx().egui_wants_keyboard_input();
        self.history.record(ui, config, restored);
    }

    /// The entries a drag of `item` moves: those picked together when it is one of them (in the tree's order), else
    /// it alone.
    fn group(&self, item: Item) -> Vec<Item> {
        if !self.selected.contains(&item) {
            return vec![item];
        }
        let mut group: Vec<Item> = self
            .shown_order
            .iter()
            .copied()
            .filter(|i| self.selected.contains(i))
            .collect();
        for i in &self.selected {
            if !group.contains(i) {
                group.push(*i);
            }
        }
        group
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
        if self.confirm.is_some() || !list_edit::keys_free(ui) {
            return;
        }
        let none = egui::Modifiers::NONE;
        let (rename, escape) = ui.input_mut(|i| {
            (
                i.consume_key(none, egui::Key::F2),
                i.consume_key(none, egui::Key::Escape),
            )
        });
        let list_edit::Keys {
            delete,
            copy,
            paste,
            duplicate,
            undo,
            redo,
        } = list_edit::read_keys(ui);
        let paste = paste.map(|text| text.and_then(|t| Clip::from_text(&t)));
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
                    let yes = widgets::danger_icon(
                        ui,
                        widgets::Icon::Delete,
                        c.tr("config-toggle-delete-ok"),
                    );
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
            Act::SetStarts(i, on) => config.toggles[i].default_on = on,
            Act::Pick(p) => {
                if !matches!(&p, Pick::Item(i) if self.selected.contains(i)) {
                    self.selected.clear();
                }
                self.picked = p;
            }
            Act::PickOnly(p) => {
                self.selected.clear();
                self.picked = p;
            }
            Act::SelectToggle(item) => {
                if self.selected.is_empty()
                    && let Pick::Item(now) = self.picked
                {
                    self.selected.push(now);
                }
                if let Some(at) = self.selected.iter().position(|i| *i == item) {
                    self.selected.remove(at);
                    // the picked one goes to another of them, or the selection ends
                    if self.picked == Pick::Item(item)
                        && let Some(other) = self.selected.last()
                    {
                        self.picked = Pick::Item(*other);
                    }
                    if self.selected.len() <= 1 {
                        self.selected.clear();
                    }
                } else {
                    self.selected.push(item);
                    self.picked = Pick::Item(item);
                }
            }
            Act::SelectRange(item) => {
                let order = &self.shown_order;
                let to = order.iter().position(|i| *i == item);
                let from = match self.picked {
                    Pick::Item(now) => order.iter().position(|i| *i == now),
                    _ => None,
                };
                match (from, to) {
                    (Some(a), Some(b)) => {
                        let (lo, hi) = (a.min(b), a.max(b));
                        self.selected = order[lo..=hi].to_vec();
                        if self.selected.len() <= 1 {
                            self.selected.clear();
                        }
                    }
                    _ => self.selected.clear(),
                }
                self.picked = Pick::Item(item);
            }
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
                self.history.undo(config);
            }
            Act::Redo => {
                self.history.redo(config);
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
                        // the entries picked together go with it, in the tree's order, each after the one before
                        let group = self.group(item);
                        let mut drop = drop;
                        let mut moved = false;
                        for &i in &group {
                            moved |= menu_tree::drop_item(config, sections, i, &drop);
                            drop = Drop::After(Target::Item(i));
                        }
                        if moved {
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
                    options: Vec::new(),
                    start_option: 0,
                    takeover: None,
                    saved: true,
                    unity: true,
                    resonite: true,
                    actions: Vec::new(),
                });
                self.open_to(level);
                self.picked = Pick::Item(Item::Toggle(config.toggles.len() - 1));
            }
            Act::AddCycler => {
                let label = unique_name(&c.tr("config-cycler-default-label"), |n| {
                    config.toggles.iter().any(|t| t.label == n)
                });
                let option = c.tr("config-cycler-option-default");
                // it starts with an option that sets nothing, so a new cycler turns nothing on by itself
                let names = std::iter::once(c.tr("config-cycler-option-off"))
                    .chain((1..=2).map(|n| format!("{option} {n}")));
                config.toggles.push(Toggle {
                    label,
                    menu: level.to_owned(),
                    default_on: false,
                    exclusive_group: String::new(),
                    options: names
                        .map(|name| CyclerOption {
                            name,
                            actions: Vec::new(),
                        })
                        .collect(),
                    start_option: 0,
                    takeover: None,
                    saved: true,
                    unity: true,
                    resonite: true,
                    actions: Vec::new(),
                });
                self.open_to(level);
                self.picked = Pick::Item(Item::Toggle(config.toggles.len() - 1));
            }
            Act::AddTakeover => {
                let label = unique_name(&c.tr("config-takeover-default-label"), |n| {
                    config.toggles.iter().any(|t| t.label == n)
                });
                // last in the takeovers' order: a new one wins over none of the others
                let order = config
                    .toggles
                    .iter()
                    .filter_map(|t| t.takeover.as_ref())
                    .map(|t| t.order + 1)
                    .max()
                    .unwrap_or(0);
                config.toggles.push(Toggle {
                    label,
                    menu: level.to_owned(),
                    default_on: false,
                    exclusive_group: String::new(),
                    options: Vec::new(),
                    start_option: 0,
                    takeover: Some(Takeover {
                        takes: Vec::new(),
                        order,
                    }),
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
                    delete_toggle(config, i);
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
    /// Scroll the picked row into view ([`State::reveal`]).
    reveal: bool,
    /// Keep the picked row in view ([`State::moved`]).
    moved: bool,
    /// The entries picked together ([`State::selected`]).
    selected: &'a [Item],
    /// Where the entries' details start, the same x for every row ([`detail_column`], task 102).
    detail_col: f32,
}

impl TreeCtx<'_, '_> {
    /// Indent per level of the tree.
    const INDENT: f32 = 12.0;

    /// The top menu, its entries, then each submenu with its entries (parents before children), skipping what a
    /// closed submenu holds.
    fn tree(&self, ui: &mut egui::Ui, top_name: &str, acts: &mut Vec<Act>) {
        // the heading over the start checkboxes, right-aligned as the column
        ui.horizontal(|ui| {
            let room = ui.available_width() - starts_width(ui, self.c) + STARTS_GAP;
            ui.add_space(room.max(0.0));
            self.c
                .muted(ui, self.c.tr("config-starts-heading"))
                .on_hover_text(self.c.tr("config-starts-heading-hint"));
        });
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
                        &[],
                        0.0,
                        self.row_state(&pick),
                    )
                })
                .inner;
            self.row_events(ui, &r, pick, acts);
        });
    }

    fn entries(&self, ui: &mut egui::Ui, path: &str, acts: &mut Vec<Act>) {
        let c = self.c;
        for &item in self.on_level.get(path).into_iter().flatten() {
            let (salt, icon, text, details) = match item {
                Item::Toggle(i) => {
                    let t = &self.config.toggles[i];
                    let icon = if t.is_takeover() {
                        Icon::Takeover
                    } else if t.is_cycler() {
                        Icon::Cycler
                    } else {
                        Icon::Toggle
                    };
                    (("toggle", i), icon, t.label.clone(), details(c, t))
                }
                Item::Key(i) => {
                    let k = &self.config.shape_keys[i];
                    let ShapeKeyPurpose::Slider(s) = &k.purpose else {
                        continue;
                    };
                    let details = vec![Detail {
                        name: key_name(&k.mesh, &k.key),
                        icon: Icon::ShapeKey,
                        kind: c.tr("config-detail-shape-key"),
                    }];
                    (
                        ("key", i),
                        Icon::Slider,
                        label_or(&s.label, &k.key),
                        details,
                    )
                }
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(Self::INDENT * menu_tree::depth(path) as f32 + 14.0);
                let pick = Pick::Item(item);
                // the Starts switch on the right (not for a cycler or slider): every one at the same x, so a drag
                // paints them (doc/ui/toggles.md, toggles tree)
                let starts = match item {
                    Item::Toggle(i) if !self.config.toggles[i].is_cycler() => Some(i),
                    _ => None,
                };
                let room = ui.max_rect().right() - starts_width(ui, c) - ui.cursor().left();
                let r = ui
                    .push_id(salt, |ui| {
                        ui.scope(|ui| {
                            ui.set_max_width(room);
                            widgets::tree_row(
                                ui,
                                icon,
                                &text,
                                None,
                                "",
                                &details,
                                self.detail_col,
                                self.row_state(&pick),
                            )
                        })
                        .inner
                    })
                    .inner;
                if let Some(i) = starts {
                    // a checkbox centred under the "Default" heading; unlabelled, so every row's box paints
                    // together (the label names the toggle for screen readers)
                    let box_w = c.metrics.checkbox_size;
                    ui.add_space(STARTS_GAP + (starts_column(ui, c) - box_w) / 2.0);
                    let mut on = self.config.toggles[i].default_on;
                    let r = ui
                        .push_id(("starts", i), |ui| widgets::checkbox(ui, &mut on, ""))
                        .inner;
                    let label = c.tr_args(
                        "config-starts-on",
                        &[("toggle", self.config.toggles[i].label.clone())],
                    );
                    ui.ctx()
                        .accesskit_node_builder(r.id, |b| b.set_label(label.clone()));
                    if r.changed() {
                        acts.push(Act::SetStarts(i, on));
                    }
                }
                self.row_events(ui, &r, pick, acts);
            });
        }
    }

    fn row_state(&self, pick: &Pick) -> TreeRowState {
        let in_group = |p: &Pick| match (p, pick) {
            (Pick::Item(a), Pick::Item(b)) => {
                a == b || (self.selected.contains(a) && self.selected.contains(b))
            }
            _ => p == pick,
        };
        TreeRowState {
            current: self.picked == pick,
            dragged: self.dragged.is_some_and(in_group),
            selected: matches!(pick, Pick::Item(i) if self.selected.contains(i)),
        }
    }

    /// A row's click (pick), right-click (pick and the menu) and drag; notes where it is for dropping.
    fn row_events(&self, ui: &egui::Ui, r: &egui::Response, pick: Pick, acts: &mut Vec<Act>) {
        self.rows.borrow_mut().push((r.rect, pick.clone()));
        super::keep_arrows(ui, r, self.picked == &pick);
        if self.picked == &pick {
            if self.reveal {
                r.scroll_to_me(Some(egui::Align::Center));
            } else if self.moved {
                r.scroll_to_me(None);
            }
        }
        if r.drag_started() && pick != Pick::Top {
            acts.push(Act::Drag(pick.clone()));
        }
        let mut chosen = None;
        let by_key = list_edit::row_menu(ui, r, self.picked == &pick, |menu| {
            chosen = self.row_menu(menu, &pick);
        });
        let mods = ui.input(|i| i.modifiers);
        match (&pick, r.clicked()) {
            (Pick::Item(item), true) if mods.command => acts.push(Act::SelectToggle(*item)),
            (Pick::Item(item), true) if mods.shift => acts.push(Act::SelectRange(*item)),
            (_, true) => acts.push(Act::PickOnly(pick)),
            _ if r.secondary_clicked() || by_key => acts.push(Act::Pick(pick)),
            _ => {}
        }
        acts.extend(chosen);
    }

    /// The right-click menu of a row: Copy, Paste, Duplicate, Delete, then New submenu and Add toggle. The row is
    /// picked by the right-click, so every command acts on it as its key does.
    fn row_menu(&self, menu: &mut list_edit::Menu<'_>, pick: &Pick) -> Option<Act> {
        let c = self.c;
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
                menu.shortcut(cmd, egui::Key::C),
                why_not.clone(),
                Act::Copy,
            ),
            (
                Icon::Paste,
                "config-menu-cmd-paste",
                menu.shortcut(cmd, egui::Key::V),
                nothing,
                Act::Paste(None),
            ),
            (
                Icon::Duplicate,
                "config-menu-cmd-duplicate",
                menu.shortcut(cmd, egui::Key::D),
                why_not,
                Act::Duplicate,
            ),
            (
                Icon::Delete,
                "config-delete",
                menu.shortcut(egui::Modifiers::NONE, egui::Key::Delete),
                top,
                Act::Delete,
            ),
        ];
        let mut out = None;
        for (icon, text, keys, disabled, act) in rows {
            if menu.command(icon, &c.tr(text), &keys, disabled.as_deref()) {
                out = Some(act);
            }
        }
        menu.rule();
        if menu.command(Icon::AddFolder, &c.tr("config-menu-new-submenu"), "", None) {
            out = Some(Act::AddSubmenu);
        }
        if menu.command(Icon::AddToggle, &c.tr("config-toggle-add"), "", None) {
            out = Some(Act::AddToggle);
        }
        if menu.command(Icon::AddCycler, &c.tr("config-cycler-add"), "", None) {
            out = Some(Act::AddCycler);
        }
        if menu.command(Icon::AddTakeover, &c.tr("config-takeover-add"), "", None) {
            out = Some(Act::AddTakeover);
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
        let mut text = text.unwrap_or_default();
        if let Pick::Item(d) = dragged
            && self.selected.contains(d)
            && self.selected.len() > 1
        {
            text = format!("{text} +{}", self.selected.len() - 1);
        }
        widgets::paint_drop(ui, found.as_ref().map(|f| f.1), &text);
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
            Pick::Item(d) => match row {
                // not onto a row that moves with it
                Pick::Item(r) => {
                    r != d && !(self.selected.contains(r) && self.selected.contains(d))
                }
                _ => true,
            },
            Pick::Top => false,
        };
        ok.then_some((drop, mark))
    }
}

/// How far right of the tree's left edge the entries' details start (task 102): after the longest entry name with
/// its indent, so the details of every row, in every submenu, start in one column.
/// Space between a tree row and its Starts switch.
const STARTS_GAP: f32 = 8.0;

/// The width of the toggles' start column: its "Default" heading, or the checkbox when wider.
fn starts_column(ui: &egui::Ui, c: &Ctx) -> f32 {
    let heading = ui
        .painter()
        .layout_no_wrap(
            c.tr("config-starts-heading"),
            egui::TextStyle::Body.resolve(ui.style()),
            egui::Color32::PLACEHOLDER,
        )
        .size()
        .x;
    heading.max(c.metrics.checkbox_size)
}

/// The width the tree keeps on the right for the toggles' start checkboxes, with the gap before them.
fn starts_width(ui: &egui::Ui, c: &Ctx) -> f32 {
    starts_column(ui, c) + STARTS_GAP + 2.0
}

fn detail_column(
    ui: &egui::Ui,
    config: &AvatarConfig,
    sections: &Sections,
    on_level: &HashMap<String, Vec<Item>>,
) -> f32 {
    on_level
        .values()
        .flatten()
        .map(|&item| {
            let label = match item {
                Item::Toggle(i) => config.toggles[i].label.clone(),
                Item::Key(i) => {
                    let k = &config.shape_keys[i];
                    match &k.purpose {
                        ShapeKeyPurpose::Slider(s) => label_or(&s.label, &k.key),
                        _ => k.key.clone(),
                    }
                }
            };
            let path = menu_tree::item_path(config, sections, item);
            TreeCtx::INDENT * menu_tree::depth(&path) as f32
                + 14.0
                + widgets::tree_row_text_end(ui, &label)
        })
        .fold(0.0, f32::max)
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
        .icon(crate::widgets::Icon::Folder)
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
        .icon(crate::widgets::Icon::Folder)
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
        if widgets::button_icon(ui, widgets::Icon::Image, c.tr("config-texture-browse")).clicked() {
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
/// Deletes toggle `i`. A toggle on one shape key (often one the default rules guessed) sets its key to Ignored
/// when no other toggle moves it, so the key no longer says "Toggle" and a "Reset avatar setup…" is needed to bring
/// the guess back (doc/config/toggles.md).
fn delete_toggle(config: &mut AvatarConfig, i: usize) {
    let key = match config.toggles[i].actions.as_slice() {
        [ToggleAction::ShapeKey { mesh, key, .. }]
            if config.toggles[i].only_moves_key(mesh, key) =>
        {
            Some((mesh.clone(), key.clone()))
        }
        _ => None,
    };
    config.remove_toggle(i);
    if let Some((mesh, key)) = key
        && config.toggles_moving_key(&mesh, &key).is_empty()
        && config
            .shape_keys
            .iter()
            .any(|k| k.mesh == mesh && k.key == key && k.purpose == ShapeKeyPurpose::Toggle)
    {
        config.set_purpose(&mesh, &key, ShapeKeyPurpose::Ignored);
    }
}

fn take_focus(r: &egui::Response, focus: &mut bool) {
    if std::mem::take(focus) {
        r.request_focus();
    }
}

/// A shape key slider picked in the tree: all its settings, as in Shape keys, and a delete button. Returns true
/// when it is to be deleted.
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
                    let ShapeKeyPurpose::Slider(s) = &mut k.purpose else {
                        return;
                    };
                    let (label, unity, resonite) = (&mut s.label, &mut s.unity, &mut s.resonite);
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
                    if let ShapeKeyPurpose::Slider(s) = &mut k.purpose {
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
    platform_columns(ui, c, toggle);
    c.gap(ui);
    Section::new(c.tr("config-actions"))
        .icon(crate::widgets::Icon::Toggle)
        .tip(c.tr("config-actions-hint"))
        .show(ui, |ui| {
            actions_ui(ui, c, toggle, labels, meshes, materials)
        });
    delete
}

/// What only one platform uses, a column per platform: VRChat's saved parameter.
fn platform_columns(ui: &mut egui::Ui, c: &Ctx, toggle: &mut Toggle) {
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
    } else if let Some(p) = platforms.first() {
        column(ui, *p, toggle);
    }
}

/// The picked cycler (task 078; doc/ui/toggle_editor.md, cyclers): label, menu, the option it starts with, the platforms, and
/// its options, each with a name and what it sets. Returns true when it is to be deleted.
#[allow(clippy::too_many_arguments)]
fn cycler_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    labels: &[String],
    meshes: &[String],
    materials: &[String],
    level: LevelPick<'_>,
    focus: &mut bool,
) -> bool {
    let out = left_out(c, toggle.unity, toggle.resonite);
    let mut s = Section::new(toggle.label.clone())
        .tip(c.tr("config-cycler-hint"))
        .delete(c.tr("config-delete"));
    if !out.is_empty() {
        s = s.note(
            RichText::new(c.tr_args("config-left-out", &[("platforms", out)]))
                .color(c.palette.muted),
        );
    }
    let delete = s
        .show(ui, |ui| {
            egui::Grid::new("cycler")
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
                    c.label(ui, "config-cycler-starts");
                    let entries: Vec<MenuEntry<usize>> = toggle
                        .options
                        .iter()
                        .enumerate()
                        .map(|(i, o)| MenuEntry::item(i, o.name.clone()))
                        .collect();
                    let mut start = toggle.start();
                    let shown = toggle.options[start].name.clone();
                    if Dropdown::new("start", shown)
                        .width(c.metrics.dropdown_width)
                        .show(ui, &mut start, &entries)
                    {
                        toggle.start_option = start;
                    }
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
    platform_columns(ui, c, toggle);
    c.gap(ui);
    Section::new(c.tr("config-cycler-options-title"))
        .icon(crate::widgets::Icon::Cycler)
        .tip(c.tr("config-cycler-options-hint"))
        .show(ui, |ui| options_ui(ui, c, toggle, meshes, materials));
    delete
}

/// A change to a cycler's option list, made after drawing it.
enum OptionEdit {
    Move(usize, bool),
    Remove(usize),
}

/// A cycler's options: name, order, delete (not the last one), and each option's actions.
fn options_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    meshes: &[String],
    materials: &[String],
) {
    let n = toggle.options.len();
    let names: Vec<String> = toggle.options.iter().map(|o| o.name.clone()).collect();
    let mut edit = None;
    for (i, option) in toggle.options.iter_mut().enumerate() {
        ui.push_id(("option", i), |ui| {
            Section::untitled().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let l = c.label(ui, "config-cycler-option-name");
                    widgets::text_field(
                        ui,
                        &mut option.name,
                        "",
                        c.metrics.field_width * 0.8,
                        false,
                    )
                    .labelled_by(l.id);
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let up = c.tr("config-move-up");
                    if widgets::icon_button(ui, i > 0, "▴", &up, &up).clicked() {
                        edit = Some(OptionEdit::Move(i, false));
                    }
                    let down = c.tr("config-move-down");
                    if widgets::icon_button(ui, i + 1 < n, "▾", &down, &down).clicked() {
                        edit = Some(OptionEdit::Move(i, true));
                    }
                    if n > 1
                        && widgets::close_button(ui, &c.tr("config-cycler-option-remove")).clicked()
                    {
                        edit = Some(OptionEdit::Remove(i));
                    }
                });
                if option.name.trim().is_empty()
                    || names.iter().filter(|m| **m == option.name).count() > 1
                {
                    error_line(ui, c, "config-cycler-option-name-taken");
                }
                option_actions_ui(ui, c, option, meshes, materials);
            });
        });
    }
    let start = toggle.start();
    match edit {
        Some(OptionEdit::Move(i, down)) => {
            let j = if down { i + 1 } else { i - 1 };
            toggle.options.swap(i, j);
            // the start option stays the same option
            if start == i {
                toggle.start_option = j;
            } else if start == j {
                toggle.start_option = i;
            }
        }
        Some(OptionEdit::Remove(i)) => {
            toggle.options.remove(i);
            if start > i || (start == i && start == toggle.options.len()) {
                toggle.start_option = start.saturating_sub(1);
            }
        }
        None => {}
    }
    if widgets::link(ui, true, c.tr("config-cycler-option-add")).clicked() {
        let name = unique_name(&c.tr("config-cycler-option-default"), |n| {
            toggle.options.iter().any(|o| o.name == n)
        });
        toggle.options.push(CyclerOption {
            name,
            actions: Vec::new(),
        });
    }
}

fn cycler_action_kind(a: &CyclerAction) -> ActionKind {
    match a {
        CyclerAction::Mesh { .. } => ActionKind::Mesh,
        CyclerAction::ShapeKey { .. } => ActionKind::ShapeKey,
        CyclerAction::Material { .. } => ActionKind::Material,
    }
}

/// A new option action of `kind`, keeping the mesh of the one it replaces.
fn new_cycler_action(kind: ActionKind, mesh: String) -> CyclerAction {
    match kind {
        ActionKind::Mesh => CyclerAction::Mesh { mesh, shown: true },
        ActionKind::ShapeKey => CyclerAction::ShapeKey {
            mesh,
            key: String::new(),
            value: 1.0,
        },
        ActionKind::Material => CyclerAction::Material {
            mesh,
            slot: 0,
            material: String::new(),
        },
    }
}

/// What one option of a cycler sets.
fn option_actions_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    option: &mut CyclerOption,
    meshes: &[String],
    materials: &[String],
) {
    if option.actions.is_empty() {
        c.muted(ui, c.tr("config-cycler-option-none"));
    }
    let mut models = c.mesh_names();
    models.retain(|m| !c.mesh_off(m));
    let choices = |names: &[String], current: &str| -> Vec<String> {
        let mut out = names.to_vec();
        if !current.is_empty() && c.mesh_off(current) && !out.iter().any(|n| n == current) {
            out.push(current.to_owned());
        }
        out
    };
    let w = c.metrics.dropdown_width;
    let mut remove = None;
    for (i, action) in option.actions.iter_mut().enumerate() {
        ui.push_id(("action", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut kind = cycler_action_kind(action);
                if choice_dropdown(ui, c, "kind", &mut kind, &ACTION_KINDS, w) {
                    *action = new_cycler_action(kind, action.mesh().to_owned());
                }
                match action {
                    CyclerAction::Mesh { mesh, shown } => {
                        name_dropdown(ui, c, "mesh", mesh, &choices(meshes, mesh), w);
                        widgets::checkbox(ui, shown, c.tr("config-cycler-shown"))
                            .on_hover_text(c.tr("config-cycler-shown-hint"));
                    }
                    CyclerAction::ShapeKey { mesh, key, value } => {
                        if name_dropdown(ui, c, "mesh", mesh, &choices(&models, mesh), w) {
                            key.clear();
                        }
                        name_dropdown(ui, c, "key", key, &c.shape_key_names(mesh), w);
                        widgets::unit_slider(ui, value, c.tr("config-cycler-value"));
                    }
                    CyclerAction::Material {
                        mesh,
                        slot,
                        material,
                    } => {
                        if name_dropdown(ui, c, "mesh", mesh, &choices(&models, mesh), w) {
                            *slot = 0;
                        }
                        slot_dropdown(ui, c, mesh, slot);
                        c.label(ui, "config-cycler-material-shows");
                        name_dropdown(ui, c, "material", material, materials, w);
                    }
                }
                if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
                    remove = Some(i);
                }
                if c.mesh_off(action.mesh()) {
                    c.muted(ui, c.tr("config-mesh-off-note"));
                }
            });
        });
    }
    if let Some(i) = remove {
        option.actions.remove(i);
    }
    if widgets::link(ui, true, c.tr("config-action-add")).clicked() {
        // the mesh of the last action, else the first mesh
        let mesh = option
            .actions
            .last()
            .map(|a| a.mesh().to_owned())
            .or_else(|| meshes.first().cloned())
            .unwrap_or_default();
        option
            .actions
            .push(new_cycler_action(ActionKind::ShapeKey, mesh));
    }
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
                            // "… off" in the key's name: at 1 while off (doc/config/default_rules.md, default rules)
                            (*off_value, *on_value, _) = key_toggles::values_for(key);
                        }
                        widgets::off_on_sliders(
                            ui,
                            off_value,
                            on_value,
                            c.tr("config-off"),
                            c.tr("config-on"),
                        );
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
