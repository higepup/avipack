//! The toggles' menu as a tree (task 057, doc/ui.md): the levels (the top menu and its submenus) and what sits on
//! each, worked out from the config's `menu` paths, and the edits the Toggles part makes on them (new submenu,
//! rename, delete, move an entry to another level). Pure functions over [`AvatarConfig`], unit tested below.
//!
//! A path is the submenu's names from the top, joined by `/`; the top menu is the empty path. Toggles say where
//! they go with their `menu`; a shape key toggle or slider with an empty `menu` goes in its Blender section, so its
//! level is that section (doc/config.md, shape keys), and one placed at the top while it has a section stores `/`
//! (a path with no names: the top level).
//!
//! Task 069 adds what the tree's right-click menu, keys and drag and drop do: copy an entry or a submenu ([`Clip`]),
//! paste it into a level or right after an entry, duplicate, and move an entry or a submenu to where it is dropped
//! ([`Drop`]).

use std::collections::{HashMap, HashSet};

use avipack_core::config::{
    AvatarConfig, ListOrder, ShapeKeyPurpose, Submenu, Toggle, ToggleAction,
};
use avipack_core::derived::ModelData;
use serde::{Deserialize, Serialize};

/// The Blender section of each shape key, by (mesh, key).
#[derive(Default)]
pub(super) struct Sections(HashMap<(String, String), String>);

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
        Self(map)
    }

    fn get(&self, mesh: &str, key: &str) -> String {
        self.0
            .get(&(mesh.to_owned(), key.to_owned()))
            .map(|s| norm(s))
            .unwrap_or_default()
    }
}

/// An entry of the menu: a toggle (position in `toggles`) or a shape key toggle / slider (position in
/// `shapeKeys`).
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

/// The menu entries: every toggle, then every shape key toggle and slider.
pub(super) fn items(config: &AvatarConfig) -> Vec<Item> {
    let keys = config
        .shape_keys
        .iter()
        .enumerate()
        .filter(|(_, k)| {
            matches!(
                k.purpose,
                ShapeKeyPurpose::Toggle(_) | ShapeKeyPurpose::Slider(_)
            )
        })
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
            let menu = match &k.purpose {
                ShapeKeyPurpose::Toggle(t) => &t.menu,
                ShapeKeyPurpose::Slider(s) => &s.menu,
                _ => return String::new(),
            };
            if menu.trim().is_empty() {
                sections.get(&k.mesh, &k.key)
            } else {
                norm(menu)
            }
        }
    }
}

/// Puts an entry on the level `path`. A shape key in its own section stores an empty `menu`; one at the top while
/// it has a section stores `/`.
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
            match &mut k.purpose {
                ShapeKeyPurpose::Toggle(t) => t.menu = stored,
                ShapeKeyPurpose::Slider(s) => s.menu = stored,
                _ => {}
            }
        }
    }
}

/// Every submenu, parents before their children: the ones in `menu.submenus` in their order, then the ones only
/// entries name, in the order of the entries. Each path's parents are listed too (a toggle in `a/b` makes `a`).
pub(super) fn levels(config: &AvatarConfig, sections: &Sections) -> Vec<String> {
    levels_of(config, sections, &items(config))
}

/// Whether an entry only acts on meshes that are Off in Meshes & variants: the tree hides it, its settings kept
/// (task 072).
pub(super) fn item_off(config: &AvatarConfig, item: Item) -> bool {
    match item {
        Item::Toggle(i) => config
            .toggles
            .get(i)
            .is_some_and(|t| config.toggle_excluded(avipack_core::targets::ToggleRef::Toggle(t))),
        Item::Key(i) => config
            .shape_keys
            .get(i)
            .is_some_and(|k| config.mesh_excluded(&k.mesh)),
    }
}

/// The submenus the tree shows: [`levels`], with only the entries that are not hidden ([`item_off`]) making
/// submenus.
pub(super) fn shown_levels(config: &AvatarConfig, sections: &Sections) -> Vec<String> {
    let shown: Vec<Item> = items(config)
        .into_iter()
        .filter(|i| !item_off(config, *i))
        .collect();
    levels_of(config, sections, &shown)
}

