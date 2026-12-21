- blendshape purposes
- decimation
- clones
- variants, overrides
- physbone/dynamicbone setup
- texture assignment overrides
- texture output settings
- excluded meshes

the JSON schema is dev work, adjusted later by hand.

# data model
Types in `avipack-core`: `config` (`avatar.json`, the user's decisions) and `derived` (`derived.json`, what was read from the inputs). The JSON schemas in `schema/` are generated from the types; a test fails when they are out of date (`UPDATE_SCHEMA=1 cargo test -p avipack-core --test model` rewrites them).

Choices made where the docs left things open (change freely, the schema follows the types):
- both files carry `formatVersion` (now 1); a file from a newer app is refused, older versions get migrated in `versioned.rs` once a version 2 exists
- JSON keys are camelCase, also the fields of tagged enum variants (`onValue`, `offValue`, `uvDiscard`); enums with data are tagged with `"type"`
- every config field has a default, so a hand-edited `avatar.json` may leave fields out; unknown config fields are an error (typos are not ignored). `derived.json` ignores unknown fields and unknown enum values (`renderMethod` -> `unknown`)
- meshes, materials, shape keys and bones are referenced by name; maps keyed by name use JSON objects (sorted)
- shape key purposes (`shapeKeys`): unassigned, ignored, viseme, eyelid, toggle, slider, expression. Visemes and eyelids are used by both platforms (Unity: the Avatar Descriptor; Resonite: lip sync and blinking, task 039); `expression` (`{"type": "expression", "expression": "JawOpen"}`, Resonite's `AvatarExpression` names, `config::FaceExpression`) is Resonite only: face tracking drives the key, Unity leaves it alone. A slider on a single key is set right on the key. Every toggle is in `toggles`, each with `actions` (mesh on/off, shape keys, material swaps), a toggle on a single shape key too (decided 2026-12-16, so a key's toggle is the same type as any other, edited on the Toggles page like the rest): the purpose `toggle` (`{"type": "toggle"}`, no settings) only says the key is moved by a toggle. Picking Toggle for a key makes a toggle with one shape key action (`config::key_toggles::new_toggle`, `AvatarConfig::make_key_toggle`): labelled after the key (numbered when taken), in the key's Blender section (its `menu` set to it; empty without one), its values from the key's name (default rules, toggles); none is made when a toggle moves the key already. "Add toggle" in a key's right-click menu (task 095, doc/ui/toggle_editor.md) makes the same toggle but in the top menu, starting nearest the key's `defaultValue`, and only while no toggle does nothing but move that key. Picking another purpose deletes the toggles that only moved that key (`remove_key_toggles`); toggles that do more keep their action. Toggles with the same `exclusiveGroup` exclude each other. Deleting a slider in the Toggles part, or a toggle that only moved a key with the toggle purpose that no other toggle moves, sets its key to `ignored` (task 058): the default rules run only on the first read and on "Reset avatar setup…", so a re-derive never brings a deleted guess back
- files from before 2026-12-16 set a toggle right on the key (`{"type": "toggle", "label", "menu", "offValue", "onValue", "defaultOn", "uvDiscard", "saved", "unity", "resonite"}`). Reading one (`AvatarConfig::from_json_with_sections`, `key_toggles::migrate`) turns each into a toggle at the end of `toggles`: an empty label becomes the key name without its on/off word, a taken one is numbered; an empty menu becomes the key's Blender section (the app passes the derived sections when it opens a project; `from_json` alone has none and puts it on the top level); the variants' `toggleDefaults` under `<mesh>/<key>` move to the new label. No format version change: the old shape is recognised by its fields, and the next save writes the new one
- **cyclers** (task 078): an entry of `toggles` with `options` is a cycler: one menu entry stepping through the
  options (doc/mapping.md, cyclers). Each option has a `name` and `actions` (`mesh` with `shown`, `shapeKey` with
  `value`, `material` with `slot` and `material`: what the option sets, not an on / off pair); `startOption` is
  the option it starts with (one past the end means the first). It keeps the toggle's label, `menu`, `saved` and
  the per-platform flags; its `actions`, `defaultOn` and `exclusiveGroup` are not used. `options` and
  `startOption` are left out of the JSON when empty / 0, so older files load unchanged. Decided over a separate
  `cyclers` list (the plan's first idea): as a toggle it is in the menu tree, list order, copy / paste, undo,
  renames and variants' label handling with no new plumbing; the writers tell the two apart through
  `targets::ToggleRef::Cycler` (`ToggleRef::of`)
- **takeovers** (task 128): an entry of `toggles` with `takeover` is a takeover: while it is on, its targets win
  over their own state (doc/mapping.md, takeovers). `takeover.takes` lists the targets, tagged by `type`: `group`
  (`group`: an `exclusiveGroup`, `on`: forced on, else off), `toggle` (`toggle`: a label, `on`), `mesh` (`mesh`,
  `shown`), `shapeKey` (`mesh`, `key`, `value`), `material` (`mesh`, `slot`, `material`); `takeover.order` is its
  place in the takeovers' order (0 the top; the editor numbers them 0, 1, 2, ... when one is moved; a tie: first
  in `toggles` wins). It keeps the toggle's label, `menu`, `defaultOn` (its start state, variants' `toggleDefaults`
  too), `saved` and the platform flags; its `actions`, `options` and `exclusiveGroup` are not used. Left out of the
  JSON when none, so older files load unchanged. A takeover is a toggle for the same reasons as a cycler (menu tree,
  order, copy / paste, undo, renames); the writers tell it apart through `targets::ToggleRef::Takeover`.
  `Toggle::is_plain` is a toggle with actions (neither). Its mesh and material names are renamed with the rest
  (`config::names`); renaming a toggle on the Toggles page renames it in the `toggle` targets too (as in the
  variants' `toggleDefaults`)
- **menu** (task 057): a toggle or slider says where it goes with its `menu` path (`a/b` nests,
  names trimmed, empty names dropped); `menu.top` holds the top menu's name (default: the avatar's name), icon
  (an image file, read only) and colour (`#rrggbb`, `config::parse_rgb`); `menu.submenus` the submenus made in the
  editor or given a look, by path. A slider with an empty `menu` goes in its key's Blender section (a toggle on one
  key gets its section stored in `menu` when it is made);
  `/` (a path with no names) puts it on the top level although it has a section. The editor keeps the paths in
  step: renaming or deleting a submenu rewrites the paths inside it (doc/ui/toggles.md, task 057)
