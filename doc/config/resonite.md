# data model: Resonite settings
Part of the config docs; index: [config.md](../config.md).

## shader and context menu
- Resonite shader: one for all materials plus per-material overrides
- Resonite context menu: `resonite.menuPageSize`, the most buttons one menu shows, its back button included (default 8, at least 3; doc/mapping.md, toggles)

## avatar setup
- Resonite avatar setup (task 040, resonite_avatar.md): `resonite.avatarProtection` (default on: `SimpleAvatarProtection` on the root and every mesh, off: none), `resonite.firstPerson` (mesh -> `show`: the mesh stays whole on the wearer's head in first person; not listed: the rule, it is in the head's first person override when it is bound to the head bone or a bone below it. A copy not listed follows its source; `hide` is stored only for a copy that is off while its source is `show`. Read and set with `AvatarConfig::shown_in_first_person` / `show_in_first_person`, which store nothing a mesh would have anyway; a copy whose own value becomes its source's follows it again. Older files had `hide` on any mesh, task 158: it counts as not listed). The blink keys are the eyelid purposes (`blink`, `blinkLeft`, `blinkRight`). Fields left out (older files) take the defaults; no format change
  - eye look has no setting (task 141): the eye pivots and `EyeRotationDriver` are always written when the eye bones map. An older `avatar.json` may have `resonite.eyeLook`: it is dropped before parsing (`AvatarConfig::from_json`), without a message and whatever its value; the next save writes the file without it

## avatar standard
- Resonite avatar standard (task 087, resonite_avatar.md, avatar standard): `resonite.standard` with `enabled` (the
  whole standard), one switch per context (`avatar`: `Root`, `Name`, `Systems`; `materials`; `renderers`; `bones`;
  `bodyNodes`; `menu`), all on by default; `off` (variables switched off one by one, by their default name without
  `Avatar/`) and `names` (default name -> the name written; since task 093 read and ignored, never written: the
  standard's names are fixed). `placement` (context id as the switches are named -> the new slot its
  variables are added to, a `SlotPick`, below); a context not listed puts them on a new slot `Variables` under the
  root (`config::default_placement`).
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

## custom spaces
- Resonite custom spaces (task 089, resonite_avatar.md, custom spaces): `resonite.customSpaces`, a list of
  `CustomSpace` (`name`, `variables`, and since task 109 `placement`: a `SlotPick` as the standard's, left out
  while it is the default new slot `Variables`), none by default and left out of the JSON while empty. A `CustomVariable` has
  a `name` and a `value` (`CustomValue`, tagged by `type`): `slot` (`slot`: a `SlotRef`), `newSlot` (`parent`,
  `position` metres, `rotation` Euler degrees), `bool`, `float`, `int`, `text`, `color` (`value`, `#rrggbb`),
  `renderer` (`mesh`), `material` (`material`). `SlotRef` is tagged by `type`: `root`, `systems`, `menu`, `proxy`
  (`node`, a `BodyNode` name), `mesh` (`mesh`), `bone` (`bone`). Names are kept as typed and cleaned by the
  standard's rule when written

## asset slots
- where materials, textures, proxies and toggle logic go (task 147, ui/resonite_pages.md, the Assets page):
  `resonite.assets` (`AssetSlots`) with `materials` (default `Assets/Materials`), `textures` (`Assets/Textures`),
  `proxies` (`Proxies`) and `toggles` (`Toggles`), each a `SlotPick` (below) from the root. A row, and the whole, is left
  out of the JSON while it is the default; a row that is there without a `suffix` is the picked slot itself. No format
  change: an older file gets the defaults, so its next package has the proxies and the logic in their new places
- rules (`resonite::assets`, for the page and the writer alike): the root, `Systems` and bones can be picked, proxies only
  on the root or `Systems`. Never a mesh (a toggle, a hidden copy or a variant switches it off or removes it; whether
  logic still runs there is not checked), the context menu (its submenu lists the slot's children) or a proxy. On the
  root a path can't start with `Model` or `Context menu`
- a pick that breaks a rule, or whose bone is gone: that row's default is used, with `warn-resonite-asset-slot`
- rows with the same path share the slot, coloured by the first one made (textures, materials, toggles, proxies). An
  item's own slot is never taken for one of that name (resonite_package.md, slots found by name)

## slot picker
- the slot picker (task 127, ui/resonite_pages.md; resonite_avatar.md, where the variables go): `SlotPick` (`slot`: a `SlotRef`,
  the root when left out; `suffix`: the path below it, `/` between levels, left out while empty; `color`:
  one of Resonite's names (`purple`, `hero.cyan`; `colors::NAMED_COLORS`, task 144) or `#rrggbb`, left out while none;
  anything else is no colour) in every place that picks a new slot or a target:
  - the UI calls `suffix` the name and fills it in at first; root with no suffix still reads and builds (a target), the
    picker warns about it (task 145)
  - `placement` (a standard box's or custom space's): always a new slot (task 157), a plain `SlotPick`; the suffix is
    required, its last part the new slot's name. Default `config::default_placement()`: root + `Variables`
  - a `placement` of an older file has a `type` (read by `PlacementFile`, never written): `own` is the default, so
    dropped; `slot` keeps its slot, suffix and colour, with the suffix `Variables` when it has none; `newSlot` is
    read as it is, also with an empty suffix (a name being typed: the page says it is required)
  - `SlotTarget::NewSlot` and `CustomValue::NewSlot`: `slot`, `suffix`, `color` beside `position` / `rotation`
  - files from before task 127 read too: a placement `{"type":"newSlot","name":N}` is the root + `N` (`name` is read as `suffix`), a slot variable's `parent` / `name` and a custom new slot's
    `parent` are read as `slot` / `suffix`; a new slot read with no path gets the variable's name (what an empty
    name, or a custom new slot, meant before), also when a newer file holds an empty path
  - helpers: `config::suffix_parts` (the path's names, trimmed, empty parts dropped), `colored_name` (the
    `<color=purple>` / `<color=#rrggbb>` tag), `colors::slot_rgb` (a slot's colour as RGB; `parse_rgb`, for every other
    colour, takes hex only), `plain_name` (a name without its tags, how a path finds a slot that is there)
