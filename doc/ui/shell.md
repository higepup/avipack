# Shell and layout
Part of the UI docs ([index](../ui.md)): language, design decisions, the TUI look, start screen, top bar and project menu, the project folder, tabs, setup list, list / detail lists, the resizable side list, sortable tables, drag to paint, "Read files" buttons, the avatar setup editors in general and the platform targets.

Earlier: the project file of task 085, replaced by the project folder: [history](../history/ui_shell.md).

## language
- every visible string comes from a translation file (Fluent `.ftl`, `locales/<lang>/`), never a literal in code; this includes warnings, errors and the names of derived things the app explains
- the language can be switched in the settings without restarting; English is the only language for now and the fallback for missing strings
- layouts must allow longer text (other languages can be 30-50% longer) and non-Latin scripts (CJK fonts)

## design decisions
Mockups: [mockups/](../mockups/README.md) (`doc/mockups/index.html`, TUI look only; brought in line with what 037 built
on 2026-11-29: the collider editor, Build, Settings and the Painter / reset dialogs). Built into the app in task 037; what was
built and where it differs from the mockups is under "the app as built from the mockups (task 037)" below and in the other area files. Decided:
- **layout**: no project column; projects on a start screen (cards) and in a project menu in the top bar. The open
  project has four tabs: Inputs, Avatar setup, Statistics, Build. No Next / Back buttons; only real actions (e.g. "Read
  files again"). Avatar setup lists its parts (Meshes, Shape keys, Toggles, Variants, PhysBones, Textures; under
  Resonite its pages) down the left, so longer translated names fit
- **platforms**: "Make for" with VRChat and Resonite chips in the top bar (clickable, off = outlined and struck
  through). No platform logos: neither VRChat nor Resonite clearly allows their use in a third-party app (Resonite
  calls its icon files protected property); revisit only with written permission
- **platform-specific settings** sit in their own column (or box) per platform, after the shared ones. Shape keys:
  key, purpose, a VRChat | Resonite switch, then a VRChat column and a Resonite column with what only that platform
  uses (saved, hide faces / slider step, face tracking expression); a platform that doesn't apply is greyed out in
  the switch. The viseme / eyelid is part of the purpose (both platforms use it, task 040)
- **warnings**: a tab or list entry shows a badge only for warnings that can be fixed there, counted where the fix
  is (an unused texture counts under Textures, not Inputs), and each one is marked there (below, warnings are marked
  where they are fixed). Messages fold into a drawer at the bottom with counts per
  kind. The bottom bar only shows while a step runs: its title, which file of how many it is at ("3/12", when it goes
  through files: checking inputs, models, Painter projects, texture files), a bar across the rest of the line with
  what it is doing (the current file), Cancel at the right; no "done" or "saved" text
- **less text**: no page headings that repeat the tab, no welcome text; explanations are ⓘ info circles with the
  text on hover. Statuses that are results stay visible ("√ read")
- **look**: "compact": neutral greys (no blue tint), purple accent `#a259f0`, 12.5 px text, small spacing, 3 px
  corners, sections split by lines (no raised islands). The friendly (large, round) and combined (compact with
  islands) looks are dropped. **Decided (2026-11-29): the app uses the TUI look**, built on compact's colours and
  spacing (mockup `look=tui`): monospace, boxed sections with the title in a plain gap of the top line, `[ … ]`
  buttons and dropdowns, larger square checkboxes filled inside when on, inverse video for the current tab / choice,
  square sliders with a plain fill. Where the TUI look and the control notes below differ (round checkboxes,
  outline-free fields), the TUI look wins. It is only a look: a real terminal app is not planned (no gain where
  the app is slow, Blender, Painter, and it would lose thumbnails and file drops)
- a slider being typed into keeps its size and padding; only its inside becomes a text field. A slider without a
  label inside centres its value; with one, label left and value right. TUI dropdowns: `[ name    ▾ ]`
- **controls** like Blender: flat filled fields without outlines; checkboxes are filled circles (grey off, accent
  on); a choice of one among a few is a row of joined buttons; the VRChat | Resonite switch looks the same but each
  half switches on its own; sliders fill with the accent, can be dragged and clicked to type (egui `DragValue`)
- labels sit next to their values (no stretched rows); tables are only as wide as their content
- texture previews: checkerboard while loading and behind transparency
- the setup list indents its entries under their group headings (Avatar, Resonite)
- "Start over" moves to the project menu (top left) as "Reset avatar setup…": puts every setting back to what the app
  guessed from the files
