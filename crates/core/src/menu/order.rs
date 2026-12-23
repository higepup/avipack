//! The order of the toggles' menu (task 168; doc/config/basics.md, list order): on every level its toggles, sliders and
//! submenus in one free order. The Toggles page shows and edits it, both writers build their menus in it.
//!
//! `listOrder.menu` names everything in the order the user made. What it doesn't name (nothing, in a project where
//! every submenu comes after its level's entries) has its usual place: a toggle after the last toggle of its level, a
//! slider after the last entry, a submenu at the end. So an older project keeps its order, and a stale, missing or
//! repeated name does no harm.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::config::{AvatarConfig, ListOrder, MenuPlace, ShapeKeyPurpose, Submenu};
use crate::derived::DerivedData;
use crate::setup_check::Entry;
use crate::targets::ToggleRef;

use super::{split_path, toggle_menu};

/// One thing on a level: an entry, or a submenu by its path (`a/b`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Row {
    Entry(Entry),
    Menu(String),
}

/// Level path (the top is empty) -> what is on it, in order. Every submenu has a level, empty or not.
pub type Levels = BTreeMap<String, Vec<Row>>;

/// A path's parts trimmed, empty ones dropped.
fn norm(path: &str) -> String {
    split_path(path).join("/")
}

/// The level a path sits on.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(p, _)| p)
}

/// Every level with everything on it. `entries`: the menu's entries with their levels, in stored order (the submenus
/// `menu.submenus` doesn't list come in the order the entries use them).
pub fn levels(config: &AvatarConfig, entries: &[(Entry, String)]) -> Levels {
    let mut out = Levels::from([(String::new(), Vec::new())]);
    let mut submenus: Vec<String> = Vec::new();
    let paths = config.menu.submenus.iter().map(|s| norm(&s.path));
    for path in paths.chain(entries.iter().map(|(_, p)| p.clone())) {
        let ends = path.match_indices('/').map(|(i, _)| i).chain([path.len()]);
        for end in ends.filter(|e| *e > 0) {
            let p = &path[..end];
            if !out.contains_key(p) {
                out.insert(p.to_owned(), Vec::new());
                submenus.push(p.to_owned());
            }
        }
    }

    let mut named: HashMap<Row, usize> = HashMap::new();
    for (n, place) in config.list_order.menu.iter().enumerate() {
        let row = match place {
            MenuPlace::Toggle(i) => Row::Entry(Entry::Toggle(*i)),
            MenuPlace::Submenu(path) => Row::Menu(norm(path)),
            MenuPlace::Slider { mesh, key } => {
                let at = |k: &crate::config::ShapeKeyConfig| k.mesh == *mesh && k.key == *key;
                match config.shape_keys.iter().position(at) {
                    Some(i) => Row::Entry(Entry::Slider(i)),
                    None => continue,
                }
            }
        };
        named.entry(row).or_insert(n);
    }

    let level_of: HashMap<Entry, &String> = entries.iter().map(|(e, p)| (*e, p)).collect();
    let toggles = config.toggle_order().into_iter().map(Entry::Toggle);
    let sliders = (0..config.shape_keys.len()).map(Entry::Slider);
    let mut rows: Vec<(String, Row)> = toggles
        .chain(sliders)
        .filter_map(|e| Some(((*level_of.get(&e)?).clone(), Row::Entry(e))))
        .collect();
    rows.extend(
        submenus
            .into_iter()
            .map(|p| (parent(&p).to_owned(), Row::Menu(p))),
    );
    let (mut placed, rest): (Vec<_>, Vec<_>) =
        rows.into_iter().partition(|(_, r)| named.contains_key(r));
    placed.sort_by_key(|(_, r)| named[r]);
    for (level, row) in placed {
        out.entry(level).or_default().push(row);
    }
    for (level, row) in rest {
        let on = out.entry(level).or_default();
        on.insert(usual_place(on, &row), row);
    }
    out
}

