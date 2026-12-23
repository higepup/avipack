//! The toggles' menu as a tree (task 057, doc/ui/toggles.md): the levels (the top menu and its submenus) and what sits on
//! each, worked out from the config's `menu` paths, and the edits the Toggles part makes on them (new submenu,
//! rename, delete, move an entry to another level). Pure functions over [`AvatarConfig`], unit tested below.
//!
//! A path is the submenu's names from the top, joined by `/`; the top menu is the empty path. Toggles say where
//! they go with their `menu`; a shape key toggle or slider with an empty `menu` goes in its Blender section, so its
//! level is that section (doc/config/default_rules.md, shape keys), and one placed at the top while it has a section stores `/`
//! (a path with no names: the top level).
//!
//! Task 069 adds what the tree's right-click menu, keys and drag and drop do: copy an entry or a submenu ([`Clip`]),
//! paste it into a level or right after an entry, duplicate, and move an entry or a submenu to where it is dropped
//! ([`Drop`]).
//!
//! The order of a level's toggles, sliders and submenus is one free order (task 168), kept by
//! [`avipack_core::menu::order`]: the functions here work out a level's new rows and store them there.

use std::collections::{HashMap, HashSet};

use avipack_core::config::{AvatarConfig, MenuPlace, ShapeKeyPurpose, Submenu, Toggle};
use avipack_core::derived::ModelData;
use avipack_core::menu::order::{self, Levels, Row};
use avipack_core::setup_check::Entry;
use serde::{Deserialize, Serialize};

/// The Blender section of each shape key, by (mesh, key).
#[derive(Default)]
pub(super) struct Sections(HashMap<(String, String), String>, Option<InModel>);

/// What the model has, for telling which entries act only on things no longer in it ([`item_archived`]).
#[derive(Default)]
pub(super) struct InModel {
    meshes: HashSet<String>,
    keys: HashSet<(String, String)>,
    materials: HashSet<String>,
}

impl Sections {
    pub fn of(model: Option<&ModelData>) -> Self {
        let mut map = HashMap::new();
        for m in model.into_iter().flat_map(|m| &m.meshes) {
            for k in &m.shape_keys {
                if let Some(s) = &k.section {
                    map.insert((m.name.clone(), k.name.clone()), s.clone());
                }
            }
        }
        let in_model = model.map(|m| InModel {
            meshes: m.meshes.iter().map(|m| m.name.clone()).collect(),
            keys: m
                .meshes
                .iter()
                .flat_map(|m| {
                    m.shape_keys
                        .iter()
                        .map(|k| (m.name.clone(), k.name.clone()))
                })
                .collect(),
            materials: m.materials.iter().map(|m| m.name.clone()).collect(),
        });
        Self(map, in_model)
    }

    fn get(&self, mesh: &str, key: &str) -> String {
        self.0
            .get(&(mesh.to_owned(), key.to_owned()))
            .map(|s| norm(s))
            .unwrap_or_default()
    }
}

/// An entry of the menu: a toggle (position in `toggles`; one on a shape key too) or a shape key slider (position
/// in `shapeKeys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Item {
    Toggle(usize),
    Key(usize),
}

/// A path with its names trimmed and empty names dropped (`" a / /b "` -> `a/b`).
pub(super) fn norm(path: &str) -> String {
    path.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// `parent/name` (just `name` under the top).
pub(super) fn join(parent: &str, name: &str) -> String {
    norm(&format!("{parent}/{name}"))
}

/// The level a path sits in (the top for a submenu of the top).
pub(super) fn parent(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(p, _)| p.to_owned())
        .unwrap_or_default()
}

/// A submenu's own name, the path's last part.
pub(super) fn name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

/// How many levels below the top a path is (0 for the top).
pub(super) fn depth(path: &str) -> usize {
    if path.is_empty() {
        0
    } else {
        path.matches('/').count() + 1
    }
}

/// The rest of `path` below `level` (empty for the level itself), if `path` is the level or inside it.
fn below<'a>(path: &'a str, level: &str) -> Option<&'a str> {
    if level.is_empty() {
        return Some(path);
    }
    if path == level {
        return Some("");
    }
    path.strip_prefix(level)?.strip_prefix('/')
}

/// `path` with `old` at its start replaced by `new`, if it is `old` or inside it.
fn rebase(path: &str, old: &str, new: &str) -> Option<String> {
    below(path, old).map(|rest| join(new, rest))
}

/// Whether `path` is `level` or inside it.
pub(super) fn is_within(path: &str, level: &str) -> bool {
    below(path, level).is_some()
}

/// The menu entries: every toggle (those on one shape key included), then every shape key slider.
pub(super) fn items(config: &AvatarConfig) -> Vec<Item> {
    let keys = config
        .shape_keys
        .iter()
        .enumerate()
        .filter(|(_, k)| matches!(k.purpose, ShapeKeyPurpose::Slider(_)))
        .map(|(i, _)| Item::Key(i));
    (0..config.toggles.len())
        .map(Item::Toggle)
        .chain(keys)
        .collect()
}

/// The level an entry is on.
pub(super) fn item_path(config: &AvatarConfig, sections: &Sections, item: Item) -> String {
    match item {
        Item::Toggle(i) => config
            .toggles
            .get(i)
            .map(|t| norm(&t.menu))
            .unwrap_or_default(),
        Item::Key(i) => {
            let Some(k) = config.shape_keys.get(i) else {
                return String::new();
            };
            let ShapeKeyPurpose::Slider(s) = &k.purpose else {
                return String::new();
            };
            let menu = &s.menu;
            if menu.trim().is_empty() {
                sections.get(&k.mesh, &k.key)
            } else {
                norm(menu)
            }
        }
    }
}

/// Puts an entry on the level `path`. A slider in its key's own section stores an empty `menu`; one at the top
/// while it has a section stores `/`.
pub(super) fn set_item_path(
    config: &mut AvatarConfig,
    sections: &Sections,
    item: Item,
    path: &str,
) {
    let path = norm(path);
    match item {
        Item::Toggle(i) => {
            if let Some(t) = config.toggles.get_mut(i) {
                t.menu = path;
            }
        }
        Item::Key(i) => {
            let Some(k) = config.shape_keys.get_mut(i) else {
                return;
            };
            let section = sections.get(&k.mesh, &k.key);
            let stored = if path == section {
                String::new()
            } else if path.is_empty() {
                "/".to_owned()
            } else {
                path
            };
            if let ShapeKeyPurpose::Slider(s) = &mut k.purpose {
                s.menu = stored;
            }
        }
    }
}