/// [`levels`] made from `items` (and every `menu.submenus` entry).
fn levels_of(config: &AvatarConfig, sections: &Sections, items: &[Item]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut add = |path: String| {
        let mut at = String::new();
        for part in path.split('/').filter(|p| !p.is_empty()) {
            at = join(&at, part);
            if seen.insert(at.clone()) {
                out.push(at.clone());
            }
        }
    };
    for s in &config.menu.submenus {
        add(norm(&s.path));
    }
    for item in items {
        add(item_path(config, sections, *item));
    }
    // Parents first, else listed order: a stable sort by the parent's place.
    let place: HashMap<String, usize> = out
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, p)| (p, i))
        .collect();
    let key = |p: &String| -> Vec<usize> {
        let mut at = String::new();
        p.split('/')
            .map(|part| {
                at = join(&at, part);
                place[&at]
            })
            .collect()
    };
    out.sort_by_key(key);
    out
}

/// The direct submenus of `level`, in [`levels`] order.
pub(super) fn children<'a>(levels: &'a [String], level: &str) -> Vec<&'a String> {
    levels.iter().filter(|p| parent(p) == level).collect()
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
    merged
}

/// Deletes level `path`: what is in it moves up to its parent (entries and submenus; a submenu named like one
/// there merges with it).
pub(super) fn delete_level(config: &mut AvatarConfig, sections: &Sections, path: &str) {
    if path.is_empty() {
        return;
    }
    let up = parent(path);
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

/// Moves toggle `index` one place up or down among the toggles on its own level, in the editor's list order
/// (display only, doc/config.md, list order). Returns whether it moved.
pub(super) fn shift_in_level(
    config: &mut AvatarConfig,
    sections: &Sections,
    index: usize,
    down: bool,
) -> bool {
    let len = config.toggles.len();
    let mut shown = avipack_core::config::ListOrder::resolve(&config.list_order.toggles, len);
    let Some(at) = shown.iter().position(|i| *i == index) else {
        return false;
    };
    let level = item_path(config, sections, Item::Toggle(index));
    // hidden entries (task 072) are passed over: a move always changes what the tree shows
    let same = |i: usize| {
        item_path(config, sections, Item::Toggle(i)) == level && !item_off(config, Item::Toggle(i))
    };
    let to = if down {
        (at + 1..len).find(|&n| same(shown[n]))
    } else {
        (0..at).rev().find(|&n| same(shown[n]))
    };
    let Some(to) = to else {
        return false;
    };
    let entry = shown.remove(at);
    shown.insert(to, entry);
    if shown.iter().enumerate().all(|(n, i)| n == *i) {
        shown.clear();
    }
    config.list_order.toggles = shown;
    true
}

/// Whether toggle `index` can move up / down on its level ([`shift_in_level`]).
pub(super) fn can_shift(config: &AvatarConfig, sections: &Sections, index: usize) -> (bool, bool) {
    let mut probe = config.clone();
    let up = shift_in_level(&mut probe, sections, index, false);
    let mut probe = config.clone();
    let down = shift_in_level(&mut probe, sections, index, true);
    (up, down)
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
        Item::Key(i) => config
            .shape_keys
            .get(i)
            .is_some_and(|k| matches!(k.purpose, ShapeKeyPurpose::Toggle(_))),
    }
}

/// An entry as a toggle with its menu path `menu` (a shape key toggle becomes a toggle with one shape key action).
fn as_toggle(config: &AvatarConfig, item: Item, menu: String) -> Option<Toggle> {
    match item {
        Item::Toggle(i) => config.toggles.get(i).map(|t| Toggle { menu, ..t.clone() }),
        Item::Key(i) => {
            let k = config.shape_keys.get(i)?;
            let ShapeKeyPurpose::Toggle(t) = &k.purpose else {
                return None;
            };
            let label = if t.label.trim().is_empty() {
                super::shape_keys::auto_label(&k.key).to_owned()
            } else {
                t.label.clone()
            };
            Some(Toggle {
                label,
                menu,
                default_on: t.default_on,
                exclusive_group: String::new(),
                saved: t.saved,
                unity: t.unity,
                resonite: t.resonite,
                actions: vec![ToggleAction::ShapeKey {
                    mesh: k.mesh.clone(),
                    key: k.key.clone(),
                    off_value: t.off_value,
                    on_value: t.on_value,
                    uv_discard: t.uv_discard,
                }],
            })
        }
    }
}

