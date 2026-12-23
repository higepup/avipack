# Toggles page: a picked entry
Part of the UI docs ([index](../ui.md)): a toggle's label from its action, guessed toggles and sliders, the delete button and keys, the platform boxes and aligned labels, cyclers, takeovers, "Add toggle" from a mesh or key, the toggle preview, the menu colour's formats.

## a toggle's label from its action (task 047)
- **toggle label from its action** (task 047): a new toggle is labelled "Toggle" ("Toggle 2", ... when taken,
  `unique_name`). While its label is still such a default label, picking an action's target names the toggle after
  it: the mesh of a "Show / hide mesh" action, the key of a "Set shape key" action (not its mesh, not a material
  swap). This happens whenever the label is still a default one, not only for the first action; once named (or
  once the user typed anything into the label) it is never rewritten. A name another toggle has is numbered
  (`Hair 2`). The new action that "Add action" fills with the first mesh is not a pick. The default label is the
  current language's `config-toggle-default-label`, so a default label from another language counts as typed.
  Sliders in Shape keys have no default label (an empty label shows the key's name as hint), and a toggle made
  there is named after its key at once, so this only applies to toggles added in the Toggles part (`views/config/toggles.rs`, `is_default_label`, `label_from_target`)

## guessed toggles editable and deletable, the delete button, keys in the tree (task 058)
Superseded 2026-12-16 for toggles: a guessed toggle on one shape key is an ordinary toggle in `toggles` (see
"shape key toggles are ordinary toggles" below); what follows still holds for sliders, and deleting such a toggle
still sets its key to `ignored`.
- **guessed toggles**: the shape key toggles and sliders the default rules guess (`_on` / `_off` / `_toggle` keys)
  are stored on their key, not in `toggles`, so the tree showed only their label and menu and had no Delete. Picked in
  the tree they now show every setting Shape keys has: label, Menu, Made for, Starts and Off / on value (toggle) or
  Start value (slider), the VRChat row (Saved, Hide faces) and the Resonite row (slider Step), each only while its
  platform is a target. The note says what it is, its mesh and key
- **deleting a guessed toggle** sets its key's purpose to `ignored` (decided 2026-12-06): no new config field, Shape
  keys shows it as Ignored and can make it a toggle again, and a re-derive ("Read files again") keeps it, because the
  default rules only fill the setup on the first read and on "Reset avatar setup…" (which brings the guess back, as
  it brings back every guess). Turning it into a `toggles` entry on edit was not chosen: it would leave the key's
  purpose to be guessed again and split one setting over two places
- **no name in the top line** (task 159): the first box of a toggle, cycler, takeover, slider or submenu reads
  `── ⓘ [ Delete ] ────`; the name is in the list and in the Label / Name field right below. Screen readers get it as
  the box's name and in the button's ("Delete Hat") (`toggles::entry_section`, `Section::title_unseen`). The top menu's
  box keeps its title "Top menu", which is what it is, not its name
- **delete button**: a red `[ Delete ]` right after the ⓘ in the box's top line (`Section::delete`,
  `widgets::danger`: the error colour, filled on hover) for a toggle, a shape key toggle / slider and a submenu.
  Before, Delete was the quiet word at the right end of the title line, far from the name on a wide window. Other
  parts (variants, PhysBones, colliders) keep the title line's right end for now
- **asking first**: deleting a toggle, shape key toggle or slider (button or key) asks "Delete Hat?" in a modal
  (`[ Delete toggle ]` in red with the keyboard, so Enter answers; Cancel, Escape or a click outside keeps it): its
  actions and settings are lost and the app has no undo. Deleting a submenu does not ask (nothing is lost, its
  entries move up, as in task 057). Since task 069 Ctrl+Z brings a deleted entry back; the question stays (decided
  2026-12-06: the user asked for undo, not for deleting without asking) and says so instead of "can't be undone"
- **keys in the tree** (while no text field has the keyboard, no dropdown is open and no question is shown): Delete
  deletes the picked entry (after asking) or submenu, F2 puts the keyboard in the picked entry's name field (Label,
  or Name of a submenu / the top menu), Escape picks the top menu again (clears the selection). Up / Down (also with Alt)
  move the picked entry or submenu

## what only one platform uses, labels and fields (task 140)
- **a platform's box** under a picked toggle, cycler or takeover is there only when it has a setting in it: VRChat's
  has "Saved between worlds", as wide as the page's other boxes; Resonite has none for them, so no box. A slider
  keeps its Resonite row (Step)
- **a label and its field's text** are on one line: `widgets::text_field` puts its text in the middle of the field
  (egui puts it at the top when the field is in a column). The error of a Label (empty or taken) is a row of its own
  under the field, so the label stays beside the field

## exclusive groups (tasks 148, 169)
- a toggle can be in several: each group a chip `Tops ✕` (`widgets::removable_chip`; a name wider than a field is cut,
  the whole on hover), as many on a line as fit in a field's width, then the field "Group name", `[ + Add ]` and
  `[ Pick ▾ ]` with the groups in use that it doesn't have yet. Without groups there is only the field's line