/// The entries with their levels, the ones the tree hides last (so they decide no submenu's place).
fn entries(config: &AvatarConfig, sections: &Sections) -> Vec<(Entry, String)> {
    let (mut all, hidden): (Vec<Item>, Vec<Item>) = items(config)
        .into_iter()
        .partition(|i| !item_hidden(config, sections, *i));
    all.extend(hidden);
    all.into_iter()
        .map(|i| (i.entry(), item_path(config, sections, i)))
        .collect()
}

/// What is on every level, in order, the hidden entries too.
fn all_rows(config: &AvatarConfig, sections: &Sections) -> Levels {
    order::levels(config, &entries(config, sections))
}

/// What the tree shows on every level, in order: no hidden entries ([`item_hidden`]), no submenus only they make.
pub(super) fn shown_rows(config: &AvatarConfig, sections: &Sections) -> Levels {
    let mut levels = all_rows(config, sections);
    let mut shown: HashSet<String> = HashSet::new();
    let paths = config.menu.submenus.iter().map(|s| norm(&s.path));
    let of_entries = items(config)
        .into_iter()
        .filter(|i| !item_hidden(config, sections, *i))
        .map(|i| item_path(config, sections, i));
    for mut path in paths.chain(of_entries) {
        while !path.is_empty() && shown.insert(path.clone()) {
            path = parent(&path);
        }
    }
    levels.retain(|l, _| l.is_empty() || shown.contains(l));
    for rows in levels.values_mut() {
        rows.retain(|r| match r {
            Row::Entry(e) => !item_hidden(config, sections, Item::of(*e)),
            Row::Menu(p) => shown.contains(p),
        });
    }
    levels
}

/// The submenus of `rows` in the tree's order.
pub(super) fn submenus_of(rows: &Levels) -> Vec<String> {
    let menus = order::walk(rows).into_iter().filter_map(|r| match r {
        Row::Menu(p) => Some(p.clone()),
        Row::Entry(_) => None,
    });
    menus.collect()
}

/// Every submenu in the tree's order, parents before their children: the ones in `menu.submenus` and the ones only
/// entries name. Each path's parents are listed too (a toggle in `a/b` makes `a`).
pub(super) fn levels(config: &AvatarConfig, sections: &Sections) -> Vec<String> {
    submenus_of(&all_rows(config, sections))
}

/// Stores the order of one level.
fn store(config: &mut AvatarConfig, sections: &Sections, level: &str, rows: Vec<Row>) {
    let entries = entries(config, sections);
    order::store(config, &entries, level, rows);
}

/// Whether the tree hides an entry: it only acts on meshes that are Off ([`item_off`]) or is archived
/// ([`item_archived`]).
pub(super) fn item_hidden(config: &AvatarConfig, sections: &Sections, item: Item) -> bool {
    item_off(config, item) || item_archived(config, sections, item)
}

/// Whether an entry is archived (task 107): it acts on a mesh, shape key or material that is no longer in the
/// model, and on nothing else that is (the rest only on meshes that are Off). The tree hides it, its settings kept;
/// it is back once the model has what it acts on again. An action not set up yet (no name) is not missing, and
/// before the model is read nothing is archived.
pub(super) fn item_archived(config: &AvatarConfig, sections: &Sections, item: Item) -> bool {
    use avipack_core::config::{CyclerAction, TakeTarget, ToggleAction};
    let Some(m) = &sections.1 else {
        return false;
    };
    let mesh_gone = |mesh: &str| {
        !mesh.is_empty()
            && !m.meshes.contains(mesh)
            && !config.clones.iter().any(|c| c.name == mesh)
    };
    let key_gone = |mesh: &str, key: &str| {
        mesh_gone(mesh) || (!key.is_empty() && !m.keys.contains(&(mesh.to_owned(), key.to_owned())))
    };
    let material_gone = |mesh: &str, material: &str| {
        mesh_gone(mesh) || (!material.is_empty() && !m.materials.contains(material))
    };
    // (missing, Off) per action: archived when one is missing and every other is missing or Off
    let judge = |gone: bool, mesh: &str| (gone, gone || config.mesh_excluded(mesh));
    let all =
        |v: Vec<(bool, bool)>| v.iter().any(|(gone, _)| *gone) && v.iter().all(|(_, out)| *out);
    match item {
        Item::Toggle(i) => {
            let Some(t) = config.toggles.get(i) else {
                return false;
            };
            let mut v: Vec<(bool, bool)> = t
                .actions
                .iter()
                .map(|a| match a {
                    ToggleAction::Mesh { mesh, .. } => judge(mesh_gone(mesh), mesh),
                    ToggleAction::ShapeKey { mesh, key, .. } => judge(key_gone(mesh, key), mesh),
                    ToggleAction::Material { mesh, material, .. } => {
                        judge(material_gone(mesh, material), mesh)
                    }
                })
                .collect();
            v.extend(t.options.iter().flat_map(|o| &o.actions).map(|a| match a {
                CyclerAction::Mesh { mesh, .. } => judge(mesh_gone(mesh), mesh),
                CyclerAction::ShapeKey { mesh, key, .. } => judge(key_gone(mesh, key), mesh),
                CyclerAction::Material { mesh, material, .. } => {
                    judge(material_gone(mesh, material), mesh)
                }
            }));
            // a takeover's mesh, shape key and material targets (a group or toggle is no model part)
            v.extend(
                t.takeover
                    .iter()
                    .flat_map(|x| &x.takes)
                    .filter_map(TakeTarget::action)
                    .map(|a| match a {
                        CyclerAction::Mesh { mesh, .. } => judge(mesh_gone(&mesh), &mesh),
                        CyclerAction::ShapeKey { mesh, key, .. } => {
                            judge(key_gone(&mesh, &key), &mesh)
                        }
                        CyclerAction::Material { mesh, material, .. } => {
                            judge(material_gone(&mesh, &material), &mesh)
                        }
                    }),
            );
            all(v)
        }
        Item::Key(i) => config
            .shape_keys
            .get(i)
            .is_some_and(|k| key_gone(&k.mesh, &k.key)),
    }
}

/// Whether an entry only acts on meshes that are Off in Meshes & variants: the tree hides it, its settings kept
/// (task 072).
pub(super) fn item_off(config: &AvatarConfig, item: Item) -> bool {
    match item {
        Item::Toggle(i) => config
            .toggles
            .get(i)
            .is_some_and(|t| config.toggle_excluded(avipack_core::targets::ToggleRef::of(t))),
        Item::Key(i) => config
            .shape_keys
            .get(i)
            .is_some_and(|k| config.mesh_excluded(&k.mesh)),
    }
}

