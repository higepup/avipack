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
//! Per toggle the user chooses the platforms it is built for
//! (doc/config/targets_variants.md, excluding toggles).

mod takeover;

use crate::widgets::HintExt as _;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use avipack_core::config::{
    AvatarConfig, CyclerAction, CyclerOption, Platform, ShapeKeyPurpose, TakeTarget, Takeover,
    Toggle, ToggleAction, key_toggles, parse_rgb, split_groups,
};
use avipack_core::derived::ModelData;
use avipack_core::menu::order::{Levels, Row};
use avipack_core::setup_check::{ActionAt, Entry};
use avipack_core::targets::{ItemState, State as Menu};
use eframe::egui::{self, RichText};

use super::colour::{self, FORMATS, Format};
use super::list_edit::{self, History};
use super::marks::Place as Marked;
use super::menu_tree::{self, Clip, Drop, Item, Pasted, Place, Sections, Target};
use super::toggle_preview::Subject;
use super::{
    Ctx, Side, choice_dropdown, error_line, left_out, made_for, move_keys, name_dropdown,
    seg_choice, split, unique_name,
};
use crate::views::page;
use crate::widgets::{
    self, Detail, DropMark, Dropdown, Icon, MenuEntry, Rows, Section, TreeRowState,
};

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
    /// The exclusive group being typed for the picked toggle.
    group_draft: GroupDraft,
    /// The entries in the order the tree last showed them (for Shift+click).
    shown_order: Vec<Item>,
    /// The archived entries are listed under the tree (task 160).
    archived_open: bool,
    /// The picked entry was archived in the last frame.
    archived_pick: bool,
    /// The picked toggle's preview (task 103).
    preview: super::toggle_preview::Preview,
}

/// The field for another exclusive group (task 169): what is typed there is kept while its toggle stays picked, and
/// only `[ + Add ]` or Enter adds it.
#[derive(Default)]
struct GroupDraft {
    /// The toggle it is for: its place in the config and its label (two toggles may have the same label).
    of: Option<(usize, String)>,
    text: String,
    /// The names last added that the toggle was in already, until something else is typed.
    had: Vec<String>,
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
    pub fn preview_mesh(&self) -> Vec<egui::Pos2> {
        self.preview.mesh()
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

    /// Picks an entry a badge goes to and opens what it is folded in: its submenus, or the archived entries.
    pub fn reveal_mark(&mut self, config: &AvatarConfig, model: Option<&ModelData>, entry: Entry) {
        let item = Item::of(entry);
        let sections = Sections::of(model);
        if menu_tree::item_hidden(config, &sections, item) {
            self.archived_open = true;
        } else {
            self.open_to(&menu_tree::item_path(config, &sections, item));
        }
        self.selected.clear();
        self.confirm = None;
        self.picked = Pick::Item(item);
    }

    /// The menu tree and the picked entry on the left, the picked entry's preview on the right.
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let cell = std::cell::RefCell::new(config);
        page::with_preview(
            ui,
            "toggles",
            self,
            |s, ui| s.content(ui, c, &mut cell.borrow_mut()),
            |s, ui, outer| s.preview_ui(ui, c, &cell.borrow(), outer),
        );
    }