- the field and `[ + Add ]` are together as wide as the other fields; beside `[ Pick ▾ ]` the field gets narrower when
  the box has no room
- only `[ + Add ]` (greyed while no name is typed), Enter and a pick add. Enter keeps the keyboard in the field for the
  next name. A letter, a comma or losing the keyboard adds nothing: the name stays in the field while the toggle stays
  picked, and goes when another row is picked. Escape empties the field
- commas separate several names added at once. A name that differs from a group in use only in upper and lower case (or
  spaces around it) is that group. One the toggle has already is not added twice; `Already in Tops` says so under the
  field until something else is typed
- each time names are added is an undo step of its own
- what is typed belongs to the toggle by its place in the config, not only its label: two toggles can have the same
  label while one is being renamed
- under them `Turns off: Shirt, Pants` for all groups together

## cyclers (task 078)
- **add**: `+ Add cycler` next to `+ Add toggle` under the tree, and in the right-click menu (a cycler icon with a
  plus). A new cycler is named "Cycler" (numbered when taken) with three options: "Off", which
  sets nothing and is the start option (a new cycler turns nothing on by itself; it can be renamed or removed like
  any option), "Option 1" and "Option 2". It is on the picked level like a new toggle
- **tree row**: a cycler icon (three quarters of a ring with an arrow head) and the note "n options"; it moves,
  copies, pastes, duplicates, deletes and undoes like a toggle (it is one in the config)
- **detail**: the box (tip: what a cycler is for, the glove example, VRChat's submenu) with Label, Menu, "Starts
  with" (a dropdown of the options), Made for; the VRChat box (Saved); then **Options**: one box per
  option, its row starting with the buttons (task 140): a red `[ Delete ]` (not for the last one: a toggle without
  options is a toggle; its name for screen readers and on hover says which option), `[ ▴ ] [ ▾ ]` to move it (the
  start option stays the same option), then its Name (an error line when empty or the same as another; the field gets
  narrower before the row would wrap), then its actions in the toggle's action row (kind, mesh, key / slot, a single **Value** slider for a key,
  **Shown** for a mesh, "shows" a material), `+ Add action` (a shape key on the last action's mesh), and under the
  options `+ Add option`. The Options tip says what an option that doesn't set something gets (doc/mapping.md,
  cyclers). An option without actions shows only `+ Add action` (task 140; a grey line said so before)
- **results**: VRChat's toggles list and Resonite's context menu show a cycler as one row, "cycler, n options,
  starts at <option>"
- not done: turning an existing toggle into a cycler (a new cycler and its options are set up by hand); a start
  option per variant

## takeovers (task 128)
- **add**: `+ Add takeover` next to `+ Add cycler` under the tree, and in the right-click menu (the takeover icon
  with a plus). A new takeover is named "Takeover" (numbered when taken), takes nothing, starts off and comes last
  in the takeovers' order; it is on the picked level like a new toggle
- **tree row**: the takeover icon (a filled switch over an outlined one, `Icon::Takeover`), its start checkbox under
  **Default** like a toggle's, and in grey what it takes (task 099 / 102 details): a toggle it forces with the
  switch icon and its label, a group as "group <name>" with the switch icon, meshes, keys and materials as a
  toggle's. It moves, copies, pastes, duplicates, deletes and undoes like a toggle