/// Every entry in the order the tree shows them with everything open; the hidden ones (archived ones too) last.
pub(super) fn tree_order(config: &AvatarConfig, sections: &Sections) -> Vec<Item> {
    let rows = shown_rows(config, sections);
    let shown = order::walk(&rows).into_iter().filter_map(|r| match r {
        Row::Entry(e) => Some(Item::of(*e)),
        Row::Menu(_) => None,
    });
    let hidden = items(config)
        .into_iter()
        .filter(|i| item_hidden(config, sections, *i));
    shown.chain(hidden).collect()
}

/// The `menu.submenus` entry of `path`, made when it has none.
pub(super) fn submenu_mut<'a>(config: &'a mut AvatarConfig, path: &str) -> &'a mut Submenu {
    let at = config
        .menu
        .submenus
        .iter()
        .position(|s| norm(&s.path) == path);
    let i = at.unwrap_or_else(|| {
        config.menu.submenus.push(Submenu {
            path: path.to_owned(),
            ..Default::default()
        });
        config.menu.submenus.len() - 1
    });
    &mut config.menu.submenus[i]
}

/// The `menu.submenus` entry of `path`, if it has one.
pub(super) fn submenu<'a>(config: &'a AvatarConfig, path: &str) -> Option<&'a Submenu> {
    config.menu.submenus.iter().find(|s| norm(&s.path) == path)
}

/// Makes a new submenu named `name` (numbered when taken) under `parent`; returns its path.
pub(super) fn add_submenu(
    config: &mut AvatarConfig,
    sections: &Sections,
    parent: &str,
    name: &str,
) -> String {
    let taken: HashSet<String> = levels(config, sections).into_iter().collect();
    let name = super::unique_name(name, |n| taken.contains(&join(parent, n)));
    let path = join(parent, &name);
    submenu_mut(config, &path);
    path
}

/// Moves level `old` (with everything in it) to `new`: every entry and submenu inside it gets the new path. When
/// `new` is a level already, the two are merged (their entries side by side; a look set on `old` fills what `new`
/// leaves empty). Returns whether it merged. Nothing happens for an empty `new` or the top.
pub(super) fn move_level(
    config: &mut AvatarConfig,
    sections: &Sections,
    old: &str,
    new: &str,
) -> bool {
    let new = norm(new);
    if old.is_empty() || new.is_empty() || new == old {
        return false;
    }
    let merged = levels(config, sections).contains(&new);
    for item in items(config) {
        if let Some(p) = rebase(&item_path(config, sections, item), old, &new) {
            set_item_path(config, sections, item, &p);
        }
    }
    for s in &mut config.menu.submenus {
        if let Some(p) = rebase(&norm(&s.path), old, &new) {
            s.path = p;
        }
    }
    dedupe(config);
    config.list_order.submenus_moved(|p| rebase(p, old, &new));
    if !merged && parent(old) != parent(&new) {
        // on another level: last there
        let place = MenuPlace::Submenu(new);
        config.list_order.menu.retain(|p| *p != place);
    }
    merged
}

/// Deletes level `path`: what is in it moves up to its parent, to where the submenu was (entries and submenus; a
/// submenu named like one there merges with it, in that one's place).
pub(super) fn delete_level(config: &mut AvatarConfig, sections: &Sections, path: &str) {
    if path.is_empty() {
        return;
    }
    let up = parent(path);
    let old = all_rows(config, sections);
    for item in items(config) {
        if let Some(rest) = below(&item_path(config, sections, item), path) {
            let p = join(&up, rest);
            set_item_path(config, sections, item, &p);
        }
    }
    config.menu.submenus.retain(|s| norm(&s.path) != path);
    for s in &mut config.menu.submenus {
        if let Some(rest) = below(&norm(&s.path), path) {
            s.path = join(&up, rest);
        }
    }
    dedupe(config);
    let moved = |p: &str| below(p, path).map(|rest| join(&up, rest));
    config
        .list_order
        .menu
        .retain(|p| !matches!(p, MenuPlace::Submenu(p) if norm(p) == path));
    config.list_order.submenus_moved(moved);
    let mut rows: Vec<Row> = Vec::new();
    let on = |level: &str| old.get(level).into_iter().flatten();
    for row in on(&up) {
        match row {
            Row::Menu(p) if p == path => rows.extend(on(path).filter_map(|r| match r {
                Row::Menu(p) => {
                    let row = Row::Menu(moved(p)?);
                    // one named like the deleted submenu itself takes its place
                    let taken = row != Row::Menu(path.to_owned()) && on(&up).any(|r| *r == row);
                    (!taken).then_some(row)
                }
                entry => Some(entry.clone()),
            })),
            row => rows.push(row.clone()),
        }
    }
    store(config, sections, &up, rows);
}

/// One `menu.submenus` entry per path (the first; a later one's icon and colour fill what it leaves empty).
fn dedupe(config: &mut AvatarConfig) {
    let mut out: Vec<Submenu> = Vec::new();
    for mut s in std::mem::take(&mut config.menu.submenus) {
        s.path = norm(&s.path);
        if s.path.is_empty() {
            continue;
        }
        match out.iter_mut().find(|o| o.path == s.path) {
            Some(o) => {
                if o.icon.is_empty() {
                    o.icon = s.icon;
                }
                if o.color.is_empty() {
                    o.color = s.color;
                }
            }
            None => out.push(s),
        }
    }
    config.menu.submenus = out;
}

/// Moves the rows `group` one place up or down, each on its own level past the toggle, slider or submenu next to it,
/// keeping their order: the one in front moves first, and one that would pass another of the group that can't go
/// further stays behind it. Hidden rows are passed over: a move always changes what the tree shows. Returns whether
/// any moved.
pub(super) fn shift(
    config: &mut AvatarConfig,
    sections: &Sections,
    group: &[Row],
    down: bool,
) -> bool {
    let shown = shown_rows(config, sections);
    let mut moved = false;
    for (level, mut rows) in all_rows(config, sections) {
        if !rows.iter().any(|r| group.contains(r)) {
            continue;
        }
        let shown = shown.get(&level).map_or(&[][..], Vec::as_slice);
        if down {
            rows.reverse();
        }
        let mut changed = false;
        for row in rows.clone().iter().filter(|r| group.contains(r)) {
            let Some(at) = rows.iter().position(|r| r == row) else {
                continue;
            };
            let to = rows[..at].iter().rposition(|r| shown.contains(r));
            if let Some(to) = to.filter(|to| !group.contains(&rows[*to])) {
                let row = rows.remove(at);
                rows.insert(to, row);
                changed = true;
            }
        }
        if changed {
            if down {
                rows.reverse();
            }
            store(config, sections, &level, rows);
            moved = true;
        }
    }
    moved
}

