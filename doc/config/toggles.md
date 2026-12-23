# data model: shape key purposes, toggles, cyclers, takeovers, menu
Part of the config docs; index: [config.md](../config.md).

## shape key purposes and shape key toggles
- shape key purposes (`shapeKeys`): unassigned, ignored, viseme, eyelid, toggle, slider, expression. Visemes and eyelids are used by both platforms (Unity: the Avatar Descriptor; Resonite: lip sync and blinking, task 039); `expression` (`{"type": "expression", "expression": "JawOpen"}`, Resonite's `AvatarExpression` names, `config::FaceExpression`) is Resonite only: face tracking drives the key, Unity leaves it alone. A slider on a single key is set right on the key. Every toggle is in `toggles`, each with `actions` (mesh on/off, shape keys, material swaps), a toggle on a single shape key too (decided 2026-12-16, so a key's toggle is the same type as any other, edited on the Toggles page like the rest): the purpose `toggle` (`{"type": "toggle"}`, no settings) only says the key is moved by a toggle. Picking Toggle for a key makes a toggle with one shape key action (`config::key_toggles::new_toggle`, `AvatarConfig::make_key_toggle`): labelled after the key (numbered when taken), in the key's Blender section (its `menu` set to it; empty without one), its values from the key's name (default rules, toggles); none is made when a toggle moves the key already. "Add toggle" in a key's right-click menu (task 095, doc/ui/toggle_editor.md) makes the same toggle but in the top menu, starting nearest the key's `defaultValue`, and only while no toggle does nothing but move that key. Picking another purpose deletes the toggles that only moved that key (`remove_key_toggles`); toggles that do more keep their action. Toggles that share an exclusive group exclude each other (below). Deleting a slider in the Toggles part, or a toggle that only moved a key with the toggle purpose that no other toggle moves, sets its key to `ignored` (task 058): the default rules run only on the first read and on "Reset avatar setup…", so a re-derive never brings a deleted guess back
- files from before 2026-12-16 set a toggle right on the key (`{"type": "toggle", "label", "menu", "offValue", "onValue", "defaultOn", "uvDiscard", "saved", "unity", "resonite"}`). Reading one (`AvatarConfig::from_json_with_sections`, `key_toggles::migrate`) turns each into a toggle at the end of `toggles`: an empty label becomes the key name without its on/off/toggle word ("hide" and "show" stay, so the label doesn't change), a taken one is numbered; an empty menu becomes the key's Blender section (the app passes the derived sections when it opens a project; `from_json` alone has none and puts it on the top level); the variants' `toggleDefaults` under `<mesh>/<key>` move to the new label. No format version change: the old shape is recognised by its fields, and the next save writes the new one

## exclusive groups
- `exclusiveGroups` (task 148): the names of the groups a toggle is in, left out while empty. Two toggles exclude each
  other when they share at least one: Dress in `Tops` and `Bottoms` turns off Shirt (`Tops`) and Pants (`Bottoms`),
  Shirt turns off Dress only. Turning a toggle off brings nothing back
- a name holds no comma (it parts them in VRCFury). Reading trims names and drops empty and repeated ones
- older files have one text, `exclusiveGroup`: read into the list, never written. One with a comma becomes several groups
  (VRCFury took it so already, Resonite took it as one name); a takeover's `group` with that same text then means the
  toggles that are in all of its parts, so those that had it before

## cyclers
- **cyclers** (task 078): an entry of `toggles` with `options` is a cycler: one menu entry stepping through the
  options (doc/mapping.md, cyclers). Each option has a `name` and `actions` (`mesh` with `shown`, `shapeKey` with
  `value`, `material` with `slot` and `material`: what the option sets, not an on / off pair); `startOption` is
  the option it starts with (one past the end means the first). It keeps the toggle's label, `menu`, `saved` and
  the per-platform flags; its `actions`, `defaultOn` and `exclusiveGroups` are not used. `options` and
  `startOption` are left out of the JSON when empty / 0, so older files load unchanged. Decided over a separate
  `cyclers` list (the plan's first idea): as a toggle it is in the menu tree, list order, copy / paste, undo,
  renames and variants' label handling with no new plumbing; the writers tell the two apart through
  `targets::ToggleRef::Cycler` (`ToggleRef::of`)

## takeovers
- **takeovers** (task 128): an entry of `toggles` with `takeover` is a takeover: while it is on, its targets win
  over their own state (doc/mapping.md, takeovers). `takeover.takes` lists the targets, tagged by `type`: `group`
  (`group`: a name in the toggles' `exclusiveGroups`, `on`: forced on, else off), `toggle` (`toggle`: a label, `on`), `mesh` (`mesh`,
  `shown`), `shapeKey` (`mesh`, `key`, `value`), `material` (`mesh`, `slot`, `material`); `takeover.order` is its
  place in the takeovers' order (0 the top; the editor numbers them 0, 1, 2, ... when one is moved; a tie: first
  in `toggles` wins). It keeps the toggle's label, `menu`, `defaultOn` (its start state, variants' `toggleDefaults`
  too), `saved` and the platform flags; its `actions`, `options` and `exclusiveGroups` are not used. Left out of the
  JSON when none, so older files load unchanged. A takeover is a toggle for the same reasons as a cycler (menu tree,
  order, copy / paste, undo, renames); the writers tell it apart through `targets::ToggleRef::Takeover`.
  `Toggle::is_plain` is a toggle with actions (neither). Its mesh and material names are renamed with the rest
  (`config::names`); renaming a toggle on the Toggles page renames it in the `toggle` targets too (as in the
  variants' `toggleDefaults`)

## what is on
- **one place works it out** (task 150, `targets/simulation.rs`, no UI): the Toggles list, its preview and both writers'
  start states ask it. `AvatarConfig::simulate` is the menu after loading, one state per entry (own, effective, the
  takeover that forces it); `Simulation::press` presses an entry; `Simulation::fields` is what every mesh, shape
  key and material slot shows then. The rules are those of doc/mapping.md (exclusive groups, takeovers)
- **an exclusive group starts with one toggle on at most** (`AvatarConfig::starts`, used by `starts_on` and `baked`): in
  that order each toggle that shares no group with one already kept stays on, so no group ends with two.
  When the file has several with `defaultOn`, the first in the list's order counts, on both platforms; the file is
  not rewritten for it. In a variant a toggle its `toggleDefaults` turns on goes before one that is on in the Base. A
  toggle on nothing but Off meshes takes no part
- **the editors keep it so**: `set_starts_on` (turning one on writes `defaultOn: false` to the others of its group;
  turning it off leaves them), `set_variant_starts_on` (drops the variant's own "on" of the others), `settle_groups`
  (after a toggle joined a group: that one stays on if it is, else the first)
- no message says that a toggle was turned off this way (task 148): the start boxes in the list show what is on, on both
  platforms alike

## actions on what the model doesn't have
`avipack_core::setup_check::toggle_problems` tells them without a build (task 160), for toggles, sliders, cyclers' options
and takeovers' targets. An action does nothing when its mesh is not in the model, its shape key is not on the mesh (a
separator is no key), or its material slot or material doesn't exist. The warning says whether the entry's other actions
still work.
- the names are the config's: a mesh copy counts as its source mesh, with the source's keys and slots
- **a mesh that is Off is no problem**: it was switched off on purpose, the editor says so next to the action and the
  tree hides an entry that acts on nothing else. It is no working action either: with a missing one beside it the entry
  does nothing
- a mesh only variants remove is no problem: the Base has it
- not picked yet (an empty name) is no problem
- an entry made for no target of the project is not checked; nothing is checked before the model is read
- a takeover's groups and toggles always work
- the Resonite writer says the same for its package (`warn-resonite-key-missing`, `-material-swap`): the app shows the live
  ones instead

## toggle labels, slider steps, UV discard
- a toggle's `label` is its id (unique among toggles). Nothing in the file marks a label as the default one: the
  editor recognises "Toggle" / "Toggle 2" ... and replaces it with the picked mesh or shape key name (doc/ui/toggle_editor.md,
  toggle label from its action)
- the slider's Resonite step (`resoniteStep`, default 0.1) is stored per slider
- `uvDiscard` on a toggle's shape key action: also hide the moved faces with Poiyomi UV tile discard (Unity only); the tiles are not stored, see generation/model_file.md (UV discard layer)

## menu
- **menu** (task 057): a toggle or slider says where it goes with its `menu` path (`a/b` nests,
  names trimmed, empty names dropped); `menu.top` holds the top menu's name (default: the avatar's name), icon
  (an image file, read only) and colour (`#rrggbb`, `config::parse_rgb`); `menu.submenus` the submenus made in the
  editor or given a look, by path. A slider with an empty `menu` goes in its key's Blender section (a toggle on one
  key gets its section stored in `menu` when it is made);
  `/` (a path with no names) puts it on the top level although it has a section. The editor keeps the paths in
  step: renaming or deleting a submenu rewrites the paths inside it (doc/ui/toggles.md, task 057)