- **detail** (`views/config/toggles/takeover.rs`): the box (tip: what a takeover does, the bikini example) with
  Label, Menu, Starts, Made for; the VRChat box (Saved); then **Takes over**: one row per target, the
  action row of toggles and cyclers with two more kinds: `[ Group of toggles | Toggle | Show / hide mesh | Set shape
  key | Swap material ]`, then for a group its name (the exclusive groups in use) and `forced [ Off | On ]`, for a
  toggle its label (toggles with actions only) and `forced [ Off | On ]`, for a mesh the mesh and **Shown**, for a
  key mesh, key and **Value**, for a material mesh, slot and "shows" material; `×` removes one; `+ Add target` adds
  a group (the first one in use) as the first target, else a mesh (the last target's). The tip says a forced
  toggle can still be pressed and remembers its state. Then **Order**: every takeover in the takeovers' order,
  "1. Bikini", the picked one in the accent colour with `[ ▴ ] [ ▾ ]` before it to move it, the names lined up (the others are renumbered 0, 1,
  2, ...); the tip says the higher one wins where two take the same thing. Decided over dragging in the tree: the
  tree's order is the menu's, the takeovers' order is another one
- **preview**: what it takes over, off and on (the toggle preview below)
- renaming a toggle renames it in the takeovers that force it
- not done: greying out a forced toggle's button (doc/mapping.md, takeovers)

## "Add toggle" in a mesh's or shape key's right-click menu (task 095)
- **where**: a right-click on a mesh's name in the meshes table of Meshes & variants (the Base and a variant), or on
  a key's name in Shape keys, opens a menu like the toggles tree's (`list_edit::row_menu`, so also the menu key /
  Shift+F10 while the name has the focus). Its one row: "Add toggle" (the toggle-with-a-plus icon). No other mesh
  or key row had a right-click menu; the menu is there for more rows later
- **what it makes** (`views/config/quick_toggle.rs`): a toggle that is already set up, in the top menu (`menu`
  empty, also for a key that has a Blender section: picking the purpose Toggle still uses the section), saved,
  built for both platforms
    - a mesh: one action showing the mesh while on; labelled after the mesh as a "Show / hide mesh" pick names a
      toggle (task 047), numbered when taken (`Hair 2`). It starts as the mesh does now: on while shown at start,
      off while other toggles hide it; a variant that starts the mesh otherwise gets that as its own start state.
      Hidden (task 082) makes the same toggle for a mesh no toggle acts on (`quick_toggle::new_mesh_toggle`)
    - a shape key: one action moving the key, as picking the purpose Toggle makes it (`key_toggles::new_toggle`):
      labelled after the key without its hide / show and last on / off / toggle word (`Jacket_off` -> `Jacket`,
      `Hide Collar` -> `Collar`), its values from the name (`Jacket_off`: 1 while off, 0 while on). It starts in the state whose value is nearer the key's
      default value (task 075), so the avatar loads as now. The key gets the purpose Toggle; whatever it had
      (slider, viseme, ...) is replaced, as picking Toggle in its dropdown does
- **not twice**: while a toggle exists that does nothing but switch that mesh (one mesh action, not a cycler) or move
  that key, the row is greyed and says which toggle on hover. A toggle that does more (an outfit hiding several
  meshes) doesn't count: a toggle of the mesh's own is still added
- the toggle is an ordinary one: the Toggles page edits, moves and deletes it like any other

## the toggle preview (tasks 103, 137)
- on the right of the Toggles page (shell.md, pages with a preview) a box "Preview · <entry>" shows what the picked
  entry does, on the faint model (`views/config/toggle_preview.rs`)
- **the state to look at** is picked over the view: `[ Off | On ]` for a toggle and a takeover (On first), the options of
  a cycler (up to three side by side, more in a dropdown; its start option first), a 0-1 slider for a slider's value
  (1 first). It only changes the preview, never the config, and starts over when another entry is picked
- **the state is a press** in the menu as it is when the avatar loads (task 150, `AvatarConfig::simulate`): a toggle turned
  on turns its exclusive group's others off, and a takeover that is on in the list still forces what it takes, so a
  toggle it forces looks the same Off and On
- **drawn** in the accent colour: the meshes that show in that state, of all that changes with the entry (its own and
  those of the toggles it turns off). Each mesh whose shape keys change with it in light grey (accent when the entry
  shows the mesh) with all its keys at their values, the edges its keys move in the accent colour. In a darker grey the
  meshes the other entries show, at rest: their moved keys are not drawn on meshes the entry has nothing to do with.
  What nothing in the menu sets shows as the model has it (a mesh only a takeover hides shows while it is off). Where
  two entries set the same mesh or key, one that is on wins over one that is off, the previewed one over the others
- a cycler's option as it is built (`AvatarConfig::cycler_fields`: what an option leaves out gets the opposite of what
  the others set). Framed on everything the entry changes, the same in every state, so they compare; the camera
  stays when the state changes
- notes instead of the view: nothing picked ("Pick a toggle, ..."), nothing to draw (no actions set up, or only
  material swaps), no preview file yet
- the shapes come from the derive's preview file (generation/material_preview.md, material preview, shape keys); a key the file has
  no shape of (a file written before, a key gone) shows "The preview has no shapes for Body.Smile yet" with a
  "Read files again" button instead of the view
- the view turns, moves and zooms like the other previews; Off meshes are left out (Ctx::wireframe)

## the menu colour's formats (task 070)
- the colour row of the top menu and of a submenu: the colour square (its popup:
  resonite_pages.md, the colour popup; crossed while unset), the text field, ✕, a `[ HEX | RGB | HSV ]`
  switch, ⓘ. The field shows the stored colour in the chosen format and reads what is typed in it; the placeholder
  says how to write it (`#rrggbb`, `r, g, b`, `h, s%, v%`). `avatar.json` keeps `#rrggbb` whatever the format
- HEX: with or without `#`, also the short `#rgb` (`f80` is `#ff8800`), any case. RGB: three numbers 0–255. HSV: hue
  0–360, saturation and value 0–100 (`%` and `°` may be typed). Commas or spaces between, `rgb( … )` / `hsv( … )`
  around them are fine (`views/config/colour.rs`)
- text that is no colour in the chosen format shows how to write it under the field and leaves the colour as it
  was; while the field has the keyboard the text stays as typed, afterwards it shows the stored colour again.
  Emptied: the platform's default colour. Before, text that was no colour was stored as typed
- the format is HEX on every start (not saved, like the messages filter)

## the action that does nothing is marked (task 160)
- in the editor of a toggle, cycler or takeover the row of an action on what the model doesn't have starts with the
  warning triangle, the reason on hover (`Ctx::mark_action`); a slider on a missing key says it at the top of its box
- an action on a mesh that is Off has no triangle: it says "Off in Meshes & variants", as before