/// Puts `row`, which is on `level` already, before or after the row `next_to` there, else in its usual place (an
/// entry after the last one of its kind, a submenu last).
fn put(
    config: &mut AvatarConfig,
    sections: &Sections,
    level: &str,
    row: Row,
    next_to: Option<(&Row, bool)>,
) {
    let mut rows = all_rows(config, sections).remove(level).unwrap_or_default();
    rows.retain(|r| *r != row);
    let beside =
        next_to.and_then(|(r, after)| Some(rows.iter().position(|x| x == r)? + usize::from(after)));
    let at = beside.unwrap_or_else(|| order::usual_place(&rows, &row));
    rows.insert(at, row);
    store(config, sections, level, rows);
}

// ---------------------------------------------------------------- copy, paste, duplicate, move (task 069)

/// What Copy takes: a toggle, or a submenu with everything in it. Paths are relative to the copied submenu (the
/// empty path is the submenu itself, with its look). A shape key toggle is copied as a toggle with one shape key
/// action (a key has one purpose, so a second one on the same key can only be a toggle); a slider can't be copied
/// and is left out of a copied submenu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Clip {
    /// Marks the clipboard text as a copied menu entry (`avipack-menu`), so other text pasted is not read as one.
    kind: String,
    /// The copied submenu's name; `None` for a copied toggle.
    pub name: Option<String>,
    pub submenus: Vec<Submenu>,
    pub toggles: Vec<Toggle>,
    /// The order of what is in a copied submenu (its toggles by their position here).
    #[serde(default)]
    order: Vec<MenuPlace>,
}

const CLIP_KIND: &str = "avipack-menu";

impl Clip {
    /// The clip as clipboard text (JSON).
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// A clip from clipboard text, if it is one.
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str::<Self>(text.trim())
            .ok()
            .filter(|c| c.kind == CLIP_KIND)
    }
}

/// Whether `item` can be copied (a slider can't).
pub(super) fn can_copy(config: &AvatarConfig, item: Item) -> bool {
    match item {
        Item::Toggle(i) => i < config.toggles.len(),
        Item::Key(_) => false,
    }
}

/// An entry as a toggle with its menu path `menu` (none for a slider).
fn as_toggle(config: &AvatarConfig, item: Item, menu: String) -> Option<Toggle> {
    match item {
        Item::Toggle(i) => config.toggles.get(i).map(|t| Toggle { menu, ..t.clone() }),
        Item::Key(_) => None,
    }
}

/// Copies an entry.
pub(super) fn copy_item(config: &AvatarConfig, item: Item) -> Option<Clip> {
    Some(Clip {
        kind: CLIP_KIND.to_owned(),
        name: None,
        submenus: Vec::new(),
        toggles: vec![as_toggle(config, item, String::new())?],
        order: Vec::new(),
    })
}

/// Copies submenu `path` with the toggles in it, in the user's list order (sliders can't be copied).
pub(super) fn copy_level(config: &AvatarConfig, sections: &Sections, path: &str) -> Option<Clip> {
    if path.is_empty() {
        return None;
    }
    let submenus = std::iter::once(path.to_owned())
        .chain(
            levels(config, sections)
                .into_iter()
                .filter(|l| l != path && is_within(l, path)),
        )
        .map(|l| {
            let look = submenu(config, &l).cloned().unwrap_or_default();
            Submenu {
                path: below(&l, path).unwrap_or_default().to_owned(),
                ..look
            }
        })
        .collect();
    let mut toggles = Vec::new();
    let mut order = Vec::new();
    for i in config.toggle_order() {
        let item = Item::Toggle(i);
        let at = item_path(config, sections, item);
        if let Some(rel) = below(&at, path)
            && let Some(t) = as_toggle(config, item, rel.to_owned())
        {
            toggles.push(t);
            order.push(i);
        }
    }
    let order = order::walk(&all_rows(config, sections))
        .into_iter()
        .filter_map(|r| match r {
            Row::Entry(Entry::Toggle(i)) => {
                let at = order.iter().position(|o| o == i)?;
                Some(MenuPlace::Toggle(at))
            }
            Row::Menu(p) if p != path => Some(MenuPlace::Submenu(below(p, path)?.to_owned())),
            _ => None,
        })
        .collect();
    Some(Clip {
        kind: CLIP_KIND.to_owned(),
        name: Some(name(path).to_owned()),
        submenus,
        toggles,
        order,
    })
}

/// A name for a copy of `name`: its number (`Hat 2`) dropped, then numbered like a new one.
pub(super) fn copy_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let base = match name.rsplit_once(' ') {
        Some((b, n)) if !b.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => {
            b
        }
        _ => name,
    };
    super::unique_name(base, taken)
}

/// Where a paste goes: into `level`, right after the row `after` when given.
#[derive(Clone, Debug, Default)]
pub(super) struct Place {
    pub level: String,
    pub after: Option<Target>,
}

/// What a paste made: the entry or submenu to pick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Pasted {
    Item(Item),
    Level(String),
}

