//! Toggles with several targets, mesh on/off or material swaps, and their exclusive groups (doc/config.md), as a
//! menu tree (task 057, [`menu_tree`]: the top menu, submenus, and on each level its toggles and shape key toggles /
//! sliders) and the picked entry's settings: the top menu's or a submenu's name, icon and colour, or a toggle.
//! Toggles on a single shape key are set on the key in the shape key part; the tree only moves them.
//! Per platform the user can set up the toggles themselves, and per toggle choose the platforms it is built for
//! (doc/config.md, excluding toggles).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use avipack_core::config::{
    AvatarConfig, ListOrder, Platform, ShapeKeyPurpose, Toggle, ToggleAction, parse_rgb,
};
use eframe::egui::{self, RichText};

use super::menu_tree::{self, Item, Sections};
use super::{
    Ctx, Side, choice_dropdown, error_line, left_out, list_row, made_for, move_buttons,
    name_dropdown, seg_choice, shape_keys, split, unique_name,
};
use crate::widgets::{self, Dropdown, MenuEntry, Section};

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

/// The tree's state: what is picked, the closed submenus, and the name typed for the picked submenu.
#[derive(Default)]
pub struct State {
    picked: Pick,
    closed: HashSet<String>,
    /// (submenu path, name typed): applied on Enter, when the field loses the keyboard, or by Rename.
    rename: Option<(String, String)>,
}

/// A change to the tree, made after drawing.
enum Act {
    Pick(Pick),
    Open(String, bool),
    AddToggle,
    AddSubmenu,
    DeleteToggle(usize),
    DeleteLevel(String),
    MoveLevel(String, String),
    SetLevel(Item, String),
}

impl State {
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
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
        // Meshes and clones can be turned on and off.
        let mut meshes = c.mesh_names();
        meshes.extend(config.clones.iter().map(|k| k.name.clone()));
        let materials = c.material_names();
        let groups: BTreeSet<String> = config
            .toggles
            .iter()
            .map(|t| t.exclusive_group.clone())
            .filter(|g| !g.is_empty())
            .collect();
        let labels: Vec<String> = config.toggles.iter().map(|t| t.label.clone()).collect();
        let sections = Sections::of(c.model());
        let levels = menu_tree::levels(config, &sections);
        let all_items = menu_tree::items(config);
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
        for item in order.iter().map(|i| Item::Toggle(*i)).chain(
            all_items
                .iter()
                .copied()
                .filter(|i| matches!(i, Item::Key(_))),
        ) {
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
                    levels: &levels,
                    picked: &self.picked,
                    closed: &self.closed,
                };
                ctx.tree(ui, &top_name, &mut acts);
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
                Pick::Top => top_ui(ui, c, config),
                Pick::Level(path) => {
                    let draft = &mut self.rename.get_or_insert_with(Default::default).1;
                    level_ui(ui, c, config, &levels, &top_name, &path, draft, &mut acts);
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
                    ) {
                        acts.push(Act::DeleteToggle(i));
                    }
                    if at != level {
                        acts.push(Act::SetLevel(Item::Toggle(i), at));
                    }
                }
                Pick::Item(Item::Key(i)) => {
                    let mut at = level.clone();
                    key_ui(ui, c, config, i, (&levels, &top_name, &mut at));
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
        for act in acts {
            self.apply(act, c, config, &sections, &level);
        }
    }

    fn apply(
        &mut self,
        act: Act,
        c: &Ctx,
        config: &mut AvatarConfig,
        sections: &Sections,
        level: &str,
    ) {
        match act {
            Act::Pick(p) => self.picked = p,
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
            Act::DeleteToggle(i) => {
                if i < config.toggles.len() {
                    config.toggles.remove(i);
                    ListOrder::removed(&mut config.list_order.toggles, i);
                }
                self.picked = if level.is_empty() {
                    Pick::Top
                } else {
                    Pick::Level(level.to_owned())
                };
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
            c.tr_count("config-menu-items", children + entries)
        };
        let current = match self.picked {
            Pick::Top => path.is_empty(),
            Pick::Level(p) => p == path,
            Pick::Item(_) => false,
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
            if list_row(ui, ("level", path), text, &note, current).clicked() {
                acts.push(Act::Pick(if path.is_empty() {
                    Pick::Top
                } else {
                    Pick::Level(path.to_owned())
                }));
            }
        });
    }

    fn entries(&self, ui: &mut egui::Ui, path: &str, acts: &mut Vec<Act>) {
        let c = self.c;
        for &item in self.on_level.get(path).into_iter().flatten() {
            let (salt, text, note) = match item {
                Item::Toggle(i) => {
                    let t = &self.config.toggles[i];
                    let note = c.tr_count("config-toggle-actions", t.actions.len());
                    (("toggle", i), t.label.clone(), note)
                }
                Item::Key(i) => {
                    let k = &self.config.shape_keys[i];
                    let (label, what) = match &k.purpose {
                        ShapeKeyPurpose::Toggle(t) => (
                            label_or(&t.label, shape_keys::auto_label(&k.key)),
                            "config-menu-key-toggle",
                        ),
                        ShapeKeyPurpose::Slider(s) => {
                            (label_or(&s.label, &k.key), "purpose-slider")
                        }
                        _ => continue,
                    };
                    (("key", i), label, c.tr(what).to_lowercase())
                }
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(Self::INDENT * menu_tree::depth(path) as f32 + 14.0);
                let current = *self.picked == Pick::Item(item);
                if list_row(ui, salt, &text, &note, current).clicked() {
                    acts.push(Act::Pick(Pick::Item(item)));
                }
            });
        }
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
fn top_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let hint = avatar_name(c, config);
    let top = &mut config.menu.top;
    Section::new(c.tr("config-menu-top-title"))
        .tip(c.tr("config-menu-top-hint"))
        .show(ui, |ui| {
            egui::Grid::new("top-menu")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-menu-name");
                    widgets::text_field(ui, &mut top.label, &hint, c.metrics.field_width, false)
                        .labelled_by(l.id);
                    ui.end_row();
                    look_rows(ui, c, &mut top.icon, &mut top.color);
                });
        });
}

