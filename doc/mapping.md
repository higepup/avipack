# platform mapping
How VRChat features are converted for Resonite. These are our own rules, meant to be adjusted.
Resonite type and field names were read live through ResoniteLink (Resonite 2026.11.25.1420, ResoniteLink 0.13.1.0; reference updated in 2026.11.26.1331). The formulas are starting values: tune them by testing.
Type names below are short; in the package they are `[FrooxEngine]FrooxEngine.<Name>`.

## avatar setup
The package is a wearable avatar (decided 2026-11-30). The Avatar Descriptor's parts map to Resonite like this.
Details, fields and what is still to check: [resonite_avatar.md](resonite_avatar.md).

| VRChat (Unity) | Resonite | From |
| --- | --- | --- |
| humanoid rig (`.meta`) | `Rig`, `BipedRig` (bone per `BodyNode`), `VRIK` bone references, `VRIKAvatar` | humanoid mapping |
| view position | Head Proxy `Target` (`AvatarPoseNode` Head), `AvatarUserViewHeadOverride` | `rules::avatar_setup` |
| lip sync (viseme blend shapes) | `DirectVisemeDriver` on the face mesh, `VisemeAnalyzer` on the Head Proxy | config visemes |
| eyelids (blink) | `EyeLinearDriver` `OpenCloseTarget` per eye | config eyelids |
| eye look (eye bones) | `EyeManager`, `EyeRotationDriver` turning an eye pivot slot per eye | humanoid eye bones |
| - | hand and foot proxies, `HandPoser`, tool anchors, body colliders, haptics, voice output | bones |
| - | `SimpleAvatarProtection`, `SimpleAwayIndicator` per mesh | always (protection can be turned off) |
| - | `AvatarExpressionDriver` (face tracking) | config `expression` shape keys (default from ARKit / Unified Expressions names) |

## variants
One `.resonitepackage` for the base avatar and one per variant built for Resonite. A mesh or clone the variant removes is not in the package at
all (no slot, no MeshX data, no materials used only by it); a kept clone whose source is removed takes the source's
place (shown at start, driven by the source's toggles). Toggles that only act on removed meshes are left out of the
menu. Rules: config/targets_variants.md (variants).

## physbones -> resonite dynamic bones
One VRChat PhysBone (one chain root) becomes one `DynamicBoneChain` on the same root bone (or one per child, below), with `Bones` filled in chain order (ignored bones left out). Resonite scales differ from PhysBone's 0-1 values; defaults are shown so the formulas land near them for mid values.

The same chains can be synced onto an avatar already in the world through the live link (task 126; doc/resonite_link/compare_sync.md, task 126): values written, chains added, replaced or removed, without a new import.

| PhysBone (Simplified integration) | DynamicBoneChain field (Resonite default) | Formula / note |
| --- | --- | --- |
| Pull (0-1) | Elasticity (100) | `Elasticity = Pull * 200` |
| Spring / Momentum (0-1) | Damping (5), Inertia (0.2) | `Damping = (1 - Spring) * 10`, `Inertia = Spring * 0.4` |
| Stiffness (0-1) | Stiffness (0.2) | `Stiffness = Stiffness` |
| Gravity (0-1, world down) | Gravity float3 (0,0,0), UseUserGravityDirection (true) | `Gravity = (0, -Gravity * k, 0)`, `k` to tune; `UseUserGravityDirection = false` |
| Radius | BaseBoneRadius (0.025) | `BaseBoneRadius = Radius * avatar scale` |
| Max Stretch | MaxStretchRatio (1) | `MaxStretchRatio = 1 + MaxStretch` |
| Allow Grabbing | IsGrabbable (false) | true/false |
| Allow Collision with self | CollideWithOwnBody (false) | true/false |
| Sphere collider | `DynamicBoneSphereCollider` (Radius) on the same bone, referenced in `StaticColliders` | radius scaled like Radius |
| Capsule collider | several `DynamicBoneSphereCollider` along the capsule axis | Resonite has only sphere colliders for dynamic bones; spheres spaced at about one radius |
| Plane collider | none | dropped; warning in the UI |
| Curves on Pull/Spring/Stiffness/Gravity/Max Stretch | none on the chain | the value is multiplied by the curve at the chain start (t = 0) |
| Curve on Radius | per-bone `RadiusModifier` | the curve at the bone's depth below the chain root / the deepest depth; `BaseBoneRadius` stays `Radius` |
| Gravity Falloff, Immobile, limits (angle, hinge, polar), posing | none | dropped; warning in the UI |

Task 110: the table gives `resonite::bones::mapped`, the values a chain gets in Resonite unless it has its own
(`dynamicBone`, doc/config/physbones.md, default system and overrides); every other `DynamicBoneChain` field then has the
component's default. A collider's spheres are `mapped_spheres` (below) unless it has its own (`resoniteSpheres`;
a plane with spheres of its own is written, without the warning). The PhysBones preview draws the same spheres.
VRChat's PhysBone fields the table doesn't name (gravity falloff, immobile, limits, squish, posing, ...) have no
Resonite match and are written for VRChat only.

Task 113: Resonite has no curves. `mapped` takes each curve's value at the chain start. The Radius curve becomes
each bone's `RadiusModifier` (t = the bone's depth below the chain root / the deepest depth in that chain; the
deepest bones get 1, a single bone on the parent 0; with `resonitePerChild` each child chain counts from its own
root). A chain's own `dynamicBone.bones` (bone name -> radius modifier, collide) replace a bone's modifier and
`Collide` while the override is used; other bones collide (`bones::bone_values`).