/// Pastes `clip` at `place`: toggles get free labels, a submenu a free name in its level. Returns what to pick.
pub(super) fn paste(
    config: &mut AvatarConfig,
    sections: &Sections,
    clip: &Clip,
    place: &Place,
) -> Option<Pasted> {
    let level = norm(&place.level);
    let (root, picked) = match &clip.name {
        Some(n) => {
            let taken: HashSet<String> = levels(config, sections).into_iter().collect();
            let fresh = copy_name(n, |x| taken.contains(&join(&level, x)));
            let root = join(&level, &fresh);
            (root.clone(), Some(Pasted::Level(root)))
        }
        None => (level.clone(), None),
    };
    let first_new = config.toggles.len();
    for t in &clip.toggles {
        let label = copy_name(&t.label, |n| config.toggles.iter().any(|t| t.label == n));
        config.toggles.push(Toggle {
            label,
            menu: join(&root, &t.menu),
            ..t.clone()
        });
    }
    let first = (!clip.toggles.is_empty()).then_some(first_new);
    let mut after = place.after.as_ref().map(Target::row);
    if clip.name.is_some() {
        let copies = clip.submenus.iter().map(|s| Submenu {
            path: join(&root, &s.path),
            ..s.clone()
        });
        config.menu.submenus.extend(copies);
        dedupe(config);
        let next_to = after.as_ref().map(|r| (r, true));
        put(config, sections, &level, Row::Menu(root.clone()), next_to);
        // inside it the order of the original
        let order: Vec<Row> = clip
            .order
            .iter()
            .filter_map(|p| match p {
                MenuPlace::Toggle(i) => Some(Row::Entry(Entry::Toggle(first_new + i))),
                MenuPlace::Submenu(p) => Some(Row::Menu(join(&root, p))),
                MenuPlace::Slider { .. } => None,
            })
            .collect();
        for (l, mut rows) in all_rows(config, sections) {
            if is_within(&l, &root) && rows.len() > 1 {
                rows.sort_by_key(|r| order.iter().position(|o| o == r));
                store(config, sections, &l, rows);
            }
        }
    } else if after.is_some() {
        for i in first_new..config.toggles.len() {
            let row = Row::Entry(Entry::Toggle(i));
            let next_to = after.as_ref().map(|r| (r, true));
            put(config, sections, &level, row.clone(), next_to);
            after = Some(row);
        }
    }
    picked.or(first.map(|i| Pasted::Item(Item::Toggle(i))))
}

/// Where a dragged row is dropped: into a level (in its usual place there), or before / after a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Drop {
    Into(String),
    Before(Target),
    After(Target),
}

/// A row of the tree a drop is next to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Item(Item),
    Level(String),
}

impl Target {
    pub fn row(&self) -> Row {
        match self {
            Target::Item(i) => Row::Entry(i.entry()),
            Target::Level(p) => Row::Menu(norm(p)),
        }
    }
}

impl Drop {
    /// The row it is next to, and whether after it.
    fn next_to(&self) -> Option<(Row, bool)> {
        match self {
            Drop::Into(_) => None,
            Drop::Before(t) => Some((t.row(), false)),
            Drop::After(t) => Some((t.row(), true)),
        }
    }
}

/// Whether submenu `path` may be dropped at `drop` (not into itself or a submenu inside it).
pub(super) fn can_drop_level(
    config: &AvatarConfig,
    sections: &Sections,
    path: &str,
    drop: &Drop,
) -> bool {
    let to = drop_level(config, sections, drop);
    !path.is_empty() && !is_within(&to, path)
}

/// The level a drop puts things on.
fn drop_level(config: &AvatarConfig, sections: &Sections, drop: &Drop) -> String {
    match drop {
        Drop::Into(l) => norm(l),
        Drop::Before(Target::Level(l)) | Drop::After(Target::Level(l)) => parent(l),
        Drop::Before(Target::Item(i)) | Drop::After(Target::Item(i)) => {
            item_path(config, sections, *i)
        }
    }
}

/// Moves an entry to where it was dropped: onto the drop's level, before or after the row it was dropped next to.
/// Returns whether anything changed.
pub(super) fn drop_item(
    config: &mut AvatarConfig,
    sections: &Sections,
    item: Item,
    drop: &Drop,
) -> bool {
    let row = Row::Entry(item.entry());
    let next_to = drop.next_to();
    if next_to.as_ref().is_some_and(|(r, _)| *r == row) {
        return false;
    }
    let before = config.clone();
    let to = drop_level(config, sections, drop);
    set_item_path(config, sections, item, &to);
    let next_to = next_to.as_ref().map(|(r, after)| (r, *after));
    put(config, sections, &to, row, next_to);
    *config != before
}