/// A submenu: its name (renaming moves everything in it), the level it is in, its icon and colour.
#[allow(clippy::too_many_arguments)]
fn level_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    levels: &[String],
    top_name: &str,
    path: &str,
    draft: &mut String,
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
        .action(c.tr("config-delete"))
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
                    look_rows(ui, c, &mut icon, &mut color);
                });
        })
        .action_clicked;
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
fn look_rows(ui: &mut egui::Ui, c: &Ctx, icon: &mut String, color: &mut String) {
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
            *color = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
        }
        widgets::text_field(
            ui,
            color,
            &c.tr("config-menu-color-none"),
            c.metrics.field_width * 0.5,
            !color.is_empty() && parse_rgb(color).is_none(),
        )
        .labelled_by(l.id);
        if !color.is_empty()
            && widgets::close_button(ui, &c.tr("config-menu-color-clear")).clicked()
        {
            color.clear();
        }
        if !color.is_empty() && parse_rgb(color).is_none() {
            error_line(ui, c, "config-menu-color-invalid");
        }
        widgets::tip(ui, c.tr("config-menu-color-hint"));
    });
    ui.end_row();
}

/// Image files a menu icon can be.
const ICON_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

/// The swatch's colour while none is set.
const DEFAULT_SWATCH: [u8; 3] = [0x80, 0x80, 0x80];

/// A shape key toggle or slider picked in the tree: its label and level; its values are set in Shape keys.
fn key_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, i: usize, level: LevelPick<'_>) {
    let k = &mut config.shape_keys[i];
    let key = k.key.clone();
    let (label, hint, what, unity, resonite) = match &mut k.purpose {
        ShapeKeyPurpose::Toggle(t) => (
            &mut t.label,
            shape_keys::auto_label(&key).to_owned(),
            "config-menu-key-toggle",
            t.unity,
            t.resonite,
        ),
        ShapeKeyPurpose::Slider(s) => (
            &mut s.label,
            key.clone(),
            "purpose-slider",
            s.unity,
            s.resonite,
        ),
        _ => return,
    };
    let out = left_out(c, unity, resonite);
    let mut note = format!("{} · {}", c.tr(what).to_lowercase(), k.mesh);
    if !out.is_empty() {
        note = format!(
            "{note} · {}",
            c.tr_args("config-left-out", &[("platforms", out)])
        );
    }
    Section::new(label_or(label, &hint))
        .tip(c.tr("config-menu-key-hint"))
        .note(RichText::new(note).color(c.palette.muted))
        .show(ui, |ui| {
            egui::Grid::new("key-entry")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-label");
                    widgets::text_field(ui, label, &hint, c.metrics.field_width, false)
                        .labelled_by(l.id);
                    ui.end_row();
                    c.label(ui, "config-menu");
                    level_dropdown(ui, c, level);
                    ui.end_row();
                });
        });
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
) -> bool {
    let out = left_out(c, toggle.unity, toggle.resonite);
    let mut s = Section::new(toggle.label.clone())
        .tip(c.tr("config-toggles-hint"))
        .action(c.tr("config-delete"));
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
                        widgets::text_field(
                            ui,
                            &mut toggle.label,
                            "",
                            c.metrics.field_width,
                            false,
                        )
                        .labelled_by(l.id);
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
        .action_clicked;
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
    let models = c.mesh_names();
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
                        if name_dropdown(ui, c, "mesh", mesh, meshes, w) {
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
                        if name_dropdown(ui, c, "mesh", mesh, &models, w) {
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
                        if name_dropdown(ui, c, "mesh", mesh, &models, w) {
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