Built (task 023, `avipack_core::resonite::bones`; starting values, to tune in Resonite):
- the chain sits on the root bone; `Bones` are the bones below it, depth first (branches included), without the
  root, as in the reference (the root stays put, its children swing). A root with no bone below it (a single breast
  bone) gets its chain on its parent bone with the root as the only bone. `OrigPosition` / `OrigRotation` are the
  bone slot's rest transform; `_posDrive` / `_rotDrive` point at the bone slot's own `Position` / `Rotation`. The
  chain moves a bone only through these drives and Resonite does not link them by itself: the first Example package
  left them null and nothing swung; with them set, a test chain built through ResoniteLink swings and settles
  (Resonite 2026.11.26.1331, 2026-11-30)
- `Gravity = (0, -Gravity * 9.81, 0)` (`bones::GRAVITY_SCALE`: PhysBone gravity 1 = one earth gravity);
  `InertiaForce` 2 as in the reference; the radius in metres (the export is in metres at scale 1)
- colliders: one `DynamicBoneSphereCollider` per sphere, shared by every chain that names the collider. On the bone
  slot itself without an offset, else on a child slot named after the collider at the offset (the offset is taken
  in the bone slot's local axes as given). Unity and Resonite agree on those axes (task 081): the FBX (primary bone
  axis Y, secondary X) and the GLB both keep Blender's bone axes, and both importers mirror X (right-handed to
  left-handed), so an offset `(x, y, z)` sits at `head - x X + y Y + z Z` in Blender's bone axes and a capsule runs
  along the bone (Y). Worked out from the formats; not yet seen in Unity or Resonite side by side. Capsule: spheres of
  the capsule's radius along its Y axis, from end cap centre to end cap centre (`height` counts the caps), at most
  one radius apart. Plane: left out (`warn-resonite-collider-plane`); an unknown collider or bone: warnings
- one chain per child (task 076, `resonitePerChild` on the chain, off by default): instead of one chain on the root,
  each child bone of the root that is not ignored is the root of its own chain, with the chain's settings, ignored
  bones and colliders (`bones::chain_roots`): root Front with children Hair, Hair.004, ... gives a chain on Hair, one
  on Hair.004, and so on, none on Front; each child stays put and the bones below it swing. Several small chains
  are cheaper in Resonite than one big one. A child with no bones below it (none, or all ignored) gets no chain and
  does not swing; a root with no child left that has bones below it keeps its one chain. VRChat is unchanged: one PhysBone on the root. The Resonite results list the split
  chains

## toggles
Toggles and sliders excluded for a platform (doc/config/targets_variants.md, excluding toggles) are not converted: only their start state is baked in.

In Unity every toggle and slider is a VRCFury Toggle component on an object of its own, under a `Toggles` object in the avatar's root that is nested like the menu (doc/unity_formats.md, the writer) (VRCFury builds the animator, menu and parameters, and compresses parameters, so the 256-bit limit is not our problem).

