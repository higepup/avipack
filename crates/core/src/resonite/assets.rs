//! The slots a package's materials, textures, proxies and toggle logic go under (task 147; `resonite.assets`,
//! [`AssetSlots`]): which slots each can be put on ([`allowed`], [`problem`], for the page and the writer alike) and
//! the slot in the package ([`slot`]).
//!
//! Never a mesh (a toggle, a hidden copy or a variant switches it off or removes it), the context menu (its submenu
//! lists the slot's children) or a proxy (made after the others; the proxies themselves would be a cycle). The
//! proxies not on a bone either: the IK moves the bones from the proxies.

use std::collections::BTreeMap;

use super::record::{SlotId, Tree};
use super::{codes, custom, toggles, warning};
use crate::config::{AssetSlots, SlotPick, SlotRef, suffix_parts};
use crate::derived::{Severity, Warning};

/// The slot under the root that holds the bones and meshes.
pub const MODEL_SLOT: &str = "Model";

/// What gets a slot picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Materials,
    Textures,
    Proxies,
    Toggles,
}

impl Kind {
    /// In the page's order.
    pub const ALL: [Kind; 4] = [
        Kind::Materials,
        Kind::Textures,
        Kind::Proxies,
        Kind::Toggles,
    ];

    /// The warning's `target` argument, also the setting's name in the project file.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Materials => "materials",
            Kind::Textures => "textures",
            Kind::Proxies => "proxies",
            Kind::Toggles => "toggles",
        }
    }

    pub fn pick(self, slots: &AssetSlots) -> &SlotPick {
        match self {
            Kind::Materials => &slots.materials,
            Kind::Textures => &slots.textures,
            Kind::Proxies => &slots.proxies,
            Kind::Toggles => &slots.toggles,
        }
    }

    pub fn pick_mut(self, slots: &mut AssetSlots) -> &mut SlotPick {
        match self {
            Kind::Materials => &mut slots.materials,
            Kind::Textures => &mut slots.textures,
            Kind::Proxies => &mut slots.proxies,
            Kind::Toggles => &mut slots.toggles,
        }
    }
}

/// Why a pick can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// A mesh, the context menu or a proxy.
    NotAllowed,
    /// The proxies on a bone: it would follow itself.
    ProxiesOnBone,
    /// The bone is not in the model.
    BoneMissing,
    /// A path under the root into the model or the context menu.
    Reserved,
}

/// Whether `kind` can go on or below `slot` (what the page's slot list offers).
pub fn allowed(kind: Kind, slot: &SlotRef) -> bool {
    match slot {
        SlotRef::Root | SlotRef::Systems => true,
        SlotRef::Bone { .. } => kind != Kind::Proxies,
        SlotRef::Menu | SlotRef::Proxy { .. } | SlotRef::Mesh { .. } => false,
    }
}

/// What keeps `pick` from being used for `kind`; `has_bone`: whether the model has a bone of that name.
pub fn problem(kind: Kind, pick: &SlotPick, has_bone: impl Fn(&str) -> bool) -> Option<Problem> {
    match &pick.slot {
        SlotRef::Bone { .. } if !allowed(kind, &pick.slot) => Some(Problem::ProxiesOnBone),
        r if !allowed(kind, r) => Some(Problem::NotAllowed),
        SlotRef::Bone { bone } if !has_bone(bone) => Some(Problem::BoneMissing),
        SlotRef::Root
            if suffix_parts(&pick.suffix)
                .first()
                .is_some_and(|p| [MODEL_SLOT, toggles::MENU_SLOT].contains(p)) =>
        {
            Some(Problem::Reserved)
        }
        _ => None,
    }
}