/// Where a row that has no place of its own goes on a level.
pub fn usual_place(on: &[Row], row: &Row) -> usize {
    let after = |f: fn(&Row) -> bool| on.iter().rposition(f).map_or(0, |p| p + 1);
    match row {
        Row::Entry(Entry::Toggle(_)) => after(|r| matches!(r, Row::Entry(Entry::Toggle(_)))),
        Row::Entry(Entry::Slider(_)) => after(|r| matches!(r, Row::Entry(_))),
        Row::Menu(_) => on.len(),
    }
}

/// Everything in the tree's order: a level's rows, each submenu followed by what is in it.
pub fn walk(levels: &Levels) -> Vec<&Row> {
    fn go<'a>(levels: &'a Levels, level: &str, out: &mut Vec<&'a Row>) {
        for r in levels.get(level).into_iter().flatten() {
            out.push(r);
            if let Row::Menu(p) = r {
                go(levels, p, out);
            }
        }
    }
    let mut out = Vec::new();
    go(levels, "", &mut out);
    out
}

/// Stores `rows` as the order of `level`, the other levels' as they are. An order that needs no free places (toggles,
/// then sliders in the shape keys' order, then submenus) is stored as before task 168: the toggles' order in
/// `listOrder.toggles`, the submenus' in `menu.submenus`. The toggles' order across levels changes only within the
/// level.
pub fn store(config: &mut AvatarConfig, entries: &[(Entry, String)], level: &str, rows: Vec<Row>) {
    let mut wanted = levels(config, entries);
    // the level's toggles take the places they have among all toggles, in their new order
    let of_level: Vec<usize> = rows.iter().filter_map(toggle).collect();
    let mut next = of_level.iter();
    let mut toggles = config.toggle_order();
    for t in &mut toggles {
        if of_level.contains(t) {
            *t = *next.next().expect("as many places as toggles");
        }
    }
    wanted.insert(level.to_owned(), rows);

    let usual = |config: &AvatarConfig| levels(config, entries) == wanted;
    config.list_order.menu.clear();
    config.list_order.toggles = if toggles.iter().enumerate().all(|(n, i)| n == *i) {
        Vec::new()
    } else {
        toggles.clone()
    };
    if usual(config) {
        return;
    }
    let before = config.menu.submenus.clone();
    order_submenus(config, &wanted);
    if usual(config) {
        return;
    }
    config.menu.submenus = before;
    config.list_order.toggles.clear();
    config.list_order.menu = flat(config, &wanted, &toggles);
}

fn toggle(row: &Row) -> Option<usize> {
    match row {
        Row::Entry(Entry::Toggle(i)) => Some(*i),
        _ => None,
    }
}

/// Puts `menu.submenus` in the order of the levels, with an entry for every submenu.
fn order_submenus(config: &mut AvatarConfig, wanted: &Levels) {
    let mut old = std::mem::take(&mut config.menu.submenus);
    for row in walk(wanted) {
        let Row::Menu(path) = row else { continue };
        match old.iter().position(|s| norm(&s.path) == *path) {
            Some(i) => config.menu.submenus.push(old.remove(i)),
            None => config.menu.submenus.push(Submenu {
                path: path.clone(),
                ..Default::default()
            }),
        }
    }
    config.menu.submenus.extend(old);
}

/// One list of everything that keeps every level's order and the toggles' order across levels.
fn flat(config: &AvatarConfig, wanted: &Levels, toggles: &[usize]) -> Vec<MenuPlace> {
    let place = |row: &Row| match row {
        Row::Entry(Entry::Toggle(i)) => MenuPlace::Toggle(*i),
        Row::Entry(Entry::Slider(i)) => MenuPlace::Slider {
            mesh: config.shape_keys[*i].mesh.clone(),
            key: config.shape_keys[*i].key.clone(),
        },
        Row::Menu(p) => MenuPlace::Submenu(p.clone()),
    };
    let mut queues: Vec<VecDeque<&Row>> = wanted.values().map(|r| r.iter().collect()).collect();
    let mut out = Vec::new();
    for t in toggles {
        let row = Row::Entry(Entry::Toggle(*t));
        let Some(q) = queues.iter_mut().find(|q| q.contains(&&row)) else {
            continue;
        };
        while let Some(r) = q.pop_front() {
            out.push(place(r));
            if *r == row {
                break;
            }
        }
    }
    out.extend(queues.iter().flatten().map(|r| place(r)));
    out
}

