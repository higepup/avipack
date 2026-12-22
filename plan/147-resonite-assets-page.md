# 147 Resonite's Assets page: where materials, textures, proxies and toggle logic go
status: done
depends: 145

## goal
Asked for by the user (2026-12-22): a new page under Platforms > Resonite, **Assets**, that picks the slots things are
placed under, and toggle logic split into slots by scope.

| Row | Default (below the avatar root) | Under it |
| --- | --- | --- |
| Materials | `Assets/Materials` | a slot per material |
| Textures | `Assets/Textures` | a slot per texture |
| Proxies | `Proxies` | the 11 proxies |
| Toggles | `Toggles` | the toggle logic, a slot per scope |

## scope
- in: the setting, the page, the four targets in the writer, the toggle logic's slots, the link's matching guard, docs
- out: the context menu's buttons (they stay under `Context menu`), a live link module for toggles or textures,
  moving anything in an avatar that is already in a world, dynamic variables for toggle states

## design

### the slot tree today
A made-up avatar `Fox`: meshes Body, Hat, Shirt, Pants; toggle Hat (menu `Clothes`), Shirt and Pants (menu `Clothes`,
exclusive group `outfit`), a slider Smile (menu `Face`), a cycler Fur (options with a material each), a takeover Bath
(forces the group `outfit` off).

```text
Fox                       avatar root: VRIK, VRIKAvatar, AvatarRoot, Rig, away FresnelMaterial, variable spaces
  Assets                  PackageBuilder::new
    Textures/<texture>    StaticTexture2D (+ ShadowRamp)
    Materials/<material>  the material component
  Model
    Armature/...          bones; DynamicBoneChain, colliders, anchors, haptics on them
    Body, Hat, ...        StaticMesh, SkinnedMeshRenderer, DynamicBlendShapeDriver, protection, viseme driver
  Context menu            ContextMenuItemSource, ContextMenuSubmenu, RootContextMenuItem
    Clothes/Hat           menu item + ValueField<bool> (the state) + ButtonToggle + colour driver
    ...                   (submenus, Back items, pages)
  Toggle logic            every driver of every toggle, slider, cycler and takeover, all on this one slot
  Head Proxy, Hips Proxy, ... (11, each with Target)
  Tag Haptics
  Variables               the standard's and custom spaces' variables (default placement)
  Systems                 when the standard writes Avatar/Systems
```

Code: `resonite/mod.rs` (`PackageBuilder::new`, `materials_slot`, `textures_slot`, `texture_with`, `build`,
`build_avatar` for materials only a swap shows), `resonite/toggles.rs` (`add`: `logic`; `takeover_layer`),
`resonite/avatar/mod.rs` (`Writer::write`: the `proxy` closure, `Tag Haptics`), `resonite/custom.rs` (`slot_of`,
`path_slot`), `resonite/standard.rs` (`add`). Order in `build_avatar`: meshes and materials, toggles, dynamic bones,
avatar setup, standard, custom spaces.

### the slot tree proposed (all defaults)
```text
Fox
  Assets
    Textures/<texture>            unchanged
    Materials/<material>          unchanged
  Model                           unchanged
  Context menu                    the buttons only: item, button, its colour or label driver
  Toggles
    Clothes                       a menu folder, empty
      Hat                         ValueField<bool> (state) + its drivers
      Shirt                       state, the group's drivers for it, its targets' drivers, "effective" (forced by Bath)
      Pants                       the same
      outfit                      the exclusive group: ValueField<int> (which one is on, -1 none), nothing else
    Face
      Smile                       ValueField<float> + a ValueCopy<float> per key
    Fur                           ValueField<int> (option) + per field a multiplexer and its ValueCopy<int>
    Bath                          state + per field it takes a multiplexer, its index driver and ValueCopy
  Proxies
    Head Proxy, Hips Proxy, ...   each with Target, as today
  Tag Haptics                     stays on the root (no proxy, no points)
  Variables, Systems              unchanged
```

### toggle logic: which slot gets what
One rule: **a component goes on the slot of the one item it serves; what several items share goes on a slot of its own
beside them.** Since a field is driven by one item only (`warn-resonite-driven-twice`), only groups share logic, and of
that only the index field.

