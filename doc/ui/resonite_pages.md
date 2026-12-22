# Resonite's pages
Part of the UI docs ([index](../ui.md)): Platforms > Resonite: the pages in the setup list, Avatar (protection, blink keys, first person, materials, context menu), Assets, Avatar Standards, custom spaces, placing a new slot, the slot picker.

Earlier: Avatar Standards with editable names (task 087): [history](../history/ui_resonite_pages.md).

## the Avatar page (tasks 040, 141)
- **Platforms > Resonite > Avatar** (`views/config/resonite.rs`, `avatar_page`): one page with a section each, in this
  order (the user, 2026-12-22: First person, Materials and Menu were pages of their own before):
    - Avatar: "Avatar protection" (on by default)
    - Blink keys: Blink (both eyes), Blink left, Blink right, each a dropdown over every shape key ("mesh / key",
      None). Picking one sets that key's eyelid purpose and unassigns the key that had it (the same purpose
      VRChat uses)
    - First person: per mesh that is not Off, Auto | Hide | Show (Auto: the rule, hidden when weighted to the head
      bone). Copies follow their mesh and are not listed; settings for meshes that are gone are listed with a remove
      button
    - Materials: one table, the shader for all materials first, then per material (Same as all or its own)
    - Context menu: buttons per menu
- layout: the Avatar box beside the blink keys, equally tall, where they fit (from 780 points), the rest under each
  other; on a wide page (from 1350) two columns, Avatar / Blink keys / First person and Materials / Context menu
- what was found in the model (humanoid bones, eye bones, visemes, face tracking keys) is not shown here (task 141).
  Statistics says whether the package is wearable, why not, and which face parts it goes without; a missing humanoid
  is also a warning of the build, with the bones it needs in its text
- eye look has no switch (task 141): it is always set up when there are eye bones

## the Assets page (task 147)
Asked for by the user (2026-12-22): pick the slots things are placed under.
- **Platforms > Resonite > Assets** (`views/config/resonite_assets.rs`): one section with an ⓘ, a grid of four rows
  `label | slot picker` (below, a target): Materials, Textures, Proxies, Toggles. What each holds is in the ⓘ
- each row's slot list has only what the row can go on (config/resonite.md, asset slots): the avatar root, Systems and,
  except for Proxies, the bones; headings left empty are not shown. A pick no longer in the list still shows its name