/// Copies an entry.
pub(super) fn copy_item(config: &AvatarConfig, item: Item) -> Option<Clip> {
    Some(Clip {
        kind: CLIP_KIND.to_owned(),
        name: None,
        submenus: Vec::new(),
        toggles: vec![as_toggle(config, item, String::new())?],
    })
}

/// Copies submenu `path` with what is in it (toggles in the user's list order, then shape key toggles).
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
    let order = ListOrder::resolve(&config.list_order.toggles, config.toggles.len());
    let toggles = order
        .into_iter()
        .map(Item::Toggle)
        .chain(
            items(config)
                .into_iter()
                .filter(|i| matches!(i, Item::Key(_))),
        )
        .filter_map(|item| {
            let rel = below(&item_path(config, sections, item), path)?.to_owned();
            as_toggle(config, item, rel)
        })
        .collect();
    Some(Clip {
        kind: CLIP_KIND.to_owned(),
        name: Some(name(path).to_owned()),
        submenus,
        toggles,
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

/// Where a paste goes: into `level`, after toggle `after` (in the user's list order) when given, and for a
/// submenu right after the submenu `after_level` (a duplicate next to its original).
#[derive(Clone, Debug, Default)]
pub(super) struct Place {
    pub level: String,
    pub after: Option<usize>,
    pub after_level: Option<String>,
}

/// What a paste made: the entry or submenu to pick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Pasted {
    Item(Item),
    Level(String),
}

/// Puts toggle `index` right after toggle `after` in the user's list order (or last).
fn order_after(config: &mut AvatarConfig, index: usize, after: Option<usize>) {
    let mut order = ListOrder::resolve(&config.list_order.toggles, config.toggles.len());
    order.retain(|i| *i != index);
    let at = after
        .and_then(|a| order.iter().position(|i| *i == a))
        .map_or(order.len(), |p| p + 1);
    order.insert(at, index);
    set_order(config, order);
}

/// Stores a list order, empty when it is the stored order.
fn set_order(config: &mut AvatarConfig, mut order: Vec<usize>) {
    if order.iter().enumerate().all(|(n, i)| n == *i) {
        order.clear();
    }
    config.list_order.toggles = order;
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
    if clip.name.is_some() {
        // The submenus, right after the one the paste sits next to (or last).
        let at = place
            .after_level
            .as_ref()
            .map(|l| {
                submenu_mut(config, l);
                let last = config
                    .menu
                    .submenus
                    .iter()
                    .rposition(|s| is_within(&norm(&s.path), l))
                    .unwrap_or_default();
                last + 1
            })
            .unwrap_or(config.menu.submenus.len());
        let copies = clip.submenus.iter().map(|s| Submenu {
            path: join(&root, &s.path),
            ..s.clone()
        });
        config.menu.submenus.splice(at..at, copies);
        dedupe(config);
    }
    let mut after = if clip.name.is_some() {
        None
    } else {
        place.after
    };
    let mut first = None;
    for t in &clip.toggles {
        let label = copy_name(&t.label, |n| config.toggles.iter().any(|t| t.label == n));
        config.toggles.push(Toggle {
            label,
            menu: join(&root, &t.menu),
            ..t.clone()
        });
        let index = config.toggles.len() - 1;
        if after.is_some() {
            order_after(config, index, after);
            after = Some(index);
        }
        first.get_or_insert(index);
    }
    picked.or(first.map(|i| Pasted::Item(Item::Toggle(i))))
}

/// Where a dragged row is dropped: into a level (last there), or before / after a row.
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

/// Moves an entry to where it was dropped: onto the drop's level, and a toggle dropped before / after another
/// toggle next to it in the user's list order (else last among the toggles). Shape key toggles and sliders follow
/// the shape keys' order, so for them only the level changes. Returns whether anything changed.
pub(super) fn drop_item(
    config: &mut AvatarConfig,
    sections: &Sections,
    item: Item,
    drop: &Drop,
) -> bool {
    let before = config.clone();
    let to = drop_level(config, sections, drop);
    if drop == &Drop::Before(Target::Item(item)) || drop == &Drop::After(Target::Item(item)) {
        return false;
    }
    set_item_path(config, sections, item, &to);
    if let Item::Toggle(i) = item {
        let mut order = ListOrder::resolve(&config.list_order.toggles, config.toggles.len());
        order.retain(|x| *x != i);
        let at = match drop {
            Drop::Before(Target::Item(Item::Toggle(t))) => order.iter().position(|x| x == t),
            Drop::After(Target::Item(Item::Toggle(t))) => {
                order.iter().position(|x| x == t).map(|p| p + 1)
            }
            _ => None,
        };
        let at = at.unwrap_or_else(|| {
            // Last among the toggles of the level.
            order
                .iter()
                .rposition(|x| item_path(config, sections, Item::Toggle(*x)) == to)
                .map_or(order.len(), |p| p + 1)
        });
        order.insert(at, i);
        set_order(config, order);
    }
    *config != before
}

/// Moves submenu `path` to where it was dropped: into the drop's level under a free name (numbered when the level
/// has one of that name; dragging never merges), and before / after the submenu it was dropped next to (else last
/// in its level). Returns the submenu's new path, or `None` when it can't go there.
pub(super) fn drop_level_at(
    config: &mut AvatarConfig,
    sections: &Sections,
    path: &str,
    drop: &Drop,
) -> Option<String> {
    if !can_drop_level(config, sections, path, drop) {
        return None;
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
    // Every submenu of the level gets an entry, so the order can be set.
    let siblings: Vec<String> = children(&levels(config, sections), &to)
        .into_iter()
        .cloned()
        .collect();
    for s in &siblings {
        submenu_mut(config, s);
    }
    let moved: Vec<Submenu> = {
        let mut out = Vec::new();
        config.menu.submenus.retain(|s| {
            let inside = is_within(&norm(&s.path), &new);
            if inside {
                out.push(s.clone());
            }
            !inside
        });
        out
    };
    let anchor = match drop {
        Drop::Before(Target::Level(l)) if *l != new => config
            .menu
            .submenus
            .iter()
            .position(|s| norm(&s.path) == *l),
        Drop::After(Target::Level(l)) if *l != new => config
            .menu
            .submenus
            .iter()
            .rposition(|s| is_within(&norm(&s.path), l))
            .map(|p| p + 1),
        _ => None,
    };
    let at = anchor.unwrap_or_else(|| {
        // Last among its new siblings (with what is inside them).
        config
            .menu
            .submenus
            .iter()
            .rposition(|s| {
                siblings
                    .iter()
                    .any(|sib| *sib != new && is_within(&norm(&s.path), sib))
            })
            .map_or(config.menu.submenus.len(), |p| p + 1)
    });
    for (n, s) in moved.into_iter().enumerate() {
        config.menu.submenus.insert(at + n, s);
    }
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::config::{ShapeKeyConfig, ShapeKeyToggle, Slider, Toggle};

    fn toggle(label: &str, menu: &str) -> Toggle {
        Toggle {
            label: label.into(),
            menu: menu.into(),
            default_on: false,
            exclusive_group: String::new(),
            saved: true,
            unity: true,
            resonite: true,
            actions: Vec::new(),
        }
    }

    fn key_toggle(key: &str, menu: &str) -> ShapeKeyConfig {
        ShapeKeyConfig {
            default_value: 0.0,
            mesh: "Body".into(),
            key: key.into(),
            purpose: ShapeKeyPurpose::Toggle(ShapeKeyToggle {
                menu: menu.into(),
                ..Default::default()
            }),
        }
    }

    fn sections() -> Sections {
        Sections(HashMap::from([(
            ("Body".to_owned(), "Jacket_off".to_owned()),
            "Outfit".to_owned(),
        )]))
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            toggles: vec![
                toggle("Hat", ""),
                toggle("Coat", "Clothes/Winter"),
                toggle("Shirt", "Clothes"),
            ],
            shape_keys: vec![
                key_toggle("Jacket_off", ""),
                ShapeKeyConfig {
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
        assert!(matches!(&c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle(t) if t.menu == "/"));
        assert_eq!(item_path(&c, &sections(), Item::Key(0)), "");
        set_item_path(&mut c, &sections(), Item::Key(0), "Outfit");
        assert!(
            matches!(&c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle(t) if t.menu.is_empty())
        );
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
        assert!(
            matches!(&c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle(t) if t.menu == "Jackets")
        );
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
        assert!(matches!(&c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle(t) if t.menu == "/"));
    }

    #[test]
    fn toggles_move_among_their_own_level() {
        let mut c = config();
        c.toggles.push(toggle("Gloves", "Clothes"));
        // Shirt (2) and Gloves (3) are in Clothes; Coat (1) is not.
        assert_eq!(can_shift(&c, &sections(), 3), (true, false));
        assert!(shift_in_level(&mut c, &sections(), 3, false));
        assert_eq!(c.list_order.toggles, [0, 1, 3, 2]);
        assert!(!shift_in_level(&mut c, &sections(), 3, false));
        assert!(shift_in_level(&mut c, &sections(), 3, true));
        assert!(c.list_order.toggles.is_empty());
        assert_eq!(can_shift(&c, &sections(), 0), (false, false));
    }

    fn labels(c: &AvatarConfig) -> Vec<(String, String)> {
        ListOrder::resolve(&c.list_order.toggles, c.toggles.len())
            .into_iter()
            .map(|i| (c.toggles[i].label.clone(), c.toggles[i].menu.clone()))
            .collect()
    }

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn copies_paste_after_the_entry_or_into_the_level() {
        let mut c = config();
        let hat = copy_item(&c, Item::Toggle(0)).unwrap();
        // Next to the picked entry: right after it, on its level, numbered.
        let place = Place {
            level: String::new(),
            after: Some(0),
            after_level: None,
        };
        assert_eq!(
            paste(&mut c, &sections(), &hat, &place),
            Some(Pasted::Item(Item::Toggle(3)))
        );
        assert_eq!(
            labels(&c),
            pairs(&[
                ("Hat", ""),
                ("Hat 2", ""),
                ("Coat", "Clothes/Winter"),
                ("Shirt", "Clothes")
            ])
        );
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
    fn a_shape_key_toggle_copies_as_a_toggle_and_a_slider_not_at_all() {
        let c = config();
        assert!(can_copy(&c, Item::Key(0)));
        assert!(!can_copy(&c, Item::Key(1)));
        let clip = copy_item(&c, Item::Key(0)).unwrap();
        let t = &clip.toggles[0];
        assert_eq!(t.label, "Jacket");
        assert!(matches!(
            &t.actions[..],
            [ToggleAction::ShapeKey { key, .. }] if key == "Jacket_off"
        ));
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
            after: None,
            after_level: Some("Clothes".into()),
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
        assert_eq!(
            labels(&c),
            pairs(&[
                ("Coat", "Clothes/Winter"),
                ("Hat", "Clothes"),
                ("Shirt", "Clothes")
            ])
        );
        // After Shirt.
        let d = Drop::After(Target::Item(Item::Toggle(2)));
        drop_item(&mut c, &sections(), Item::Toggle(0), &d);
        assert_eq!(
            labels(&c)[1..],
            pairs(&[("Shirt", "Clothes"), ("Hat", "Clothes")])
        );
        // Into the top, out of the submenu.
        drop_item(
            &mut c,
            &sections(),
            Item::Toggle(0),
            &Drop::Into(String::new()),
        );
        assert_eq!(c.toggles[0].menu, "");
        // A shape key toggle only changes level.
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
