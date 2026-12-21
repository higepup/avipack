//! Which collections of a `.blend` are read (task 071, doc/generation/model_file.md, derive).
//!
//! The derive script reports the active scene's collection tree ([`ModelCollection`]) and reads only the objects
//! that sit directly in the scene's own collection or in at least one picked collection. A collection is picked by
//! the user's choice ([`CollectionPicks`], overrides only), else by default unless it is excluded in Blender's view
//! layer; it is only read when its parents are too. `derive.py` applies the same rule; this module is the Rust side
//! for the reuse check, the UI and dropping overrides of collections that are gone.

use std::collections::BTreeMap;

use crate::derived::ModelCollection;
use crate::storage::CollectionPicks;

/// The default pick of a collection: everything except what is excluded in the view layer.
pub fn default_pick(c: &ModelCollection) -> bool {
    !c.excluded
}

/// The collection's own pick (the checkbox): the user's override, else the default.
pub fn own_pick(c: &ModelCollection, picks: &CollectionPicks) -> bool {
    picks
        .get(&c.name)
        .copied()
        .unwrap_or_else(|| default_pick(c))
}

/// Whether each collection is read with `picks`: its own pick and its parents' (the tree lists parents first).
pub fn read(tree: &[ModelCollection], picks: &CollectionPicks) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    for c in tree {
        let parent = c
            .parent
            .as_ref()
            .and_then(|p| out.get(p).copied())
            .unwrap_or(true);
        out.insert(c.name.clone(), parent && own_pick(c, picks));
    }
    out
}

/// Whether the tree was read with the same picks as `picks` give now (false: the model needs reading again).
pub fn same_picks(tree: &[ModelCollection], picks: &CollectionPicks) -> bool {
    let now = read(tree, picks);
    tree.iter().all(|c| now.get(&c.name) == Some(&c.picked))
}

/// Whether the choice is offered: two or more collections hold meshes or armatures directly.
pub fn offered(tree: &[ModelCollection]) -> bool {
    tree.iter().filter(|c| c.meshes + c.armatures > 0).count() >= 2
}

/// Sets a collection's pick, keeping only what differs from the default. Returns whether anything changed.
pub fn set_pick(picks: &mut CollectionPicks, c: &ModelCollection, picked: bool) -> bool {
    if own_pick(c, picks) == picked {
        return false;
    }
    if picked == default_pick(c) {
        picks.remove(&c.name);
    } else {
        picks.insert(c.name.clone(), picked);
    }
    true
}

/// Drops overrides naming a collection the tree no longer has; returns their names (sorted).
pub fn drop_gone(picks: &mut CollectionPicks, tree: &[ModelCollection]) -> Vec<String> {
    let gone: Vec<String> = picks
        .keys()
        .filter(|name| !tree.iter().any(|c| &c.name == *name))
        .cloned()
        .collect();
    for name in &gone {
        picks.remove(name);
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(name: &str, parent: Option<&str>, excluded: bool) -> ModelCollection {
        ModelCollection {
            name: name.into(),
            parent: parent.map(Into::into),
            meshes: 1,
            armatures: 0,
            excluded,
            picked: false,
        }
    }

    fn tree() -> Vec<ModelCollection> {
        vec![
            col("Avatar", None, false),
            col("Outfit", Some("Avatar"), false),
            col("Old", Some("Outfit"), false),
            col("Refs", None, true),
        ]
    }

    #[test]
    fn default_leaves_out_excluded() {
        let r = read(&tree(), &CollectionPicks::new());
        assert!(r["Avatar"] && r["Outfit"] && r["Old"]);
        assert!(!r["Refs"]);
    }

    #[test]
    fn overrides_on_top_of_the_default() {
        let t = tree();
        let mut picks = CollectionPicks::new();
        assert!(set_pick(&mut picks, &t[3], true));
        assert!(set_pick(&mut picks, &t[1], false));
        assert_eq!(picks.len(), 2);
        let r = read(&t, &picks);
        assert!(r["Refs"] && r["Avatar"]);
        // a parent left out leaves its children out
        assert!(!r["Outfit"] && !r["Old"]);
        // back to the default: no override kept
        assert!(set_pick(&mut picks, &t[1], true));
        assert!(!set_pick(&mut picks, &t[1], true));
        assert_eq!(picks.keys().collect::<Vec<_>>(), ["Refs"]);
    }

    #[test]
    fn same_picks_compares_what_was_read() {
        let mut t = tree();
        let picks = CollectionPicks::new();
        let r = read(&t, &picks);
        for c in &mut t {
            c.picked = r[&c.name];
        }
        assert!(same_picks(&t, &picks));
        let other = CollectionPicks::from([("Old".to_owned(), false)]);
        assert!(!same_picks(&t, &other));
    }

    #[test]
    fn gone_overrides_are_dropped() {
        let mut picks =
            CollectionPicks::from([("Outfit".to_owned(), false), ("Removed".to_owned(), true)]);
        assert_eq!(drop_gone(&mut picks, &tree()), ["Removed"]);
        assert_eq!(picks.keys().collect::<Vec<_>>(), ["Outfit"]);
    }

    #[test]
    fn offered_with_two_collections_holding_objects() {
        let mut t = tree();
        assert!(offered(&t));
        for c in &mut t[1..] {
            c.meshes = 0;
        }
        assert!(!offered(&t));
    }
}