In Resonite a toggle is a menu item that flips a bool, and drivers that follow that bool. No ProtoFlux needed:
- menu: `RootContextMenuItem` (on the avatar root) -> `ContextMenuItemSource` (Label, Sprite) with `ButtonToggle` on the same slot; groups of toggles in a `ContextMenuSubmenu`
- state: `ValueField<bool>` (or `DynamicValueVariable<bool>` inside a `DynamicVariableSpace` on the avatar root, so other items can read it)
- targets, each driven from the state:
    - object on/off -> `BooleanValueDriver<bool>` on the slot's `Active`
    - shape key -> `DynamicBlendShapeDriver` (matches blendshapes **by name**, so dropped zero-delta keys don't shift anything), its value driven by `BooleanValueDriver<float>` (FalseValue 0, TrueValue 1)
    - material swap on one slot -> `AssetMultiplexer<Material>` on `Materials[i]`, or `MaterialSet` for the whole list
    - several targets from one state -> `ValueMultiDriver<T>`
- exclusive groups (one of several outfits) -> an index field with an equality driver per item (built below)
- UV tile discard (Poiyomi) -> Resonite has no tile discard; the hidden part is hidden with its shape key or by turning off its mesh

Built (task 023, `avipack_core::resonite::toggles`), following the reference package:
- slots `Context menu` (`ContextMenuItemSource` labelled with the top menu's name (menus below), `ContextMenuSubmenu` on itself,
  `RootContextMenuItem`) and `Toggles` (the logic behind the buttons, below) under the package root. A toggle's `menu` (`a/b` nests) is a submenu:
  a child slot with `ContextMenuItemSource` + `ContextMenuSubmenu`; a slider without a menu uses the key's Blender
  section. Label: the toggle's, else (a slider without one) the key name. A toggle on a single shape key is an
  ordinary toggle (config/toggles.md, shape key purposes)
- **the logic's slots** (task 147; earlier: [history](history/resonite_layout.md)): under the slot picked for Toggles
  (`resonite.assets.toggles`, default `Toggles`; config/resonite.md, asset slots). What serves one item is on that
  item's slot, `<menu folders>/<label>`; a folder per submenu, empty (no pages, no `Back`), and the picked slot itself
  stays empty. What a group's toggles share is on the group's slot. Folders and items come as first used, then the
  groups. Slots are found by id: equal labels, or a group named as a toggle, stay apart. No items: no slot. The
  buttons under `Context menu` hold only the item, its button and its colour or label driver
- state `ValueField<bool>` first on the item's logic slot (no dynamic variables yet), `ButtonToggle` on the button
  pointing at it
- one target per action: a driver on the item's logic slot and a `ValueCopy<bool>` from the state to the driver's `State`
  (the reference's way; `ValueMultiDriver` is not used). Mesh: `BooleanValueDriver<bool>` on the slot's `Active`
  (the slot starts as the start state gives). Shape key: one `DynamicBlendShapeDriver` per mesh listing every key
  a toggle or slider drives (its `_drive` the renderer's `BlendShapeWeights` element of that name), and a
  `BooleanValueDriver<float>` (off / on values) on that entry's `Value`
- a field is driven once: a second toggle on the same mesh or key leaves it alone (`warn-resonite-driven-twice`); a
  key the mesh doesn't have is left out (`warn-resonite-key-missing`); a toggle with nothing left to drive (all its
  meshes removed in the variant) is not in the menu. In a variant the start states are the variant's
  (`AvatarConfig::starts_on`), actions on a replaced mesh act on its clone
- state colour: the item is red while off and green while on, a `BooleanValueDriver<colorX>` on its
  `ContextMenuItemSource.Color` with a `ValueCopy<bool>` from the state, both on the button's slot (asked for after the
  first try in Resonite: no other sign of the state). Sliders stay orange
- back buttons: every submenu, pages included, starts with a `Back` item (`ContextMenuItemSource` labelled `Back`,
  orange, + `ContextMenuSubmenu` whose `ItemsRoot` is the menu it came from), the way the user's own avatar menus go
  back (read over ResoniteLink: the same two components, there with a sprite and an empty `ItemsRoot`; the writer
  names the parent menu instead, so pressing it opens that menu's items). Only types the reference already has, so
  no new export was needed. The top menu has none. The label is fixed English text in the package (`toggles::BACK_LABEL`)
- menu size: `resonite.menuPageSize` (avatar.json, default 8, 3-16 in the UI, Avatar setup > Resonite) is the most
  buttons one menu shows, **the back button included**: the top menu shows up to that many entries, a submenu or page
  one fewer next to its back button. A longer menu is split into pages, submenus "<menu> (1/n)", paged again when
  the pages don't fit (the default rules gave Example 39 items in one list). Entries keep their order (menus)
- exclusive groups (not `BooleanSwitcher`, which drives a list of bools from an index and has no "none"): a
  `ValueField<int>`, alone on the group's slot, holds the index of the member that is on (-1 none; at most one member
  starts on, below). That slot is beside the toggles, in the deepest menu folder all its built members share (`Toggles` itself
  when they share none); the toggles stay in their own menu folders. Each member keeps its `ValueField<bool>` state and drivers; a `ValueEqualityDriver<int>` (group == its index)
  drives that state, and its button is `ButtonValueSet<int>` (sets the group to its index) whose `SetValue` a
  `BooleanValueDriver<int>` turns to -1 while it is on, so a second press turns it off, as a VRCFury toggle does
- **a toggle in several exclusive groups** (task 148) is on while every one of its groups holds its index; no slot moves,
  and a toggle in one group has the components above, unchanged
    - state: a `ValueEqualityDriver<int>` per group, joined by `BooleanValueDriver<bool>`: the first comparison drives its
      `State`, the second its `TrueValue`, `FalseValue` is false, it drives the state. A third group: one more of them in
      front of that `TrueValue`
    - button: a `ButtonValueSet<int>` per group on the item's slot, each writing its index. Only the first one's
      `SetValue` is driven to -1 while the toggle is on: one group is enough to turn it off
    - a group may go on holding the index of a toggle that is off: Shirt takes `Tops` from Dress, `Bottoms` still holds
      Dress. It does no harm: only Dress's own button writes Dress's index, into all its groups, so the next press turns it
      on whatever they held, and Pants overwrites it
    - tested by pressing the written package's buttons and running its drivers against the app's simulation, every
      sequence of 5 presses of Dress / Shirt / Pants / Shoes, also with three groups and a start state, and of 4 with a
      takeover (`several_exclusive_groups_do_what_the_simulation_does`, `resonite_writer`)
    - several `ButtonValueSet` on one slot: the Resonite wiki (Button Events, read 2026-12-22) says a press calls every
      receiver on the slot, in no defined order, and the engine's update order (FrooxEngine) has input before the stage in
      which components react to changed values. So all of them write what was driven before the press. A design with one
      button component would need an index per combination of toggles. Not checked in Resonite yet (doc/testing/resonite.md,
      several exclusive groups)
    - Unity: the names joined with `, ` in VRCFury's `exclusiveTag`; it parts them at commas, trims them and builds a
      layer per tag that turns the tag's other toggles off (its `ToggleBuilder.cs`, read 2026-12-22)
- start states: of an exclusive group at most one toggle starts on, the same one on VRChat and Resonite
  (`AvatarConfig::starts`, doc/config/toggles.md, what is on; task 150). VRCFury itself would load with every one on
- material swap: an `AssetMultiplexer<Material>` on the toggle's logic slot drives the renderer's `Materials` element
  (`Assets` = the slot's own material, the swap material; a material only a swap uses is added to the materials' slot),
  its `Index` from a `BooleanValueDriver<int>` (0 / 1) with a `ValueCopy<bool>` from the state. A slot the mesh
  doesn't have or a material the model doesn't have: left out (`warn-resonite-material-swap`); one slot swapped by
  two toggles: `warn-resonite-driven-twice`
- checked in Resonite 2026.11.26.1331 (2026-11-30) on the reference item: the hats are exclusive (a second press turns
  the hat off), the swap switches the material, the colours follow the state

## menus
Task 056; the config is `menu` (doc/config/toggles.md, menu), shared code in `avipack_core::menu`.

- **paths nest on both platforms**: a toggle's `menu` is a path, `appearance/accessories/toggle1`-style paths make
  nested submenus (`appearance` > `accessories`, the toggle inside). Unity: the VRCFury toggle's name is the path
  plus its label (`appearance/accessories/Hat`), VRCFury makes the submenus. Resonite: one submenu slot per level.
  Parts are trimmed and empty parts dropped on both (`menu::split_path`). Tested: `the_top_menu_and_submenus_get_their_look`
  (prefab tests), `the_menu_takes_its_look_from_the_config` (resonite_writer)
- **order** (task 168): every menu has the order of the Toggles page, submenus among the entries (config/basics.md, list
  order). A submenu no toggle uses (in the package or variant) builds nothing. The order decides only where the
  buttons are; what drives what stays in config order. Tested: `the_menu_has_the_lists_order` (prefab tests,
  resonite_writer); before: [history](history/config.md)
  - Resonite: the order of the slots under `Context menu`; the pages of a split menu follow it
  - Unity: VRCFury orders each menu by its components' order in the hierarchy, a submenu at its first button
    (`MenuManager.SortMenu`), so the objects under `Toggles` are made in the menu's order. The takeovers' components have
    to come last (takeovers), so only a menu whose order that changes gets `ReorderMenuItem`s (below). VRCFury splits a menu of
    more than 8 into "Next" pages in that order
  - Unity, two toggles on one thing: VRCFury's layers follow the hierarchy too, so while both are on the one
    lower in the menu wins there
- **Resonite**: the top `Context menu` item is labelled `menu.top.label`, else the avatar's name; its
  `ContextMenuItemSource.Color` is `menu.top.color`, else the purple it had. A submenu's colour is its entry's colour,
  else the same purple; pages of a split menu take the colour of the menu they split. **Icons are left out**: an
  icon needs a sprite asset (`ContextMenuItemSource.Sprite` takes an `IAssetProvider<Sprite>`, in Resonite a
  `SpriteProvider` with the texture, its `Rect`, `Borders`, `Scale` and filtering), and neither the reference package
  nor the avatar references have one, so its members and their serialization are not known. Rather than guessing,
  a package whose menu would show an icon gets the info `warn-resonite-menu-icon` (which menus). To add icons: put an
  item with a sprite (a `StaticTexture2D` + `SpriteProvider` on the menu item) into the reference package
  (021's script), then write the texture under `Assets/Textures` and the provider like the reference
- **Unity**: VRChat's root expressions menu has no name, icon or colour of its own. So when `menu.top` sets anything
  (label, icon or colour), every toggle goes into one submenu of that name (the top label, else the avatar's name;
  a `/` in it is escaped `\/` for VRCFury, whose paths split at unescaped `/`); with an empty `menu.top` the toggles
  stay in the root menu as before. The looks are VRCFury features on the `Toggles` object, which VRCFury applies after it built
  the menu from the toggles (`MenuChangesService`, `FeatureOrder.MoveMenuItems`; `FinalizeMenuService`), so the
  toggles' names and parameters don't change with them:
  - icon: `SetIcon` ("Override Menu Icon") with the menu's path and the icon as a texture in the package
    (`Menu icons/<file name>.png`, the image read and scaled to at most 256 px, a TextureImporter colour texture with
    alpha transparency, `unity::meta::menu_icon_meta`; one texture per file). An icon that can't be read is left out
    (`warn-menu-icon-unreadable`)
  - colour: VRChat's expression menu shows rich text, so a coloured menu is renamed to `<color=#rrggbb>name</color>`
    with `MoveMenuItem` (from the path to the same path with the coloured name; the `/` of the end tag escaped).
    Decided over putting the tag into the toggles' names: those become the parameter names and the menu paths,
    and a rename keeps them plain. VRCFury finds a menu by its name with tags ignored (`MenuManager.FindControlsWithName`),
    so the icon, order and deeper renames still find it; renames go innermost first, the top menu last
  - order: `ReorderMenuItem` in the menus where a takeover's button is not last (`reorders`): from the first button
    or submenu out of place on, each gets its position (n, n + 1, ...). VRCFury applies them after sorting, in component
    order, each a move to that index
  - a variant keeps the Base's features; one whose menu the variant no longer uses (all its toggles removed) is
    removed there (`m_RemovedComponents`)
  - not checked in Unity or VRChat yet (written from VRCFury 1.1526.0's sources: `SetIcon` version 1,
    `MoveMenuItem` 3, `ReorderMenuItem` 0, the icon a `GuidTexture2d` like `MaterialAction`'s `mat`). The safe subset
    if rich text turns out not to show: drop the colour renames, keep icons and order
- **colour or icon on a toggle itself**: not part of this (VRCFury toggles have their own `icon`; Resonite items
  keep their red / green state colours)

## sliders
A VRChat radial (float parameter 0-1) becomes a Resonite cycling value: each press steps the value, and after the max it wraps back to the min.
- state: `ValueField<float>`
- menu item with `ButtonValueShift<float>` (Delta = step, Min 0, Max 1, WrapAround true), or `ButtonValueCycle<float>` with the explicit list of values
- step size per slider, set in the UI, default 0.1 over 0-1 (11 values)
- the value drives the same blendshape (through `DynamicBlendShapeDriver`) or material property as in Unity; a non-linear Unity curve goes through `ValueGradientDriver<float>`

Built (task 023): `ValueField<float>` (start value) + `ButtonValueShift<float>` (Delta = the slider's step, a step
outside (0, 1] is 0.1; Min 0, Max 1, WrapAround, MaxIsExclusive false) on the item slot, and a `ValueCopy<float>`
from it to the shape key's `DynamicBlendShapeDriver` value, as in the reference.

## cyclers
Task 078 (decided 2026-12-10). A cycler is one menu entry with named options, each a set of actions (shape key
values, mesh on/off, material swaps). It is the answer to several toggles wanting the same shape key: Resonite allows
one driver per field, so the toggles writer keeps the first and warns (`warn-resonite-driven-twice`); a cycler drives
each field once, from one index, with a value per option. In the config it is a toggle with `options`
(doc/config/toggles.md, cyclers).
- **fields** (`AvatarConfig::cycler_fields`, `targets::CyclerField`): every mesh, (mesh, key) and (mesh, slot) any
  option sets, in first-use order, with each option's value. An option that doesn't set one that another option
  sets takes the opposite of what the others set (decided 2026-12-17: options are mostly made to show things, so
  a mesh one option shows is hidden in the others, and a key the others raise above 0 is at 0, one they set to 0
  at 1; `key_toggles::opposite_value`). When the options that set it don't agree (one shows, another hides; one
  raises the key, another sets 0), a shape key takes its default value (doc/config/default_rules.md, shape keys, task 075), a
  mesh its start state (as the model has it). A material slot takes its own material. In a variant, actions on a removed mesh act on the clone in its
  place or do nothing; every option keeps its place, so the indices stay the same. A material the model doesn't
  have leaves that option on the slot's own (`warn-resonite-material-swap`)
- **order and claims**: cyclers are in `toggles`, so in config order with the toggles and before the shape keys'
  toggles and sliders. A cycler claims its fields like a toggle: whoever comes first drives the field, a later
  toggle, slider or cycler on it is left out there with `warn-resonite-driven-twice`. A takeover claims nothing: it sits in front
  of the one driver (takeovers below)
- **Resonite** (`resonite::toggles`): the item slot has `ContextMenuItemSource` (blue, labelled `<label>: <option>`),
  `ValueField<int>` (the option, the start option at first), `ButtonValueShift<int>` (Delta 1, Min 0, Max options - 1,
  WrapAround, so each press goes to the next and after the last back to the first), `ValueMultiplexer<string>` on
  the item's `Label` with each option's text, and a `ValueCopy<int>` from the option to its `Index`. In `Toggle
  logic` one multiplexer per field with the value of each option and a `ValueCopy<int>` from the option to its
  `Index`: `ValueMultiplexer<bool>` on the mesh slot's `Active`, `ValueMultiplexer<float>` on the key's
  `DynamicBlendShapeDriver` value, `AssetMultiplexer<Material>` on the renderer's `Materials` element (one asset
  per option, the slot's own where the option shows none). The slot, the driver value, the renderer's weight
  (for every driven key, also a toggle's or slider's: `Tree::set_value`) and the material start as the start option
  has them. Not in the reference package; the members were read over ResoniteLink
  (doc/resonite_package.md, types outside the reference)
- **Unity** (VRChat has no cycling button): a submenu named after the cycler (`<menu>/<label>`) with one VRCFury
  toggle per option (`<menu>/<label>/<option>`), all with the exclusive tag `cycler <label>` (commas dropped). The
  start option starts on and is the tag's off state (`exclusiveOffState: 1`), so turning the current option off
  goes back to it. Every option's toggle sets every field (the values above written out: the key's value, the
  mesh's state with `ObjectToggleAction`, the slot's own material with `MaterialAction`); at rest the prefab
  shows the start option. No UV tile discard in a cycler
- **left out of a platform**: the start option as the fields above have it is baked in like a left-out toggle's
  start state (`AvatarConfig::baked`), so what it doesn't set is the opposite of what the other options set
- a cycler has no on / off start state: variants don't set its start (`toggleDefaults` ignores it; a per-variant
  start option is left for later), and it starts with `startOption` everywhere