    fn preview_ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &AvatarConfig, outer: egui::Vec2) {
        let subject = match self.picked {
            Pick::Item(Item::Toggle(i)) => config.toggles.get(i).map(|t| Subject {
                index: i,
                label: &t.label,
                toggle: Some(t),
            }),
            // the menu's entries are the toggles, then the sliders
            Pick::Item(Item::Key(i)) => config.shape_keys.get(i).and_then(|k| match &k.purpose {
                ShapeKeyPurpose::Slider(s) => Some(Subject {
                    index: config.toggles.len()
                        + config.shape_keys[..i]
                            .iter()
                            .filter(|k| matches!(k.purpose, ShapeKeyPurpose::Slider(_)))
                            .count(),
                    label: if s.label.is_empty() { &k.key } else { &s.label },
                    toggle: None,
                }),
                _ => None,
            }),
            _ => None,
        };
        self.preview.ui(ui, c, config, subject.as_ref(), outer);
    }

    fn content(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        // A text field that had the keyboard before this frame keeps its keys (Escape there only leaves the field).
        let typing = std::mem::take(&mut self.typing) || ui.ctx().egui_wants_keyboard_input();
        // Changed elsewhere (another part, reading the files, another project): the history no longer fits it.
        if self.history.begin(config) {
            self.group_draft = GroupDraft::default();
        }
        // Meshes and clones can be turned on and off; not those that are Off in Meshes & variants (task 072).
        let mut meshes = c.mesh_names();
        meshes.extend(config.clones.iter().map(|k| k.name.clone()));
        meshes.retain(|m| !c.mesh_off(m));
        let materials = c.shown_material_names();
        let groups: BTreeSet<String> = config
            .toggles
            .iter()
            .flat_map(|t| t.exclusive_groups())
            .map(str::to_owned)
            .collect();
        let labels: Vec<String> = config.toggles.iter().map(|t| t.label.clone()).collect();
        let sections = Sections::of(c.model());
        let levels = menu_tree::levels(config, &sections);
        // Entries that only act on meshes that are Off are hidden (task 072), and so are those that act on what is no
        // longer in the model (archived, task 107); their settings are kept.
        let (all_items, hidden): (Vec<Item>, Vec<Item>) = menu_tree::items(config)
            .into_iter()
            .partition(|i| !menu_tree::item_hidden(config, &sections, *i));
        let archived: Vec<Item> = hidden
            .iter()
            .copied()
            .filter(|i| menu_tree::item_archived(config, &sections, *i))
            .collect();
        // those can be picked too, from their own list
        let pickable: Vec<Item> = all_items.iter().chain(&archived).copied().collect();
        let rows = menu_tree::shown_rows(config, &sections);
        // A pick that is gone (deleted, renamed elsewhere) falls back to the top.
        let valid = match &self.picked {
            Pick::Top => true,
            Pick::Level(p) => levels.contains(p),
            Pick::Item(i) => pickable.contains(i),
        };
        if !valid {
            self.picked = Pick::Top;
        }
        let in_archive = matches!(&self.picked, Pick::Item(i) if archived.contains(i));
        if std::mem::replace(&mut self.archived_pick, in_archive)
            && let Pick::Item(i) = self.picked
            && all_items.contains(&i)
        {
            // it acts on something again: it is back in the tree, in view
            self.open_to(&menu_tree::item_path(config, &sections, i));
            self.reveal = true;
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

        // the entries per level, for the counts, warnings and the details' column
        let on_level: HashMap<String, Vec<Item>> = rows
            .iter()
            .map(|(level, rows)| {
                let entries = rows.iter().filter_map(|r| match r {
                    Row::Entry(e) => Some(Item::of(*e)),
                    Row::Menu(_) => None,
                });
                (level.clone(), entries.collect())
            })
            .collect();
        let top_name = top_name(c, config);
        // what is on, with the exclusive groups and takeovers applied (task 150)
        let menu = config.simulate(None, None).items;
        let groups_before: Vec<Vec<String>> = config
            .toggles
            .iter()
            .map(|t| t.exclusive_groups.clone())
            .collect();
        // a name typed but not added goes when another row is picked
        let picked_toggle = match &self.picked {
            Pick::Item(Item::Toggle(i)) => Some((*i, config.toggles[*i].label.clone())),
            _ => None,
        };
        if self.group_draft.of != picked_toggle {
            self.group_draft = GroupDraft {
                of: picked_toggle,
                ..Default::default()
            };
        }

        let mut acts = Vec::new();
        // the page's end in view, not the content's, which a wide row itself moves on
        let view_right = ui.max_rect().left() + ui.clip_rect().width();
        // not dragged: wider than the other pages' lists, for the columns (dragged, the settings keep its width)
        // the page's width in view, not the content's, which the list itself widens
        let usual = c.metrics.list_width;
        let own_width = (ui.clip_rect().width() * LIST_SHARE).clamp(LIST_WIDTH.0, LIST_WIDTH.1);
        let undragged = c.list_width.get() == usual;
        if undragged {
            c.list_width.set(own_width);
        }
        c.editing.set(match self.picked {
            Pick::Item(i) => Some(i.entry()),
            _ => None,
        });
        split(ui, c, |ui, side| match side {
            Side::List => {
                let names = detail_column(ui, config, &sections, &on_level);
                let top = widgets::tree_row_text(&top_name, Some(rows[""].len()));
                let needed = names.max(widgets::tree_row_text_end(ui, &top));
                let columns = Columns::new(ui, c, config, &menu, needed);
                let left = ui.max_rect().left();
                let room = ui.max_rect().width() - columns.width();
                let detail_col = if room < DETAILS_ROOM {
                    left + names.min(room)
                } else {
                    widgets::tree_detail_column(left, room, names)
                };
                let ctx = TreeCtx {
                    c,
                    config,
                    menu: &menu,
                    columns,
                    on_level: &on_level,
                    levels: &rows,
                    picked: &self.picked,
                    closed: &self.closed,
                    dragged: self.drag.as_ref(),
                    can_paste: self.clip.is_some(),
                    reveal: std::mem::take(&mut self.reveal),
                    moved: std::mem::take(&mut self.moved),
                    selected: &self.selected,
                    detail_col,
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
                c.hidden_note(ui, hidden.len() - archived.len());
                ctx.archived(ui, &archived, &mut self.archived_open, &mut acts);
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
                .on_hover_hint(c.tr_args(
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
                }
                Pick::Item(Item::Toggle(i)) => {
                    let mut at = level.clone();
                    let turns_off: Vec<String> = config
                        .excluded_by(i)
                        .into_iter()
                        .filter(|o| all_items.contains(&Item::Toggle(*o)))
                        .map(|o| config.toggles[o].label.clone())
                        .collect();
                    let own = menu[i].own == Menu::On(true);
                    let mut starts = own;
                    let state = ToggleState {
                        groups: &groups,
                        draft: &mut self.group_draft,
                        right: view_right - c.metrics.section_padding,
                        turns_off: &turns_off,
                        forced: forced_text(c, config, &menu[i]),
                        starts: &mut starts,
                    };
                    if toggle_ui(
                        ui,
                        c,
                        &mut config.toggles[i],
                        state,
                        &labels,
                        &meshes,
                        &materials,
                        (&levels, &top_name, &mut at),
                        &mut self.focus_name,
                    ) {
                        acts.push(Act::AskDelete(Item::Toggle(i)));
                    }
                    // renamed, it is still the same toggle
                    self.group_draft.of = Some((i, config.toggles[i].label.clone()));
                    if starts != own {
                        acts.push(Act::SetStarts(i, starts));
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
        if undragged && c.list_width.get() == own_width {
            c.list_width.set(usual);
        }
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
        // A toggle that joined a group stays on there if it is on, else the first one that is (task 150).
        if let Some(i) = config
            .toggles
            .iter()
            .zip(&groups_before)
            .position(|(t, before)| t.exclusive_groups != *before)
        {
            config.settle_groups(&[i]);
            // names added one after the other with Enter are undone one by one
            self.history.own_step();
        }
        if !typing {
            self.keys(ui, &mut acts);
        }
        // Up / Down move the picked entry or submenu, or the entries picked together
        let group: Vec<Row> = match &self.picked {
            Pick::Item(i) if all_items.contains(i) => {
                let group = self.group(*i);
                group.into_iter().map(|i| Row::Entry(i.entry())).collect()
            }
            Pick::Level(p) => vec![Row::Menu(p.clone())],
            _ => Vec::new(),
        };
        if self.confirm.is_none()
            && !group.is_empty()
            && let Some(down) = move_keys(ui)
        {
            config.settle_groups(&[]);
            self.moved = menu_tree::shift(config, &sections, &group, down);
        }
        self.confirm_ui(ui, c, config, &pickable, &mut acts);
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
                after: Some(Target::Item(*item)),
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
                widgets::half_gap(ui);
                ui.label(text);
                widgets::gap(ui);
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
        // Where an older project has several of a group on, the first in the list counts: that one stays on when the
        // list changes. A pasted toggle never turns off one that was there.
        let there: Vec<usize> = match &act {
            Act::Paste(_) | Act::Duplicate | Act::Drop(_, Some(_)) | Act::DeleteToggle(_) => {
                config.settle_groups(&[]);
                (0..config.toggles.len()).collect()
            }
            _ => Vec::new(),
        };
        match act {
            Act::SetStarts(i, on) => config.set_starts_on(i, on),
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
                let mut place = self.paste_place(config, sections);
                if clip.name.is_some() {
                    // a submenu goes last
                    place.after = None;
                }
                let pasted = menu_tree::paste(config, sections, &clip, &place);
                config.settle_groups(&there);
                self.picked_pasted(pasted, &place.level);
            }
            Act::Duplicate => {
                let Some(clip) = self.copy_picked(config, sections) else {
                    return;
                };
                let place = match &self.picked {
                    Pick::Level(p) => Place {
                        level: menu_tree::parent(p),
                        after: Some(Target::Level(p.clone())),
                    },
                    _ => self.paste_place(config, sections),
                };
                let pasted = menu_tree::paste(config, sections, &clip, &place);
                config.settle_groups(&there);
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
                    exclusive_groups: Vec::new(),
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
                    exclusive_groups: Vec::new(),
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
                    exclusive_groups: Vec::new(),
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
                config.settle_groups(&[]);
                menu_tree::drop_item(config, sections, item, &Drop::Into(path.clone()));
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
    /// What every level shows, in order.
    levels: &'a Levels,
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
    /// Every toggle's state, by index ([`AvatarConfig::simulate`]).
    menu: &'a [ItemState],
    columns: Columns,
}

/// An entry's row: its id, icon, name and details.
type Look = ((&'static str, usize), Icon, String, Vec<Detail>);

impl TreeCtx<'_, '_> {
    /// Indent per level of the tree.
    const INDENT: f32 = 12.0;

    /// The top menu and what is on it, each open submenu followed by what is in it.
    fn tree(&self, ui: &mut egui::Ui, top_name: &str, acts: &mut Vec<Act>) {
        self.level_row(ui, "", top_name, acts);
        self.level(ui, "", acts);
    }

    /// What is on a level, in its order.
    fn level(&self, ui: &mut egui::Ui, level: &str, acts: &mut Vec<Act>) {
        for row in self.levels.get(level).into_iter().flatten() {
            match row {
                Row::Entry(e) => self.entry(ui, level, Item::of(*e), acts),
                Row::Menu(path) => {
                    self.level_row(ui, path, menu_tree::name(path), acts);
                    if !self.closed.contains(path) {
                        self.level(ui, path, acts);
                    }
                }
            }
        }
    }

    fn level_row(&self, ui: &mut egui::Ui, path: &str, text: &str, acts: &mut Vec<Act>) {
        let c = self.c;
        let inside = self.levels.get(path).map_or(0, Vec::len);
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
            } else if inside > 0 {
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
                if !open {
                    c.mark_inside(ui, self.marked_in(path));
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
                        Some(inside),
                        &[],
                        0.0,
                        TreeRowState {
                            kept: if path.is_empty() {
                                self.columns.width()
                            } else {
                                0.0
                            },
                            ..self.row_state(&pick)
                        },
                    )
                })
                .inner;
            if path.is_empty() {
                ui.ctx().accesskit_node_builder(r.id, |b| {
                    b.set_description(c.tr("config-menu-top-note"));
                });
                self.headings(ui, r.rect);
            }
            self.row_events(ui, &r, pick, acts);
        });
    }

    /// The headings of the columns on the right, over the top menu's row. They only have a hint on hover: clicks,
    /// drops and the right-click menu are the row's.
    fn headings(&self, ui: &egui::Ui, row: egui::Rect) {
        let c = self.c;
        let color = if self.picked == &Pick::Top {
            c.palette.on_accent
        } else {
            c.palette.muted
        };
        let columns = &self.columns;
        let mut x = row.right() - columns.width() + COLUMN_GAP;
        for (key, hint, width) in [
            (
                "config-groups-heading",
                "config-groups-heading-hint",
                columns.groups,
            ),
            (
                "config-forced-heading",
                "config-forced-heading-hint",
                columns.forced,
            ),
            (
                "config-starts-heading",
                "config-starts-heading-hint",
                columns.starts,
            ),
        ] {
            if width <= 0.0 {
                continue;
            }
            let text = c.tr(key);
            let galley = one_line(ui, &text, width, color);
            let rect = egui::Rect::from_x_y_ranges(x..=x + width, row.y_range());
            let r = ui.interact(rect, ui.scope_id().with(key), egui::Sense::hover());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &text));
            let hint = if galley.elided {
                format!("{text}: {}", c.tr(hint))
            } else {
                c.tr(hint)
            };
            let at = egui::pos2(x, row.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, color);
            r.on_hover_hint(hint);
            x += width + COLUMN_GAP;
        }
    }

    /// How many entries with a warning are in a submenu and the ones in it.
    fn marked_in(&self, path: &str) -> usize {
        self.on_level
            .iter()
            .filter(|(level, _)| menu_tree::is_within(level, path))
            .flat_map(|(_, items)| items)
            .filter(|i| self.c.marked(&Marked::Toggle(i.entry())).is_some())
            .count()
    }

    /// The archived entries: "3 entries archived ⓘ", unfolded a row for each, which can be picked to change or delete
    /// it (task 160).
    fn archived(&self, ui: &mut egui::Ui, items: &[Item], open: &mut bool, acts: &mut Vec<Act>) {
        let c = self.c;
        if items.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let label = c.tr(if *open {
                "config-archived-close"
            } else {
                "config-archived-open"
            });
            if widgets::chevron(ui, *open, &label).clicked() {
                *open = !*open;
            }
            if !*open {
                let marked = |i: &&Item| c.marked(&Marked::Toggle(i.entry())).is_some();
                c.mark_inside(ui, items.iter().filter(marked).count());
            }
            c.archived_note(ui, items.len());
        });
        if !*open {
            return;
        }
        let mut rows = Rows::new(ui, "archived", c.version, items.len());
        for &item in items {
            let Some((salt, icon, text, details)) = self.look(item) else {
                continue;
            };
            let place = Marked::Toggle(item.entry());
            rows.row_kept(ui, item, c.jumps_to(&place), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if !c.mark_wide(ui, &place, Some(MARK_WIDTH)) {
                        ui.add_space(MARK_WIDTH);
                    }
                    let pick = Pick::Item(item);
                    let state = self.row_state(&pick);
                    let r = ui
                        .push_id(salt, |ui| {
                            let col = self.detail_col;
                            widgets::tree_row(ui, icon, &text, None, &details, col, state)
                        })
                        .inner;
                    if r.clicked() {
                        acts.push(Act::PickOnly(pick));
                    }
                });
            });
        }
        rows.end(ui);
    }

    /// What an entry's row shows.
    fn look(&self, item: Item) -> Option<Look> {
        let c = self.c;
        Some(match item {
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
                    return None;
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
        })
    }

    fn entry(&self, ui: &mut egui::Ui, path: &str, item: Item, acts: &mut Vec<Act>) {
        let c = self.c;
        let Some((salt, icon, text, details)) = self.look(item) else {
            return;
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(Self::INDENT * menu_tree::depth(path) as f32);
            // a warning's triangle sits where a submenu has its chevron
            if !c.mark_wide(ui, &Marked::Toggle(item.entry()), Some(MARK_WIDTH)) {
                ui.add_space(MARK_WIDTH);
            }
            let pick = Pick::Item(item);
            // the Starts switch on the right (not for a cycler or slider): every one at the same x, so a drag
            // paints them (doc/ui/toggles.md, toggles tree)
            let starts = match item {
                Item::Toggle(i) if !self.config.toggles[i].is_cycler() => Some(i),
                _ => None,
            };
            let room = ui.max_rect().right() - self.columns.width() - ui.cursor().left();
            let room = room.max(0.0);
            let r = ui
                .push_id(salt, |ui| {
                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        widgets::tree_row(
                            ui,
                            icon,
                            &text,
                            None,
                            &details,
                            self.detail_col,
                            self.row_state(&pick),
                        )
                    })
                    .inner
                })
                .inner;
            if let Some(i) = starts {
                let forced = self.state_cells(ui, i, acts);
                // a checkbox centred under the "Default" heading; unlabelled, so every row's box paints
                // together (the label names the toggle for screen readers)
                let box_w = c.metrics.checkbox_size;
                ui.add_space(COLUMN_GAP + (self.columns.starts - box_w) / 2.0);
                let mut on = self.menu[i].own == Menu::On(true);
                let mut r = ui
                    .push_id(("starts", i), |ui| {
                        // faint while a takeover decides what shows
                        if forced.is_some() {
                            ui.multiply_opacity(0.55);
                        }
                        widgets::checkbox(ui, &mut on, "")
                    })
                    .inner;
                if let Some(takeover) = forced {
                    r = r.on_hover_hint(
                        c.tr_args("config-forced-own-hint", &[("takeover", takeover)]),
                    );
                }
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

    /// The cells between a toggle's row and its start checkbox: its exclusive groups (a click picks the row), and
    /// what a takeover that is on forces it to. Returns the takeover's label.
    fn state_cells(&self, ui: &mut egui::Ui, i: usize, acts: &mut Vec<Act>) -> Option<String> {
        let c = self.c;
        let t = &self.config.toggles[i];
        if self.columns.groups > 0.0 {
            ui.add_space(COLUMN_GAP);
        }
        let groups = t.exclusive_groups().join(", ");
        if groups.is_empty() || self.columns.groups == 0.0 {
            ui.add_space(self.columns.groups);
        } else {
            let name = c.tr_args(
                "config-groups-of",
                &[("toggle", t.label.clone()), ("groups", groups.clone())],
            );
            let r = cell(ui, &groups, &name, self.columns.groups, c.palette.muted);
            if r.on_hover_hint(groups).clicked() {
                acts.push(Act::PickOnly(Pick::Item(Item::Toggle(i))));
            }
        }
        if self.columns.forced > 0.0 {
            ui.add_space(COLUMN_GAP);
        }
        let (Some(text), Some(by)) = (
            forced_text(c, self.config, &self.menu[i]),
            self.menu[i].forced_by,
        ) else {
            ui.add_space(self.columns.forced);
            return None;
        };
        let on = self.menu[i].effective == Menu::On(true);
        let state = c.tr(if on { "config-on" } else { "config-off" });
        let name = format!("{}: {text}", t.label);
        cell(ui, &state, &name, self.columns.forced, c.palette.accent).on_hover_hint(text);
        Some(self.config.toggles[by].label.clone())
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
            kept: 0.0,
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

    /// The drop under pointer position `p`, and how to show it: on the top menu's row into it; on a submenu's row
    /// before it (its upper quarter), after it (its lower quarter) or into it; on an entry's row before or after it (by
    /// half). After an open submenu is after what is in it: the line is drawn there, as far left as the submenu's row.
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
        let target = match row {
            Pick::Top => None,
            Pick::Level(l) => Some(Target::Level(l.clone())),
            Pick::Item(i) => Some(Target::Item(*i)),
        };
        let edge = if matches!(row, Pick::Level(_)) {
            0.25
        } else {
            0.5
        };
        let (drop, mark) = match (target, row) {
            (Some(t), _) if frac < edge => (Drop::Before(t), line(rect.top())),
            (Some(t), _) if frac >= 1.0 - edge => {
                // below everything that is in it
                let inside = |p: &Pick| match (row, p) {
                    (Pick::Level(l), Pick::Level(p)) => menu_tree::is_within(p, l),
                    (Pick::Level(l), Pick::Item(i)) => {
                        menu_tree::is_within(&menu_tree::item_path(self.config, sections, *i), l)
                    }
                    _ => false,
                };
                let last = rows.iter().rev().find(|(_, p)| inside(p));
                (Drop::After(t), line(last.map_or(rect, |(r, _)| r).bottom()))
            }
            (_, Pick::Level(l)) => (Drop::Into(l.clone()), DropMark::Into(*rect)),
            _ => (Drop::Into(String::new()), DropMark::Into(*rect)),
        };
        let ok = match dragged {
            // not next to itself either
            Pick::Level(path) => {
                row != dragged && menu_tree::can_drop_level(self.config, sections, path, &drop)
            }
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

/// The list's width until it is dragged: this share of the page, at least and at most so wide.
const LIST_SHARE: f32 = 0.55;
const LIST_WIDTH: (f32, f32) = (240.0, 420.0);

/// The room for a warning's triangle before an entry: a submenu's chevron.
const MARK_WIDTH: f32 = 14.0;

/// Space before each column on the right of the tree.
const COLUMN_GAP: f32 = 8.0;

/// The most of the list's width the exclusive groups take; longer ones are cut with `…`.
const GROUPS_SHARE: f32 = 0.33;

/// The names and details keep at least this share of the list's width before the groups get any.
const NAME_SHARE: f32 = 0.45;

/// With less room than this for name and details, the names are shown whole and the details get what is left.
const DETAILS_ROOM: f32 = 230.0;

/// A list narrower than this cuts the "Forced" heading.
const NARROW_LIST: f32 = 270.0;

/// The widths of the columns on the right of the tree: a toggle's exclusive groups, what a takeover forces it to
/// (only while one does, else 0), and its start checkbox.
#[derive(Clone, Copy)]
struct Columns {
    groups: f32,
    forced: f32,
    starts: f32,
}

impl Columns {
    /// `names`: the width the longest name takes.
    fn new(ui: &egui::Ui, c: &Ctx, config: &AvatarConfig, menu: &[ItemState], names: f32) -> Self {
        let width = |text: String| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let g = ui
                .painter()
                .layout_no_wrap(text, font, egui::Color32::PLACEHOLDER);
            // a hair more, so the text at its own width is never cut
            g.size().x.ceil() + 1.0
        };
        // no narrower than the heading's longest word
        let heading = c.tr("config-groups-heading");
        let whole = width(heading.clone());
        let least = heading
            .split_whitespace()
            .map(|word| width(word.to_owned()))
            .fold(0.0, f32::max);
        let groups = config
            .toggles
            .iter()
            .map(|t| width(t.exclusive_groups().join(", ")))
            .fold(least, f32::max);
        let list = ui.max_rect().width();
        let mut columns = Columns {
            groups: 0.0,
            forced: 0.0,
            starts: width(c.tr("config-starts-heading")).max(c.metrics.checkbox_size),
        };
        if menu.iter().any(|i| i.forced_by.is_some()) {
            columns.forced = width(c.tr("config-off")).max(width(c.tr("config-on")));
            // the heading is cut where the list is narrow
            if list >= NARROW_LIST {
                columns.forced = columns.forced.max(width(c.tr("config-forced-heading")));
            }
        }
        // in a narrow list the names come before the groups: without room for the heading's longest word there is no
        // column (the picked toggle's box names its group)
        let share = list * NAME_SHARE;
        let rest = list - columns.width();
        columns.groups = groups
            .min((list * GROUPS_SHARE).max(least))
            .min(rest - share);
        // the heading whole where the names (up to their share) leave the room, before the details
        if rest - COLUMN_GAP - names.min(share) >= whole {
            columns.groups = columns.groups.max(whole);
        }
        if columns.groups < least {
            columns.groups = 0.0;
        }
        columns
    }

    /// What they take on the right of the tree, with the gaps before them.
    fn width(&self) -> f32 {
        let forced = if self.forced > 0.0 {
            self.forced + COLUMN_GAP
        } else {
            0.0
        };
        let groups = if self.groups > 0.0 {
            self.groups + COLUMN_GAP
        } else {
            0.0
        };
        groups + forced + COLUMN_GAP + self.starts + 2.0
    }
}

/// `text` on one line, cut with `…` at `width`.
fn one_line(ui: &egui::Ui, text: &str, width: f32, color: egui::Color32) -> Arc<egui::Galley> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

/// A text cell of a column: one line, cut with `…` at `width`. `name` is what screen readers say.
fn cell(
    ui: &mut egui::Ui,
    text: &str,
    name: &str,
    width: f32,
    color: egui::Color32,
) -> egui::Response {
    let galley = one_line(ui, text, width, color);
    let size = egui::vec2(width, galley.size().y);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    ui.painter().galley(rect.min, galley, color);
    r
}

/// "Forced off by Bikini while it is on" for an entry a takeover forces.
fn forced_text(c: &Ctx, config: &AvatarConfig, item: &ItemState) -> Option<String> {
    let takeover = config.toggles.get(item.forced_by?)?.label.clone();
    let key = if item.effective == Menu::On(true) {
        "config-forced-on"
    } else {
        "config-forced-off"
    };
    Some(c.tr_args(key, &[("takeover", takeover)]))
}

/// How far right of the tree's left edge the entries' details start (task 102): after the longest entry name with
/// its indent, so the details of every row, in every submenu, start in one column.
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

/// The first box of a picked entry or submenu: `── ⓘ [ Delete ] ──`. Its name is not in the top line, the Label or
/// Name field right below and the list have it (task 159); screen readers still get it.
fn entry_section(c: &Ctx, name: &str, hint: String) -> Section {
    let delete = c.tr_args("config-delete-named", &[("name", name.to_owned())]);
    Section::new(name)
        .title_unseen()
        .tip(hint)
        .delete(c.tr("config-delete"), delete)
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
    let hint = c.tr_args("config-menu-submenu-hint", &[("parent", parent_text)]);
    let delete = entry_section(c, menu_tree::name(path), hint)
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
                &crate::thumbnails::Texture::File(icon.as_str().into()),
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
        colour::well(ui, c, color, &c.tr("config-menu-color-pick"));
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
    entry_section(c, &label_or(&label, &hint), c.tr("config-menu-key-hint"))
        .note(RichText::new(note).color(c.palette.muted))
        .show(ui, |ui| {
            if let Some(text) = c.marks.action(Entry::Slider(i), ActionAt::Slider) {
                ui.horizontal_wrapped(|ui| {
                    c.mark_action(ui, ActionAt::Slider);
                    ui.label(RichText::new(text).color(c.palette.warning));
                });
            }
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
                    made_for(ui, c, unity, resonite, [None, None]);
                    ui.end_row();
                    if let ShapeKeyPurpose::Slider(s) = &mut k.purpose {
                        c.label(ui, "config-default-value");
                        widgets::unit_slider(ui, &mut s.default_value, "");
                        ui.end_row();
                        if c.unity() {
                            c.label(ui, "platform-unity");
                            widgets::checkbox(ui, &mut s.saved, c.tr("config-saved"))
                                .on_hover_hint(c.tr("config-saved-hint"));
                            ui.end_row();
                        }
                        if c.resonite() {
                            c.label(ui, "platform-resonite");
                            widgets::Slider::new(&mut s.resonite_step, 0.01..=1.0)
                                .label(c.tr("config-resonite-step"))
                                .show(ui)
                                .on_hover_hint(c.tr("config-resonite-step-hint"));
                            ui.end_row();
                        }
                    }
                });
        })
        .delete_clicked
}

/// What the picked toggle's box shows of the other entries, and its start state.
struct ToggleState<'a> {
    /// The exclusive groups in use.
    groups: &'a BTreeSet<String>,
    /// The field for another group.
    draft: &'a mut GroupDraft,
    /// Where a box ends when the page is not scrolled sideways.
    right: f32,
    /// The toggles it turns off (labels).
    turns_off: &'a [String],
    /// What a takeover that is on forces it to ([`forced_text`]).
    forced: Option<String>,
    /// Whether it starts on, as its group leaves it; changed by its switch.
    starts: &'a mut bool,
}

