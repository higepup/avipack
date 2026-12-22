//! Where a package's materials, textures and proxies go (task 147, `resonite.assets`): the default tree, other
//! picks, and picks that can't be used. The rules themselves are unit tests in `resonite/assets.rs`.

use std::collections::BTreeMap;

use avipack_core::config::{
    AssetSlots, AvatarConfig, AvatarStandard, CustomSpace, CustomValue, CustomVariable,
    CyclerAction, CyclerOption, Placement, SlotPick, SlotRef, TakeTarget, Takeover, Toggle,
    ToggleAction, key_toggles,
};
use avipack_core::derived::{Material, RenderMethod};
use avipack_core::resonite::avatar::math::Pose;

use crate::resonite;
use crate::resonite_avatar::{
    Item, assert_references_resolve, config, config_with_every_variable, derived, floats, humanoid,
    variables, write_with,
};

const ROOT: &str = "/Avipack Humanoid";

const PROXIES: [&str; 11] = [
    "Head Proxy",
    "Hips Proxy",
    "Chest Proxy",
    "Left Hand Proxy",
    "Right Hand Proxy",
    "Left Elbow Proxy",
    "Right Elbow Proxy",
    "Left Foot Proxy",
    "Right Foot Proxy",
    "Left Knee Proxy",
    "Right Knee Proxy",
];

/// A material only a toggle's swap shows: made after the model's own.
const SWAP: &str = "Context menu";

/// Every standard variable, and a toggle swapping to [`SWAP`].
fn full_config(assets: AssetSlots) -> AvatarConfig {
    let mut c = config_with_every_variable();
    c.resonite.assets = assets;
    c.toggles.push(Toggle {
        label: "Fur".into(),
        menu: String::new(),
        default_on: false,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::Material {
            mesh: "Body".into(),
            slot: 0,
            material: SWAP.into(),
        }],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    });
    c
}

/// The written package and its asset slot warnings.
fn write(config: &AvatarConfig) -> (Item, usize) {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let mut d = derived(&model);
    d.model.as_mut().unwrap().materials.push(Material {
        name: SWAP.into(),
        double_sided: false,
        render_method: RenderMethod::Opaque,
    });
    let (item, warnings) = write_with(&model, &d, config, dir.path());
    let n = warnings
        .iter()
        .filter(|w| *w == avipack_core::resonite::codes::ASSET_SLOT)
        .count();
    (item, n)
}

/// The names of the slots right below `path`, in order.
fn below<'a>(item: &'a Item, path: &str) -> Vec<&'a str> {
    item.slots
        .iter()
        .filter_map(|(p, _)| p.strip_prefix(path)?.strip_prefix('/'))
        .filter(|n| !n.contains('/'))
        .collect()
}

/// The parents of the slots named `name` that hold a component `ty`.
fn parents_of<'a>(item: &'a Item, ty: &str, name: &str) -> Vec<&'a str> {
    item.slots
        .iter()
        .filter(|(_, s)| item.components(s).iter().any(|(t, _)| t == ty))
        .filter_map(|(p, _)| p.strip_suffix(name)?.strip_suffix('/'))
        .collect()
}

/// The root-space pose of every slot of the proxies, by its path from the proxy.
fn proxy_poses(item: &Item) -> BTreeMap<String, Pose> {
    let mut world: BTreeMap<&str, Pose> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (path, s) in &item.slots {
        let (parent, _) = path.rsplit_once('/').unwrap();
        let local = Pose {
            position: floats(s.at("Position")).try_into().unwrap(),
            rotation: floats(s.at("Rotation")).try_into().unwrap(),
        };
        let pose = world
            .get(parent)
            .copied()
            .unwrap_or(Pose::IDENTITY)
            .then(local);
        world.insert(path, pose);
        if let Some(p) = PROXIES.iter().find_map(|p| path.find(&format!("/{p}"))) {
            out.insert(path[p..].to_owned(), pose);
        }
    }
    out
}

fn on_bone(bone: &str, suffix: &str) -> SlotPick {
    SlotPick {
        slot: SlotRef::Bone { bone: bone.into() },
        suffix: suffix.into(),
        color: None,
    }
}

/// The materials, textures and proxies are below these paths, nothing is missing and every reference resolves.
fn assert_placed(item: &Item, materials: &str, textures: &str, proxies: &str) {
    for name in ["Body", "Glasses", "Hat", SWAP] {
        assert_eq!(
            parents_of(item, "XiexeToonMaterial", name),
            [materials],
            "{name}"
        );
    }
    assert_eq!(
        parents_of(item, "StaticTexture2D", "ShadowRamp"),
        [textures]
    );
    let found: Vec<&str> = below(item, proxies)
        .into_iter()
        .filter(|n| n.ends_with(" Proxy"))
        .collect();
    assert_eq!(found, PROXIES);
    assert_references_resolve(item);
}