| Slot | Components |
| --- | --- |
| menu folder (`Clothes`) | none; mirrors `Item::menu` (a slider's Blender section too), as Unity's `Toggles` object does. No pages, no Back |
| toggle | `ValueField<bool>` state; per target `BooleanValueDriver<bool / float>` + `ValueCopy<bool>`, a material swap also `AssetMultiplexer<Material>` + `BooleanValueDriver<int>`; while a takeover forces it, the "effective" `ValueField<bool>` and the `ValueCopy` into the innermost multiplexer |
| exclusive group, beside its toggles | `ValueField<int>`: which one is on. Nothing else, no child slots |
| a toggle in a group, extra (on the toggle's slot) | `ValueEqualityDriver<int>` (group == index -> state), `BooleanValueDriver<int>` + `ValueCopy<bool>` for its button's `SetValue` |
| slider | `ValueField<float>`, a `ValueCopy<float>` per key |
| cycler | `ValueField<int>`, per field `ValueMultiplexer` / `AssetMultiplexer` + `ValueCopy<int>` |
| takeover | `ValueField<bool>` state; per field it takes one multiplexer, `BooleanValueDriver<int>`, `ValueCopy<bool>`. A chain over several takeovers crosses their slots by reference |

- **states move** from the menu item to the logic slot, so everything of a toggle is in one place; the buttons
  (`ButtonToggle`, `ButtonValueSet`, `ButtonValueShift`) point at them (the groups' buttons already point into `Toggle
  logic`). The item keeps its colour driver or label multiplexer with the `ValueCopy` that feeds it
- **a toggle always stays in its own menu folder**, in a group or not. **A group's slot** is beside them, in the deepest
  menu folder all its built members share (`Toggles` itself when they share none), named as the group. Chosen by the
  user (2026-12-22) over toggles under their group: a toggle can later be in several groups (task 148, a dress in both
  Tops and Bottoms), and then no slot has to move. A group with one built member still gets its slot
- **stays on the mesh**: `DynamicBlendShapeDriver` (one per mesh, for every key) and the standard's material drivers
- **names**: the menu labels as they are. Equal names stay equal, as in the menu (the keyed tree numbers them
  `Hat[1]`); slots are found by id, never by name, so a group may have the name of a toggle or folder beside it.
  Folders are only shared by the same menu path
- no items: no `Toggles` slot. Order: folders and items as first used in `items`, then the groups (as first used), so
  they come last in their folder

### the setting
`ResoniteConfig::assets: AssetSlots` (`resonite.assets`), with `materials`, `textures`, `proxies`, `toggles`, each a
`SlotPick` (task 145 left its data unchanged).
- `Default` = `SlotPick::root("Assets/Materials")` etc.; container `#[serde(default, deny_unknown_fields)]`; each field
  and the whole are left out of the JSON while default. A field that is there with no `suffix` is the picked slot itself
- no format change. Older projects read unchanged and get the defaults: their next package has the proxies under
  `Proxies` and the logic under `Toggles` instead of on the root and in `Toggle logic`; materials and textures stay.
  Proxies on the avatar root with an empty name is the old place for them. The page has the triangle there (task 145),
  the writer takes it without a warning

### rules for a pick (`resonite/assets.rs`, new)
- `Kind { Materials, Textures, Proxies, Toggles }` (`ALL`, `key()`, `pick(&AssetSlots)`, `pick_mut`);
  `allowed(kind, &SlotRef)`; `problem(kind, &SlotPick, has_bone) -> Option<Problem>` for the page and the writer alike
  (`NotAllowed`, `ProxiesOnBone`, `BoneMissing`, `Reserved`); `slot(&mut Tree, &bones, kind, &SlotPick) -> (SlotId,
  Option<Warning>)`
- **offered slots**: the avatar root, Systems, and bones; for Proxies only the root and Systems. Not offered:
    - meshes: a toggle, a hidden copy or a variant switches them off or removes them, and logic under an inactive slot
      may stop (not verified, so avoided)
    - the context menu: its submenu lists the slot's children
    - proxies: Proxies under a proxy is a cycle, and the others are made before the proxies
    - bones for Proxies: the IK moves the bones from the proxies' targets, so a proxy on a bone would follow itself
- **reserved names**: on the root, a path starting with `Model` or `Context menu` is a problem (it would end up inside
  the model or the menu)
- a pick with a problem, or a bone that is gone: that row's default is used, warning `warn-resonite-asset-slot`
  (arg `target`), and the page shows why under the row
- two rows with the same path share the slot; the first one made gives it its colour (textures, materials, toggles,
  proxies). Nothing is looked up by name among the items

### what moving does and does not break
- **references** are by id, in the package and in every component: a parent change breaks none
- **variable spaces** are on the root and every target is below it, so variables placed on their part still bind
- **proxies**: `Proxies` (and a path below the root or Systems) is at identity, so each proxy keeps its numbers.
  The wiki counts any slot *under* the avatar root with an `AvatarPoseNode` as an avatar node, "most often" a direct
  child (wiki.resonite.com/Avatar, 2026-12-22). That the poses work with a slot in between is **not verified**: live
  check below
- **VRIK, `VRIKAvatar`, `Rig`, `AvatarUserPositioner`** hold references and stay on the root
- **the standard**: `SlotRef::Proxy` and `Avatar/Proxy.*` go through `Built::avatar`, materials through
  `Built::material_slots`. Only the menu is found by name among the root's children (`custom::slot_of`,
  `Found::of_built`, `Key::Menu`): with items on the root a toggle called "Context menu" could be taken for it. Keep
  its id in a new `Built::menu` and use that in all three
- **variants**: only the kept meshes' materials and the built items make slots, as today
- a standard or custom space placement on `Assets/...` or `Toggles` goes on the same slot (`path_slot` finds it)

### the live link
- meshes match by path and name their material by its slot's last name, chains by host and bones: all under `Model` or
  independent of the folder, so avatars imported with the old layout compare and sync as before. There is no module for
  toggles, textures or proxies yet. An old `Head Proxy` on the root still pairs with `Proxies/Head Proxy` by name (about
  0.93 by the formula)
- **one new risk**: the logic slots have the names of meshes and bones (`Hat`, `Tail`). When the user renamed the
  model's path in the world, so nothing is exact, pass 3 goes level by level and a logic slot high up can take the
  bone `Tail` before the deeper bone gets its turn. Guard in `compare/matching.rs`: a project slot whose components are all
  logic (`ValueField`, `ValueCopy`, `BooleanValueDriver`, `ValueEqualityDriver`, `ValueMultiplexer`, `AssetMultiplexer`)
  is a candidate in passes 3 and 5 only for a world slot that shares a component type. Folders and groups with no
  components: only for a world slot that has none and whose children share a name

### the page
- `ResonitePage::Assets` between Avatar and Avatar Standards, "Assets", icon `Icon::Package`. A new view file
  `views/config/resonite_assets.rs`: one section with an ⓘ, a grid of four rows `label | slot picker`
  (`SlotPickKind::Target`), the row's problem under it in the warning colour, a muted line under each label saying what
  lands there
- the picker is task 145's: always `[colour][slot]/[name] ⚠`, the square off while the name is empty. The avatar root
  with an empty name is allowed and gets its warning triangle; Systems or a bone with an empty name gets none
- the slot list is `slot_entries` filtered by `assets::allowed`, without the headings left empty. `pick_slot` makes its
  own list today, so it gets a filter (or the entries) from its callers; a pick no longer in the list still shows its
  name (`slot_text`)
- `fix_tab("warn-resonite-asset-slot")` is this page, so its badge counts there

## parts
Part 0 first, then A to D can run in parallel; they share no file.

| Part | Files | What |
| --- | --- | --- |
| 0 | `core/src/config.rs`, `schema/`, `core/src/resonite/assets.rs` (new), `custom.rs`, `resonite/mod.rs`, one line each in `bones.rs` and `toggles.rs`, `locales/en/resonite.ftl`, `core/tests/model.rs` | `AssetSlots`; the rules; `path_slot` and the root / Systems / bone part of `slot_of` (`tree_slot`) take `&mut Tree`; `Built::menu` declared and set by `toggles::add` (A's tests need it, B's file is touched before B starts); the warning code and text (`codes::ALL`) |
| A | `resonite/mod.rs`, `resonite/avatar/mod.rs`, `custom.rs`, `standard.rs`, `core/tests/resonite_avatar.rs`, `core/tests/resonite_assets.rs` (new, in `integration.rs`) | materials, textures, proxies; `Built::menu` used |
| B | `resonite/toggles.rs`, `core/tests/resonite_writer.rs` | the logic slots, the states; the pick reaches `add` through `MenuStyle` (`of` has the config), so `resonite/mod.rs` stays A's |
| C | `app/src/state.rs`, `views/setup_nav.rs`, `views/config/{mod,resonite,custom_spaces,resonite_assets}.rs`, `locales/en/{ui,config}.ftl`, `ui_tests/` | the page |
| D | `link/src/compare/matching.rs` | the guard and its test |

- **A**: `PackageBuilder` loses `assets_slot`; `textures_slot` / `materials_slot` are set by `build` when a kept mesh has
  a material: picks on the root or Systems right after the tree is made (so `Assets` stays before `Model`), picks on a
  bone after the skeleton. Textures first, then materials. Without `build` (unit tests) they fall back to the defaults.
  `Writer::write` makes the proxies' slot with `assets::slot`, adds it to `rig.poses` at identity and passes it to the
  `proxy` closure instead of `root`
- **B**: `fn logic_slots(tree, base, items) -> LogicSlots { items: BTreeMap<usize, SlotId>, groups: BTreeMap<String,
  SlotId> }`: the folders and items first, each item in the folder of its own menu path; then a slot per group with a
  built toggle, in the folder of its members' longest common menu path. An item's slot never depends on its group.
  `base` is `assets::slot(.., Kind::Toggles, ..)`, its warning goes to `built.warnings`; `add` and `takeover_layer` take the slot from it instead of `logic`; `Field::Toggle(label)`'s effective
  field goes on the forced toggle's slot (find its item index with the start value)
- the tests that name `Toggle logic` look for a component below `Toggles`; `state_of` reads the new path
- docs, with the last part: mapping.md (toggles, exclusive groups, material swap, sliders, cyclers, takeovers),
  resonite_avatar.md (proxies, avatar standard), resonite_package.md (toggles), resonite_link.md (the guard),
  config/resonite.md (`assets`), ui/resonite_pages.md (the page, the setup list), architecture.md if it lists the files,
  testing/resonite.md (below, and `Toggle logic` in the takeovers check). The old layout goes to doc/history/. The
  module docs of `resonite/mod.rs`, `toggles.rs`, `avatar/mod.rs`

Size: about 20 code and test files and 8 docs; roughly 350 lines of core and link code, 150 of app code, 400 of tests.

## done when
- the default tree of the full sample is the proposed one, no component is left on `Toggles` or a menu folder, and the
  drivers run over the written package give the same results as before
  (`takeovers_take_over_while_on_and_give_back_while_off`, the group and cycler tests)
- the toggles of a group are in their own menu folders and the group's slot, with only the index field, beside them:
  members in one menu, one deeper than the other (`Clothes`, `Clothes/Formal`: the group in `Clothes`), in two menus
  (the group directly under `Toggles`); a group named as a toggle beside it, and two toggles with the same label
- each row on another path, on a bone (not Proxies), on the root with an empty name, and two rows on one path: the
  items are there, every reference resolves, the proxies' root-space poses are unchanged
- a mesh as slot, a bone that is gone, a proxy on a bone, `Model/x`: the default and the warning
- `avatar.json` without `assets` loads, saves without it, and a changed row round-trips; the schema is up to date
- link: a world tree in the old layout gives no new differences for meshes and chains; with a renamed model path a bone
  `Tail` still matches the bone although a toggle is called Tail
- UI test: the page's four rows, one changed and saved, the problem text, the badge
- the live check is written into doc/testing/resonite.md:
    1. wear a package with the defaults: head, hands, hips and feet follow (desktop and VR, with trackers when there are
       any), voice, lip sync and first person work, taking it off and wearing it again too
    2. press every kind of item: toggle, exclusive group (and off again), slider, cycler, takeover over a group
    3. the inspector shows the tree above; saved to the inventory and spawned again it still works
    4. Materials, Textures and Toggles on a bone; Proxies on the root with an empty name
    5. an avatar imported with an older package still compares as before

## spec
`doc/ui/resonite_pages.md` "Resonite's pages in the setup list" and the slot picker, `doc/config/resonite.md` "slot
picker", `doc/mapping.md` toggles to takeovers, `doc/resonite_avatar.md` "proxies", `doc/resonite_link.md` "matching for
the comparison"