impl ListOrder {
    /// Toggle `index` was deleted: forgotten, the ones after it move up.
    pub fn toggle_removed(&mut self, index: usize) {
        Self::removed(&mut self.toggles, index);
        self.menu.retain(|p| *p != MenuPlace::Toggle(index));
        for p in &mut self.menu {
            if let MenuPlace::Toggle(i) = p
                && *i > index
            {
                *i -= 1;
            }
        }
    }

    /// Submenu paths changed (`new`: the new path of one that did). Two that are one now have the first one's place.
    pub fn submenus_moved(&mut self, new: impl Fn(&str) -> Option<String>) {
        let mut seen = HashSet::new();
        self.menu.retain_mut(|p| {
            let MenuPlace::Submenu(path) = p else {
                return true;
            };
            *path = norm(path);
            if let Some(n) = new(path) {
                *path = n;
            }
            seen.insert(path.clone())
        });
    }
}

impl AvatarConfig {
    /// The toggles (positions in `toggles`) in the list's order, over all levels.
    pub fn toggle_order(&self) -> Vec<usize> {
        let named: Vec<usize> = self
            .list_order
            .menu
            .iter()
            .filter_map(|p| match p {
                MenuPlace::Toggle(i) => Some(*i),
                _ => None,
            })
            .collect();
        let order = if self.list_order.menu.is_empty() {
            &self.list_order.toggles
        } else {
            &named
        };
        ListOrder::resolve(order, self.toggles.len())
    }
}

/// Where every entry is in the menu, for the writers: its row on the top level, then on each submenu down to its own.
/// Sorted by it, entries come in the tree's order.
pub struct Places(HashMap<*const (), Vec<usize>>);

impl Places {
    pub fn of(config: &AvatarConfig, derived: &DerivedData) -> Self {
        let sliders = config.shape_keys.iter().enumerate();
        let sliders = sliders.filter(|(_, k)| matches!(k.purpose, ShapeKeyPurpose::Slider(_)));
        let ids = (0..config.toggles.len())
            .map(Entry::Toggle)
            .chain(sliders.map(|(i, _)| Entry::Slider(i)));
        // the same entries in the same order; those on nothing but Off meshes, which the list hides, last
        let mut all: Vec<(Entry, ToggleRef<'_>)> = ids.zip(config.all_toggles()).collect();
        all.sort_by_key(|(_, t)| config.toggle_excluded(*t));
        let entries: Vec<(Entry, String)> = all
            .iter()
            .map(|(e, t)| (*e, toggle_menu(t, derived).join("/")))
            .collect();
        let levels = levels(config, &entries);
        let mut row_at: HashMap<&Row, usize> = HashMap::new();
        for rows in levels.values() {
            row_at.extend(rows.iter().enumerate().map(|(n, r)| (r, n)));
        }
        let places = all.iter().zip(&entries).map(|((e, t), (_, path))| {
            let parts = split_path(path);
            let mut place: Vec<usize> = (1..=parts.len())
                .map(|n| row_at[&Row::Menu(parts[..n].join("/"))])
                .collect();
            place.push(row_at[&Row::Entry(*e)]);
            (address(t), place)
        });
        Self(places.collect())
    }

    /// The place of an entry of the config the places are of.
    pub fn get(&self, t: &ToggleRef<'_>) -> Vec<usize> {
        self.0.get(&address(t)).cloned().unwrap_or_default()
    }
}

/// Tells the entries of one config apart.
fn address(t: &ToggleRef<'_>) -> *const () {
    match t {
        ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => {
            std::ptr::from_ref(*t).cast()
        }
        ToggleRef::Slider { slider, .. } => std::ptr::from_ref(*slider).cast(),
    }
}