#[test]
fn the_defaults_and_other_slots() {
    let (item, warnings) = write(&full_config(AssetSlots::default()));
    assert_eq!(warnings, 0);
    let at = |p: &str| format!("{ROOT}/{p}");
    assert_placed(
        &item,
        &at("Assets/Materials"),
        &at("Assets/Textures"),
        &at("Proxies"),
    );
    let top = below(&item, ROOT);
    assert_eq!(top[..2], ["Assets", "Model"]);
    assert!(top.contains(&"Tag Haptics"), "{top:?}");
    assert!(!top.iter().any(|n| n.ends_with(" Proxy")), "{top:?}");
    assert_eq!(below(&item, &at("Assets")), ["Textures", "Materials"]);
    let poses = proxy_poses(&item);
    // the 11, each with its Target, the feet with a KneeTarget
    assert!(poses.len() >= 24, "{:?}", poses.keys());

    // the proxies on the root, their place before task 147; materials on the root too, textures below Systems
    let (item, warnings) = write(&full_config(AssetSlots {
        materials: SlotPick::root(""),
        textures: SlotPick {
            slot: SlotRef::Systems,
            suffix: "Mine/Tex".into(),
            color: None,
        },
        proxies: SlotPick::root(""),
        ..Default::default()
    }));
    assert_eq!(warnings, 0);
    assert_placed(&item, ROOT, &at("Systems/Mine/Tex"), ROOT);
    assert!(!below(&item, ROOT).contains(&"Assets"));
    assert_eq!(proxy_poses(&item), poses);

    // materials on a bone itself, textures below one; proxies below Systems
    let (item, warnings) = write(&full_config(AssetSlots {
        materials: on_bone("Head", ""),
        textures: on_bone("Head", "Tex"),
        proxies: SlotPick {
            slot: SlotRef::Systems,
            suffix: "Rig".into(),
            color: None,
        },
        ..Default::default()
    }));
    assert_eq!(warnings, 0);
    let head = item
        .slots
        .iter()
        .map(|(p, _)| p.clone())
        .find(|p| p.ends_with("/Head"))
        .unwrap();
    assert_placed(&item, &head, &format!("{head}/Tex"), &at("Systems/Rig"));
    assert_eq!(proxy_poses(&item), poses);
}

/// Rows with the same path share its slot, coloured by the first one made (the textures').
#[test]
fn rows_on_one_path_share_the_slot() {
    let pick = |color: &str| SlotPick {
        color: Some(color.into()),
        ..SlotPick::root("Parts/All")
    };
    let (item, warnings) = write(&full_config(AssetSlots {
        materials: pick("red"),
        textures: pick("cyan"),
        proxies: pick("purple"),
        ..Default::default()
    }));
    assert_eq!(warnings, 0);
    // one slot, not found by its path here: a coloured name has a slash
    let named: Vec<&str> = item
        .slots
        .iter()
        .map(|(_, s)| s.at("Name").data().str())
        .filter(|n| n.contains("All"))
        .collect();
    assert_eq!(named, ["<color=cyan>All</color>"]);
    let children = names_below(item.slot(named[0]));
    for name in ["Body", SWAP, "ShadowRamp", "Head Proxy"] {
        assert!(children.contains(&name), "{name}: {children:?}");
    }
    assert_references_resolve(&item);
}

fn names_below(slot: &resonite::Bson) -> Vec<&str> {
    slot.at("Children")
        .arr()
        .iter()
        .map(|c| c.at("Name").data().str())
        .collect()
}

/// A pick that can't be used: the row's default, and one warning per row.
#[test]
fn picks_that_cant_be_used_get_the_default() {
    let mesh = SlotPick {
        slot: SlotRef::Mesh { mesh: "Hat".into() },
        suffix: "x".into(),
        color: None,
    };
    for (materials, textures, proxies) in [
        (mesh.clone(), on_bone("Gone", "x"), on_bone("Head", "x")),
        (
            SlotPick::root("Model/x"),
            SlotPick::root("Context menu"),
            mesh,
        ),
    ] {
        let (item, warnings) = write(&full_config(AssetSlots {
            materials,
            textures,
            proxies,
            ..Default::default()
        }));
        assert_eq!(warnings, 3);
        assert_placed(
            &item,
            &format!("{ROOT}/Assets/Materials"),
            &format!("{ROOT}/Assets/Textures"),
            &format!("{ROOT}/Proxies"),
        );
    }
}