- a toggle's `label` is its id (unique among toggles). Nothing in the file marks a label as the default one: the
  editor recognises "Toggle" / "Toggle 2" ... and replaces it with the picked mesh or shape key name (doc/ui/toggle_editor.md,
  toggle label from its action)
- the slider's Resonite step (`resoniteStep`, default 0.1) is stored per slider
- `uvDiscard` on a toggle's shape key action: also hide the moved faces with Poiyomi UV tile discard (Unity only); the tiles are not stored, see generation/model_file.md (UV discard layer)
- decimation is a share of triangles kept (`ratio`, 0-1, 0 excluded); clones are extra meshes with their own optional decimation, off in the base avatar; `derived.json` keeps the triangle counts before / after of the last export (`decimation`)
- **targets** (`targets`): the project is built for Unity (VRChat), Resonite, or both (default); at least one stays on. A target that is off generates nothing, its editors and result views are hidden, its warnings are not shown, and inputs or steps only it needs are skipped (Resonite only: no Unity project input, no Poiyomi materials, no `.unitypackage`; Unity only: no Resonite shader choice, no `.resonitepackage`). A variant can only be built for targets that are on
- **excluding toggles**: every toggle and slider has the platforms it is built for (Unity, Resonite, both, neither; default both), and each platform has one switch that leaves out all toggles and sliders, for users who set them up themselves. An excluded toggle keeps its start state, baked in: a part that starts hidden stays hidden (removed in that platform's output, like a variant removal), a shape key stays at its start value; the object or shape key itself stays, so the user can wire it up. Unity: no VRCFury component for it; Resonite: no menu item, state or drivers. Variant start states only apply to toggles built for that platform
- targets and toggle exclusion (task 034; code `avipack_core::targets`, the one place the writers 019 / 023, the UI and the warnings list ask):
    - JSON: `targets: {unity, resonite}` (a field left out is on; both off is refused when read, `config::NO_TARGET`), `ownToggles: {unity, resonite}` (default off) and `unity` / `resonite` (default on) on every toggle and slider
    - a toggle is built for a platform when that platform is a target, its `ownToggles` is off and the toggle's own switch is on (`AvatarConfig::builds`, `built_toggles`); a variant when the platform is a target and the variant wants it (`builds_variant`, `variants_for`); `starts_on` gives a toggle's start state per platform and variant
    - baked start state of a toggle left out of a platform (`AvatarConfig::baked`, with the base avatar's start state): a mesh it hides at start is removed from that platform's output, unless another left-out toggle shows it at start or a built toggle turns it on / off (`removed_for` adds the variant's own removals); shape keys keep their start value (a slider its start value), a key a built toggle drives is not baked, and for a key set by several left-out toggles the first in config order (`toggles`, then `shapeKeys`) wins, and a key no toggle sets keeps its own `defaultValue` when above 0 (task 075); a material swap that is on at start stays; on Unity a UV-discard key whose baked value is above 0 stays discarded (its tile stays in the layer, so the user can still animate it). In a variant an action on a removed mesh does nothing and one on a mesh replaced by a clone acts on the clone
    - "Reset avatar setup…" (was "Start over") keeps `targets` and `ownToggles`: they are choices, not guesses
- warnings of a platform that is off are not shown (`targets::warning_platform`, by code: no subject is platform-specific). Unity: `warn-unity-*`, `warn-no-unity-project`, `warn-humanoid-*`, `warn-model-no-armature`, `warn-uv-discard-*`, `warn-export-uv-discard`, and the rules' view position notes. The rules' notes on visemes, duplicate viseme / eyelid keys and eye bones are about both (Resonite: lip sync, blinking, eye look; task 040). Resonite: `warn-resonite-*` (the package writer's, task 023). The PhysBone notes stay: the chains are used by both
- a mesh's start state comes only from the toggles that act on it (`defaultOn`, a variant's `toggleDefaults`):
  the Meshes & variants page's Hidden (task 082, ui/meshes.md) writes those, there is no separate hidden flag
- a mesh that is Off (`excludedMeshes`) keeps its `decimation` and its toggles' start states (task 083): nothing of
  it is processed (no export, no decimation, no warning about its decimation), and turning it On brings them back
- the base avatar is not a variant; a variant lists what it **removes** (`removed`: meshes and clones), its toggle start states, and whether it is built for Unity and/or Resonite. Decided 2026-11-28 (task 033) instead of shown/hidden overrides: a removed mesh is gone from the variant completely (not in its Resonite package, removed from its Unity prefab variant, see app_control.md, prefab variants), so it costs nothing in the variant's performance rank. A kept clone whose source the variant removes is shown in its place and takes over the source's toggle actions (same shape keys and material slots); any other kept clone keeps its base state (`enabled`). `AvatarConfig::clone_shown` gives the rule. Toggle actions on a removed mesh do nothing in that variant (019 / 023 leave them out). No format migration: nothing had shipped, `formatVersion` stays 1 and the old `meshes` map is an unknown field
- **Quest variants** (task 032, code `avipack_core::quest`): `quest: true` on a variant (default false, so older
  files read unchanged) makes it a Quest (Android) variant: built for Unity only (`Variant::wants(Resonite)` is
  false whatever `resonite` says), a prefab variant of the same Base in the same `.unitypackage`, with VRChat's mobile
  materials on every renderer slot (unity_formats.md, Quest materials) and ranked against VRChat's mobile limits
  (generation/build.md, performance rank). `AvatarConfig::builds_quest` (a Quest variant built for Unity) switches on the
  Quest materials and the textures' Android override (`textures.output.questMaxSize`, default 1024; app_control.md,
  import settings). The heavier decimation default is `quest::apply_preset`, applied when the UI turns a variant
  into a Quest variant: every mesh the variant keeps (after the Base's decimation) is replaced by a copy
  `<mesh>_<variant>` (off in the Base, removed by every other variant, as the variants editor makes them) so the
  variant has about 10 000 triangles (`TRIANGLE_TARGET`, VRChat's mobile Good limit and its "under 10 000" advice);
  copies the variant already shows count towards it and are left alone; nothing is decimated under the target. Not
  done: merging meshes or materials (mobile Excellent / Good allow one skinned mesh and one material slot; the rank
  shows it), trimming PhysBones to the mobile limits (above Poor VRChat removes every PhysBone on mobile; the rank
  shows it)
- physbones: chains (root bone, ignored bones, kind, origin, PhysBone values) and named colliders the chains refer to.
  A chain's `resonitePerChild` (task 076, left out of the JSON when off) is Resonite only: the package gets one
  dynamic bone chain per child of the root instead of one on the root (doc/mapping.md, physbones); Unity ignores
  it (one PhysBone on the root as before). The editor shows it only when Resonite is a target; with Resonite off
  the flag stays in the file and changes nothing
- **default system and overrides** (task 110, decided 2026-12-19): the targets decide which system a chain and a
  collider are set up in. VRChat a target (alone or with Resonite): VRChat's PhysBone (`settings`, every field of
  the component but curves: integration, pull, spring / momentum, stiffness, gravity and falloff, immobile type and
  value, radius, own / others' hands, limit type, angles and rotation, stretch, squish, stretch motion, grabbing,
  posing, grab movement, snap to hand, several children, is animated, reset when disabled, parameter; older files
  get the component's defaults for the fields added). Only Resonite: Resonite's own values. A chain's `dynamicBone`
  (`DynamicBoneSettings`, the `DynamicBoneChain` component's fields; left out while none) replaces the values
  worked out from `settings` (doc/mapping.md): with VRChat a target it is the Resonite override, with only
  Resonite the setup itself, filled from the worked-out values on the first change (an old project converts once).
  A collider's `resoniteSpheres` (`ColliderSphere`: radius, offset; left out while none) does the same for its
  Resonite spheres. Old projects open unchanged: PhysBone values, nothing overridden. Switching an override off
  keeps its values (`dynamicBoneOff`, `resoniteSpheresOff`: true while off, left out while false; decided
  2026-12-19 so nothing is lost): they are not used (the values are worked out again) until it is switched on,
  which brings the same values back. Detect and a new root switch the override off, keeping it; a preset for both
  replaces Resonite's values only while the override is on (`PhysBoneChain::dynamic_bone_used`,
  `PhysBoneCollider::spheres_used`)
- **per-bone Resonite settings** (task 113): `dynamicBone.bones` (bone name -> `radiusModifier`, `collide`; left
  out while empty) sets single bones of the Resonite chain; a bone not listed gets its radius modifier from the
  PhysBone's Radius curve (1 without one) and collides (doc/mapping.md, physbones)
- **curves** (`settings.curves`, task 113; tangents task 116): a field's `PbCurve` has `keys` (in time order, at least
  one) and `off`. A `CurveKey` is `time`, `value` and its tangents: `left` / `right` (`linear` the default,
  `clampedAuto`, `auto`, `free`, `constant`), `inSlope` / `outSlope` (used by a `free` side) and `broken`; each left
  out while default, so curves from before task 116 read and write as they did (straight lines). Not broken, a
  smooth mode (`clampedAuto`, `auto`, `free`) is used on both sides with one slope (`inSlope`). Between two keys the
  curve is a cubic (Hermite) from the left key's out-slope and the right key's in-slope, a straight line when both
  are `linear`, a step when either is `constant`; beyond the ends the end values. Resonite takes the curve's value
  where it needs one (`PbCurve::eval`, doc/mapping.md); Unity gets the keys with their slopes (doc/unity_formats.md)
- **kind and presets** (task 110): `kind` `custom` (read from `other` in older files) once a value differs from the
  type's preset: a changed value makes the kind Custom. Picking a type on a Custom chain asks which platform's
  values the preset replaces (PhysBone, Dynamic Bone, both; only the targets offered); on a chain of a type it
  replaces both (Resonite's own values only while it has them). The chain takes the type when the default
  system's values were replaced, else stays Custom. A Unity project's chain is of its name's kind only while its
  values are that preset's, else Custom
- **list order** (`listOrder`, 2026-12-01): the order the editors list `toggles`, `variants`, `physbones.chains` and
  `physbones.colliders` in, as positions in those lists (`{"chains": [1, 0, 2]}`; doc/ui/shell.md, lists). Display only:
  reordering never changes the lists themselves, because the writers read them in stored order and that order is
  output: the VRCFury / Resonite menu order of toggles, the order of PhysBone / collider components on a bone and
  of the prefab's component lists, which of several left-out toggles bakes a shared shape key (first in config
  order), the order variants are written in. Keeping a separate display order means moving an entry changes no
  package (tests `the_list_order_changes_nothing` for the Unity prefabs and Resonite packages). The field is left out
  of `avatar.json` while every list is in stored order (also after moving an entry back), so files from before load
  unchanged; positions out of range or repeated (a hand edit) are skipped and entries not named follow in stored
  order (`ListOrder::resolve`). Deleting an entry closes the gap (`ListOrder::removed`); new entries go last; "Reset
  avatar setup…" drops it with the lists it ordered. Setting the menu order on purpose would be a separate feature
- texture overrides per material: a texture set, single maps by role, or no textures. Output: the max size and the compression of the textures, for all (`maxSize` 2048, `compression` auto, `crunch` off) and per output file (`maxSizePerTexture`, `compressionPerTexture`; tasks 080, 129, see textures below), the Android max size for Quest variants (`questMaxSize`, 1024), and whether to write the loose files
- Resonite shader: one for all materials plus per-material overrides
- Resonite context menu: `resonite.menuPageSize`, the most buttons one menu shows, its back button included (default 8, at least 3; doc/mapping.md, toggles)
- **menu** (`menu`, task 056; both writers in doc/mapping.md, menus): toggles and sliders say where they go with
  their own `menu` path (`appearance/accessories` nests: every `/` is a submenu level; a slider
  without one uses its key's Blender section; `/` puts it at the top level, no section, on both writers). `menu` holds what a path alone can't say:
  - `top` (`MenuLook`): `label` (the top menu's name; empty = the avatar's name, `Avatar` without one), `icon` (an
    image file, the user's, only read: PNG, JPG, TGA, TIFF, EXR or PSD; empty = none), `color` (`#rrggbb`, also
    without `#`, any case; empty = the platform's colour)
  - `submenus` (`Submenu`): `path` (the same path a toggle names; its label is the path's last part, so renaming
    changes the path), `icon`, `color` as above. The list's order is the submenus' order in their menu (listed
    ones first, then the others as toggles first use them). A submenu nothing uses builds nothing (kept for the
    editor). A path is compared part by part, trimmed (`" a / b "` is `a/b`)
  - `config::parse_rgb` reads a colour (`MenuLook::rgb`, `Submenu::rgb`); the field is left out of `avatar.json`
    while empty (`MenuConfig::is_empty`), so older files load unchanged
  - helpers in `avipack_core::menu` (for the writers and the UI): `top_label`, `split_path`, `toggle_menu` (a
    toggle's path), `submenu` (the entry for a path), `submenu_order`, `paths_in_use(config, derived, platform)`
    (every submenu path the toggles use, parents included, in menu order: the UI's submenu list), `read_icon` (the
    image as a PNG of at most 256 px, `ICON_MAX_SIZE`), `check` (warnings `warn-menu-icon-unreadable` and
    `warn-menu-color-invalid`, `locales/en/menu.ftl`, given by the generation step for both platforms)
- Resonite avatar setup (task 040, resonite_avatar.md): `resonite.avatarProtection` (default on: `SimpleAvatarProtection` on the root and every mesh, off: none), `resonite.eyeLook` (default on: the eye pivots and `EyeRotationDriver` when the eye bones map; off: neither, the eye bones stay where they are, blinking stays while there are blink keys, no Eye Manager without them), `resonite.firstPerson` (mesh -> `hide` / `show`; a mesh not listed follows the rule, listed in the head's first person override when weighted to the head bone or a bone below it; a copy not listed follows its source, `AvatarConfig::first_person`; `hide` lists a mesh, which only hides what is weighted to the head). The blink keys are the eyelid purposes (`blink`, `blinkLeft`, `blinkRight`). Fields left out (older files) take the defaults; no format change
- Resonite avatar standard (task 087, resonite_avatar.md, avatar standard): `resonite.standard` with `enabled` (the
  whole standard), one switch per context (`avatar`: `Root`, `Name`, `Systems`; `materials`; `renderers`; `bones`;
  `bodyNodes`; `menu`), all on by default; `off` (variables switched off one by one, by their default name without
  `Avatar/`) and `names` (default name -> the name written; since task 093 read and ignored, never written: the
  standard's names are fixed). Task 093: `placement` (context id as the switches are named -> `{"type":"slot",
  "slot":<SlotRef>}`, `{"type":"newSlot","name":...}` or `{"type":"own"}` (each on its part); since task 108 a
  context not listed puts its variables on a new slot `Variables` under the root, `config::DEFAULT_PLACEMENT_SLOT`).
  Left out of the JSON while it is the default (`AvatarStandard::is_default`); older files get the defaults, so a
  package written again gets the standard. `AvatarStandard::off()` is the package as before task 087
  - task 088 (resonite_avatar.md, the standard page): more contexts, all on by default: `user` (`User`, `HasUser`,
    `Voice`, `EyeData`, `MouthData`), `blendshapes`, `proxies`, `anchors`, `colliders`, `voice` (`VisemeAnalyzer*`,
    `Volume`); `on` (variables that are off until switched on: the user ones, `Renderers`, `Visible`,
    `Renderer.<mesh>.Enabled`, by default name); values `base`, `baseVariant` (text, empty: not written),
    `awayMaterials` (material -> the away material), `blendshapeKeys` (shape key names). The menu colour is
    `menu.top.color` (shared with the toggles tree's menu). `off`, `on` and `names` are keyed by `Entry::id`: the
    default name, `Menu#colorX` / `Menu#Sprite` for the menu's colour and icon. Every new field is left out of the
    JSON while empty / default; older files load unchanged
  - task 094 (resonite_avatar.md, the standard page: proposals set up): the context `proposals` (on by default);
    `slots` (`Booper` / `MenuToggles` -> a `SlotTarget`, tagged by `type`: `slot` (`slot`: a `SlotRef`) or `newSlot`
    (`name`, empty: the variable's; `parent` a `SlotRef`; `position` metres; `rotation` Euler degrees, as a custom
    space's new slot; since task 127 a slot picker's `slot`, `suffix`, `color`, below)) and `colors` (`Color.Primary` / `.Secondary` / `.Tertiary` -> `#rrggbb`). Unset (not in the
    map, or an empty colour) is not written; both are left out of the JSON while empty
- Resonite custom spaces (task 089, resonite_avatar.md, custom spaces): `resonite.customSpaces`, a list of
  `CustomSpace` (`name`, `variables`, and since task 109 `placement`: a `Placement` as the standard's, left out
  while it is the default new slot `Variables`), none by default and left out of the JSON while empty. A `CustomVariable` has
  a `name` and a `value` (`CustomValue`, tagged by `type`): `slot` (`slot`: a `SlotRef`), `newSlot` (`parent`,
  `position` metres, `rotation` Euler degrees), `bool`, `float`, `int`, `text`, `color` (`value`, `#rrggbb`),
  `renderer` (`mesh`), `material` (`material`). `SlotRef` is tagged by `type`: `root`, `systems`, `menu`, `proxy`
  (`node`, a `BodyNode` name), `mesh` (`mesh`), `bone` (`bone`). Names are kept as typed and cleaned by the
  standard's rule when written
- the slot picker (task 127, ui/resonite_pages.md; resonite_avatar.md, where the variables go): `SlotPick` (`slot`: a `SlotRef`,
  the root when left out; `suffix`: the path below it, `/` between levels, left out while empty; `color`:
  `#rrggbb`, left out while none) in every place that picks a new slot or a target:
  - `Placement` (a standard box's or custom space's): `{"type":"own"}`, `{"type":"slot", …SlotPick}` (a target: the
    suffix may be empty) or `{"type":"newSlot", …SlotPick}` (a new slot: the suffix is required, its last part the
    new slot's name). Default `Placement::default_new_slot()`: root + `Variables`
  - `SlotTarget::NewSlot` and `CustomValue::NewSlot`: `slot`, `suffix`, `color` beside `position` / `rotation`
  - older files read unchanged: `{"type":"slot","slot":…}` is that slot with no path, `{"type":"newSlot","name":
    N}` the root + `N` (`name` is read as `suffix`), a slot variable's `parent` / `name` and a custom new slot's
    `parent` are read as `slot` / `suffix`; a new slot read with no path gets the variable's name (what an empty
    name, or a custom new slot, meant before), also when a newer file holds an empty path
  - helpers: `config::suffix_parts` (the path's names, trimmed, empty parts dropped), `colored_name` (the
    `<color=#rrggbb>` tag), `plain_name` (a name without its tags, how a path finds a slot that is there)
- **additional models** (task 043, generation/additional_models.md): `derived.json` keeps the merged model in `model` (what every
  part of the app reads), the main model alone in `mainModel` and per file `additionalModels` (path, mode, bone, the
  bone it was attached to, the scene read, what Blender read with the file's names, its warnings and the name mapping
  of meshes, materials and bones, the bones it added, `placedBones` (bones matched by place, task 055) and
  `humanoidBones`: the bones matched through the humanoid
  mapping rather than by name, task 044, left out when empty). `armature.addedBones` lists the bones the files added (bone ->
  file), which the humanoid mapping leaves out. All three are left out without additional models, so files from before
  read unchanged and no migration is needed. The config refers to the merged names
- **meshes that are Off** (`excludedMeshes`, the Base's Off in Meshes & variants; task 072, code
  `config/excluded.rs`): turning a mesh off hides what only belongs to it and **keeps every setting made for it**:
  nothing in `avatar.json` is deleted or rewritten, and turning the mesh on again shows it all as configured. What
  belongs only to meshes that are Off (`AvatarConfig::mesh_excluded`: the mesh, or a copy whose source is Off):
    - its shape keys (`toggle_excluded` for a slider on it; a toggle on one of its keys like the next point)
    - a toggle whose actions all act on such meshes or their copies (`toggle_excluded`; a toggle without actions
      belongs to no mesh and stays shown). A toggle that also acts on a mesh that is on stays, with its actions on
      the Off mesh kept (they do nothing in the output, as an action on a removed mesh in a variant)
    - a material only such meshes use, in a slot or swapped in by an action on one (`material_excluded`);
      `materials_in_use` is the rest. A material no mesh uses is not hidden
    - a PhysBone chain whose root bone only such meshes move (`chain_excluded`). Derive reads no vertex weights, so
      this is only told where it is certain: the root bone was added to the armature by additional models
      (`armature.addedBones`) and every additional model that brings or binds to that bone has all its meshes Off.
      A chain on a bone of the main model always stays (any mesh may be weighted to it). Colliders always stay
  The outputs leave them out the same way: such a toggle is not built and bakes nothing (`builds`, `baked`: its
  meshes are not in the output, so the Unity writer no longer warns that it acts on nothing), the chains go through
  `built_chains` (Unity prefab, Resonite package, performance rank, Statistics), Poiyomi materials are made for
  `materials_in_use` only. Meshes that are Off were already left out of the export, the rank and the Resonite
  package. Warnings whose subject is such a mesh, one of its shape keys or such a material are not shown
  (`warning_excluded`, the messages drawer). Nothing removes the hidden entries: the editors hide them but still
  check "no longer in the model" against the whole model (an Off mesh is still in it), the default rules run only on
  the first read and on "Reset avatar setup…" (which starts everything over, `excludedMeshes` included), and a read
  again only moves settings after a rename (task 061)
- **names** (task 061, `config::NameKind`, `AvatarConfig::names` / `rename`): settings are stored under model
  names. Meshes: `excludedMeshes`, `shapeKeys[].mesh`, every toggle action's `mesh`, `decimation` keys, `clones[].source`,
  `variants[].removed` and `resonite.firstPerson` keys (the last two also hold copies' own names, which are not
  model names); materials: material swap actions' `material`, `textures.assignments` and `resonite.materialShaders`
  keys; bones: `physbones.chains[].rootBone` / `ignoredBones` and `physbones.colliders[].bone`. After a read that
  renamed an additional model's mesh, material or bone (generation/additional_models.md, what a read changed) every setting under the
  old name moves to the new one and is saved (`warn-read-settings-moved`), when the old name is gone from the model
  and no setting uses the new one yet; otherwise nothing moves (two things would end up under one name), and when settings already use the new name they now apply to the renamed thing: `warn-read-settings-taken` says so. Settings
  that name something the read took away are listed (`warn-read-settings-orphaned`) and show as no longer in the
  model as before. A mesh renamed in the user's own model is not guessed: it is one gone and one new
- derived warnings hold a Fluent key, its arguments and the thing they are about, never display text
- derived texture assignments record how they were matched and a confidence (0-1) for the UI; `derived.json` holds the automatic ones, the user's overrides are applied on top when needed (`textures::assign::apply`, rules in generation/textures.md, image gathering). An override names a texture set by name and single maps by image path; `none` gives the material no textures

# default rules
what the app guesses before the user edits anything. everything it guesses is shown in the UI and can be changed.

Code: `avipack_core::rules` (`defaults(name, &derived)` -> config, descriptor setup, warnings). Pure Rust on the
derived data, nothing is stored besides the config; warnings in `locales/en/rules.ftl`.

## shape keys
- **visemes**: the 15 VRChat visemes in descriptor order, with the names the VRChat SDK's auto-detect looks for
  (`vrc.v_<code>`): sil `sil`, PP `pp`, FF `ff`, TH `th`, DD `dd`, kk `kk`, CH `ch`, SS `ss`, nn `nn`, RR `rr`,
  aa `aa`, E `e`, I `ih`, O `oh`, U `ou`. A key matches case-insensitively as `vrc.v_<name>`, `v_<name>` or
  `<name>`, where `<name>` is the code or an alias: aa `a` `あ`; E `eh` `え`; I `i` `い`; O `o` `お`;
  U `u` `uu` `う`; sil `silence`. As a last resort, like the SDK's auto-detect, a name that contains
  `v_<code>` (`Mouth_v_aa`). Single consonants (`p`, `k`, ...) are not aliases (too likely to mean something else)
- **face mesh**: visemes and eyelid shapes are only taken from one mesh (the descriptor reads them from one
  renderer): the one with the most distinct viseme / eyelid matches, the first on a tie. Matching keys on other
  meshes stay unassigned
- several keys for one viseme or eyelid: `vrc.v_x` before `v_x` before `x` before a contained `v_x`, then the
  first; the others stay unassigned (info). Fewer than 15 visemes: info with the missing ones; none: info
- **eye keys** (case, `_ . -` and spaces ignored, optional `vrc.` prefix): `blink` / `まばたき` -> blink;
  `blink_left`, `blink_l`, `wink`, `wink_left`, `wink_l`, `ウィンク` -> left; `blink_right`, `blink_r`,
  `wink_right`, `wink_r`, `ウィンク右` -> right; `lowerlid_left/_l`, `lowerlid_right/_r` -> lower lids. A plain
  `wink` is the left eye, as MMD's `ウィンク`
- **face tracking** (Resonite, task 039): a key that is not a viseme, eyelid or toggle and is named after a face
  tracking standard gets the `expression` purpose, on any mesh (several meshes may follow the same expression: a
  tongue on a teeth mesh). Case, `_ . -` and spaces ignored, a last `L` / `R` is `Left` / `Right`. ARKit: `jawOpen`
  `jawForward` `jawLeft` `jawRight` -> `Jaw*`; `mouthSmile*` -> `Smile*`; `mouthFrown*` -> `Frown*`; `mouthDimple*`
  -> `MouthDimple*`; `mouthStretch*` -> `LipStretch*`; `mouthPress*` -> `LipsPress*`; `mouthPucker` -> `Pout`;
  `mouthRollUpper/Lower` -> `LipUnderlayUpper/Lower`; `mouthShrugUpper/Lower` -> `ChinRaiseTop/Bottom`;
  `mouthUpperUp*` -> `LipRaiseUpper*`; `mouthLowerDown*` -> `LipRaiseLower*`; `cheekPuff` -> `CheekPuff`;
  `cheekSquint*` -> `CheekRaise*`; `noseSneer*` -> `NoseWrinkle*`; `tongueOut` -> `TongueOut`. Unified
  Expressions adds: `MouthCornerPull*` -> `Smile*`, `MouthCornerSlant*` -> `Smirk*`, `MouthSad*` -> `Frown*`,
  `MouthRaiserUpper/Lower` -> `ChinRaiseTop/Bottom`, `MouthTightener*` -> `LipTighten*`, `MouthUpper/Lower Left/Right`
  -> `LipMove*`, `LipSuck*` -> `LipUnderlay*`, `LipPucker*` -> `Pout*`, `CheekPuff*`, `CheekSuck*`, `NoseSneer` ->
  `NoseWrinkle`, `TongueUp/Down/Left/Right/Roll`. Eye, brow, `mouthFunnel` and `mouthClose` keys have no Resonite
  expression and stay unassigned (the eyes are the Eye Manager's). Plain names (`Smile`, `Angry`) are not face
  tracking keys. ARKit `eyeBlinkLeft/Right` and Unified Expressions `EyeClosedLeft/Right` are eyelid aliases
  (`blink_left` / `blink_right`). Starting values (rules `shape_keys::expression_match`), tune by testing
- **toggles** (`config::key_toggles`): a key's name is split into words at anything that is not a letter or digit
  and before a capital that follows a small letter or digit (`ShirtOff` -> `Shirt`, `Off`). Only keys whose last
  word is "on", "off" or "toggle" (any case, with a word before it: `Jacket_off`, `Hat On`, `SocksToggle`) get a
  toggle, one ordinary toggle in `toggles` per key, on any mesh (the purpose `toggle`). Its values come from the
  last "on" or "off" word of the name, also when the user picks Toggle for any other key (`Off_Jacket`): "off":
  off 1, on 0, starts on; else off 0, on 1, starts off, so the avatar always starts with the key at 0 as modelled.
  Label: the name without its last on/off/toggle word and the separator before it (numbered when taken); menu:
  the key's Blender section
- **sections** (Blender `-----` separator keys): only used to group the menu, never create toggles on their
  own; separator keys are not listed in the config
- **default value** (task 075): every key can have a `defaultValue` (0 to 1, default 0, left out of the JSON when
  0; added without a format version change, an older file reads as 0): the fixed weight the key has when the avatar
  loads, on both platforms. It is not animated. It goes into `AvatarConfig::baked` under what toggles and sliders
  set, so a toggle or slider built for the platform that drives the key overrides it (the key is driven, not baked)
  and a left-out one's start value wins over it. Resonite: the renderer's start `BlendShapeWeights` element; Unity:
  the prefab's rest weight (`m_BlendShapeWeights`, x 100). A viseme, eyelid or face tracking key is moved at runtime
  by the descriptor / Resonite's drivers on top of it. The default rules never set it
- **bake** (task 086, decided 2026-12-17): `bake: true` on a key (left out of the JSON when off) mixes the key into
  its mesh at its `defaultValue` in the export and leaves the key out of both files (fewer keys, a lighter avatar).
  Only while the key is not used (`AvatarConfig::key_used`): a purpose other than unassigned / ignored, or moved by
  any toggle or cycler action, keeps it a key; the setting stays in the file and applies again once the key is not
  used (`bakes_key`, `baked_keys`). A baked key gets no load weight (`baked`), the Unity writer counts its blend
  shape indices without baked keys, and the re-import check expects the files without them
- everything else: listed in `shapeKeys` as `unassigned`, so the UI shows it

## physbones
- unity project given and it has this avatar: its PhysBones and colliders are taken over as they are, even
  none (the user's existing setup); a chain whose root bone is not in the model is dropped (warning); a chain
  gets the kind its root bone's name suggests while its values are that kind's preset, else `custom` (settings
  unchanged; task 110). Every PhysBone field is read (integration, limits, filters, grab and pose, options)
- otherwise: chains guessed from bone names. The name is split into words (non-alphanumerics, camelCase,
  letters/digits); a bone is of a kind when a word matches (CJK: anywhere in the name):
    - hair: `hair(s)`, `ahoge`, `bang(s)`, `fringe`, `ponytail`, `twintail(s)`, `braid(s)`, `pigtail(s)`, `髪`
    - tail: `tail(s)`, `尻尾`, `しっぽ`, `シッポ`
    - ear: `ear(s)`, `kemomimi`, `耳` (`earring` is no ear)
    - skirt: `skirt(s)`, `スカート`
    - breast: `breast(s)`, `boob(s)`, `bust`, `oppai`, `乳`

  A bone an additional model added whose own name is of no kind takes the kind its file's name has (task 055:
  `Wolftail.01` from `Wolf-tail.fbx` is a tail; a glued `wolftail` is one word and no tail by itself).

  A bone of a kind that is not inside an earlier chain and not mapped to a Unity human bone is a chain root; the
  chain is the root and everything below it. No colliders are guessed. A root without children (a single
  breast bone) needs an endpoint in the PhysBone (task 019). Presets (Simplified values; radius in metres;
  starting values, tune by testing):

  | kind | pull | spring | stiffness | gravity | radius | grabbing |
  | --- | --- | --- | --- | --- | --- | --- |
  | hair | 0.2 | 0.2 | 0.2 | 0.1 | 0.02 | yes |
  | tail | 0.3 | 0.4 | 0.1 | 0.1 | 0.03 | yes |
  | ear | 0.4 | 0.3 | 0.4 | 0 | 0.02 | yes |
  | skirt | 0.15 | 0.1 | 0.2 | 0.25 | 0.03 | no |
  | breast | 0.3 | 0.6 | 0.2 | 0.05 | 0 | no |

  Max stretch 0, no self collision.
- neither: no physbones (info)
- the user can edit, add and remove chains in the UI

## textures
- **bit depth**: PNG, same bit depth as the source channel, capped at 16-bit (8-bit sources stay 8-bit, so packages don't grow for nothing)
- **size and compression** (tasks 080, 129, `avipack_core::textures::size`): a texture is an output file of the repacking
  (`Body_BaseColor.png`), named by its file name; the settings are per file, else the value for all. Keyed by the
  output file and not by the source map, because one source can end up in several files (Poiyomi's packed map, PBS
  Specular's base colour) and one file can mix sources; a file whose name changes (a renamed material, another
  shader) falls back to the values for all, and an entry for a file no longer written stays in the config, unused
    - **max size**: 2048 by default; the longer side of the texture at most this many pixels, rounded down to one of
      Unity's sizes (32-16384). It is a property of the written file, for every target: the repacking scales a
      larger file down to it (aspect kept, never enlarged), Unity imports it at that max size (`.meta`), Resonite gets
      the smaller file (Resonite used to get the full size). One setting for both platforms because the file is
      shared by Unity and Resonite materials; a platform-specific size would need two files. Before task 080 these
      were `unityMaxSize` / `unityMaxSizePerTexture` (Unity only); those names still load (serde aliases, no format
      version change) and are saved under the new ones
    - **compression** (task 129, decided with the user 2026-12-21; replaces task 080's format,
      doc/history/textures_format.md; the old values still load, below): one quality intent per texture for both platforms, no
      per-platform setting: Auto (default), Small, Balanced, High quality, Uncompressed (`TextureQuality`). Each
      writer turns it into its own concrete format by what the texture holds (`TextureUse`, from the repacking
      plan's layout and whether the alpha is used), in one place, `textures::size::unity_format` /
      `resonite_format`, which the writers, the memory estimate and the Textures page all call. Auto by role
      (Unity `TextureImporterFormat` number, Resonite `TextureCompression`):

      | role (layouts) | Unity | Resonite |
      | --- | --- | --- |
      | colour, alpha not used (BaseColor, BaseColorSpecular, SpecularGloss) | DXT1 (10) | `BC1_LZMA` |
      | colour, alpha used | DXT5 (12) | `BC3_LZMA` |
      | normal map | texture type Normal map, DXT5 (12, Unity stores it as DXT5nm) | `BC3nm_LZMA`, `IsNormalMap` |
      | single-channel mask (Occlusion, OutlineMask, ShadowRampMask) | BC4 (26; Poiyomi reads `_LightingAOMaps` and `_OutlineMask` from R, generation/textures.md) | `BC1_LZMA` (most Resonite shaders can't read a red-only texture) |
      | packed masks (PoiyomiPacked, MetallicGloss) | DXT1, DXT5 when alpha used; linear | `BC1_LZMA`, `BC3_LZMA` when alpha used; `PreferredProfile` Linear |
      | emission | DXT1 (10) | `BC1_LZMA` |
      | flat colour | task 104 (a 4 x 4 file of its colour) | task 104 |

      - **Balanced** = Auto. **Small** = Auto's block formats, always crunched: those are already the smallest
        that keep each role's channels (DXT1 / BC4 at 4 bits a pixel; DXT5 only where the alpha or a normal map
        needs it, and dropping to DXT1 there would lose the alpha or break the normal map), so Small saves download
        size (crunch), not GPU memory. Unity DXT1Crunched (28) / DXT5Crunched (29) for the DXT formats, BC4
        stays BC4 (not crunchable); Resonite `BC1_Crunched` / `BC3_Crunched` / `BC3nm_Crunched`, `CrunchCompressed`
        on. **High quality**: BC7 (25) / `BC7_LZMA` for every colour, packed map and emission; normal maps BC5
        (27) in Unity and `BC3nm_LZMA` in Resonite (no BC5 there); single-channel masks BC4 in Unity (one channel
        at 4 bits a pixel already keeps it well), `BC7_LZMA` in Resonite. High quality is offered for a
        Resonite-only project too (`BC7_LZMA` exists; task 080 said wrongly that Resonite has no such choice).
        **Uncompressed**: Unity `textureCompression` 0 with its automatic uncompressed format (RGBA32, 4) and no
        override; Resonite `Uncompressed` true, `PreferredFormat` none (both as task 080 wrote it)
      - **crunch** (`crunch`, off by default): one option for all textures. With it Auto and Balanced crunch as
        Small does; High quality and Uncompressed never crunch (BC7 / BC5 / BC4 / RGBA can't be crunched, and
        crunch adds loss). Without it Resonite gets the LZMA forms and `CrunchCompressed` off (task 080 crunched
        every Resonite texture). Crunch shrinks the download only; GPU memory is the uncrunched format's
      - Unity forces the format through a `Standalone` platform override in the `.meta` (doc/app_control.md,
        import settings); the default platform entry keeps the settings of before (`textureCompression` 1, 2
        for High quality, 0 uncompressed; automatic format). Android (Quest variants) keeps ASTC 6x6 at
        `questMaxSize`. Resonite gets it through `StaticTexture2D.PreferredFormat` (doc/resonite_package.md).
        Resonite re-encodes from the PNG; no pre-compressed data is shipped
      - per-platform differences (normal maps at high quality, single-channel masks, Quest) are resolved by these
        rules and shown in the Textures page's parentheses (doc/ui/textures.md), never set per platform
      - the writers read whether the alpha is used from the written pixels (`OutputFile::alpha_used`); the
        estimate and the Textures page from the source images, by the estimate's rule (doc/generation/build.md,
        texture memory). They agree unless an opacity map is white everywhere
      - **old projects** (saved before task 129): read through `TextureOutputFile`. A file without `compression`
        reads task 080's `format` / `formatPerTexture` (missing = compressed) as: `compressed` -> "Compressed (as
        before)" (`compressedAsBefore`: Unity Normal quality, automatic format, no override; Resonite
        `PreferredFormat` none, crunched), `highQuality` -> "High quality (as before)" (`highQualityAsBefore`:
        Unity High quality, automatic; Resonite as compressed), `uncompressed` -> Uncompressed. So an old
        project writes byte-identical `.meta` files and `StaticTexture2D`s until the user picks an intent; the
        memory estimate counts them as before (DXT1 / DXT5, BC7). The legacy entries show in the dropdowns only
        while the value for all or some texture's own value is one; picking an intent replaces that value. A
        save writes `compression` / `compressionPerTexture` / `crunch` only (a legacy value is saved under its
        own name, `compressedAsBefore` / `highQualityAsBefore`, so it survives until replaced) and drops the old
        keys at once, rather than keeping them while a legacy value is left: one set of keys to read, the same
        result. No format version change. A new project starts at Auto. A file with both keys reads the new ones
      - not checked in Resonite yet (steps in doc/testing/resonite.md, texture compression): whether Resonite
        loads each `PreferredFormat` as named, and how it treats `CrunchCompressed` on an `*_LZMA` format (the
        writer sets them consistently, so it doesn't matter)
      - sources: Unity `TextureImporterFormat` (UnityCsReference `TextureImporterEnums.cs`); wiki.resonite.com
        Component:StaticTexture2D (`PreferredFormat` replaces the automatic choice; crunch goes on top of it and
        changes the download size only), Type:TextureCompression (the names above)
- **EXR / HDR**: clamped to 0-1 and written as 16-bit PNG (colour maps converted to sRGB); a warning in the UI when values above 1 were clipped (mostly emission)
- **PSD**: the flattened composite image, layers are not read
- **packing per shader**: generation/textures.md, texture repacking (task 013)
