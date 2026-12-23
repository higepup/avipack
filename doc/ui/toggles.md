# Toggles page: the tree
Part of the UI docs ([index](../ui.md)): the toggles' menu as a tree, its look, editing it like a file tree (copy, paste, drag, undo), several picked, the details after a name, the Starts column, archived toggles.

Earlier: the kind icons at a row's end (task 097), replaced by the grey details: [history](../history/ui_toggles.md).

## the Toggles page (task 037)
- **toggles**: the list is the menu as a tree since task 057 (task 057 below)

## the toggles' menu as a tree (task 057)
- **the list is the menu** (`views/config/toggles.rs`, the tree logic in `views/config/menu_tree.rs` with unit
  tests): the top menu first (its name), then what is on it, each submenu indented under its parent with
  a `▸` / `▾` to close / open it (the top is always open) and what is on it. Entries are the toggles (since 2026-12-16 a
  toggle on one shape key is one of them) and the sliders of Shape keys ("slider"). Entries and submenus of a level are
  in one order the user makes (task 168, below). The submenus are `menu.submenus` plus every path
  a toggle or slider names, with their parents (`menu_tree::levels`, in the tree's order); a slider with no menu of its
  own is in its key's Blender section's submenu, as the writers place it
- **pick a level**: the top, a submenu, or an entry (an entry's level is its own). "Add toggle" and "New submenu"
  under the tree add on the picked level (hover says which); a new submenu is named "Submenu" ("Submenu 2" when
  taken), stored in `menu.submenus` and picked, ready to rename. Up / Down move the picked row
  on its own level (task 168)
- **top menu** (picked first): Name (placeholder: the avatar's name, which is the default), Icon (thumbnail, the path,
  `[ Browse… ]` with a PNG / JPG filter, ✕ to remove, "missing" when the file is gone), Colour (egui's colour
  swatch opens the picker, the `#rrggbb` text beside it, ✕ back to the default, an error line for text that is no
  colour). Stored in `menu.top`
- **submenu**: Name, In (the level it is in: a dropdown of the top and every submenu not inside it), Icon, Colour
  (stored in its `menu.submenus` entry, made when first set), Delete in the box's title line. The name is applied on
  Enter, when the field loses the keyboard, or by `[ Rename ]`, never per key typed: renaming per keystroke would
  merge with every submenu whose name the typing passes through ("Ha" on the way to "Hair"). A `/` in the name makes
  nested submenus (typing a path is still possible here). Renaming or moving (In) rewrites the path start of every
  toggle, slider and submenu inside it (`menu_tree::move_level`); onto a name that is there
  already the two merge, and the field says so in the warning colour before it is applied ("Outfit is here already:
  renaming merges the two submenus."); the merged entry keeps the first look and takes the other's icon / colour
  where it has none. Delete moves its entries and submenus up into its parent, where it stood (`menu_tree::delete_level`, no
  question: nothing is lost, and a submenu named like one in the parent merges with it)
- **toggle**: as before, but Menu is a dropdown of the levels ("Example (top)", "Outfits / Winter", with a search
  field) instead of free text; which platform boxes it has, and how its labels line up:
  [toggle_editor.md](toggle_editor.md) (task 140); the shape key editor keeps its free-text Menu field. A slider picked in the tree
  shows its label and Menu dropdown (since task 058 all its settings). Putting a slider whose key is in a Blender
  section on the top stores the menu `/` (doc/config/toggles.md, toggles), on its own section an empty menu
- no undo: the app has no undo; every edit is saved at once as in the other editors (`AppState::set_config`).
  Since task 069 the Toggles part has its own undo (task 069 below)
- plural forms: `Ctx::tr_count` passes `$count` as a number, so `[one]` matches ("1 action", "1 entry"; with the
  count as text Fluent always took the other form, "1 actions")
- no mockup was made: the tree follows the list / detail layout of the other parts

## shape key toggles are ordinary toggles (2026-12-16)
- before, picking Toggle for a shape key (and the default rules' guess) stored the toggle on the key, a second kind
  of toggle with its own tree icon, editor and copy rules. Now it is a toggle in `toggles` with one shape key action
  (doc/config/toggles.md, shape key purposes): the Toggles page lists, edits, copies, moves and deletes it like any other
  (switch icon, "n actions", actions can be added). Shape keys still shows it on the key's row (Made for, Saved,
  Hide faces) and in the box under the table; both edit that same toggle
- its values come from the key's name: a "hide" / "show" as its first or last word (`Hide Collar`,
  task 166), else the last "on" / "off" word, at any separator or camelCase (`Jacket_off`, `ShirtOff`, `Hat On`);
  "hide" and "off": off 1, on 0, starts on
- an older `avatar.json` is converted when the project opens (labels and Blender sections kept, variants' start
  states follow)

## the toggles tree's look (task 068)
- **rows** (`widgets::tree_row`): `[▾][icon] name (n)`, details in grey after an entry's name. The picked row is
  in inverse video only, as in every list (task 139): in the tree `▸` / `▾` are only a submenu's open / close arrow
- **count**: a submenu (and the top menu) says what is in it, its entries and submenus, as `(n)` right after its
  name (`Submenu (1)`) instead of the note "1 entry" / "0 entries". For screen readers the row's label stays the name,
  its value is `(n)`
- **icons** (`widgets::Icon`, drawn as lines by `widgets::paint_icon`: the bundled Hack font has no such glyphs): a
  folder for the top menu and every submenu, a switch for a toggle (one on a shape key too since 2026-12-16; the
  diamond it had before is gone), a bar with its knob for a slider. Drawn in the row's text colour (on the accent when
  picked)
- **icons across the app** (decided 2026-12-17, "use more icons"): the same line-drawn set, in the text colour
  of what they are on. Project tabs: a file (Inputs), three sliders (Avatar setup), a bar chart (Statistics), a box
  (Build). The setup list: a wire cube (Meshes & variants), a diamond with a dot (Shape keys, Blender's shape key
  mark), a switch (Toggles), a bone (PhysBones), a picture (Textures), a head and shoulders (Resonite's Avatar page; the list is
  18 px wider for them). Buttons carry one inside their brackets (`widgets::button_icon`, `primary_icon`,
  `ghost_icon`, `danger_icon`): read / read again two arrows in a circle, picking a model or file a file, texture
  files a picture, a folder (choose / open) a folder, Build packages a box, Settings a gear, delete a bin. Section
  titles have one where the box is about one kind of thing (`Section::icon`): meshes, textures, packages, the
  variant / avatar boxes, menus (folder), actions (switch), cycler options, PhysBone chains, a shape key's details.
  Small things (`+ Add …` links, `✕`, `[ ▴ ]`) keep their glyphs

## the toggles tree edited like a file tree (task 069)
- **right-click** a row: it is picked, and a menu (`widgets::command_row`: icon, text, the key on the right) has
  Copy, Paste, Duplicate, Delete, then New submenu and Add toggle. Copy, Duplicate and Delete are greyed for the top
  menu, Copy and Duplicate for a slider, Paste while nothing was copied, each with the reason on hover
- **keys** (while no text field has the keyboard, no dropdown is open and no question is shown; as in task 058):
  Delete, Ctrl+C, Ctrl+V, Ctrl+D, Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y (Cmd on macOS). The window sends Ctrl+C / Ctrl+V as
  copy / paste events (with the clipboard's text), so both those and the plain keys are read
- **copy** (`menu_tree::Clip`): a toggle, or a submenu with everything in it (its look, the submenus inside, the
  toggles in the user's order). It is kept in the Toggles part and also put on the system clipboard as JSON marked
  `avipack-menu`, so a paste in another window or project works and Ctrl+V reaches the app even when the clipboard
  held no text before. Pasted text that is no such JSON pastes what was copied here. A toggle on one shape key is
  copied like any toggle (it is one since 2026-12-16); a **slider can't be copied** (a slider is the key's purpose; there is no slider action)
  and is left out of a copied submenu
- **paste** goes into the picked submenu or the top menu (last there), or right after the picked entry (a submenu:
  last on that level).
  **Duplicate** puts the copy right after the original (a submenu's with the order inside it). Copies get free names: a number the name ends in is dropped first, so a
  copy of "Hat 2" is "Hat 3", not "Hat 2 2" (`menu_tree::copy_name`); a pasted submenu likewise. The copy is picked.
  Variant start states are not copied (a copy starts as its toggle says)
- **drag and drop**: press a row (not the top menu) and drag. On an entry's row the upper half drops before it, the
  lower half after it; on a submenu's row the upper quarter drops before it, the lower quarter after it, the middle
  into it; on the top menu's row into the top. An accent line shows before / after, an accent outline into; the
  dragged row is greyed and its name follows the pointer. Anything takes the place it is dropped at, next to entries and
  submenus alike (task 168); dropped into a level a toggle goes after the last toggle there, a slider after the last
  entry, a submenu last. After an open submenu means after everything in it: the line is drawn there, starting at the
  submenu's own indent, while after its last entry is the same line at that entry's indent. A submenu never goes into
  itself or a submenu inside it, and a level that has its name already gets it numbered (dragging never merges, unlike
  renaming). Let go elsewhere: nothing changes
- **undo** (`toggles::State`): the config before each change made in the Toggles part (the tree and the picked
  entry's settings), at most 200 steps; Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y walk them. Typing in one field, and anything
  done while the pointer is held (a drag, a slider), is one step. A change made anywhere else (another part, reading
  the files again, the targets) makes the history start again, so an undo never takes back something that wasn't
  done here. Not saved; undo in other parts is not part of this. The delete question stays (task 058, [toggle_editor.md](toggle_editor.md))

## several toggles picked and moved together (task 101)
- in the toggles tree Ctrl+click (Cmd on macOS) adds an entry to the ones picked together or takes it away;
  Shift+click picks the entries from the picked one to the clicked one, in the order the tree shows them. Picked
  together they have a light background (the last one clicked is the picked one, in inverse video, its settings
  on the right); under the tree "n picked · drag one to move them all". A plain click picks one again, as do
  Escape and picking a submenu
- dragging one of them moves them all: in the tree's order, the first where it is dropped, each next one after
  the one before (into a submenu: all of them there). They can't be dropped onto one of themselves. One undo step.
  The drag shows `Name +n` by the pointer
- Up / Down move them all one place (task 139), each on its own level and in their order: one at the top or bottom
  of its level stays there and the others close up behind it. They pass toggles, sliders and submenus alike (a
  submenu with all that is in it), and a picked submenu moves the same way (task 168). One
  undo step per key press
- submenus aren't picked together; the other commands (copy, delete, ...) still act on the picked one only. Adding
  or deleting entries, undo and redo end the selection

## one order per level (task 168)
- asked for by the user 2026-12-23 ("i cant move the top folder anywhere"): a submenu can stand anywhere among the
  toggles, cyclers, takeovers and sliders of its level. Both packages' menus have the order shown (../mapping.md, menus)
- stored as ../config/basics.md, list order, says; a project from before shows the order it had: toggles, sliders,
  submenus. Before: [history](../history/ui_toggles.md)
- "Add toggle" puts the new one after the last toggle of the level, "New submenu" last; hidden and archived entries
  keep their place and are passed over by a move
- the two menu lists on Statistics are in this order too

## what a toggle changes, in grey after its name (tasks 097, 099, 102)
- a toggles tree row reads `toggle icon · name · details`: the toggle's icon (switch, ring for a cycler, slider),
  its label, then in grey what it changes, each as `type-icon name`: the mesh icon (wire cube) and the mesh it shows
  or hides, the shape key diamond and the key it moves as `mesh.key` (`Body.Smile`), the material icon (a ball with
  a shine, `Icon::Material`) and the material it puts in a slot. One per action, the same one once; a cycler's from
  its options' actions; a slider shows its key. An action not set up yet adds nothing. No "n actions" count
- (task 102) the details of every row start in one column, in every submenu: right after the longest entry name
  with its indent (`toggles::detail_column`), so the icons line up and the names start together. The column goes
  no further right than leaves the details 45% of the tree's width (`widgets::tree_detail_column`); a name that
  would run into it is cut with `…`. Widening the side list (task 100) shows more
- what doesn't fit after the column is left out with `+n` after the last one shown, the last one cut with `…`; the
  whole name and list on hover. Screen readers get them as the row's description: `Hair (mesh), Body.Smile (shape
  key)` (`toggles::details`, `widgets::Detail`)

## each toggle's Starts in the tree (task 106)
- every toggle row of the toggles tree ends in its start checkbox (ticked: on when the avatar loads; the same value
  as Starts in its settings; task 111 made it a checkbox, was `[ Off | On ]`), under a **Default** heading
  in the top menu's row, every box at the same x; a cycler (its start is an option) and a slider have none. The tree keeps
  that width on the right (`toggles::starts_width`); the name and details fit in the rest. A box has no visible
  label (so all of them paint together) and is read out as "<toggle> starts on"
- (task 150) the boxes follow the exclusive groups and takeovers, see the last section
- a click flips one toggle; pressing a box and dragging up or down paints its new value over every row passed (the
  checkboxes' drag to paint, task 059), one undo step and one save for the whole drag

## toggles on what the model lost are archived (task 107)
- a toggle, cycler or slider whose actions act on a mesh, shape key or material that is no longer in the model, and
  on nothing else that is (the rest only on meshes that are Off), is archived: left out of the toggles tree like an
  entry on Off meshes (a submenu only archived entries make is not shown, moves pass over them), its settings kept
  in `avatar.json`. It is back, unchanged, once the model has what it acts on again (`menu_tree::item_archived`)
- an action not set up yet (no mesh or key picked) is not missing, and nothing is archived before the model is read.
  A toggle that still acts on something in the model stays, its missing names marked "(not in the model)"
- under the tree "2 entries archived ⓘ" (the hover says why and that the settings are kept), next to the count of
  entries hidden for Off meshes, which no longer counts archived ones
- the note unfolds into a list of them (task 160): a row per entry, which can be picked to change or delete it. They are
  not moved or dragged. An entry that acts on something again after a change is back in the tree, in view
- out: the outputs are unchanged (what they do with a missing name is as before); other parts keep their own
  "no longer in the model" handling

## the list works like the menu in game (task 150)
- the start boxes show what is on when the avatar loads, worked out as both packages do (doc/config/toggles.md, what
  is on), so the list is also a way to try the toggles' logic
- **exclusive groups**: ticking a toggle unticks the others in its group (their start state really changes); unticking
  leaves them. A toggle that joins a group while on stays on there and the others go off; if it is off, the first in
  the list that is on stays. One undo step. A pasted or duplicated toggle never turns off
  one that was there. An older project with several on shows the first as on; nothing is written by opening it
- **takeovers**: while one is ticked and forces a toggle, a column **Forced** appears before Default with `Off` / `On` in
  the accent colour ("Forced off by Bikini while it is on" on hover). The toggle's own box stays, faint: it is the
  state it goes back to, and pressing it changes only that, as in game. The forced state beside the own one
  was chosen over one box showing the forced state, where a press would seem to do nothing
- **the column "Exclusive groups"** between the details and Default: the toggle's groups, separated by
  commas, empty for none. As wide as its longest text, at most a third of the list, then cut with `…` (the
  whole on hover); a click picks the row. At least as wide as its heading where the names leave
  the room. In a narrow list the names come first: the details get only what the names leave, the column shrinks (its
  heading cut with `…`, whole on hover), and without room for the heading's longest word it is left out, with its
  heading
- **the headings are in the top menu's row** (task 159; was a line of their own above it, and the row said "top menu"
  at its right end): `[folder] name (n)   Exclusive groups  Forced  Default`, each over its column on one line, muted,
  in the selection's text colour while the row is picked. A name that would run into them is cut with `…`. They only
  have their hint on hover: a click, a drop or a right-click there is the row's. The row scrolls with the list, as the
  headings' line did. Screen readers get "top menu" as the row's description
- until it is dragged the list is wider than the other pages' (55% of the page in view, 240 to 420 px), for the columns; a
  double-click on its handle goes back to that
- the picked toggle's box: under Exclusive groups `Turns off: Shirt, Pants` (every toggle in the list that shares a
  group, each once), under Starts what a takeover forces it to
- Shape keys' box for a key's toggle, Hidden / Visible in Meshes & variants and a variant's start states follow the
  groups the same way

## entries that do nothing are marked (task 160)
- an entry with an action on a mesh, shape key, material slot or material the model doesn't have gets a warning triangle
  left of its icon, right after the edit, without a build (../config/toggles.md, actions on what the model doesn't have).
  The hover says whether its other actions still work. The same for what the last build says of two toggles on one thing
- a closed submenu and the closed list of archived entries show a triangle when a marked entry is in them
- how it is counted and jumped to: shell.md, warnings are marked where they are fixed