/// The menu is found by its slot, not by its name: a material on the root called the same, made before the menu, is
/// not taken for it.
#[test]
fn the_menu_is_not_mixed_up_with_an_item_of_its_name() {
    let menu_space = CustomSpace {
        name: "Mine".into(),
        placement: Some(Placement::Own),
        variables: vec![CustomVariable {
            name: "Menu".into(),
            value: CustomValue::Slot {
                slot: SlotRef::Menu,
            },
        }],
    };
    let on_root = AssetSlots {
        materials: SlotPick::root(""),
        ..Default::default()
    };
    let mut c = full_config(on_root.clone());
    c.resonite.custom_spaces = vec![menu_space.clone()];
    let (item, _) = write(&c);
    let slots: Vec<&resonite::Bson> = item
        .slots
        .iter()
        .filter(|(p, _)| p == &format!("{ROOT}/{SWAP}"))
        .map(|(_, s)| s)
        .collect();
    assert_eq!(slots.len(), 2, "the material's and the menu's");
    let has = |s: &resonite::Bson, ty: &str| item.components(s).iter().any(|(t, _)| t == ty);
    assert!(has(slots[0], "XiexeToonMaterial"));
    assert!(has(slots[1], "RootContextMenuItem"));
    let menu = slots[1].at("ID").str();
    for name in ["Avatar/Menu", "Mine/Menu"] {
        let v = variables(&item, name);
        let slot = v
            .iter()
            .find(|(_, t, _)| t.starts_with("[FrooxEngine]FrooxEngine.DynamicReferenceVariable"))
            .unwrap_or_else(|| panic!("no {name}"));
        assert_eq!(slot.2.at("Reference").data().str(), menu, "{name}");
    }

    // without a menu the material's slot is not the menu either
    let mut c = config();
    c.resonite.assets = on_root;
    c.resonite.standard = Default::default();
    c.resonite.custom_spaces = vec![menu_space];
    let dir = tempfile::tempdir().unwrap();
    let mut model = humanoid();
    for m in &mut model.meshes {
        for name in m.materials.iter_mut().flatten() {
            if name == "Hat" {
                *name = SWAP.into();
            }
        }
    }
    let (item, _) = write_with(&model, &derived(&model), &c, dir.path());
    assert_eq!(
        parents_of(&item, "XiexeToonMaterial", SWAP),
        [ROOT],
        "the material is there"
    );
    assert!(variables(&item, "Avatar/Menu").is_empty());
    assert!(variables(&item, "Mine/Menu").is_empty());
}

fn toggle(label: &str, menu: &str, group: &str, actions: Vec<ToggleAction>) -> Toggle {
    Toggle {
        label: label.into(),
        menu: menu.into(),
        exclusive_groups: avipack_core::config::split_groups(group),
        actions,
        ..key_toggles::new_toggle("Body", "Blink", None, &[])
    }
}

/// The slots named `name` right below the root, in order.
fn top_slots<'a>(item: &'a Item, name: &str) -> Vec<&'a resonite::Bson> {
    let path = format!("{ROOT}/{name}");
    item.slots
        .iter()
        .filter(|(p, _)| *p == path)
        .map(|(_, s)| s)
        .collect()
}

/// Everything at its defaults in one package: materials, textures, the avatar setup, the standard, a custom space, and
/// toggles of every kind.
#[test]
fn a_full_package_with_the_defaults() {
    let mesh = |mesh: &str| ToggleAction::Mesh {
        mesh: mesh.into(),
        on: true,
    };
    let mut c = full_config(AssetSlots::default());
    c.resonite.standard = AvatarStandard::default();
    c.toggles.extend([
        toggle("Hat", "Clothes", "outfit", vec![mesh("Hat")]),
        toggle("Glasses", "Clothes/Face", "outfit", vec![mesh("Glasses")]),
        Toggle {
            options: vec![
                CyclerOption {
                    name: "Own".into(),
                    actions: Vec::new(),
                },
                CyclerOption {
                    name: "Other".into(),
                    actions: vec![CyclerAction::ShapeKey {
                        mesh: "Body".into(),
                        key: "vrc.v_aa".into(),
                        value: 1.0,
                    }],
                },
            ],
            ..toggle("Mood", "", "", Vec::new())
        },
        Toggle {
            takeover: Some(Takeover {
                takes: vec![TakeTarget::Group {
                    group: "outfit".into(),
                    on: false,
                }],
                ..Default::default()
            }),
            ..toggle("Bath", "", "", Vec::new())
        },
    ]);
    let (item, warnings) = write(&c);
    assert_eq!(warnings, 0);
    let at = |p: &str| format!("{ROOT}/{p}");
    assert_placed(
        &item,
        &at("Assets/Materials"),
        &at("Assets/Textures"),
        &at("Proxies"),
    );
    let mut top = below(&item, ROOT);
    top.sort_unstable();
    assert_eq!(
        top,
        [
            "Assets",
            "Context menu",
            "Model",
            "Proxies",
            "Systems",
            "Tag Haptics",
            "Toggles",
            "Variables",
        ]
    );
    assert_eq!(
        below(&item, &at("Toggles")),
        ["Fur", "Clothes", "Mood", "Bath"]
    );
    assert_eq!(
        below(&item, &at("Toggles/Clothes")),
        ["Hat", "Face", "outfit"]
    );
    // no state or driver of a toggle is left anywhere else
    for (path, s) in &item.slots {
        let logic = item.components(s).iter().any(|(t, _)| {
            ["ValueField", "ValueMultiplexer<bool", "AssetMultiplexer"]
                .iter()
                .any(|l| t.starts_with(l))
        });
        assert!(!logic || path.starts_with(&at("Toggles/")), "{path}");
    }
}