/// The picked toggle; `level` is the level it is on, changed by its Menu dropdown. Returns true when it is to be
/// deleted.
#[allow(clippy::too_many_arguments)]
fn toggle_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    state: ToggleState<'_>,
    labels: &[String],
    meshes: &[String],
    materials: &[String],
    level: LevelPick<'_>,
    focus: &mut bool,
) -> bool {
    let out = left_out(c, toggle.unity, toggle.resonite);
    let mut s = entry_section(c, &toggle.label, c.tr("config-toggles-hint"));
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
                    label_row(ui, c, &mut toggle.label, labels, focus);
                    c.label(ui, "config-menu");
                    level_dropdown(ui, c, level);
                    ui.end_row();
                    group_rows(ui, c, toggle, state.groups, state.draft, state.right);
                    if !state.turns_off.is_empty() {
                        let toggles = [("toggles", state.turns_off.join(", "))];
                        note_row(ui, c, c.tr_args("config-exclusive-turns-off", &toggles));
                    }
                    c.label(ui, "config-starts");
                    seg_choice(
                        ui,
                        c,
                        state.starts,
                        &[(false, "config-off"), (true, "config-on")],
                    );
                    ui.end_row();
                    if let Some(forced) = state.forced {
                        note_row(ui, c, forced);
                    }
                    c.label(ui, "config-built-for");
                    made_for(ui, c, &mut toggle.unity, &mut toggle.resonite, [None, None]);
                    ui.end_row();
                });
        })
        .delete_clicked;
    c.gap(ui);
    platform_box(ui, c, toggle);
    Section::new(c.tr("config-actions"))
        .icon(crate::widgets::Icon::Toggle)
        .tip(c.tr("config-actions-hint"))
        .show(ui, |ui| {
            actions_ui(ui, c, toggle, labels, meshes, materials)
        });
    delete
}

