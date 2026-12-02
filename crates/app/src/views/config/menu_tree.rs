//! The toggles' menu as a tree (task 057, doc/ui.md): the levels (the top menu and its submenus) and what sits on
//! each, worked out from the config's `menu` paths, and the edits the Toggles part makes on them (new submenu,
//! rename, delete, move an entry to another level). Pure functions over [`AvatarConfig`], unit tested below.
//!
//! A path is the submenu's names from the top, joined by `/`; the top menu is the empty path. Toggles say where
//! they go with their `menu`; a shape key toggle or slider with an empty `menu` goes in its Blender section, so its
//! level is that section (doc/config.md, shape keys), and one placed at the top while it has a section stores `/`
//! (a path with no names: the top level).

use std::collections::{HashMap, HashSet};

use avipack_core::config::{AvatarConfig, ShapeKeyPurpose, Submenu};
use avipack_core::derived::ModelData;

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
    for item in items(config) {
        add(item_path(config, sections, item));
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
    let same = |i: usize| item_path(config, sections, Item::Toggle(i)) == level;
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
}