## takeovers
Task 128 (decided with the user 2026-12-21, "like a mixing desk's solo but customizable"). A takeover is a menu
toggle with its own targets that apply only while it is on and win over the targets' own state; off, every target
shows its own state again (what it is now, not a reset). In the config it is a toggle with `takeover`
(doc/config/toggles.md, takeovers). Example: "Bikini" shows the bikini mesh, sets "Chubby tummy" to 1 and forces the toggles
of the exclusive group `clothes` off; turned off, the clothes that were on are on again and the tummy slider shows
its own value.
- **targets** (`AvatarConfig::takes`, `targets::Take`): a group of toggles (each toggle with actions that
  has it among its `exclusiveGroups`, so forcing `Tops` off forces a dress in `Tops` and `Bottoms` too) or one toggle, forced off or on; a mesh shown or hidden; a shape key at a value; a
  material in a slot. Meshes through `acted_on` (a removed mesh's clone in a variant, or nothing). A field taken
  twice by one takeover keeps the first; a cycler or another takeover can't be forced
- **wins over** toggles, sliders and cyclers on the same field, and their own state is never written: a forced
  toggle flipped while the takeover is on changes its own state (the menu shows it), stays forced, and shows that
  state once the takeover is off. Neither platform greys a forced button out: VRChat's expression menu has no
  disabled state, and Resonite's `ContextMenuItemSource.ButtonEnabled` would also stop the press the user may want
  (the remembered state); not done
- **several takeovers on one field**: the one higher in the takeovers' order wins (`order`, lower first; a tie: the
  one first in `toggles`; `AvatarConfig::takeover_rank`). Not "the last turned on" (more machinery on both
  platforms, harder to predict)