/// A row of a box's grid with only a muted text, under the field it is about.
fn note_row(ui: &mut egui::Ui, c: &Ctx, text: String) {
    ui.label("");
    ui.scope(|ui| {
        ui.set_max_width(c.metrics.field_width);
        ui.add(egui::Label::new(RichText::new(text).color(c.palette.muted)).wrap());
    });
    ui.end_row();
}

/// Puts a toggle in the exclusive groups named in `text` (between its commas). A name that differs from a group in
/// use only in upper and lower case is that group. Returns the groups named that it was in already.
fn add_groups(toggle: &mut Toggle, text: &str, in_use: &BTreeSet<String>) -> Vec<String> {
    let mut had = Vec::new();
    for typed in split_groups(text) {
        let groups = || in_use.iter().chain(&toggle.exclusive_groups);
        let same = |g: &&String| g.to_lowercase() == typed.to_lowercase();
        let name = groups()
            .find(|g| **g == typed)
            .or_else(|| groups().find(same))
            .cloned()
            .unwrap_or(typed);
        if toggle.exclusive_groups.contains(&name) {
            had.push(name);
        } else {
            toggle.exclusive_groups.push(name);
        }
    }
    had
}

/// The width of the dropdown beside the field for another group, unless its text needs more.
const PICK_WIDTH: f32 = 84.0;
/// The field for another group is at least this wide.
const GROUP_FIELD_MIN: f32 = 87.0;
/// The width of [`widgets::tip`].
const TIP_WIDTH: f32 = 14.0;