/// The slot `kind` goes under in the tree, made when missing (rows with the same path share it). A pick with a
/// [`Problem`]: the default's slot, and the warning. On a bone, `bones` has to be filled already.
pub fn slot(
    tree: &mut Tree,
    bones: &BTreeMap<String, SlotId>,
    kind: Kind,
    pick: &SlotPick,
) -> (SlotId, Option<Warning>) {
    let base = match problem(kind, pick, |b| bones.contains_key(b)) {
        None => custom::tree_slot(tree, bones, &pick.slot),
        Some(_) => None,
    };
    if let Some(base) = base {
        let (s, _) = custom::path_slot(tree, base, &pick.suffix, pick.color.as_deref());
        return (s, None);
    }
    let defaults = AssetSlots::default();
    let root = tree.root();
    let (s, _) = custom::path_slot(tree, root, &kind.pick(&defaults).suffix, None);
    let w = warning(
        Severity::Warning,
        codes::ASSET_SLOT,
        &[("target", kind.key())],
        None,
    );
    (s, Some(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(slot: SlotRef, suffix: &str) -> SlotPick {
        SlotPick {
            slot,
            suffix: suffix.into(),
            color: None,
        }
    }

    fn bone(b: &str) -> SlotRef {
        SlotRef::Bone { bone: b.into() }
    }

    #[test]
    fn problems_per_kind() {
        let check = |kind, p: &SlotPick| problem(kind, p, |b| b == "Hips");
        let mesh = SlotRef::Mesh {
            mesh: "Body".into(),
        };
        let proxy = SlotRef::Proxy {
            node: "Head".into(),
        };
        for kind in Kind::ALL {
            assert_eq!(check(kind, kind.pick(&AssetSlots::default())), None);
            assert_eq!(check(kind, &SlotPick::root("")), None);
            assert_eq!(check(kind, &on(SlotRef::Systems, "Model")), None);
            for r in [&mesh, &proxy, &SlotRef::Menu] {
                assert_eq!(check(kind, &on(r.clone(), "A")), Some(Problem::NotAllowed));
            }
            for path in ["Model", " Model / x", "/Context menu/x"] {
                assert_eq!(check(kind, &SlotPick::root(path)), Some(Problem::Reserved));
            }
            assert_eq!(check(kind, &SlotPick::root("Models/Model")), None);
        }
        for kind in [Kind::Materials, Kind::Textures, Kind::Toggles] {
            assert_eq!(check(kind, &on(bone("Hips"), "Model")), None);
            assert_eq!(
                check(kind, &on(bone("Gone"), "")),
                Some(Problem::BoneMissing)
            );
        }
        assert_eq!(
            check(Kind::Proxies, &on(bone("Hips"), "")),
            Some(Problem::ProxiesOnBone)
        );
    }

    #[test]
    fn slots_are_made_once_and_fall_back_to_the_default() {
        let mut tree = Tree::new("Fox");
        let root = tree.root();
        let hips = tree.add_slot(root, "Hips");
        let bones = BTreeMap::from([("Hips".to_owned(), hips)]);
        let mut get = |kind, p: &SlotPick| slot(&mut tree, &bones, kind, p);

        let (materials, w) = get(Kind::Materials, &SlotPick::root("Assets/Materials"));
        assert_eq!(w, None);
        // the same path is the same slot, whatever the row
        assert_eq!(
            get(Kind::Textures, &SlotPick::root("Assets / Materials")),
            (materials, None)
        );
        assert_eq!(get(Kind::Proxies, &SlotPick::root("")), (root, None));
        assert_eq!(get(Kind::Toggles, &on(bone("Hips"), "")), (hips, None));
        // a problem: the default's slot, and the warning naming the row
        let (s, w) = get(Kind::Materials, &on(bone("Gone"), "x"));
        assert_eq!(s, materials);
        let w = w.unwrap();
        assert_eq!(w.code, codes::ASSET_SLOT);
        assert_eq!(w.args["target"], "materials");
        assert!(get(Kind::Proxies, &on(bone("Hips"), "x")).1.is_some());
        let names: Vec<&str> = tree.children(root).iter().map(|s| tree.name(*s)).collect();
        assert_eq!(names, ["Hips", "Assets", "Proxies"]);
        assert!(tree.children(hips).is_empty());
    }
}