/// Items named like the app's own slots, right on the root where those are looked up by name: each keeps its slot, the
/// app's are made beside it.
#[test]
fn an_item_is_never_taken_for_a_slot_of_its_name() {
    let names = ["Proxies", "Toggles", "Variables", "Systems"];
    let full = |assets: AssetSlots| {
        let mut c = full_config(assets);
        c.resonite.standard = AvatarStandard::default();
        c.resonite.custom_spaces.clear();
        c
    };
    // a package's own slots: what is on the one that is not the item's
    let own = |item: &Item, is_item: &dyn Fn(&resonite::Bson) -> bool| {
        for name in names {
            let slots = top_slots(item, name);
            let (items, own): (Vec<_>, Vec<_>) = slots.into_iter().partition(|s| is_item(s));
            assert_eq!((items.len(), own.len()), (1, 1), "{name}");
            let vars = item.components(own[0]).len();
            let children = names_below(own[0]);
            match name {
                "Proxies" => assert_eq!(children, PROXIES),
                "Toggles" => assert!(!children.is_empty()),
                "Variables" => assert!(vars > 0),
                _ => assert!(children.is_empty() && vars == 0),
            }
        }
        assert_references_resolve(item);
    };

    // four materials, the last one only on a swap
    let mut c = full(AssetSlots {
        materials: SlotPick::root(""),
        ..Default::default()
    });
    let mut model = humanoid();
    for m in &mut model.meshes {
        for name in m.materials.iter_mut().flatten() {
            *name = match name.as_str() {
                "Body" => names[0],
                "Glasses" => names[1],
                _ => names[2],
            }
            .into();
        }
    }
    c.toggles.last_mut().unwrap().actions = vec![ToggleAction::Material {
        mesh: "Body".into(),
        slot: 0,
        material: names[3].into(),
    }];
    let mut d = derived(&model);
    d.model.as_mut().unwrap().materials.push(Material {
        name: names[3].into(),
        double_sided: false,
        render_method: RenderMethod::Opaque,
    });
    let dir = tempfile::tempdir().unwrap();
    let (item, _) = write_with(&model, &d, &c, dir.path());
    own(&item, &|s| {
        item.components(s)
            .iter()
            .any(|(t, _)| t == "XiexeToonMaterial")
    });

    // the toggle logic on the root: a menu folder, a toggle, a group
    let mut c = full(AssetSlots {
        toggles: SlotPick::root(""),
        ..Default::default()
    });
    let show = |mesh: &str| {
        vec![ToggleAction::Mesh {
            mesh: mesh.into(),
            on: true,
        }]
    };
    c.toggles = vec![
        toggle("Hat", "Proxies", "", show("Hat")),
        toggle("Systems", "", "Variables", show("Glasses")),
    ];
    let (item, _) = write(&c);
    for (name, first) in [
        ("Proxies", None),
        ("Systems", Some("ValueField<bool>")),
        ("Variables", Some("ValueField<int>")),
    ] {
        let slots = top_slots(&item, name);
        assert_eq!(slots.len(), 2, "{name}");
        let types = |s| -> Vec<String> { item.components(s).into_iter().map(|(t, _)| t).collect() };
        assert_eq!(types(slots[0]).first().map(String::as_str), first, "{name}");
        assert!(!types(slots[1]).iter().any(|t| t.starts_with("ValueField")));
    }
    assert_eq!(names_below(top_slots(&item, "Proxies")[0]), ["Hat"]);
    assert_eq!(names_below(top_slots(&item, "Proxies")[1]), PROXIES);
    assert_references_resolve(&item);
}