/// The picked toggle's exclusive groups: a chip each with a `✕`, on as many rows of the grid as they need, then the
/// field for another name with its `[ + Add ]` and the groups in use to pick from. Only the button, Enter and a pick
/// add; losing the keyboard doesn't. `right`: where the box ends ([`ToggleState::right`]).
fn group_rows(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    in_use: &BTreeSet<String>,
    draft: &mut GroupDraft,
    right: f32,
) {
    let l = c.label(ui, "config-exclusive-group");
    let room = c.metrics.field_width;
    let gap = ui.spacing().item_spacing.x;
    let mut rows: Vec<Vec<&String>> = Vec::new();
    let mut used = f32::INFINITY;
    for g in &toggle.exclusive_groups {
        let w = widgets::removable_chip_width(ui, g, room);
        match rows.last_mut() {
            Some(row) if used + gap + w <= room => {
                row.push(g);
                used += gap + w;
            }
            _ => {
                rows.push(vec![g]);
                used = w;
            }
        }
    }
    let mut removed = None;
    for row in rows {
        ui.horizontal(|ui| {
            for g in row {
                let remove = c.tr_args("config-exclusive-remove", &[("group", g.clone())]);
                if widgets::removable_chip(ui, g, &remove, room) {
                    removed = Some(g.clone());
                }
            }
        });
        ui.end_row();
        ui.label("");
    }
    // Pick an existing group instead of typing it again.
    let others: Vec<MenuEntry<String>> = in_use
        .iter()
        .filter(|g| !toggle.exclusive_groups.contains(g))
        .map(|g| MenuEntry::item(g.clone(), g.clone()))
        .collect();
    ui.horizontal(|ui| {
        let add = c.tr("config-exclusive-add");
        let pick = c.tr("config-exclusive-pick");
        // the field and its button are as wide as the other fields; with the dropdown the field gives way when the
        // window is narrow
        let mut width = room - widgets::button_width(ui, &add) - gap;
        if !others.is_empty() {
            let rest = widgets::button_width(ui, &add) + PICK_WIDTH + TIP_WIDTH + 3.0 * gap;
            width = width
                .min(right - ui.cursor().left() - rest)
                .max(GROUP_FIELD_MIN);
        }
        // an id of its own: the rows of chips above come and go while the field has the keyboard
        let id = egui::Id::unique(("toggle-group", draft.of.as_ref().map(|(i, _)| *i)));
        let hint = c.tr("config-exclusive-name");
        let field = |ui: &mut egui::Ui| {
            widgets::text_field(ui, &mut draft.text, &hint, width, false).labelled_by(l.id)
        };
        let r = ui
            .scope_builder(egui::UiBuilder::new().scope_id(id), field)
            .inner;
        if r.changed() {
            draft.had.clear();
        }
        let left_with = |key| r.lost_focus() && ui.input(|i| i.key_pressed(key));
        let enter = left_with(egui::Key::Enter);
        if enter {
            // for the next name
            r.request_focus();
        }
        if left_with(egui::Key::Escape) {
            draft.text.clear();
        }
        let named = !split_groups(&draft.text).is_empty();
        let label = c.tr("config-exclusive-add-label");
        let clicked = widgets::button_enabled_labelled(ui, named, &add, &label).clicked();
        if named && (enter || clicked) {
            draft.had = add_groups(toggle, &draft.text, in_use);
            draft.text.clear();
        }
        if !others.is_empty() {
            let mut picked = String::new();
            if Dropdown::new("groups", pick)
                .width(PICK_WIDTH)
                .show(ui, &mut picked, &others)
            {
                toggle.exclusive_groups.push(picked);
                draft.had.clear();
            }
        }
        widgets::tip(ui, c.tr("config-exclusive-group-hint"));
    });
    ui.end_row();
    draft.had.retain(|g| removed.as_ref() != Some(g));
    if !draft.had.is_empty() {
        let groups = [("groups", draft.had.join(", "))];
        note_row(ui, c, c.tr_args("config-exclusive-had", &groups));
    }
    if let Some(name) = removed {
        toggle.exclusive_groups.retain(|g| *g != name);
    }
}