/// Moves submenu `path` to where it was dropped: into the drop's level under a free name (numbered when the level
/// has one of that name; dragging never merges), and before / after the row it was dropped next to (else last in
/// its level). Returns the submenu's new path, or `None` when it can't go there.
pub(super) fn drop_level_at(
    config: &mut AvatarConfig,
    sections: &Sections,
    path: &str,
    drop: &Drop,
) -> Option<String> {
    if !can_drop_level(config, sections, path, drop) {
        return None;
    }
    let next_to = drop.next_to();
    if next_to
        .as_ref()
        .is_some_and(|(r, _)| *r == Row::Menu(path.to_owned()))
    {
        return Some(path.to_owned());
    }
    let to = drop_level(config, sections, drop);
    let new = if parent(path) == to {
        path.to_owned()
    } else {
        let taken: HashSet<String> = levels(config, sections).into_iter().collect();
        let n = super::unique_name(name(path), |x| taken.contains(&join(&to, x)));
        join(&to, &n)
    };
    move_level(config, sections, path, &new);
    // it keeps existing without the entries that made it
    submenu_mut(config, &new);
    let next_to = next_to.as_ref().map(|(r, after)| (r, *after));
    put(config, sections, &to, Row::Menu(new.clone()), next_to);
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::config::{ShapeKeyConfig, Slider, Toggle};

    fn toggle(label: &str, menu: &str) -> Toggle {
        Toggle {
            label: label.into(),
            menu: menu.into(),
            default_on: false,
            exclusive_groups: Vec::new(),
            options: Vec::new(),
            start_option: 0,
            takeover: None,
            saved: true,
            unity: true,
            resonite: true,
            actions: Vec::new(),
        }
    }

    /// A slider on a key of Body.
    fn key_slider(key: &str, menu: &str) -> ShapeKeyConfig {
        ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Body".into(),
            key: key.into(),
            purpose: ShapeKeyPurpose::Slider(Slider {
                menu: menu.into(),
                ..Default::default()
            }),
        }
    }

    /// The stored menu of the slider on Jacket_off.
    fn jacket_menu(c: &AvatarConfig) -> &str {
        match &c.shape_keys[0].purpose {
            ShapeKeyPurpose::Slider(s) => &s.menu,
            _ => panic!("Jacket_off is a slider"),
        }
    }

    fn sections() -> Sections {
        Sections(
            HashMap::from([(
                ("Body".to_owned(), "Jacket_off".to_owned()),
                "Outfit".to_owned(),
            )]),
            None,
        )
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            toggles: vec![
                toggle("Hat", ""),
                toggle("Coat", "Clothes/Winter"),
                toggle("Shirt", "Clothes"),
            ],
            shape_keys: vec![
                key_slider("Jacket_off", ""),
                ShapeKeyConfig {
                    bake: false,
                    default_value: 0.0,
                    mesh: "Body".into(),
                    key: "Smile".into(),
                    purpose: ShapeKeyPurpose::Slider(Slider {
                        menu: "Face".into(),
                        ..Default::default()
                    }),
                },
            ],
            ..Default::default()
        }
    }

    /// The direct submenus of `level`, in [`levels`] order.
    fn children<'a>(levels: &'a [String], level: &str) -> Vec<&'a String> {
        levels.iter().filter(|p| parent(p) == level).collect()
    }

    fn paths(c: &AvatarConfig) -> Vec<String> {
        items(c)
            .into_iter()
            .map(|i| item_path(c, &sections(), i))
            .collect()
    }

    #[test]
    fn paths_are_normalised() {
        assert_eq!(norm(" a / /b/ "), "a/b");
        assert_eq!(norm("/"), "");
        assert_eq!(join("", "x"), "x");
        assert_eq!(join("a", "b/c"), "a/b/c");
        assert_eq!(parent("a/b/c"), "a/b");
        assert_eq!(parent("a"), "");
        assert_eq!(name("a/b"), "b");
        assert_eq!(depth(""), 0);
        assert_eq!(depth("a/b"), 2);
        assert!(is_within("a/b", "a") && is_within("a", "a") && is_within("a", ""));
        assert!(!is_within("ab", "a"));
    }

    #[test]
    fn levels_come_from_submenus_and_entries_parents_first() {
        let mut c = config();
        c.menu.submenus.push(Submenu {
            path: "Extra/Deep".into(),
            ..Default::default()
        });
        assert_eq!(
            levels(&c, &sections()),
            [
                "Extra",
                "Extra/Deep",
                "Clothes",
                "Clothes/Winter",
                "Outfit",
                "Face"
            ]
        );
        // A shape key in a section is on that level; "/" puts it at the top.
        assert_eq!(
            paths(&c),
            ["", "Clothes/Winter", "Clothes", "Outfit", "Face"]
        );
        set_item_path(&mut c, &sections(), Item::Key(0), "");
        assert_eq!(jacket_menu(&c), "/");
        assert_eq!(item_path(&c, &sections(), Item::Key(0)), "");
        set_item_path(&mut c, &sections(), Item::Key(0), "Outfit");
        assert_eq!(jacket_menu(&c), "");
    }

    #[test]
    fn new_submenus_are_numbered_under_their_parent() {
        let mut c = config();
        assert_eq!(add_submenu(&mut c, &sections(), "", "Submenu"), "Submenu");
        assert_eq!(add_submenu(&mut c, &sections(), "", "Submenu"), "Submenu 2");
        assert_eq!(
            add_submenu(&mut c, &sections(), "Clothes", "Winter"),
            "Clothes/Winter 2"
        );
        assert_eq!(c.menu.submenus.len(), 3);
    }

    #[test]
    fn renaming_rewrites_every_path_below() {
        let mut c = config();
        submenu_mut(&mut c, "Clothes/Winter").color = "#ff0000".into();
        assert!(!move_level(&mut c, &sections(), "Clothes", "Outfits"));
        assert_eq!(
            paths(&c),
            ["", "Outfits/Winter", "Outfits", "Outfit", "Face"]
        );
        assert_eq!(c.menu.submenus[0].path, "Outfits/Winter");
        // A section's level: the keys in it get the new path stored.
        assert!(!move_level(&mut c, &sections(), "Outfit", "Jackets"));
        assert_eq!(jacket_menu(&c), "Jackets");
        // Onto an existing name: merged, the look kept.
        submenu_mut(&mut c, "Face").icon = "face.png".into();
        assert!(move_level(&mut c, &sections(), "Outfits/Winter", "Face"));
        assert_eq!(paths(&c), ["", "Face", "Outfits", "Jackets", "Face"]);
        let face: Vec<_> = c
            .menu
            .submenus
            .iter()
            .filter(|s| s.path == "Face")
            .collect();
        assert_eq!(face.len(), 1);
        assert_eq!(
            (face[0].icon.as_str(), face[0].color.as_str()),
            ("face.png", "#ff0000")
        );
        // Nothing for the top or an empty name.
        assert!(!move_level(&mut c, &sections(), "", "x"));
        assert!(!move_level(&mut c, &sections(), "Face", " / "));
        assert_eq!(paths(&c), ["", "Face", "Outfits", "Jackets", "Face"]);
    }

    #[test]
    fn deleting_moves_everything_up() {
        let mut c = config();
        submenu_mut(&mut c, "Clothes").icon = "c.png".into();
        submenu_mut(&mut c, "Clothes/Winter/Deep");
        delete_level(&mut c, &sections(), "Clothes");
        assert_eq!(paths(&c), ["", "Winter", "", "Outfit", "Face"]);
        assert_eq!(
            c.menu
                .submenus
                .iter()
                .map(|s| s.path.as_str())
                .collect::<Vec<_>>(),
            ["Winter/Deep"]
        );
        // A section's key moved to the top keeps it there with "/".
        delete_level(&mut c, &sections(), "Outfit");
        assert_eq!(paths(&c), ["", "Winter", "", "", "Face"]);
        assert_eq!(jacket_menu(&c), "/");
    }

    /// The whole tree in its order: labels, shape keys, and submenu paths with a `/` at the end.
    fn tree(c: &AvatarConfig) -> Vec<String> {
        order::walk(&all_rows(c, &sections()))
            .into_iter()
            .map(|r| match r {
                Row::Entry(Entry::Toggle(i)) => c.toggles[*i].label.clone(),
                Row::Entry(Entry::Slider(i)) => c.shape_keys[*i].key.clone(),
                Row::Menu(p) => format!("{p}/"),
            })
            .collect()
    }

    fn t(i: usize) -> Row {
        Row::Entry(Entry::Toggle(i))
    }

    fn menu(path: &str) -> Row {
        Row::Menu(path.into())
    }

    /// Up and Down go past toggles, sliders and submenus of the level, and an order as before task 168 is stored as before.
    #[test]
    fn everything_moves_past_everything_on_its_level() {
        let mut c = config();
        c.toggles.push(toggle("Gloves", "Clothes"));
        let start = [
            "Hat",
            "Clothes/",
            "Shirt",
            "Gloves",
            "Clothes/Winter/",
            "Coat",
            "Outfit/",
            "Jacket_off",
            "Face/",
            "Smile",
        ];
        assert_eq!(tree(&c), start);
        let s = sections();
        assert!(shift(&mut c, &s, &[t(3)], false));
        assert_eq!(c.list_order.toggles, [0, 1, 3, 2]);
        assert!(!shift(&mut c, &s, &[t(3)], false), "the first");
        assert!(shift(&mut c, &s, &[t(3)], true));
        assert!(c.list_order.is_empty());
        // past the submenu in its level
        assert!(shift(&mut c, &s, &[t(3)], true));
        assert_eq!(
            tree(&c)[1..6],
            ["Clothes/", "Shirt", "Clothes/Winter/", "Coat", "Gloves"]
        );
        assert!(!shift(&mut c, &s, &[t(3)], true), "the last");
        // the submenu back down, and the top's submenu above the toggle
        assert!(shift(&mut c, &s, &[menu("Clothes/Winter")], true));
        assert!(c.list_order.is_empty());
        assert_eq!(tree(&c), start);
        assert!(shift(&mut c, &s, &[menu("Clothes")], false));
        assert_eq!(tree(&c)[..2], ["Clothes/", "Shirt"]);
        assert_eq!(tree(&c)[5], "Hat");
        assert!(!shift(&mut c, &s, &[menu("Clothes")], false));
        // mixed, together: the one in front is stopped, the other closes up
        let group = [t(0), menu("Face")];
        assert!(shift(&mut c, &s, &group, true));
        assert_eq!(
            tree(&c)[5..],
            ["Outfit/", "Jacket_off", "Hat", "Face/", "Smile"]
        );
        assert!(!shift(&mut c, &s, &group, true));
    }

    /// Hidden entries are passed over, and the order of what is hidden is kept.
    #[test]
    fn moves_pass_over_hidden_entries() {
        let mut c = config();
        c.toggles.push(toggle("Off", ""));
        c.toggles[3].actions = vec![avipack_core::config::ToggleAction::Mesh {
            mesh: "Gone".into(),
            on: true,
        }];
        c.excluded_meshes.push("Gone".into());
        assert!(shift(&mut c, &sections(), &[menu("Clothes")], false));
        assert_eq!(tree(&c)[..2], ["Clothes/", "Shirt"]);
        let shown = shown_rows(&c, &sections());
        assert_eq!(shown[""][..2], [menu("Clothes"), t(0)]);
        assert!(!shift(&mut c, &sections(), &[menu("Clothes")], false));
    }

    /// A submenu between toggles and before the first one, a toggle and a slider next to submenus.
    #[test]
    fn dropped_rows_stand_anywhere() {
        let mut c = config();
        let s = sections();
        c.toggles.push(toggle("Belt", ""));
        let before = |x| Drop::Before(Target::Item(Item::Toggle(x)));
        drop_level_at(&mut c, &s, "Clothes", &before(3)).unwrap();
        assert_eq!(
            tree(&c)[..6],
            [
                "Hat",
                "Clothes/",
                "Shirt",
                "Clothes/Winter/",
                "Coat",
                "Belt"
            ]
        );
        drop_level_at(&mut c, &s, "Clothes", &before(0)).unwrap();
        assert_eq!(tree(&c)[0], "Clothes/");
        // out of its submenu, between the toggles
        let after = Drop::After(Target::Item(Item::Toggle(0)));
        assert_eq!(
            drop_level_at(&mut c, &s, "Clothes/Winter", &after).unwrap(),
            "Winter"
        );
        assert_eq!(
            tree(&c)[..6],
            ["Clothes/", "Shirt", "Hat", "Winter/", "Coat", "Belt"]
        );
        // a toggle and a slider after a submenu's row
        let after = Drop::After(Target::Level("Winter".into()));
        assert!(drop_item(&mut c, &s, Item::Toggle(2), &after));
        assert!(drop_item(&mut c, &s, Item::Key(1), &after));
        assert_eq!(
            tree(&c),
            [
                "Clothes/",
                "Hat",
                "Winter/",
                "Coat",
                "Smile",
                "Shirt",
                "Belt",
                "Outfit/",
                "Jacket_off"
            ]
        );
        // saved and read again: the same
        let read = AvatarConfig::from_json(&c.to_json()).unwrap();
        assert_eq!(tree(&read), tree(&c));
        // a new toggle after the last toggle, a new submenu last
        c.toggles.push(toggle("New", ""));
        add_submenu(&mut c, &s, "", "Extra");
        assert_eq!(
            tree(&c)[6..],
            ["Belt", "New", "Outfit/", "Jacket_off", "Extra/"]
        );
    }

    /// The order follows renamed, moved, deleted and copied submenus.
    #[test]
    fn a_free_order_survives_other_edits() {
        let mut c = config();
        let s = sections();
        shift(&mut c, &s, &[menu("Clothes")], false);
        shift(&mut c, &s, &[menu("Clothes/Winter")], false);
        assert_eq!(
            tree(&c)[..5],
            ["Clothes/", "Clothes/Winter/", "Coat", "Shirt", "Hat"]
        );
        // a duplicate has the original's order
        let clip = copy_level(&c, &s, "Clothes").unwrap();
        let clip = Clip::from_text(&clip.to_text()).unwrap();
        let place = Place {
            level: String::new(),
            after: Some(Target::Level("Clothes".into())),
        };
        paste(&mut c, &s, &clip, &place);
        assert_eq!(
            tree(&c)[4..9],
            [
                "Clothes 2/",
                "Clothes 2/Winter/",
                "Coat 2",
                "Shirt 2",
                "Hat"
            ]
        );
        move_level(&mut c, &s, "Clothes 2", "Spare");
        assert_eq!(tree(&c)[4..6], ["Spare/", "Spare/Winter/"]);
        c.remove_toggle(0);
        assert_eq!(tree(&c)[7..9], ["Shirt 2", "Outfit/"]);
        // deleted: what is in it stands where it stood
        delete_level(&mut c, &s, "Spare");
        assert_eq!(tree(&c)[4..7], ["Winter/", "Coat 2", "Shirt 2"]);
        delete_level(&mut c, &s, "Clothes");
        // its Winter is the one that is there already
        assert_eq!(tree(&c)[..4], ["Shirt", "Winter/", "Coat", "Coat 2"]);
        // into another level: last there
        move_level(&mut c, &s, "Winter", "Face/Winter");
        assert_eq!(tree(&c).last().unwrap(), "Coat 2");
    }

    /// Stale, repeated and missing names: every thing once, at its usual place when not named.
    #[test]
    fn a_broken_order_heals() {
        let mut c = config();
        c.list_order.menu = serde_json::from_str(
            r#"["Face", 9, "Gone", " Face ", {"mesh": "Body", "key": "No"}, 2, 2, "Clothes"]"#,
        )
        .unwrap();
        assert_eq!(
            tree(&c),
            [
                "Hat",
                "Face/",
                "Smile",
                "Clothes/",
                "Shirt",
                "Clothes/Winter/",
                "Coat",
                "Outfit/",
                "Jacket_off"
            ]
        );
        // the next edit stores only what is there
        shift(&mut c, &sections(), &[menu("Face")], false);
        let text = c.to_json();
        assert!(!text.contains("Gone") && !text.contains("\"No\""));
        assert_eq!(tree(&c)[..3], ["Face/", "Smile", "Hat"]);
    }

    #[test]
    fn copies_paste_after_the_entry_or_into_the_level() {
        let mut c = config();
        let hat = copy_item(&c, Item::Toggle(0)).unwrap();
        // Next to the picked entry: right after it, on its level, numbered.
        let place = Place {
            level: String::new(),
            after: Some(Target::Item(Item::Toggle(0))),
        };
        assert_eq!(
            paste(&mut c, &sections(), &hat, &place),
            Some(Pasted::Item(Item::Toggle(3)))
        );
        assert_eq!(tree(&c)[..4], ["Hat", "Hat 2", "Clothes/", "Shirt"]);
        // Into a picked submenu: last.
        let place = Place {
            level: "Clothes".into(),
            ..Default::default()
        };
        paste(&mut c, &sections(), &hat, &place);
        assert_eq!(c.toggles[4].label, "Hat 3");
        assert_eq!(c.toggles[4].menu, "Clothes");
        // A copy of "Hat 2" is "Hat 4", not "Hat 2 2".
        assert_eq!(
            copy_name("Hat 2", |n| c.toggles.iter().any(|t| t.label == n)),
            "Hat 4"
        );
        // Clipboard text round trip; other text is no clip.
        assert_eq!(Clip::from_text(&hat.to_text()), Some(hat));
        assert_eq!(Clip::from_text("{\"name\":null}"), None);
        assert_eq!(Clip::from_text("hello"), None);
    }

    #[test]
    fn a_slider_is_not_copied() {
        let c = config();
        assert!(can_copy(&c, Item::Toggle(0)));
        assert!(!can_copy(&c, Item::Key(0)));
        assert!(copy_item(&c, Item::Key(0)).is_none());
    }

    #[test]
    fn a_submenu_copies_with_what_is_in_it() {
        let mut c = config();
        submenu_mut(&mut c, "Clothes").color = "#112233".into();
        let clip = copy_level(&c, &sections(), "Clothes").unwrap();
        assert_eq!(clip.name.as_deref(), Some("Clothes"));
        assert_eq!(
            clip.submenus
                .iter()
                .map(|s| s.path.as_str())
                .collect::<Vec<_>>(),
            ["", "Winter"]
        );
        assert_eq!(clip.submenus[0].color, "#112233");
        assert!(copy_level(&c, &sections(), "").is_none());
        // Duplicated next to the original: "Clothes 2" with its own copies.
        let place = Place {
            level: String::new(),
            after: Some(Target::Level("Clothes".into())),
        };
        assert_eq!(
            paste(&mut c, &sections(), &clip, &place),
            Some(Pasted::Level("Clothes 2".into()))
        );
        assert_eq!(
            levels(&c, &sections())[..4],
            ["Clothes", "Clothes/Winter", "Clothes 2", "Clothes 2/Winter"]
        );
        assert_eq!(c.toggles[3].label, "Coat 2");
        assert_eq!(c.toggles[3].menu, "Clothes 2/Winter");
        assert_eq!(c.toggles[4].menu, "Clothes 2");
        assert_eq!(submenu(&c, "Clothes 2").unwrap().color, "#112233");
    }

    #[test]
    fn dropped_entries_move_and_reorder() {
        let mut c = config();
        // Hat before Shirt: into Clothes, placed before it.
        let d = Drop::Before(Target::Item(Item::Toggle(2)));
        assert!(drop_item(&mut c, &sections(), Item::Toggle(0), &d));
        assert_eq!(tree(&c)[..3], ["Clothes/", "Hat", "Shirt"]);
        // After Shirt.
        let d = Drop::After(Target::Item(Item::Toggle(2)));
        drop_item(&mut c, &sections(), Item::Toggle(0), &d);
        assert_eq!(tree(&c)[..3], ["Clothes/", "Shirt", "Hat"]);
        // Into the top, out of the submenu.
        drop_item(
            &mut c,
            &sections(),
            Item::Toggle(0),
            &Drop::Into(String::new()),
        );
        assert_eq!(c.toggles[0].menu, "");
        // A slider too.
        drop_item(
            &mut c,
            &sections(),
            Item::Key(0),
            &Drop::Into("Clothes".into()),
        );
        assert_eq!(item_path(&c, &sections(), Item::Key(0)), "Clothes");
        // Onto itself: nothing.
        let d = Drop::Before(Target::Item(Item::Toggle(0)));
        assert!(!drop_item(&mut c, &sections(), Item::Toggle(0), &d));
    }

    #[test]
    fn dropped_submenus_move_and_reorder_but_not_into_themselves() {
        let mut c = config();
        // Face before Clothes: reordered among the top's submenus.
        let d = Drop::Before(Target::Level("Clothes".into()));
        assert_eq!(
            drop_level_at(&mut c, &sections(), "Face", &d).as_deref(),
            Some("Face")
        );
        assert_eq!(
            children(&levels(&c, &sections()), ""),
            ["Face", "Clothes", "Outfit"]
        );
        // Winter out to the top; Clothes into Face.
        let into_top = Drop::Into(String::new());
        assert_eq!(
            drop_level_at(&mut c, &sections(), "Clothes/Winter", &into_top).as_deref(),
            Some("Winter")
        );
        assert_eq!(c.toggles[1].menu, "Winter");
        let d = Drop::Into("Face".into());
        assert_eq!(
            drop_level_at(&mut c, &sections(), "Clothes", &d).as_deref(),
            Some("Face/Clothes")
        );
        assert_eq!(c.toggles[2].menu, "Face/Clothes");
        // Not into itself or below it.
        assert_eq!(drop_level_at(&mut c, &sections(), "Face", &d), None);
        let below = Drop::Into("Face/Clothes".into());
        assert_eq!(drop_level_at(&mut c, &sections(), "Face", &below), None);
        // A name that is taken there is numbered, never merged.
        submenu_mut(&mut c, "Winter/Clothes");
        let d = Drop::Into("Winter".into());
        assert_eq!(
            drop_level_at(&mut c, &sections(), "Face/Clothes", &d).as_deref(),
            Some("Winter/Clothes 2")
        );
    }
}