- a pick that can't be used has the reason under its picker at once, in the warning colour, with the default that is
  used instead (wrapped at the page's edge). The badge comes from the last build's `warn-resonite-asset-slot`

## Resonite's pages in the setup list (tasks 091, 141, 147)
- decided with the user (2026-12-18): no row of tabs at the top of Platforms > Resonite. Resonite's pages are entries
  of the setup list, indented under Resonite: Avatar, Assets, Avatar Standards (`SetupTab::Resonite(ResonitePage)`,
  `state.rs`), then In-world avatar. Resonite itself is a heading (never shown selected) that opens its first page;
  the selected page is the setup list's selection (`state.setup_tab`), kept while the app runs like the other entries
- badges: a warning counts on the entry where it is fixed (`fix_tab`), Resonite's heading shows the sum of its
  pages' badges. Badges count what the last build said too (as the messages drawer shows it), so the writers'
  warnings have badges: the Resonite writer's count where their setup is made, a toggle's (material swap, driven
  twice, key missing, menu icons) under Toggles, a chain's or collider's under PhysBones, an unreadable texture under
  Textures, "no humanoid" on Resonite's Avatar page, and a slot that can't be used under Assets
- icons: in the list each entry has its own (task 142, [shell.md](shell.md)): Resonite `Globe`, Avatar `Avatar`, Assets
  `Package`, Avatar Standards `Setup`, In-world avatar `Link`; on the Avatar page First person `Mesh` (which meshes the wearer sees),
  Materials `Image`, Context menu `Folder` (the toggles tree's menu mark)
- Resonite off: no Resonite heading and no Resonite pages in the list; an open Resonite page falls back to the first
  entry (Meshes & variants)

## Avatar Standards lists every variable (task 088)
- the table: `☑ | Avatar/<name> | Type | Status | Target` (task 093: the name is fixed text, "Points at" is now
  "Target"). The checkbox only on switched rows (on by default or
  off until switched on); a value row or a never-written row has none and is read out by its variable. Status:
  "Written" (green), "Off" (muted), "Needs a value" (muted since task 143), "Not written" (muted) with an ⓘ saying why. Points
  at: what the variable holds, or the field that sets it: Base / Base.Variant a text field, `Material.<n>.Away` a
  dropdown of the package's materials (None), `Menu` colorX the top menu's colour as `#rrggbb` (the same value as the
  toggles tree's menu), `Blendshape.<key>` "The key's weight, on every mesh that has it" and a Remove button. A never-written row shows its name muted, no field
- Shape keys: a dropdown "Add a shape key" (searchable) of the free keys (no toggle, slider, cycler or face purpose
  moves them, so no visemes); each picked key is a row
- the Type column: each type in Resonite's type colour (resonite_avatar.md, type colours), always written out

## Avatar Standards as nested parts (task 143)
Asked for by the user (2026-12-22). Earlier: [history](../history/ui_resonite_pages.md).
- one box holds the part **All** (`▾ ☑ All ⓘ`; its checkbox is the master switch `enabled`, its ⓘ says what the
  standard is). In it the sections with an ⓘ: **User-Assigned** (The wearer), **Armature** (Bones, Body parts,
  Proxies, Tool anchors, Colliders), **Avatar** (Avatar, Materials, Meshes, Shape keys, Voice, Menu) and
  **Proposals**, which holds its table directly. A context with nothing is not shown, except Shape keys (its picker)
- every part is a `widgets::Fold`: triangle, checkbox, bold title, ⓘ on one line, the body indented under it along a
  thin line, no box of its own. The triangle and the title open and close it, the checkbox only switches. At first
  All and the sections are open, the contexts and Proposals closed; kept while the app runs, not in the project
- **closed only**: "n variables", those that will be written ("none written" for zero: switched off, All off, or
  nothing in it can be written yet), and a `!` (the reason on hover) when something in it that is switched on has to
  be fixed (`Entry::to_fix`): text that is no colour, a new slot without a name, a slot or material that is gone.
  An optional value that was never set gives no mark, so a fresh project has none. Open, its rows show both
- **All off**: nothing is written; the parts stay, greyed, still open and close, and keep their choices
- **a section's checkbox** is worked out from its contexts (no field in the project): on, off, or mixed (a bar in the
  box). A click on off or mixed switches all of them on, on on all off, also contexts not shown (no menu yet)
- **User-Assigned** follows the same rule, but its variables are each off until switched on in the list: the checkbox
  only allows those to be written and switches none on (the ⓘ says so), so it can be on with "none written"
- read out: the triangle a button with the part's name, expanded or collapsed; the checkboxes "Write Bones", "Write
  All", a section's "Write all of Armature" (checked, unchecked, mixed). Tab reaches both, Space or Enter uses them
- **Custom spaces** have no on / off setting, so no checkbox; the box and each space fold the same way (open at
  first). A space's count leaves out variables with a problem, a closed one has the `!` with the problem on hover

## Avatar Standards: fixed names, a slot per box (tasks 093, 108)
- decided with the user (2026-12-18): the standard's variable names can't be edited, that is the point of the
  standard; the name is plain text. Instead each context has "Add to [ ... ]" above its list: **Each on its
  part** (default: a bone's variable on the bone, a material's on its slot), **A new slot** (a name field follows,
  `Variables` at first; made under the root, boxes naming the same slot share it) or any slot of the avatar (the
  custom spaces' slot list: root, Systems, the context menu, proxies, meshes, bones). Read out as "Add to:
  <context>". The variables still point at their parts; the material drivers stay on the meshes
- (task 108, decided 2026-12-19) **New slot** is the default and first in the list (`Variables`, left out of the
  project file while unchanged); **Each on its part** is written as `{"type":"own"}`. Renamed: "A new slot" ->
  "New slot", "The avatar's root" -> "Avatar root" (also in the custom spaces' slot list). The Target column says
  what a variable points at in a few words ("Blendshape (shared)", "Head proxy - viseme analyser", "Lip sync -
  strength", "Wearer (when worn)")
- a Target that is only text (what the variable points at, nothing to change) is muted, as the `Avatar/` prefix; one
  with a control (field, dropdown, slot picker) keeps its look (task 145)
- the last column is "Target"
- no Status column (the user): the first column says it. A switched row has its checkbox (hover: Written / Off); a
  row whose optional value is not set has a muted `–` read out as "Needs a value" (hover: fill in its field under
  Target); a row whose value has to be fixed has a warning `!` (hover: why; task 143); a row that can't be written
  has a muted `–` read out as "Not supported" (hover: why); a value row that is written a green `√`. The proposals'
  table drops the column too (every proposal is not written). Custom space variables the same: `√`, or `!` with the
  problem on hover, in the first column

## variables set up in the Target column, a new slot placed in a preview (task 094)
- asked for by the user (2026-12-18): every variable that can be set up has its field where it is listed, under
  Target
- **colours** (`colorX`: the menu colour, `Color.Primary` / `.Secondary` / `.Tertiary`, a custom space's colour):
  a `#rrggbb` text field and the colour square beside it (`colour::hex_field`; the colour popup, below), both editing
  the same text; the field is in the warning colour while it holds no colour, empty is unset (the square is crossed,
  the picker starts white). Read out
  as "<variable> value" and "<variable> value picker"
- **slots** (`Booper`, `MenuToggles`): a dropdown "Not set" / "A new slot" / the avatar's slots (the custom spaces'
  list). A new slot shows the slot picker (task 127, below; its name starts as the variable's name), the
  position sliders (`X cm` ..., ±50 cm dragged, 10 m typed) and rotation sliders (`X °` ...), and **Place in
  preview**. A custom space's `Slot (new)` has the same fields and button
- **Proposals**: the part (closed at first) has its checkbox and "Add to" like the contexts, then the table
  `mark | Variable | Type | Target` in the wiki's order: the writable ones as the other rows (`–` until set, `√`
  once written), the rest a muted `–` read out as "Not supported", the reason on hover, and the proposal's name
  under Target. A value row that is set while its context is off shows a muted `·` ("Off"; it showed `√` before)
- **placement window** ("Place <name>", `views/config/slot_preview.rs`): a floating window (egui `Window`, one at
  a time, closed by its `×` or **Done**) over the page. At the top `[ Move | Rotate ]`, the look switch
  `[ Wireframe | Solid | Texture ]` and an ⓘ; then the whole avatar in the previews' view (`wire_view`, 520 x 440,
  every material's edges in grey, or the faces; framed on the model and the slot), the new slot drawn at its
  position and rotation: a thin grey line from its parent, its own axes short, and the handles. **Move**: an arrow
  per axis of the parent (X red, Y green, Z blue; the palette's error, success and info colours) with a square tip;
  a drag along it moves the slot along that axis only. **Rotate**: three rings, each about the axis its Euler angle
  turns about (Y the parent's Y, X the Y-turned X, Z the slot's own Z; the angles apply Z, X, then Y), so a drag on
  a ring changes that angle only; angles stay within -180..180. The dragged handle is in the accent colour. A drag
  elsewhere turns the view as in every preview (Shift+drag moves it, scroll zooms). Under the view the slot picker
  (task 127) and the same position / rotation sliders: typing and dragging edit the same numbers. Screen readers get
  "Placement of <name>" with the view's angles and the slot's position and rotation as its value
- **frames** (decided): the numbers are Resonite's, in the parent's space; the preview maps them with the parent's
  frame: a bone's own axes with X mirrored (the PhysBones preview's rule), the root's for the root, Systems, the
  menu and a mesh (Resonite's X the avatar's right, Y up, Z forward). A proxy is drawn at its bone with the root's
  axes: right for the head, hips and chest proxies, while the hand proxies are turned to the hand in the package, so
  a slot under one is placed rightly but turned approximately (to check in task 092)
- the Avatar Standards page now reads the preview's wireframe like the Textures page (only while it is shown)

## custom spaces (task 089)
- below "All", a box **Custom spaces** that folds (task 143) with an ⓘ (what a space is for), "n spaces", "No custom space. Add
  one when a system you wear needs it." while there is none, and **Add a space** (named `AvatarExt`, then
  `AvatarExt2`, ...)
- in it a part per space that folds, "Space <name>" with a red **Remove the space** and "n variables": the name field ("Space name";
  a problem in warning colour after it: no name, taken, `Avatar` is the standard's), then (task 109) "Add to
  [ New slot ▾ ] Variables" as a standard box has, then a table
  `Variable | Type | Value / points at | Status`: `<space>/` and the name field (what the character rule writes,
  muted, when it differs), a dropdown of its Resonite type, each shown in its type colour (task 093: `Slot`,
  `Slot (new)`, `bool`, `float`, `int`, `string`, `colorX`, `SkinnedMeshRenderer`, `IAssetProvider<Material>`;
  changing it starts the value afresh), the field for it, "Written" or why not, and **Remove**. Then **Add a variable** (`Variable`,
  `Variable2`, ...; a slot, the root)
- the fields: a slot is a searchable dropdown of the avatar's slots (the root, Systems, the context menu, then the
  proxies, meshes and bones under headings; proxies only with the avatar setup); a new slot is the slot picker (task
  127, below; its name starts as the variable's name), then three sliders `X cm` / `Y cm` / `Z cm` (drag ±50 cm, typed up to 10 m) and three `X °` / `Y °` / `Z °`;
  a number and a whole number a slider labelled Value; text and colour a text field (`#rrggbb`, warning colour while
  it is none); a renderer and a material a dropdown of the package's meshes / materials

## one slot picker for new slots and targets (tasks 127, 145)
- asked for by the user (2026-12-21): every place that picks where a NEW slot goes, or a TARGET something is added
  to (variables, components), uses one control, `widgets::SlotPicker` (`widgets/slot_picker.rs`;
  `views/config/custom_spaces.rs::pick_slot` gives it the avatar's slot list and the texts). A slot that is only
  referenced (a custom `Slot` variable, `Booper` / `MenuToggles` pointing at a slot of the avatar, the toggles'
  mesh dropdowns) keeps the plain dropdown. Future fields: ask the user which one they get
- **the control** (reworked by the user's wish, task 145): `[■][ Avatar root ▾ ] / [ name ] ⚠`, always all of it, so
  nothing moves while typing
  - **colour**: a square in the colour of the slot the picker makes, crossed while it has none (the default); a
    click opens the colour popup (below) with **No colour**. Written as Resonite's rich text tag on that slot's name,
    `<color=purple>Name</color>` for a named colour, else `<color=#rrggbb>Name</color>` (checked on
    wiki.resonite.com/Text_formatting, 2026-12-21: `<color=…>` takes `#rrggbbaa` with the alpha optional, `#rgb` and
    colour names; the app writes names and `#rrggbb`). Only the slot the name
    ends in is coloured; the ones made along the way get plain names. Disabled while the name is empty (hover: "The
    colour is for the named slot: type a name first"); a colour picked before is kept
  - **slot**: the searchable dropdown of the avatar's slots (root, Systems, the context menu, proxies, meshes,
    bones), always one picked, the avatar root by default
  - **name**: the slot below the picked one, `/` for deeper levels (said on hover); filled in by default everywhere, so
    the bare avatar root is never what the user starts with. Each that is not there is made when the package
    is written (once: pickers naming the same path share it). Its last part, the slot the colour is for, is drawn in
    the colour, at once (task 144); so is the name in the placement window's title. A colour too close to the
    background (contrast under 3:1, `Palette::backing`) stays as it is and gets the text colour behind it. No prefix field (dropped by the user: the dropdown
    already says where the path starts)
  - **warning triangle** (`Icon::Warning`, the warning colour) at the end of the row while the avatar root is picked and
    the name is empty (or only spaces and `/`), for new slots and targets; hover and screen readers: "Avatar Root is not
    recommended as a target". Its place is kept free while it is not shown
  - in a narrow window the slot (180 to 90) and the name (150 to 70) shrink; if that is not enough `/`, name and
    triangle go on a second line. "Add to" puts the whole picker on the next line when it doesn't fit at full width
  - under the row: for a **new slot** an error while the name is empty ("A new slot needs a name: type it after the
    slash"; the field's line in the warning colour; nothing is written: the box's variables, the slot variable or
    the custom variable say "needs a name")
  - read out as "<what> colour" (value `purple`, `#rrggbb` or "No colour") and "<what> slot name"; the dropdown by its value
- **where**: a standard box's and a custom space's **Add to** (`[ New slot | Each on its part | A slot of the avatar ]`
  then the picker: New slot as a new slot, `Variables` under the root by default and left out of the project file
  while unchanged; A slot of the avatar as a target, `Variables` under the root at first too; the ⓘ is after that
  dropdown); `Booper` / `MenuToggles` on **New slot** and a custom space's `Slot (new)` (a new slot, the name the
  variable's at first, `Variable` for a variable without one). A target saved as the bare root stays so and shows
  the triangle; the placement window under the view

## the colour popup: Resonite's named colours (task 144)
- asked for by the user (2026-12-22): every colour field opens the same popup (`widgets::color_well`,
  `widgets/color_well.rs`): egui's free picker, and beside it "Resonite's colours" as swatches: the 14 basic names,
  then the palette with a row per group (its name after it) and a column per hue. The table is
  `avipack_core::colors::NAMED_COLORS`; `clear` is left out (a name in it can't be seen)
- a swatch says `purple #8000ff` on hover and to screen readers, the current one has a frame; Tab and the arrow keys
  reach them, Enter or Space picks. The popup stays open until a click outside or Esc
- **a slot's colour** stores the name and is written with it; a freely picked colour is `#rrggbb` even when a name has
  the same value (then no swatch is framed)
- **every other colour** (the menu's, `colorX` variables) stores the swatch's hex: none ends up in a Resonite text tag,
  and Unity, TextMesh Pro and HTML mean other colours by the same names