/// What only one platform uses, a box per platform that has such a setting: VRChat's saved parameter. Resonite has
/// none for a toggle, so it has no box (task 140).
fn platform_box(ui: &mut egui::Ui, c: &Ctx, toggle: &mut Toggle) {
    if !c.unity() {
        return;
    }
    Section::untitled().show(ui, |ui| {
        widgets::heading(ui, c.tr(super::platform_key(Platform::Unity)));
        widgets::checkbox(ui, &mut toggle.saved, c.tr("config-saved-worlds"))
            .on_hover_hint(c.tr("config-saved-hint"));
    });
    c.gap(ui);
}

/// `[ ▴ ] [ ▾ ]` at the start of a row, moving it in its list. Returns whether it goes down, when pressed.
fn move_buttons(ui: &mut egui::Ui, c: &Ctx, can_up: bool, can_down: bool) -> Option<bool> {
    let mut moved = None;
    let spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 2.0;
    let up = c.tr("config-move-up");
    if widgets::icon_button(ui, can_up, "▴", &up, &up).clicked() {
        moved = Some(false);
    }
    ui.spacing_mut().item_spacing.x = spacing;
    let down = c.tr("config-move-down");
    if widgets::icon_button(ui, can_down, "▾", &down, &down).clicked() {
        moved = Some(true);
    }
    moved
}