- an "Advanced" section holds what most people don't need (now: also writing the FBX and PNG files next to the
  packages)

## hints (task 146)
A hint is any text shown on hover: an ⓘ, a button's or a name's hover text. All go through one helper,
`HintExt::on_hover_hint` / `on_disabled_hover_hint` (`widgets/hint.rs`; `widgets::tip` for an ⓘ), never egui's
`on_hover_text`, so they look the same.

- one or two short sentences (about two lines, 130 letters) stay one paragraph
- anything longer is structured: first a line saying what the thing does, then a blank line and short paragraphs, or
  a list where the text names options, cases or conditions, an option per line starting with its name. No sentence
  that only repeats the label; plain words
- the markup, nothing else: a blank line starts a paragraph, a line starting with `- ` is a list item, `Name: ` at an
  item's start (up to 40 letters) is drawn in the accent colour. Every line break of the text is kept
- in a `.ftl` file: the text starts on the line after `key =`, indented by four spaces. A line can't start with `[`,
  `*`, `.` or `}` (Fluent's own signs). The 3D previews' hints end with the shared `{ -preview-controls }`
- a list made in code (matched bones, renamed names): `widgets::hint_list(intro, items)`
- drawn 420 px wide at most (`Metrics::hint_width`), the bullet painted, wrapped lines under the item's text; a hint
  too tall for the window gets wider, then smaller text, so all of it stays visible
- screen readers get the lines without the markup (`widgets::plain_hint`), as the ⓘ's name or the widget's description
- a test (`long_hints_are_structured`, i18n) fails for a long hint in one paragraph; it finds hints by `hint`, `tip`
  or `help` in the key, so name them that way

## the avatar setup editors (tasks 025, 034)
- targets: Unity (VRChat) and Resonite, as two switches at the top of the project (at least one on); a target that is off hides its editors, result views and warnings everywhere
- toggles: per toggle / slider the platforms it is built for (doc/config/targets_variants.md)

Targets (task 034, moved in 037): the target switches are the "Make for" chips in the top bar (`views/top_bar.rs`);
the last one that is on can't be turned off (and the Base's "Made for" in Meshes & variants is the same switch). Chosen before the first derive, they are saved in an
`avatar.json` that holds nothing but the targets; such a file counts as no config yet, so the first derive still
fills it from the default rules (keeping the targets). Unity off: the Unity project input is hidden but kept (not
read, its `inputs.json` record unchanged, so it comes back when Unity is turned on; switching Unity with a Unity
project given marks the inputs as changed), a Unity project dropped meanwhile is refused; the editors hide UV tile
discard and saved parameters (visemes and eyelids stay: Resonite uses them too, task 040).
Resonite off: no Resonite group in the setup list, no slider step, no face tracking purpose (a key that has it keeps
it), no plane-collider note. Per toggle / slider a "Made for"
VRChat | Resonite switch with one part per target (greyed out where the user sets up that platform's toggles) and a
note where it is left out; variants offer only the targets that are on and mark start states of toggles not built
for them. Statistics and the result views (026) follow the same rule (`OpenProject::targets`)
- show the config that the user can edit
- the meshes picked for export, with a checkbox per mesh to exclude it
- texture output: max size (default 2048) and format, per texture or for all (task 080, Texture size / format)
- per slider: the step size used for the resonite cycling value (default 0.1 over 0-1, see mapping.md)
- Resonite: buttons per context menu (`resonite.menuPageSize`, default 8, a slider 3-16 in the Resonite part; the back button counts, see mapping.md)

The editors (task 025, `crates/app/src/views/config/`):
- shown once the inputs were read. A project without `avatar.json` gets it from the default rules (doc/config/default_rules.md) right
  after its first derive (and the Avatar setup tab opens); reading the inputs again never changes the config.
  "Reset avatar setup…" in the project menu (asks once more) replaces it with the default rules' guess. What the rules point out is listed with the warnings (not stored)
- every change is saved to `avatar.json` at once (no save button)
- an `avatar.json` that can't be read (a broken hand edit) is never overwritten: the editors are off and the error
  is shown, with a button that replaces it with the default rules' guess
- one part per entry of the setup list (task 037 layout, see the design decisions above): Meshes & variants, Shape keys, Toggles,
  PhysBones, Textures, and Resonite's pages under Resonite
- choices come from the derived data. A name in the config the inputs no longer have stays selected and is shown
  as "not in the model"; settings for meshes / keys / materials that are gone are listed with a remove button
- renaming a toggle or collider carries its references along (variant start states, chain colliders); editing a
  chain marks it as the user's (`origin: user`)
- groups start closed (task 033): the shape key groups (mesh and section) and a chain's bones past the first few.
  Opening hundreds of rows at once made the first try slow; a shape key filter opens the groups with matches
- unique names (toggle labels, variants, copies, colliders) are checked in place, an error line under the field; the
  file is still saved

## the app as built from the mockups (task 037)
Code: `crates/app/src` (doc/architecture.md, UI). Every mockup screen has its counterpart; the UI tests drive them and
can render them (`AVIPACK_UI_SNAPSHOTS`).
- **look**: the TUI look in `theme.rs` (colours of the mockup's `.app.tui`, one monospace size, square corners, hard
  menu shadows) and `widgets.rs`, which draws the controls by hand: `[ … ]` buttons, the filled main button, square
  checkboxes, joined choices `[ a │ b ]` (also the VRChat | Resonite switch, each part on its own: on in inverse
  video, off plain, a part that doesn't apply greyed and struck through with the reason on hover and never filled,
  since it is not made for that platform whatever its own flag holds; the flag is kept for when it applies again.
  Fixed 2026-12-01: a greyed part whose flag was on was drawn in a dim filled box, which read as "on" for a Quest
  variant's Resonite), `[ name ▾ ]`
  dropdowns with a boxed menu (a search field above 12 entries: fuzzy since task 084, the letters typed in that order
  but not necessarily side by side, words typed apart in any order, case ignored, best matches first, no group
  headings while searching; the Shape keys filter matches the same way; group headings, notes such as which key already has a
  viseme, greyed entries with the reason on hover; keyboard, added 2026-12-16: Up / Down on the focused field opens
  the menu, in the open menu Up / Down move an outlined marked row that starts on the current value, skips greyed rows
  and headings and wraps around, Home / End without a search field, Enter picks, Escape closes, and after Enter or
  Escape the field keeps the focus; a mouse pick leaves it, so keys such as the Toggles tree's Delete go on working), the slider (drag, or click to type; it keeps its size while typed
  in), sections with the title in their top line, ⓘ tips, tags, badges, chips. The bundled font (Hack) has no ✓, ✕,
  ＋ or ⓘ: the app writes `√` and `+`, and draws ✕ and ⓘ. A light variant of the colours exists for a light OS theme
- **start screen**: a "New avatar" card (a project named "New avatar", renamed from the project menu) and one card
  per project: name, model file and number of texture inputs, when it was last read, its platforms. Dropping a model
  file on the start screen starts a project named after the file. A project whose folder is gone: "Not found" and
  where it was, with Locate… and Remove (task 125, below)
- **top bar** (since task 138 also the window's title bar, below): app name, the project menu (Rename…, Reset avatar setup…, the project folder's entries (task 125,
  below), Close project, Delete project…; Rename, Reset and Delete with a dialog), the "Make for" chips, Settings (a window). Renaming the project also renames the avatar
  (`config.name`: Unity folder, package names), so there is no separate avatar name field any more
- **tabs**: Inputs, Avatar setup (badge), Statistics (was Validation, renamed 2026-12-19 with a bar-chart icon,
  `Icon::Chart`; task 112), Build, current in inverse video. A project that has a setup
  opens on Avatar setup, a new one on Inputs; the first read switches to Avatar setup
- **setup list**: Avatar (Meshes & variants, Shape keys, Toggles, PhysBones, Textures) and, for a project made
  for Resonite, Resonite (its pages Avatar, Assets, Avatar Standards, task 091, and last "In-world avatar", the live
  link, task 121), every entry as far in as the others (task 155); badges count the rows with a warning (not notes, the last build's included) where they
  are fixed (`views/config/marks.rs`, `home`: assignment and repack warnings under Textures, viseme / UV discard ones
  under Shape keys, PhysBone rules under PhysBones, decimation and copy export warnings under Meshes & variants, the
  Resonite writer's as in task 091); the Avatar setup tab's badge is their sum
- **lists** (list / detail split: variants, toggles, PhysBone chains and colliders; 2026-12-01): a row's name is
  never cut. The name takes the space it needs (wrapping onto a second line when it is wider than the row) and the
  dim note on the right ("under Head", "2 actions", a triangle count) gets what is left, elided with `…`, or is left
  out when less than four characters fit; then the row shows "name · note" on hover, and screen readers always get
  the note as the row's description (`widgets::list_row_layout`). Before, the note was drawn at full width and the
  name clipped under it ("Breast.R" read as "Breast.F" next to "under Breast-root"). The list is 240 px wide (was
  210) so the usual "under <bone>" notes fit whole.
  The picked row is in inverse video and nothing else (task 139: no `▸` before it, also not in dropdowns and
  menus), so a name never moves when it is picked.
  Entries can be put in the user's own order with the keys (task 139; the `[ ▴ ] [ ▾ ]` buttons under the lists are
  gone): Up / Down, also with Alt, move the picked entry one place (`config::move_keys`); several toggles picked
  together move together ([toggles.md](toggles.md)). They are the list's only while nothing else has the keyboard,
  or the picked row has it: a text field, a dropdown, a slider, a preview, an open menu or dialog keep them, and with
  another row or button focused they move the focus as in egui. The moved row stays picked, in view, and keeps the
  keyboard (`config::keep_arrows`: egui's ids go by position, so the focus is handed on to it). Reordered:
  toggles, variants (the Base stays first; the Statistics tab's variant boxes and a variant's toggle start states follow the
  order), PhysBone chains and colliders (each its own order). Not
  reordered: shape keys and meshes (model order, grouped by mesh / section), texture materials (model order), mesh
  copies (made by the variants editor, not listed). The order is display only, but for the toggles', which is the
  menu's in both packages (doc/config/basics.md, list order)
- **not shown any more** (037): "done" / "saved" / "cancelled" status messages (kept in `AppState::status`, not drawn), the
  welcome text, the separate mesh copies editor (copies are made by the variants editor)

## title bar (task 138)
Asked for by the user (2026-12-22): "move the very top row of the app, into the top app bar". The top bar is the
window's title bar, on the start screen too; there is no title strip of the system above it (`window_frame.rs`).
- **Windows, Linux**: an undecorated window. Minimize, maximize / restore and close are at the bar's right end, drawn
  as lines, 40 px wide and as high as the bar (hover: accent, close: error colour), with their names on hover and for
  screen readers. Close makes the same request as the system's own (Alt+F4, the taskbar)
- **macOS**: the system's three buttons stay, over the bar's left end (72 px left free, none in full screen); the
  system resizes the window
- **move**: drag the bar's empty space or a text in it; double click maximizes / restores. A press that starts on a
  control, also a greyed one, never moves the window (`set_held`: the project menu to the chips, and everything from
  the update button or Settings to the right)
- **resize**: strips of 5 px along every edge; the last 12 px to a corner resize both ways. None while maximized or in
  full screen. They lie over the content, so nothing loses more than those 5 px; scroll bars are further in
- **dialogs** cover the bar, but moving, the window buttons and resizing go on working (drawn over them)
- **narrow window**: the bar leaves texts out so the window buttons and 48 px to drag by always stay, in this order:
  the project's name cut to 160 px, "Settings" (icon only), "Make for" and its ⓘ, the update's text (icon only), the
  app's name; then the project's name is cut further (its full name is on hover)
- the window keeps its title for the taskbar. The app does not save the window's size or position: it opens maximized
- not offered: the system menu on a right click on the bar (Alt+Space opens it) and Windows 11's snap layouts when the
  pointer rests on maximize (Win+Z opens them)

Checked live on Windows 11 (2026-12-22): the three buttons, and that the maximized window leaves the taskbar free.
Live check list for a person, after changes here (Windows; Linux on X11 and Wayland, macOS when there is one):
1. drag the window by the empty space and by the app's name; drag a maximized window down: it restores under the pointer
2. double click the empty space: maximizes, again: restores
3. resize on each of the 4 edges and 4 corners: right pointer shape, the window follows; maximized: no resizing
4. snap: drag to the left, right and top edge of the screen, Win+arrow keys
5. minimize and restore from the taskbar; close with the button, with Alt+F4 and from the taskbar
6. drag to a second monitor with other scaling: sharp, same size of the bar, buttons and edges still where they show;
   maximize there: the taskbar stays free
7. click the scroll bar at the right and the drawer's "Show" at the bottom right: they work next to the edges
8. macOS: the three buttons don't touch the app's name; full screen leaves no gap for them

## the project folder (task 125)
A project is a folder `<name>.avipack`, by default next to the model (doc/storage.md, project folder).
- **project menu**: "Move next to the model…" (greyed with the reason when there is no model or the folder is there
  already), "Move project folder…" (a folder picker; the project folder goes inside the picked folder), "Show
  project folder" (the folder's name as the note; opens it). Both moves ask first ("Move the project folder?", Move /
  Cancel). Rename renames the folder; a name whose folder is taken is refused in the status line
- **start screen**: "Open project…" under the cards (a file picker for `project.json` in a project folder, or an old
  `.avipack.json`); dropping a project folder, its `project.json` or an old project file opens it (never an input).
  A card whose folder is not found shows "Not found" (hover: where it was) with "Locate…" (pick its `project.json`)
  and "Remove"
- **dialogs** (modal, like the project menu's): an old project with a model, when it opens: "Keep this project in a
  folder of its own?" with Next to the model / Pick a folder… / Not now; a folder the project folder can't go into
  (read-only, a texture folder input, Unity's own folders like `Assets` or `Library` in a Unity project): the reason,
  "Use <folder>" for the Unity project's root (next to `Assets`), Pick a folder… / Not now; inputs found by
  neither path: the list, "Locate…" (pick a folder to search) / Not now
- **messages**: the folder moved (info), inputs found again / none found, a project that can't be opened, a located
  folder that is another project, an old linked project file that is gone or broken
- the Delete dialog says the project folder is deleted with it, for a project folder

## the setup list is resizable and collapses to its icons (tasks 142, 155)
Asked for by the user (2026-12-22): "the left sidepanel should be draggable, and moving it to the left too much would
collapse it into buttons".
- its right edge, as tall as the page, is dragged (resize cursor, an accent line while hovered, dragged or focused; 8
  points to grab, in both forms), or moved by 16 with Left / Right while it has the focus (`setup_nav::edge`)
- 180 to 400 points wide, 232 until it is dragged; the page beside it keeps 320 points, so a small window narrows the
  list down to 180 without changing what is saved. It never collapses by itself
- held left of 110 points the list snaps to its icons, right of 130 it opens again, in the same drag too; between the
  two it stays as it is. With the keys it collapses with Left at 180 and opens with Right
- a double-click puts the usual width back; on the collapsed list it shows the names again, as wide as before
- a name the list is too narrow for is cut with `…`, whole on hover and for screen readers; a row is always one line
- collapsed, the list is 50 points wide and the page gets the rest. The same rows at the same heights: an icon per entry
  (the current one in inverse video), the group headings as lines (the group's name on hover). An entry's name is on
  hover and for screen readers
- a badge becomes a dot in the warning colour on the icon; the hover text (and the description for screen readers) says
  how many warnings can be fixed there
- the entries' icons differ: Resonite's Avatar page is the head and shoulders, the In-world avatar a chain
  (`setup_nav::icon`). A new entry needs an icon no other entry has
- kept in `settings.json` once the edge is let go (`setupNavWidth`, `setupNavCollapsed`), for every project on this
  computer; collapsing keeps the width it had

## warnings are marked where they are fixed (task 160)
- one source for a badge's number, the marks on its page and the jump: `views/config/marks.rs`. `home` names a page and
  a kind of row for every warning code (a code without one is not fixed in the setup; a test goes through all codes),
  `Marks` holds the marked places of the open project, `AppState::marks` keeps it until the project, its config, the
  last build or the language changes
- a **badge's number is the number of marked places**, so it never counts what isn't on the page. A row with several
  warnings counts once and its triangle says them all. Notes are not marked
- a marked row has a warning triangle before its name, the drawer's text on hover and as its name for screen readers
  (`Ctx::mark`, `widgets::warning_mark`). Something folded with marked rows in it (a submenu, a group of shape keys, the
  archived entries, the unused files, the Base while a variant is picked) has a triangle too, with how many
- marked are: Meshes & variants a mesh (decimation); Shape keys a key; Toggles an entry and, in its editor, the action
  (toggles.md, toggle_editor.md); PhysBones chains and colliders; Textures materials, unused sets and files
  (textures.md); Assets a slot
- a warning without a row on its page (the rig is no humanoid, a copy that isn't made, a mesh with too many keys to hide)
  is a **line over the page** with the whole text; more than six lines scroll. A texture choice saved for a material the
  model lost can be removed there with ✕
- a badge is a button, with the keyboard too: a click **goes to the next marked place**, in the page's order, and round
  again after the last (the tab's badge goes through every page). The page opens, what the row is folded in unfolds, the
  row is scrolled into view, picked where the page has a pick, and highlighted for 1.5 seconds. A long list draws the
  row it goes to wherever it is (`Rows::row_kept` with `Ctx::jumps_to`). A click on the entry's name only opens the page;
  the collapsed list's dot is no button
- warnings of the last build that the setup no longer gives are left out, here and in the drawer
  (`avipack_core::setup_check::still_true`), and what the texture assignment says is always asked for the choices of now.
  Until the next build or read stay: textures that couldn't be read, the rig, and a PhysBone of the Unity project on an
  unknown bone. Something new is told at once only for toggles (../config/toggles.md) and texture assignments
- a new page row that a warning can be about: add a `Place`, its order, and call `Ctx::mark` where the row starts

## margins (task 137)
One set, in `theme::Metrics`, used by every page:
- `page_padding` (12): around a region's content (page, side list, and left and right in the bars)
- `bar_padding` (6, was 4 before task 142): above and below a bar's content
- the title bar and the tab bar are the same height, `Metrics::bar_height()`: a control row (22) and `bar_padding` above
  and below, 34, plus the line under each. Their controls, the tabs' fill too, are as high as the row. The window
  buttons fill the bar
- `section_gap` (12): between boxes, under each other (`widgets::gap`) and side by side (list, detail, preview); half
  of it (`widgets::half_gap`) between parts inside a box or a dialog
- `section_padding`: inside a box; `grid_spacing`: between a table's cells
- a list's box starts level with the top line of the first box beside it; every box of a page is as wide as the
  widest one

## pages with a preview (tasks 137, 151)
- Meshes & variants, Toggles, Bones, Textures and Inputs (with an additional model) have their preview on the right, in
  a narrow window too, as tall as the page. Only the content on its left scrolls (`views/page.rs`,
  `page::with_preview`); the preview never moves, and the wheel over it zooms
- the usual size, the same on every page: 21 % of the page's width, 280 to 720 points. In a window 1600 wide with the
  setup list open the content then has about 1035 points, enough for every page without scrolling sideways
- the line between content and preview resizes the preview (task 151, asked for by the user): dragged (resize cursor, an
  accent line while hovered, dragged or focused; 8 points to grab, in the middle of the gap, so the margins stay), or
  moved by 16 with Left / Right while it has the focus. A double-click puts the usual size back
- a size is for that page only, in every project on this computer; a page never resized keeps the usual one. It is saved
  once the line is let go (`previewShares` in `settings.json`), as a share of the page's width, so it follows the window
- limits: the preview keeps 200 points and the content 320, whatever the saved share; on a page too small for both
  they get about half each. The 3D view keeps its angle and zoom
- content wider than its part (the texture table, the bone settings) scrolls sideways, with the bar always shown then
- the switches over a preview go on more lines when it is narrow
- a page without a preview scrolls as a whole (`page::scroll`); each page keeps its own scroll position

## the side list is resizable (tasks 100, 105)
- the list on the left of Meshes & variants, Toggles and PhysBones (`config::split`) has a handle on its right edge:
  dragged (resize cursor, an accent line while hovered or dragged) it makes the list wider or narrower, between
  180 points and 720 (at most 70% of the page); Left / Right move it by 16 while the handle has the focus; a
  double-click puts the usual width back. Saved in the settings once the button is let go, per project and per
  page (task 105, `sideListWidths`: project id -> page key -> width), so each project's Toggles list keeps its own
  width; a page never dragged has the usual width

## scrolling with the middle mouse button (task 164)
As browsers do on Windows, everywhere the app scrolls: pages (also sideways), the setup list, warnings over a page, the
messages drawer, open dropdowns and texture menus, the update notes. Dialogs and the lightbox have nothing else that
scrolls.

- **click** the middle button and let go: a marker (a disc with an arrow in each direction the area scrolls) stays there,
  and the area scrolls towards the pointer until the next click of any button, Escape, a turn of the wheel, the window
  losing the focus, or the area being gone. That click or Escape does nothing else
- **hold** it and move: scrolls until it is let go
- speed: nothing within 10 points of the marker, then `4 d + 0.02 d²` points per second for `d` points further out (100:
  600, 300: 3000), for each direction on its own; the same at any frame rate
- which area: the innermost under the pointer with more to show than fits, picked at the start; it stays that one
  wherever the pointer goes, also at its end
- while it scrolls the app sees no pointer: no highlights or hints on what passes by. The cursor shows the directions
- beside an open menu the click closes the menu, as any click does
- the button keeps its own use in the 3D previews (moves the view) and the curve editor (drags a point, as any
  button does). In a text field on Linux it pastes the selected text; without one it scrolls
- code: `widgets/autoscroll.rs`, an egui plugin that takes the mouse out of the input before the widgets see it. A new
  scroll area is shown with `ScrollAreaExt::show_in` / `show_both_in` (`clippy.toml` refuses egui's own `show`), a
  new widget with a use of its own for the button calls `widgets::own_middle_button`

## tables sorted by a click on a column's header (task 098)
- a left click on a sortable column's header sorts the table by it ascending, the next click descending, the next
  puts the rows back in their own order (the model's). A click on another column's header starts it at ascending.
  The sorted column's name is in the text colour with an accent `▴` / `▾` triangle in the gap after it (drawn,
  not text, so the column never changes width); the others look as before (muted). Reported as column headers
  with their sort direction. Per table, kept while the app runs, not saved (`views/config/sort.rs`)
- text is compared without case and with numbers by value (`Hair 2` before `Hair 10`); equal values keep their own
  order
- which columns: only those the table doesn't edit, so rows don't move while the user drags a slider or paints
  switches (tables: drag to paint, below)
    - Meshes & variants, the Base's and a variant's meshes: Mesh, Triangles
    - Shape keys: Shape key, within each mesh / section group (the groups stay in model order)
    - Textures, sizes per texture: Texture, Material, Source size, Memory (VRChat). A size or format picked moves its
      row once when the table is sorted by memory
- not (yet): the lists edited like a file tree (Toggles, PhysBones), which have their own order the user moves rows
  in; the results and validation tables

## tables: drag to paint the joined choices (task 059)
- **drag to paint**: in a table, pressing a part of a joined choice (`[ Full │ Decimated │ Off ]`) and dragging up or
  down sets every row the pointer passes over to that part, like painting; letting go ends it. The part first pressed
  is painted (and set at once in its own row); a plain click works as before. Done in the shared widget
  (`widgets::seg`), so every table with joined choices has it
- the rows that take part are the joined choices with the same parts whose `[` starts at the same x (one column of
  one table), in the visible part of the list. A part disabled in a row is skipped there. Rows between two frames'
  pointer positions are painted too, so a fast drag doesn't leave gaps
- one save per drag: while the button is down the config view holds the change (`AppState::hold_config`, shown but
  not written) and saves `avatar.json` when it is let go. No undo (the app has none)
- the flag switches (`seg_toggles`, VRChat | Resonite) don't paint: each part flips on its own, there is no one value
  to paint. Their parts sense drags too, so a press on them no longer scrolls the list
- **checkboxes paint too** (added 2026-12-17, asked for with Bake): pressing a checkbox flips it at once (its
  release is no second flip; a keyboard or screen reader click flips it as before), and dragging up or down sets
  every checkbox with the same label in the same column the pointer passes over to that new value (Bake, Saved,
  Hide faces...). Greyed-out boxes are skipped. Done in `widgets::checkbox` with the joined choices' paint
  (`paint_target`), so `painting` and the one save per drag apply too

## "Read files" where it is asked for (task 052)
- a message that asks to read the files (again) has the button beside it: `views::read_files_button`, "Read files"
  before the first read and "Read files again" after (`derive-run` / `derive-run-again`), disabled while they can't
  be read (a job running, no model). It starts the same derive as the Inputs tab's button
- where: the material preview's placeholders "No preview yet…" and "No faces to fill yet…", the placement preview's
  "No preview yet…" and "<file> was not read yet…", the Build tab beside "The inputs changed: read the files again
  first." / "Read the files first.", the line "Read the inputs first: …" of Avatar setup, Statistics and Build
  (`views::not_read`), and the drawer's rows whose warning says to read the inputs again
  (`messages::READ_AGAIN`: a file open in Blender or Painter, Painter skipped, a mesh gone from the model), left
  of `copy`
- not in tooltips (the offset's ⓘ, a missing name's hover): a tooltip can't hold a button; the Inputs tab's button
  is the one for those