- **menu** (`menu`, task 056; both writers in doc/mapping.md, menus): toggles and sliders say where they go with
  their own `menu` path (`appearance/accessories` nests: every `/` is a submenu level; a slider
  without one uses its key's Blender section; `/` puts it at the top level, no section, on both writers). `menu` holds what a path alone can't say:
  - `top` (`MenuLook`): `label` (the top menu's name; empty = the avatar's name, `Avatar` without one), `icon` (an
    image file, the user's, only read: PNG, JPG, TGA, TIFF, EXR or PSD; empty = none), `color` (`#rrggbb`, also
    without `#`, any case; empty = the platform's colour)
  - `submenus` (`Submenu`): `path` (the same path a toggle names; its label is the path's last part, so renaming
    changes the path), `icon`, `color` as above. The list's order is the submenus' order in their menu (the others follow as toggles
    first use them) unless `listOrder.menu` gives them another place (basics.md, list order). A submenu nothing uses builds nothing (kept for the
    editor). A path is compared part by part, trimmed (`" a / b "` is `a/b`)
  - `config::parse_rgb` reads a colour (`MenuLook::rgb`, `Submenu::rgb`); the field is left out of `avatar.json`
    while empty (`MenuConfig::is_empty`), so older files load unchanged
  - helpers in `avipack_core::menu` (for the writers and the UI): `top_label`, `split_path`, `toggle_menu` (a
    toggle's path), `submenu` (the entry for a path), `order` (the order of
    every level, for the UI, and `Places`, each entry's place, for the writers), `read_icon` (the
    image as a PNG of at most 256 px, `ICON_MAX_SIZE`), `check` (warnings `warn-menu-icon-unreadable` and
    `warn-menu-color-invalid`, `locales/en/menu.ftl`, given by the generation step for both platforms)