- **known difference, not fixed**: a higher takeover forces Shirt off while a lower one that is on too shows the Shirt
  mesh itself. VRChat hides the mesh (the higher one's clip holds the forced toggle's actions and comes last), Resonite
  shows it (forcing acts on the toggle's state, behind the lower takeover's multiplexer on the mesh). The app's
  preview hides it, as VRChat
- **a takeover's own value beats a toggle it forces** on the same field: a takeover that forces Shirt off and shows
  the Shirt mesh shows it (Resonite: the mesh's multiplexers sit in front of Shirt's drivers; Unity: the clip writes
  its own value first and leaves out the forced toggle's on that field)
- **start state, variants, platforms** as a toggle's: `defaultOn`, a variant's `toggleDefaults`, `unity` /
  `resonite`. Left out of a platform, a takeover that starts on bakes its mesh, shape key and material targets
  like a left-out toggle's start state, over the toggles' (`AvatarConfig::baked`: left-out takeovers first, highest
  first); the toggles it forces keep their own baked start state. A built takeover keeps the meshes it may show in
  the output (they are not removed for being hidden at start by a left-out toggle)
- **Resonite** (`resonite::toggles`, `takeover_layer`): the takeover's item is a toggle item (`ContextMenuItemSource`,
  `ButtonToggle`, red / green colour driver; its `ValueField<bool>` state on its logic slot). It claims nothing: the field keeps its one
  driver (toggles, claims above), and the takeover layer sits in front of it. Per field a takeover takes, one
  `ValueMultiplexer<T>` per takeover, on that takeover's logic slot (`AssetMultiplexer<Material>` for a material slot), the
  highest takeover outermost: it drives the field (the slot's `Active`, the key's `DynamicBlendShapeDriver` value,
  the renderer's `Materials` element) with `Values` = [what's inside, the takeover's value]; its `Index` from a
  `BooleanValueDriver<int>` (0 / 1) with a `ValueCopy<bool>` from the takeover's state. The next takeover's
  multiplexer drives the first one's `Values[0]`, and so on; the innermost `Values[0]` is what the field's own driver
  (toggle, slider, cycler) drives instead of the field, or the field's start value when nothing else drives it (a
  key only takeovers take still gets its `DynamicBlendShapeDriver` entry, at the renderer's weight). A forced toggle
  gets an "effective" `ValueField<bool>` on its own logic slot with the same chain in front of it: its targets' drivers
  copy from that field instead of the state, the state is copied into the innermost `Values[0]`; the state itself
  (its button, its group's `ValueEqualityDriver`, its colour) stays the toggle's own. A takeover that starts on
  shows its values from the start (the slot's `Active`, the key's value and weight, the material). Only types the
  writer had already; the semantics are tested by running the drivers over the written package
  (`takeovers_take_over_while_on_and_give_back_while_off`); not checked in Resonite yet (doc/testing/resonite.md,
  takeovers)
- **Unity** (`unity::prefab::takeover`, doc/unity_formats.md, takeovers): one VRCFury Toggle per takeover (its menu
  button and saved parameter as any toggle's), on `Toggles/Takeovers/<label>` after every other toggle's object, the
  lowest in the order first: VRCFury builds one FX layer per toggle in component order (`FeatureOrder.Default`, then
  the component's place in the hierarchy), so the takeovers' layers come after the toggles' and sliders', and a
  higher takeover's after a lower one's. Its one action is an `AnimationClipAction` with a clip of the package
  (`Takeovers/<prefab> <label>.anim`) that sets its targets (a forced toggle as its actions at that state, the slot's
  own material for a swap forced off); while off the layer's state plays nothing. That works with Write Defaults
  off, which VRCFury picks for an avatar without FX states of its own (its "Write Defaults Report": "Only managed
  layers -> OFF"): an empty state leaves the field to the layers before it. An avatar whose own controllers make
  VRCFury pick Write Defaults on would have the takeover's off state write the defaults over the toggles: not
  handled (the generated avatar has none). Why a clip and an exit time: doc/unity_formats.md, takeovers. Saved
  parameters untouched; in VRChat's menu a takeover comes after the other entries of its menu (its object is in
  `Takeovers`)

## materials
One material per slot in both platforms. The Resonite shader is chosen by the user, per material or for all.

| Setting from Blender / Unity | XiexeToonMaterial | PBS Metallic / Specular |
| --- | --- | --- |
| single-sided | `Culling = Back` | `PBS_Metallic` / `PBS_Specular` (always single-sided) |
| double-sided (no backface culling) | `Culling = Off` | `PBS_DualSidedMetallic` / `PBS_DualSidedSpecular` (`Culling = Off`) |
| opaque | `BlendMode = Opaque` | `BlendMode = Opaque` / dual-sided: `AlphaHandling = Opaque` |
| cutout (BaseMap alpha used) | `BlendMode = Cutout`, `AlphaClip` | `BlendMode = Cutout`, `AlphaCutoff` / dual-sided: `AlphaHandling = AlphaClip`, `AlphaClip` |
| transparent | `BlendMode = Alpha` | `BlendMode = Alpha` / dual-sided: `AlphaHandling = AlphaBlend` |

Texture fields per shader:

| Map | XiexeToonMaterial | PBS_Metallic | PBS_Specular |
| --- | --- | --- | --- |
| albedo + alpha | MainTexture | AlbedoTexture | AlbedoTexture |
| normal | NormalMap | NormalMap | NormalMap |
| metallic / smoothness | MetallicGlossMap (R metallic, A smoothness) | MetallicMap | SpecularMap (RGB specular, A smoothness) |
| emission | EmissionMap (+ EmissionColor) | EmissiveMap (+ EmissiveColor) | EmissiveMap (+ EmissiveColor) |
| occlusion | OcclusionMap | OcclusionMap | OcclusionMap |
| outline mask | OutlineMask (Outline style, width, colour) | - | - |
| shadow ramp mask | ShadowRampMask | - | - |
| height | - | - (not used for now: generation/textures.md, height maps) | - |

Textures are `StaticTexture2D` providers; normal maps set `IsNormalMap = true`. The packed layouts of these files (which
channel holds what, PBS Specular's conversion from metallic) are in generation/textures.md, texture repacking. Normal maps are
OpenGL (Y+), as in Unity.

Built (task 023, `avipack_core::resonite::materials`):
- blend (`materials::Blend::of`): no alpha in the base colour file (`OutputFile::alpha_used`) is opaque. With alpha,
  the Unity project's Poiyomi material decides when there is one (`_Mode` 0 opaque, 1 cutout, 9 trans clipping
  as cutout, the rest transparent). Else transparent only for Blender's blended render methods (`BLENDED`, legacy
  `BLEND`) **and** an alpha that is really in between (at least 10 % of the pixels between 0.1 and 0.9,
  `materials::Alpha`); everything else is cutout (`AlphaClip` / `AlphaCutoff` 0.5). Found on the first try in
  Resonite (2026-11-30): Blender's default render method is blended, so Example's head and body (alpha 0 / 1 except
  at edges) came out alpha-blended; with culling off (Blender's default, below) the back faces showed through the
  front ones and the textures looked scrambled
- culling: Blender's backface culling is off by default, so most materials come out double-sided (`Culling = Off`);
  correct, only more expensive. A per-material setting may follow
- tints white; emission colour white when there is an emission map, else the type's default (black)
- Xiexe: `Metallic` and `Glossiness` 1 when there is a metallic map (Xiexe multiplies the map by them; 0, the
  default, would cancel it), else 0. An outline mask turns outlines on (`Outline = Lit`, width 0.3, black, the
  reference's values), as Poiyomi's outline section is turned on by its mask (018). `ShadowRamp` is the app's own
  ramp (resonite_package.md, components)
- PBS Metallic: `Metallic` 0 / `Smoothness` 0.25 left at their defaults (Unity's Standard shader uses the map instead
  when one is set; to check that Resonite does the same). PBS Specular: `SpecularColor` white with a specular map
  (the map holds the colour), else 0.2 gray (Unity's default)

## mesh
Per mesh slot in the package:
- `StaticMesh` (URL to the MeshX asset)
- `SkinnedMeshRenderer`: `Mesh` -> the StaticMesh, `Materials` -> the material providers in slot order, `Bones` -> the bone slots in the mesh's bone-index order, `BlendShapeWeights` (one float per blendshape, in mesh order, no names; a key's default value from Shape keys is its start weight, task 075, doc/config/default_rules.md)