/// The Label row of a picked entry's grid; an error under the field when the label is empty or `labels` (every
/// toggle's) has it twice. The error is a row of its own, so the label stays beside the field.
fn label_row(ui: &mut egui::Ui, c: &Ctx, label: &mut String, labels: &[String], focus: &mut bool) {
    let l = c.label(ui, "config-label");
    let r = widgets::text_field(ui, label, "", c.metrics.field_width, false).labelled_by(l.id);
    take_focus(&r, focus);
    ui.end_row();
    if label.trim().is_empty() || labels.iter().filter(|l| *l == label).count() > 1 {
        ui.label("");
        error_line(ui, c, "config-toggle-label-taken");
        ui.end_row();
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
    let mut s = entry_section(c, &toggle.label, c.tr("config-cycler-hint"));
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
                    label_row(ui, c, &mut toggle.label, labels, focus);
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
                    made_for(ui, c, &mut toggle.unity, &mut toggle.resonite, [None, None]);
                    ui.end_row();
                });
        })
        .delete_clicked;
    c.gap(ui);
    platform_box(ui, c, toggle);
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

/// A cycler's options: delete (not the last one), order, name, and each option's actions.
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
                ui.horizontal(|ui| {
                    if n > 1 {
                        let which = c.tr_args(
                            "config-cycler-option-delete",
                            &[("option", option.name.clone())],
                        );
                        if widgets::danger_labelled(ui, c.tr("config-delete"), &which).clicked() {
                            edit = Some(OptionEdit::Remove(i));
                        }
                    }
                    if let Some(down) = move_buttons(ui, c, i > 0, i + 1 < n) {
                        edit = Some(OptionEdit::Move(i, down));
                    }
                    let l = c.label(ui, "config-cycler-option-name");
                    // narrower rather than on a line of its own, away from its label
                    let width = ui.available_width().min(c.metrics.field_width * 0.8);
                    widgets::text_field(ui, &mut option.name, "", width.max(100.0), false)
                        .labelled_by(l.id);
                });
                if option.name.trim().is_empty()
                    || names.iter().filter(|m| **m == option.name).count() > 1
                {
                    error_line(ui, c, "config-cycler-option-name-taken");
                }
                option_actions_ui(ui, c, i, option, meshes, materials);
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

/// What option `n` of a cycler sets.
fn option_actions_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    n: usize,
    option: &mut CyclerOption,
    meshes: &[String],
    materials: &[String],
) {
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
                c.mark_action(ui, ActionAt::Option(n, i));
                let mut kind = cycler_action_kind(action);
                if choice_dropdown(ui, c, "kind", &mut kind, &ACTION_KINDS, w) {
                    *action = new_cycler_action(kind, action.mesh().to_owned());
                }
                match action {
                    CyclerAction::Mesh { mesh, shown } => {
                        name_dropdown(ui, c, "mesh", mesh, &choices(meshes, mesh), w);
                        widgets::checkbox(ui, shown, c.tr("config-cycler-shown"))
                            .on_hover_hint(c.tr("config-cycler-shown-hint"));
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
                c.mark_action(ui, ActionAt::Action(i));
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
                            .on_hover_hint(c.tr("config-action-mesh-on-hint"));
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
                            // "hide …" or "… off" in the key's name: at 1 while off (doc/config/default_rules.md, default rules)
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
                                .on_hover_hint(c.tr("config-uv-discard-hint"));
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
