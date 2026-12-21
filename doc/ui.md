
# user ui
## language
- every visible string comes from a translation file (Fluent `.ftl`, `locales/<lang>/`), never a literal in code; this includes warnings, errors and the names of derived things the app explains
- the language can be switched in the settings without restarting; English is the only language for now and the fallback for missing strings
- layouts must allow longer text (other languages can be 30-50% longer) and non-Latin scripts (CJK fonts)
## user input section
- .blend or model extension file : required
    - depending on which we get we can derive more and do more.
- textures : optional
    - .spp files, texture files or directories are accepted
- unity project folder : optional
    - used to reuse existing GUIDs and settings; without it nothing is derived from unity
## config
- targets: Unity (VRChat) and Resonite, as two switches at the top of the project (at least one on); a target that is off hides its editors, result views and warnings everywhere
- toggles: per toggle / slider the platforms it is built for, and per platform a switch "set up toggles myself" that leaves them all out (doc/config.md)

Built (task 034, moved in 037): the target switches are the "Make for" chips in the top bar (`views/top_bar.rs`);
the last one that is on can't be turned off (and the Base's "Made for" in Meshes & variants is the same switch). Chosen before the first derive, they are saved in an
`avatar.json` that holds nothing but the targets; such a file counts as no config yet, so the first derive still
fills it from the default rules (keeping the targets). Unity off: the Unity project input is hidden but kept (not
read, its `inputs.json` record unchanged, so it comes back when Unity is turned on; switching Unity with a Unity
project given marks the inputs as changed), a Unity project dropped meanwhile is refused; the editors hide UV tile
discard and saved parameters (visemes and eyelids stay: Resonite uses them too, task 040).
Resonite off: no Resonite entry in the setup list, no slider step, no face tracking purpose (a key that has it keeps
it), no plane-collider note. Per toggle / slider a "Made for"
VRChat | Resonite switch with one part per target (greyed out where the user sets up that platform's toggles) and a
note where it is left out; variants offer only the targets that are on and mark start states of toggles not built
for them. Statistics and the result views (026) follow the same rule (`OpenProject::targets`)
- show the config that the user can edit
- the meshes picked for export, with a checkbox per mesh to exclude it
- texture output: max size (default 2048) and format, per texture or for all (task 080, Texture size / format)
- per slider: the step size used for the resonite cycling value (default 0.1 over 0-1, see mapping.md)
- Resonite: buttons per context menu (`resonite.menuPageSize`, default 8, a slider 3-16 in the Resonite part; the back button counts, see mapping.md)

Built (task 025, `crates/app/src/views/config/`):
- shown once the inputs were read. A project without `avatar.json` gets it from the default rules (config.md) right
  after its first derive (and the Avatar setup tab opens); reading the inputs again never changes the config.
  "Reset avatar setup…" in the project menu (asks once more) replaces it with the default rules' guess. What the rules point out is listed with the warnings (not stored)
- every change is saved to `avatar.json` at once (no save button)
- an `avatar.json` that can't be read (a broken hand edit) is never overwritten: the editors are off and the error
  is shown, with a button that replaces it with the default rules' guess
- one part per entry of the setup list (task 037 layout, see design below): Meshes & variants, Shape keys, Toggles,
  PhysBones, Textures, and Resonite under Platforms
- choices come from the derived data. A name in the config the inputs no longer have stays selected and is shown
  as "not in the model"; settings for meshes / keys / materials that are gone are listed with a remove button
- renaming a toggle or collider carries its references along (variant start states, chain colliders); editing a
  chain marks it as the user's (`origin: user`)
- groups start closed (task 033): the shape key groups (mesh and section) and a chain's bones past the first few.
  Opening hundreds of rows at once made the first try slow; a shape key filter opens the groups with matches
- unique names (toggle labels, variants, copies, colliders) are checked in place, an error line under the field; the
  file is still saved
## warnings
- the messages drawer at the bottom: closed, one line with the counts per kind (errors, warnings, notes) and the last
  status message (a warning or error: a refused file, a failed save); open (resizable), the list in its own scroll
  area, so a long list never grows the page. Only the rows in view are drawn; the translated rows are kept until the
  derived data or the language changes
- built (task 041): each row is one line (`▸`, kind, subject, the text cut off with the full text on hover, `copy` on
  the right). Clicking the row or its `▸` opens it: subject and text wrapped over as many lines as they need (`▾`
  closes it). `copy` puts the whole message on the clipboard as "Kind · Subject: text" and says "copied" until
  another row is copied. The counts in the bar are the filters: each kind (errors, warnings, notes) switches on its
  own, a filled dot while shown, a ring and a muted count while hidden; the counts always count every message. With
  every kind off the list says how many messages are hidden
- the filter is **not saved** (decided 2026-12-01): every start shows all kinds again, so a
  kind switched off once can't hide a new error later. It stays while the app runs (also across projects), like the
  drawer being open

## texture thumbnails
- a small preview wherever textures are listed: texture file inputs, the maps the automatic match uses per
  material, the maps of a user override
- decoded and shrunk off the UI thread (`avipack_core::textures::ingest::thumbnail`, also PSD and EXR, EXR clamped
  as stored), kept per path and size as egui textures; a checkerboard while loading and behind transparency, a
  crossed-out box with the error on hover when the file can't be read. After a derive each file is checked again (size, modification time) and
  decoded again when it changed
- larger 2D previews (task 074), every thumbnail: hovering shows the path and the texture up to 192 points on its
  longer side (`Metrics::texture_preview_size`) in the tooltip, next to any text the place adds (role and file in
  the Textures table). A left-click (or Enter / Space while focused) on a clickable thumbnail (Textures table,
  single maps, Unused files, Inputs tab) opens the **lightbox**: a modal over the dimmed app with the file name,
  its size in pixels (`16 × 16 px`) and role when the derived data knows it, a close button, and the texture as
  large as 90 % of the window allows (aspect kept, small ones enlarged) on the checkerboard. Escape, a click
  outside or the close button closes it. A right-click keeps opening the texture menu (task 042). The larger
  images come from the same cache, decoded off the UI thread at the next power of two of the shown size (64 to
  4096 px), so a resize or a second look decodes nothing again; the checkerboard with "Loading preview…" shows
  meanwhile

## substance painter
- before Painter opens in a derive run: a dialog says that it opens in its own window, on a copy of the project
  (never the user's file), and closes by itself; "Open Painter and continue" or "Skip the .spp files this time"
  (app_control.md, Painter session)
- settings: "Never open Substance 3D Painter" (the `.spp` files get an info warning and are not read) and "Tell me
  before Substance 3D Painter opens"
- when Painter can't start or export, the warning says how to export the textures by hand and add the folder

## dependencies
- show which versions the unitypackage is built against (Poiyomi Toon free, VRCFury, VRChat Avatars SDK) and where to get them
- if a unity project was given and its installed versions differ, show a warning
## result 
- show the user the derived data, also the results of their config, whats expected in unity(hierarchy, toggles,physbones,material assignments,texture assignments), and whats expected in resonite mostly the platform specific things
    - for meshes show vertex/face information and compare it to the original
    - unity version shows Avatar Performance Ranking estimation based on VRChat documentation
    - importance depends on wether its relevant for the user to see if the app detected everything properly, and also to see if the users input effected the generation template and derivation properly.

## design
Mockups: [mockups/](mockups/README.md) (`doc/mockups/index.html`, TUI look only; brought in line with what 037 built
on 2026-11-29: toggles' "set up toggles myself", the collider editor, Build, Settings and the Painter / reset dialogs). Built into the app in task 037; what was
built and where it differs from the mockups is under "built" at the end of this section. Decided:
- **layout**: no project column; projects on a start screen (cards) and in a project menu in the top bar. The open
  project has four tabs: Inputs, Avatar setup, Statistics, Build. No Next / Back buttons; only real actions (e.g. "Read
  files again"). Avatar setup lists its parts (Meshes, Shape keys, Toggles, Variants, PhysBones, Textures; Resonite
  under Platforms) down the left, so longer translated names fit
- **platforms**: "Make for" with VRChat and Resonite chips in the top bar (clickable, off = outlined and struck
  through). No platform logos: neither VRChat nor Resonite clearly allows their use in a third-party app (Resonite
  calls its icon files protected property); revisit only with written permission
- **platform-specific settings** sit in their own column (or box) per platform, after the shared ones. Shape keys:
  key, purpose, a VRChat | Resonite switch, then a VRChat column and a Resonite column with what only that platform
  uses (saved, hide faces / slider step, face tracking expression); a platform that doesn't apply is greyed out in
  the switch. The viseme / eyelid is part of the purpose (both platforms use it, task 040)
- **warnings**: a tab or list entry shows a badge only for warnings that can be fixed there, counted where the fix
  is (an unused texture counts under Textures, not Inputs). Messages fold into a drawer at the bottom with counts per
  kind. The bottom bar only shows while a step runs: its title, which file of how many it is at ("3/12", when it goes
  through files: checking inputs, models, Painter projects, texture files), a bar across the rest of the line with
  what it is doing (the current file), Cancel at the right; no "done" or "saved" text
- **less text**: no page headings that repeat the tab, no welcome text; explanations are ⓘ info circles with the
  text on hover. Statuses that are results stay visible ("✓ read · 4 meshes")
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
- **validation** (was "check"): every variant has its own box (the base first): every mesh and copy, the ones not in that variant
  greyed and struck through, then VRChat and Resonite side by side with that variant's numbers (VRChat: performance rank, triangles, materials, PhysBones, toggles;
  Resonite: package, triangles, menu items). A variant not made for a platform says so in that platform's columns
- the setup list indents its entries under their group headings (Avatar, Platforms)
- **meshes and variants in one tab** ("Meshes & variants"): Base is the first entry of the variant list. In Base each
  mesh is Full, Decimated (with how many triangles to keep) or Off (not part of the avatar at all); in a variant each
  mesh is Unchanged, Decimated or Removed. Triangles before / after and a total per entry; a row whose after count
  is a decimated one also shows the mesh's original count in brackets after it, muted: `1 000 (2 000)` (task 079;
  in a variant the original is the full mesh's, as a copy is made from it). No separate meshes or mesh
  copies editor: the data model stays (Base Decimated = the mesh's `decimation`, Base Off = `excludedMeshes`, a variant's
  Decimated = a mesh copy with decimation that the variant shows instead of the original, Removed = `removed`); the
  editor creates and names the copies itself
- **three switches per row** (task 083, replacing 082's one four-way choice): Base `[ On | Off ] [ Full | Decimated ]
  (keep) [ Visible | Hidden ]`, a variant `[ On | Removed ] [ Unchanged | Decimated ] (keep) [ Visible | Hidden ]`;
  columns In the avatar / In this variant, Detail, the keep slider (only while Decimated), At start. Off / Removed
  greys the other two out: they can't be changed and are not processed, but Off keeps the mesh's decimation and start
  state in the config, so On brings them back (a variant's decimated copy goes with Removed, as before). Hidden and
  Decimated go together: a decimated mesh can start hidden. Visible / Hidden writes only the start states, Full /
  Decimated only the decimation, On / Off only `excludedMeshes` / `removed`
- **Hidden** (task 082): keeps the mesh in the avatar and starts it hidden: asked for to set the
  toggles' start states from the meshes table (Visible = on, Hidden = off). No field of its own: it is the
  start state of every plain toggle with a mesh action on the mesh (the Base: `defaultOn`; a variant:
  `toggleDefaults`, an override equal to the Base's dropped), so the Toggles page shows the same. A mesh starts
  hidden when toggles act on it and all of them hide it at start. Visible starts it shown; the other switches leave
  the start states alone. A mesh no toggle acts on gets one when set Hidden: labelled after
  the mesh (made unique), showing it while on, top level, saved, both platforms; it stays when the mesh is shown
  again. A toggle that acts on several meshes changes for all of them. Cyclers are not touched (their start option
  is set on the Toggles page). A variant whose Base has the mesh Hidden shows it Hidden until set Visible
- "Start over" moves to the project menu (top left) as "Reset avatar setup…": puts every setting back to what the app
  guessed from the files
- PhysBones: each chain shows where its root bone sits (the path down from the hips, its parent highlighted; "under
  Head" in the list), so a wrongly guessed bone is easy to spot
- the Unity project input is one line (title, optional, Choose folder…); only one can be chosen
- PhysBones: Kind and Preset are one field, "Type" (hair, tail, ear, skirt, breast, other): picking a type sets the
  movement values to its defaults. The app's guess is the default; "Detect" puts the type and every value back
  to it and is greyed out while nothing differs from the guess (ⓘ explains)
- an "Advanced" section holds what most people don't need (now: also writing the FBX and PNG files next to the
  packages)
- texture match text in plain words: "Body in Example.spp · same name", "Hair_1 · similar name, check this",
  "single files · only some words match, check this" (word matching, task 046); no
  percentages. The names compared are the material's (from the model) and the texture set's (Painter texture set, or
  a file name without its role suffix: `Body_BaseColor.png` -> `Body`)
- validation, textures: per material where its textures come from and, per platform, the shader and which of its texture
  slots are filled (thumbnails); a map the shader has no slot for, or a slot with no map, is greyed and struck
  through with the reason on hover

### built (task 037)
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
- **top bar**: app name, the project menu (Rename…, Reset avatar setup…, the project folder's entries (task 125,
  below), Close project, Delete project…; Rename, Reset and Delete with a dialog), the "Make for" chips, Settings (a window). Renaming the project also renames the avatar
  (`config.name`: Unity folder, package names), so there is no separate avatar name field any more
- **tabs**: Inputs, Avatar setup (badge), Statistics (was Validation, renamed 2026-12-19 with a bar-chart icon,
  `Icon::Chart`; task 112), Build, current in inverse video. A project that has a setup
  opens on Avatar setup, a new one on Inputs; the first read switches to Avatar setup
- **inputs**: one box each for model and textures (type mark or thumbnail, what was read: `√ read · 4 meshes, 92
  bones`, `√ 5 texture sets`), the Unity project on one line; "Read files" / "Read files again" at the bottom right,
  with the "inputs changed" note next to it
- **setup list**: Avatar (Meshes & variants, Shape keys, Toggles, PhysBones, Textures) and Platforms (Resonite, with
  its pages indented under it, task 091, and last "In-world avatar", the live link, task 121); badges count warnings (not notes, the last build's included) by where they
  are fixed (`views/setup_nav.rs`, `fix_tab`: assignment and repack warnings under Textures, viseme / UV discard ones
  under Shape keys, PhysBone rules under PhysBones, decimation and copy export warnings under Meshes & variants, the
  Resonite writer's as in task 091); the Avatar setup tab's badge is their sum
- **meshes & variants** (`views/config/variants.rs`): mapping functions with unit tests (`base_mode`,
  `set_base_mode`, `variant_mode`, `set_variant_mode`, `remove_unused_copies`). A variant's Decimated makes a copy
  `<mesh>_<variant>` (decimated 0.5, off in the Base), removes the mesh in that variant and the copy in every other
  one; each variant gets its own copy. A copy no variant keeps, off in the Base and named by no toggle is deleted
  (after a mode change or a deleted variant). A new variant removes every copy that is off in the Base. Meshes that
  are Off in the Base are not listed in variants. The list shows the triangles of each entry, the tables before /
  after per mesh and a total. **Quest** (task 032, shown while Unity is a target): one checkbox "Quest (Android)
  variant" under Made for, with a tip. Turning it on runs `set_quest` (`quest::apply_preset`: Decimated copies of
  every kept mesh, ~10 000 triangles in all, which the mesh table then shows and the user can change), and Made
  for's Resonite part is greyed out with "A Quest variant is made for VRChat only"; turning it off only clears the
  flag (the copies stay)
- **shape keys**: one table grouped by mesh and section, columns VRChat / Resonite only for targets that are on;
  clicking a key's name shows its label, menu, start and values under the table (a key that becomes a toggle or a
  slider is picked automatically). Picking Toggle makes an ordinary toggle (2026-12-16; doc/config.md, shape key
  purposes), the same one the Toggles page lists and edits: its row here edits the toggle's Made for, Saved and
  Hide faces, the box under the table its label (must be unique), menu (free text), start and off / on values,
  with a tip that it is also on the Toggles page. A key moved only by toggles that do more (or by none) shows which
  ones in that box instead. Picking another purpose deletes the toggle that only moved the key. A slider's label
  hint is the key's name
- **a toggle's off / on values** (here and in a shape key action on the Toggles page, decided 2026-12-17):
  picking a key in an action takes the values from its name ("… off": off 1, on 0), and moving one value moves the
  other to its opposite (0 for a value above 0, 1 for 0; `widgets::off_on_sliders`) while the other still is the
  opposite of the old value, so a value the user set apart stays
- **toggles**: the "set up toggles myself" switches stay above the list (not in the mockups); the list is the
  menu as a tree since task 057 (see "built (task 057)" below)
- **lists** (list / detail split: variants, toggles, PhysBone chains and colliders; 2026-12-01): a row's name is
  never cut. The name takes the space it needs (wrapping onto a second line when it is wider than the row) and the
  dim note on the right ("under Head", "2 actions", a triangle count) gets what is left, elided with `…`, or is left
  out when less than four characters fit; then the row shows "name · note" on hover, and screen readers always get
  the note as the row's description (`widgets::list_row_layout`). Before, the note was drawn at full width and the
  name clipped under it ("Breast.R" read as "Breast.F" next to "under Breast-root"). The list is 240 px wide (was
  210) so the usual "under <bone>" notes fit whole.
  Entries can be put in the user's own order: `[ ▴ ] [ ▾ ]` under the list move the picked entry (greyed at the
  edges; hover says the shortcut), and Alt+↑ / Alt+↓ do the same while no text field has the keyboard. Rows keep
  their keyboard focus when they move (ids follow the entry); plain ↑ / ↓ move the focus between rows as in egui.
  Buttons rather than drag and drop: they fit the TUI look and work from the keyboard and screen readers. Reordered:
  toggles, variants (the Base stays first; the Statistics tab's variant boxes and a variant's toggle start states follow the
  order), PhysBone chains and colliders (each its own order, one pair of buttons for the picked entry). Not
  reordered: shape keys and meshes (model order, grouped by mesh / section), texture materials (model order), mesh
  copies (made by the variants editor, not listed). The order is display only (doc/config.md, list order)
- **toggle label from its action** (task 047): a new toggle is labelled "Toggle" ("Toggle 2", ... when taken,
  `unique_name`). While its label is still such a default label, picking an action's target names the toggle after
  it: the mesh of a "Show / hide mesh" action, the key of a "Set shape key" action (not its mesh, not a material
  swap). This happens whenever the label is still a default one, not only for the first action; once named (or
  once the user typed anything into the label) it is never rewritten. A name another toggle has is numbered
  (`Hair 2`). The new action that "Add action" fills with the first mesh is not a pick. The default label is the
  current language's `config-toggle-default-label`, so a default label from another language counts as typed.
  Sliders in Shape keys have no default label (an empty label shows the key's name as hint), and a toggle made
  there is named after its key at once, so this only applies to toggles added in the Toggles part (`views/config/toggles.rs`, `is_default_label`, `label_from_target`)
- **PhysBones**: the guess Detect goes back to is the default rules' chain on the same root bone (so a chain taken
  from the Unity project goes back to its Unity values), else the type the bone name suggests with its preset;
  Detect also puts the chain's origin back. Colliders are edited in the same list (name, bone, shape, size,
  offset as X / Y / Z sliders). With Resonite a target the chain has a "Resonite" row under Type with the
  checkbox "One chain per child" (ⓘ: each bone directly under the root that has bones under it gets its own dynamic bone chain, cheaper;
  VRChat keeps one PhysBone; task 076); a Unity-only project does not show it
- **textures**: a material's "Chosen" starts from the set that was found; "Single maps (n)…" opens its maps editor in
  the table. Unused files are the loose texture files no material uses (with "Use for…" when their role is known),
  in a box that opens with its `▸` (task 073).
  VRChat max size: 512 / 1024 / 2048 / 4096 as joined choices plus a dropdown with every Unity size (moved into
  Texture size / format by task 080, below)

### built (task 125): the project folder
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
  (read-only, an input folder, inside a Unity project): the reason, "Use <folder>" for the Unity project's parent,
  Pick a folder… / Not now; inputs found by neither path: the list, "Locate…" (pick a folder to search) / Not now
- **messages**: the folder moved (info), inputs found again / none found, a project that can't be opened, a located
  folder that is another project, an old linked project file that is gone or broken
- the Delete dialog says the project folder is deleted with it, for a project folder

### built (task 085): the project file (replaced by the project folder in task 125: these items are gone)
Asked for by the user: the avatar's settings should be findable, and keepable in their own project folder (git) or
sendable (doc/storage.md, project file).
- **project menu**: "Save project file…" (a save dialog starting in the model's folder, named
  `<project>.avipack.json`; once saved, "Save project file as…" starting at the file), then while the project is kept
  in a file "Show project file" (the file's name as the note; opens its folder) and "Stop saving the project file",
  and always "Show <app>'s files for this project" (opens `projects/<id>/` in the app folders). The menu's hover
  says so
- **start screen**: "Open project file…" under the cards; dropping a project file anywhere on the window does the
  same (it never becomes an input)
- **messages**: a project file that is gone, can't be read (not written until fixed), can't be opened, or names
  inputs that are not on this computer shows in the status line (the missing inputs are also marked on the Inputs
  tab as before)
- the Delete dialog says the project file stays, when there is one

### built (task 080): Texture size / format
- a section of the Textures page under the unused files (`views/config/texture_sizes.rs`), for every target (it was
  "Max size" for Unity only): "Max size for all" (512 / 1024 / 2048 / 4096 joined, a dropdown with every size) and
  "Format for all" (Compressed / High quality / Uncompressed; High quality only when VRChat is a target), then a table
  of the textures the avatar uses: the files the repacking writes (`textures::size::used`, the same plan the output
  and the estimate use), not the input files, so a packed map is one row and a texture used by several materials is
  one row. A texture only materials of Off meshes use is not listed (the hidden-entries note counts it)
- per row: a small thumbnail of its first source, a checkbox with the file name, the materials using it, the source
  size, the max size (a dropdown: "For all (2048 px)" then every size), the size it is written at (accent colour when
  it is scaled down), the format (dropdown: "For all (Compressed)" then the formats) and, with VRChat a target, its
  memory in VRChat (PC) as the performance rank counts it ("≈0.17 MB"). "For all" removes the row's own value
- mass edit: "Select all" and the row checkboxes select rows; with a selection, "n selected:", "Set the size…" and
  "Set the format…" (the same entries, applied to every selected row at once, "For all" resets them) and "Clear the
  selection". The selection is the view's (by file name), not saved; rows that disappear leave it
- under the table "3 textures · ≈0.67 MB in VRChat (PC)": the rows' memory, without Poiyomi's own textures (they
  are in the Statistics tab's number). The Statistics tab's VRChat box shows the texture memory on its own row ("Texture memory"),
  so the effect of an edit is seen there too
- the previews (material, whole avatar, Meshes & variants, Inputs placement) load a base colour no larger than its
  file's max size (Unity's file when both targets have one; at most 1024 as before), so a texture set to 256 px
  looks as blurry as it will

### built (task 042): textures by right-click
- **right-click menus** (`views/config/texture_menu.rs`): a texture is assigned by right-clicking it. Targets: a
  material's name (mode Automatic / No textures, its texture sets, the loose files, "Set a single map…"), a
  material's map thumbnails in the table and in its single maps ("<file> for <material> as" the roles, "Another
  material…", "Another file as <role>…"), the set named by an automatic match ("Use set <set> for" the materials),
  the unused files' thumbnails and names, and on the Inputs tab each texture input (an image: the file; a `.spp`:
  its texture sets; a folder: the sets and loose files read from it; only once the inputs are read). The menu asks
  for what is missing one step at a time (material, then role, or role, then file) in the same popup, with
  "◂ Back"; it is measured again on each step. Rows are the dropdown's rows (`widgets::menu_row`): the current
  choice in inverse video (a file's own role, the role a map is shown for, the material's mode or set), notes on the
  right (the file each role of the material uses now, a material's current set)
- **keyboard and screen readers**: every target is focusable (outlined while focused); the menu key or Shift+F10
  opens the menu under the target with the focus on the current choice (else the first row); ↑ / ↓ / Tab move,
  Enter picks, Escape closes, and the focus goes back to the target. Targets carry "Right-click (or Shift+F10) to
  assign" on hover and as their accessibility description; a menu row's note is its description
- **one write path**: a pick writes what the controls write, through the same functions (`textures::choose_mode`,
  `use_set`, `use_map`): a set or a map on a material that is not Chosen first makes it Chosen as the choice does
  (starting from the set that was found), then sets the set / adds the map. "Use for…" on an unused file goes the
  same way (it used to leave the set empty). A map set from a menu opens that material's single maps, so the
  controls show it at once. The UI tests compare the saved config with what the dropdowns save
- **every loaded texture in the source dropdown** (fixed 2026-12-01): a Chosen material's source dropdown listed only
  texture sets, so loose files the ingest could not group (no role suffix it knows, e.g. `body_2D_View.png`,
  `Mane_..._BaseMap_sRGB.png`) were only reachable from a single map's file dropdown. The dropdown (and the material's
  right-click menu) now ends with "Single files": every loose file with the role its name suggests ("use unknown"
  when none). A file is not a set, so picking one adds it as a single map (its role, base colour when unknown) and
  opens the single maps to change the role; the grouping itself is unchanged (generation.md, image gathering)
- **validation**: per variant the meshes (Off ones left out), and per platform: VRChat rank (PC; "Rank (Quest)" with
  the mobile limits for a Quest variant), triangles, material
  slots, PhysBone components (as the rank counts them: copies that are off count too), toggles built for it;
  Resonite package name and triangles (platform-specific removals of left-out toggles counted). The rank (task 020,
  generation.md, performance rank) is coloured by how good it is, followed by "set by <stat> (<value>)" for the
  stats that set it; its ⓘ lists every stat with its value and rank, `≈` before estimated values. Resonite menu
  items are the toggles and sliders the package gets (`resonite::toggles::menu_items`, the writer's own rule, task
  023). Textures: the
  source in plain words and per shader every slot (filled with a thumbnail of its source map, empty ones struck
  through), plus the maps the shader has no slot for
- **build**: see "built (task 026)" below
- **not shown any more** (037): "done" / "saved" / "cancelled" status messages (kept in `AppState::status`, not drawn), the
  welcome text, the separate mesh copies editor (copies are made by the variants editor)

### built (task 026)
- **Build tab** (`views/build.rs`): the output folder (the one picked for the project, kept in `settings.json`,
  else the model's folder, see storage.md, outputs) with "Choose folder…" and "Open folder"; the files a build writes
  (`generate::outputs`; loose PNGs as one line with their count), each one already in the folder marked "replaced";
  "Build packages", greyed with the reason while a step runs, the inputs changed since the last read, no folder
  is chosen, the folder is in an input folder or a file would replace an input file (`AppState::output_conflict`).
  When files would be replaced a dialog lists them first ("Replace and build" / Cancel). The build runs
  as a job (progress, Cancel); its result: "Last build · 2026-12-01 14:05" (when it finished, local date and time to
  the minute, `build::local_date_time`; the Fluent string orders them), every file written with its size, the total,
  "Open folder", and how many warnings it gave. The build's warnings are listed first in the messages drawer. The
  last build is kept for the session only (`OpenProject::last_build`, not in a project file)
- **Statistics** (`views/results.rs`, below the variant boxes, worked out once per revision and config):
    - Meshes: every mesh and copy with vertices and triangles in the model and as the last build exported them
      ("not built yet" before one). Meshes that are Off are not listed in the table (decided 2026-12-17: they are
      not in the avatar): a fold-out under it, "▸ n meshes that are Off", closed at first (not saved), lists them
      struck through and marked off
    - VRChat · Unity package: the Base prefab's hierarchy (root with the descriptor, the `Toggles` object with
      the number of VRCFury toggles, the armature with its bone count, the bones that carry a PhysBone or collider, every mesh and copy
      with its materials and the toggles that switch it), and the toggles with their menu path and start state
    - Resonite · base package: the context menu items (menu path, start state, slider step, exclusive group;
      `resonite::toggles::resolve`, the writer's own rule), the dynamic bone chains with how many bones swing (a chain split per
      child: one line per child, task 076), and
      each material's shader
    - Dependencies (Unity on): Poiyomi Toon, VRCFury, the VRChat Avatars and Base SDK with the versions the package
      is built for (`unity::project::BUILT_AGAINST`), the version in the Unity project with same / older / newer /
      missing (or "no Unity project given"), and a link where to get each; the reader's mismatch warnings stay in
      the messages
    - the Resonite menu items in the variant boxes come from the writer (023); the performance rank uses the
      exported triangle counts once a build ran

### built (task 043)
- **inputs**: an "Additional models" box between the model and the textures (optional, ⓘ explains both modes and
  the renaming). Per file: the type mark, the name, what was read (`√ read · 2 meshes, 2 bones added`, the model's
  own row counts the main model only) and `· n names changed` in the warning colour with the old -> new names on
  hover, the remove `✕`; under it the mode as joined choices `[ Follows the armature │ Attached to a bone ]` and,
  when attached, `Bone [ Automatic (Head) ▾ ]` over the main armature's bones (not the added ones; a bone that is gone
  is shown in the warning colour). "Add models…" opens the file dialog (several files at once). Changing a mode or
  bone marks the inputs as changed ("Read files again"; it needs no Blender run), also when the project is opened
  again
- **meshes & variants**: a mesh from an additional model has its file name next to it (muted), with "From the
  additional model … , where it is called …" on hover when it was renamed
- the warnings of the merge go to the drawer; they have no badge (they are fixed in the Inputs tab, which has none)

### built (task 044)
- **inputs, additional models**: the read line counts the shared bones too (`√ read · 1 mesh, 30 bones matched, 2
  bones added`); when some were matched through the humanoid rig, a muted `· n through the humanoid rig` follows, with
  the file -> model bone pairs on hover (`J_Bip_C_Hips → Hips`). Those pairs are not "names changed" (that stays for
  clashes). What could not be matched stays as before (`bones added`); a humanoid bone without a partner is also a
  warning in the drawer (`warn-additional-bones-unmatched`), the pairs an info (`warn-additional-bones-humanoid`). The
  ⓘ of the section says bones are found by name, else through the humanoid rig

### built (task 045)
- **inputs**: each additional model's row has "Change…" (after what was read; `✕` at the right edge), like the
  model's row; it opens the file
  dialog for one model file and puts it in that entry's place, keeping the mode and bone. The inputs are then changed
  ("Read files again"; the new file is read by Blender). Picking the same file again changes nothing; a file that
  already is the main model or another additional model is refused with a warning ("This file is already one of the
  project's models")
- the config is left as it is, the same rule as for a replaced main model (built (task 025)): what referred to the old
  file's meshes or materials stays, shown as "not in the model" / listed as no longer in the model with a remove
  button, so a new version of the same file with the same names keeps its setup (generation.md, additional models)
- UI tests can't drive a native file dialog: in test builds `pick_model` takes the file from `AppState::test_picks`
  and never opens one

### built (task 030)
- **updates** (doc/distribution.md, updates): Settings › Updates has "Check for updates on start" and "Check now"
  (as in the settings mockup), this version, and what the last check said on its own wrapped line (a muted note when
  no updates are published for this build, the error colour for a real failure). A found release shows as
  "[ Update to x.y.z ]" in the top bar, left of Settings; it opens the update dialog (release notes, release page
  link, "Install and restart" / "Later"; progress and Cancel while it downloads). The check on start never opens the
  dialog by itself

### built (task 040)
- **shape keys**: the purpose is one dropdown (search field, the visemes and eyelids in their own groups, the key
  that already has one as a note); a viseme shows as "Viseme aa", an eyelid by its name. Visemes and eyelids are made
  for both platforms (VRChat's Avatar Descriptor; Resonite's lip sync and blinking): both parts of "Made for" on,
  with a tip; a lower lid has the Resonite part greyed (Resonite has none). "Face tracking" (offered while Resonite
  is a target) has the VRChat part greyed and, in the Resonite column, a dropdown of Resonite's expression names
  (untranslated, as Resonite shows them; picked from the key's name when it matches the default rule, else the
  first). The rules' notes on visemes, eyelid keys and eye bones are shown for Resonite-only projects too
- **shape key value** (task 075): a "Value" column after "Made for", shared by both platforms (a tip on the header):
  a narrow 0-1 slider per key (drag, or click to type), the weight the key loads at (`defaultValue`, doc/config.md).
  Greyed out for a key that is a toggle or slider itself, with a hover saying its own start value decides (set
  below the table); a key another toggle drives keeps the control, the tip says the toggle overrides it
- **Bake** (task 086): a "Bake" checkbox next to each key's value, with a tip (built into the mesh at that value,
  left out of the avatar). Greyed out while the key is used (a purpose, or a toggle / cycler moves it), with a hover
  saying why; it then shows off, but a Bake set before stays in the config
- **Platforms > Resonite** (`views/config/resonite.rs`; since task 087 on pages of their own, see below), before the
  shader parts:
    - Avatar: what was found for the setup (humanoid bones, eye bones, visemes "n of 15", face tracking keys; "not
      found" for the humanoid in the warning colour with the reason on hover), "Avatar protection" and "Eyes look
      around" (both on by default)
    - Blink keys: Blink (both eyes), Blink left, Blink right, each a dropdown over every shape key ("mesh / key",
      None). Picking one sets that key's eyelid purpose and unassigns the key that had it (the same purpose
      VRChat uses)
    - First person: per mesh that is not Off, Auto | Hide | Show (Auto: the rule, hidden when weighted to the head
      bone). Copies follow their mesh and are not listed; settings for meshes that are gone are listed with a remove
      button
- **validation**: the Resonite column of each variant box says "Avatar wearable" or "not wearable" with the reason
  (the bones don't map to a humanoid), and "Without" the face parts the package goes without: eye look (no eye
  bones, only while eye look is on), lip sync (no visemes in that variant), blinking (no blink keys)
  (`resonite::avatar::missing`). A Quest variant's Resonite column says "Not made for Resonite" and that a Quest
  variant is made for VRChat only

### built (task 091): Resonite's pages in the setup list
- decided with the user (2026-12-18): the row of tabs at the top of Platforms > Resonite is gone. Resonite's pages
  are entries of the setup list, indented under Resonite: Avatar, First person, Materials, Menu, Avatar Standards
  (`SetupTab::Resonite(ResonitePage)`, `state.rs`). Resonite itself is a heading (never shown selected) that opens
  its first page; the selected page is the setup list's selection (`state.setup_tab`), kept while the app runs like
  the other entries
- badges: a warning counts on the entry where it is fixed (`fix_tab`), Resonite's heading shows the sum of its
  pages' badges. Badges count what the last build said too (as the messages drawer shows it), so the writers'
  warnings have badges: the Resonite writer's count where their setup is made, a toggle's (material swap, driven
  twice, key missing, menu icons) under Toggles, a chain's or collider's under PhysBones, an unreadable texture under
  Textures, and "no humanoid" on Resonite's Avatar page
- icons: the app's existing ones, no new icons (the user, 2026-12-18): Resonite keeps `Avatar`; Avatar `Bone` (rig,
  IK, proxies, eye look), First person `Mesh` (which meshes the wearer sees), Materials `Image`, Menu `Folder` (the
  toggles tree's menu mark), Avatar Standards `Setup`
- Resonite off: no Resonite heading and no Resonite pages in the list; an open Resonite page falls back to the first
  entry (Meshes & variants)

### built (task 121): In-world avatar, the live link's page
- the last entry under Resonite in the setup list, **In-world avatar** (icon `Avatar`, no badge), only while Resonite
  is a target; drawn by `views/link/` (doc/resonite_link.md), not by the config editors, and it needs no read
  project. A project without Resonite has no entry; an open page falls back to Meshes & variants
- box **Connect to Resonite** (ⓘ: what it is for, that it only reads): a grid
  - **Port**: a text field (placeholder `e.g. 41234`; warning line and "A port is a number from 1 to 65535." while
    the text is not one), then `[ Connect ]` (primary, greyed while there is no port; Enter in the field also
    connects) or, while connected, connecting or retrying, `[ Disconnect ]` (Enter with another port connects to
    that one). The port is remembered in `settings.json` on Connect and filled in the next time
  - **State**: Not connected (muted) / Connecting to port n… / Connected to port n, waiting for Resonite's answer…
    / Connected to port n (success colour) / Connected, but Resonite did not say which version it is (warning, the
    reason on hover) / The connection was lost. Trying again in n s… / Resonite was not reached on port n. Trying
    again in n s… / Trying port n again… (warning; the socket's reason on hover). It retries every 3 s until it is
    back or the user disconnects
  - **Resonite** and **ResoniteLink**: the versions `requestSessionData` answered, `–` until known (always listed,
    so the page does not jump)
  - under the grid, in the warning colour, when ResoniteLink is not the version the app was checked with (0.13.1.0):
    "<app> was checked with ResoniteLink 0.13.1.0. With this version something may not work." Only the ResoniteLink
    version is compared: the Resonite version changes with every release, a note for it would always show
- box **Before you connect**: the conditions as a list: host the session as Builder or Admin; the world must allow
  ResoniteLink; switch it on in each session (Dash > Session > Settings > Enable ResoniteLink), type the port it
  shows; the app on the same computer as Resonite; nothing in the world is changed, the app only reads

### built (task 122): In-world avatar, the avatar list
- box **Avatars in your world** (ⓘ: what it lists, that nothing is written), under Connect to Resonite while the
  session is known: `[ Refresh list ]` (greyed while anything is read) and "Looking through the world…" while the
  list is read; then a grid, one row per avatar: name (bold when picked) | where, muted: "Worn by <user>", "In the
  world", "In the world, under <parent> / <parent>" | "n meshes" | a "not set up" tag on a model with only a
  humanoid rig (hover: what still works) | `[ Pick ]`, or "Picked" (success colour) on the picked one. "No avatars
  were found in the world." when there are none; "n parts of the world could not be read" when children of `Root`
  went away during the read; "The world could not be read: <why>" when a refresh fails
- the list is read after every connection; when the picked avatar is gone (not in a refreshed list, or a new
  session), the box says "The avatar you picked (<name>) is no longer in the world. Pick it again from the list."
  in the warning colour until another is picked

### built (task 123): In-world avatar, the picked avatar's read
- picking an avatar reads it at once; a box **Picked: <name>** (ⓘ: what it is, that Refresh reads again) sits
  between Connect to Resonite and the list while an avatar is picked: `[ Refresh ]` (greyed while anything is read)
  and "Reading the avatar…"; a grid **Meshes**, **Materials**, **Toggles**, **Sliders and cyclers**, **Dynamic bone
  chains** ("2 (14 bones)"), **Read in** ("0.6 s, 621.1 KB, 121 requests"), **Last read** (local time to the
  second); under it, muted, "n assets outside the avatar were read with it", in the warning colour "n assets
  outside the avatar could not be read", and "The wearer was away: …" when the away swap was undone. A model that
  is not set up says that its face and first person parts show as missing. A failed read: "The avatar could not
  be read: <why>"; a gone avatar: the box goes, the list says so (task 122)

### built (task 124): In-world avatar, the comparison with the project
- a box **Compare with the project** (ⓘ: what it compares, that Refresh compares again, that driven values are
  listed as driven, that nothing is written) under the picked avatar's box: `Variant [ Base avatar ▾ ]` (the base
  avatar and every variant built for Resonite; greyed while the project's side is built) and `[ Compare ]`
  (primary; greyed until a read is in and while anything is read or built). Before the first Compare a muted line
  says to pick the variant the avatar was made from and that the first time exports the model in Blender
- while the project's side is built: "Exporting the model in Blender for the comparison…" (the first time and
  after the project changed) or "Building the project's side…" (another variant). Errors in the warning colour:
  Blender not found, "The project's side could not be built: <why>"; "This variant is not built for Resonite."
- the result, per module (meshes and materials; dynamic bones from task 126): its name bold, then its counts ("2 same · 1 only in
  the project", only the kinds that occur; success colour when nothing differs, else warning); a grid row per
  thing: name (the slot path on hover), kind (Same green; Differs, Only in the project, Only in the world warning;
  Not comparable muted), then muted details one per line: "active: on in the project, off in the world", "shader
  of material 1: XiexeToonMaterial in the project, PBS_Metallic in the world", "Driven in the world: material 1",
  why a row is not comparable
- after Compare, each new read (Refresh) is compared again at once; the project's side is built again only when the
  model, the derived data or the config changed, or for another variant

### built (task 126): In-world avatar, syncing dynamic bones
- the comparison shows a second part, **Dynamic bones**: a row per chain (its root bone; the host slot path on
  hover), kind, then muted details: each value "Elasticity: 150.0000 in the project, 40.0000 in the world" (named as
  Resonite names them), "bones: …", "radius of <bone>", "collision of <bone>", "<bone> moved by the chain",
  "colliders: …", "Driven in the world: Elasticity", and notes: the chain is replaced (its bones changed), a rest
  pose differs (import only), a collider the world lacks is left out, a bone is not in the world (new import), the
  project's chains on the child bones take the world chain's place
- a part whose module syncs has `[ Sync all ]` after its counts (only while something differs or is only in the
  project; hover: what it writes, that what was built in the world alone stays) and `[ Sync ]` on every row that
  differs or is on one side only, in a column between the kind and the details (hover on a world-only row: it
  removes the chain). Greyed while anything is read, built, planned or written
- Sync plans at once and opens a framed **Write to the avatar in Resonite** box under the part: "These changes will
  be written to <avatar> in your world:", one line per change ("· Change the chain on Tail" with each value
  "Elasticity: 40.0000 → 150.0000" indented, "· Add the chain on Hand.R", "· Remove the chain on …", "· Replace
  the chain on …", "· Put <bone> back at its rest pose"), the notes under them, then the rows left out in the
  warning colour ("Left out: <chain>. <why>"); `[ Write ]` (primary, absent when there is nothing to write: "Nothing
  to write.") and `[ Cancel ]`. Nothing is sent before Write
- after Write: "Writing to the avatar…", then "Reading the avatar again to check what was written…"; the box then
  says "All n changes were written and read back as planned." (success colour) or "w of n changes …" (warning),
  one line per change ("Written: …", "Not written as planned: …" with "Resonite said: <words>" and "<value> reads
  <x>; <y> was written" indented, "Not known whether it was written: …", "Not sent: …"), a batch that failed as a
  whole, and "The change is in your world only: save the avatar in Resonite to keep it (<app> never saves)."
  `[ Close ]` closes it. A refused batch: "Nothing was sent: …" with the guard's reasons
- the comparison runs again on the read after the write by itself, so the synced rows show Same
- the texts that said the page only reads now say nothing is written until the user syncs and confirms (the title
  box's ⓘ, the avatar list's ⓘ, the comparison's ⓘ, the last condition)

### built (task 088): Avatar Standards lists every variable
- the box "Resonite avatar standard" (master switch, "n variables written") stays first. Then a heading per section
  with an ⓘ: **Filled when worn** (The wearer), **Armature** (Bones, Body parts, Proxies, Tool anchors, Colliders),
  **Avatar** (Avatar, Materials, Meshes, Shape keys, Voice, Menu); a box per context as before ("Write these", read
  out as "Write these: <context>"; more than 12 rows start closed). A context with nothing is not shown, except Shape
  keys (its picker)
- the table: `☑ | Avatar/<name> | Type | Status | Target` (task 093: the name is fixed text, "Points at" is now
  "Target"). The checkbox only on switched rows (on by default or
  off until switched on); a value row or a never-written row has none and is read out by its variable. Status:
  "Written" (green), "Off" (muted), "Needs a value" (warning), "Not written" (muted) with an ⓘ saying why. Points
  at: what the variable holds, or the field that sets it: Base / Base.Variant a text field, `Material.<n>.Away` a
  dropdown of the package's materials (None), `Menu` colorX the top menu's colour as `#rrggbb` (the same value as the
  toggles tree's menu), `Blendshape.<key>` "The key's weight, on every mesh that has it" and a Remove button. A never-written row shows its name muted, no field
- Shape keys: a dropdown "Add a shape key" (searchable) of the free keys (no toggle, slider, cycler or face purpose
  moves them, so no visemes); each picked key is a row
- the Type column: each type in Resonite's type colour (resonite_avatar.md, type colours), always written out
- **Proposals**: a closed box at the end (`▸`), "n variables"; open, a table `Variable | Type | Status | Proposal`,
  every row "Not written, a proposal". Custom spaces (task 089) follow it

### built (task 089): custom spaces
- after the proposals, a box **Custom spaces** with an ⓘ (what a space is for), "n spaces", "No custom space. Add
  one when a system you wear needs it." while there is none, and **Add a space** (named `AvatarExt`, then
  `AvatarExt2`, ...)
- a box per space, "Space <name>" with a red **Remove the space** and "n variables": the name field ("Space name";
  a problem in warning colour after it: no name, taken, `Avatar` is the standard's), then (task 109) "Add to
  [ New slot ▾ ] Variables" as a standard box has, then a table
  `Variable | Type | Value / points at | Status`: `<space>/` and the name field (what the character rule writes,
  muted, when it differs), a dropdown of its Resonite type, each shown in its type colour (task 093: `Slot`,
  `Slot (new)`, `bool`, `float`, `int`, `string`, `colorX`, `SkinnedMeshRenderer`, `IAssetProvider<Material>`;
  changing it starts the value afresh), the field for it, "Written" or why not, and **Remove**. Then **Add a variable** (`Variable`,
  `Variable2`, ...; a slot, the root)
- the fields: a slot is a searchable dropdown of the avatar's slots (the root, Systems, the context menu, then the
  proxies, meshes and bones under headings; proxies only with the avatar setup); a new slot is the slot picker (task
  127, below; its path starts as the variable's name), then three sliders `X cm` / `Y cm` / `Z cm` (drag ±50 cm, typed up to 10 m) and three `X °` / `Y °` / `Z °`;
  a number and a whole number a slider labelled Value; text and colour a text field (`#rrggbb`, warning colour while
  it is none); a renderer and a material a dropdown of the package's meshes / materials

### built (task 087): Resonite's pages, Avatar Standards
- **pages** (a row of tabs until task 091, now setup list entries, above): **Avatar** (what was found, protection,
  eye look, the blink keys), **First person**, **Materials** (the shader for all and per material), **Menu** (buttons
  per menu), **Avatar Standards**
- **Avatar Standards**: a box "Resonite avatar standard" with an ⓘ (what the standard is), "Follow the avatar
  standard" (the master switch) and "n variables written". Then a box per context in the standard's order (Avatar,
  Materials, Meshes, Bones, Body parts, Menu; a context with nothing is not shown) with an ⓘ on what it is for and
  "n variables" after the title: "Write these" (the context's switch, greyed while the master is off), then a table
  `☑ | Avatar/[name] | Type | Points at`. The checkbox switches the one variable (read out by its default name);
  the name field shows the standard's name as its hint, typing sets the user's name (cleared: the standard's again);
  a name whose characters the standard doesn't allow shows what is written instead, muted. Rows grey out while their
  context or the master is off. A context with more than 12 variables (bones, body parts) starts closed behind
  "Show the list" / "Hide the list", so the switch stays reachable
- the Materials ⓘ says what the drivers do and what they cost: a slot a toggle swaps is left to the toggle, and the
  grey look of an away wearer can't replace slots that follow the variables

### built (task 049): material preview
- **what**: in Avatar setup › Textures, a box "Preview · <material>" shows the faces the material is on as a
  wireframe in the accent purple, with the rest of the model in a very faint muted colour behind it for context
  (decided: without it a small part such as an eye or a strap floats in empty space and is hard to place). Materials
  are often called `Material.002`; seeing the part tells which texture it needs
- **where** (changed after the first try): on a wide page the preview is a column of its own on the right, 40 % of
  the page (320–1200 px), as tall as the visible page down to the messages bar; the materials table, the unused files
  and the output / advanced settings stay in the column on its left. Decided because a 240 px box was too small to
  tell parts apart, and the right side was empty. When the materials would get less than 760 px, the preview goes
  under the materials table at the theme's `preview_size` (`material_preview::column_width`)
- **window**: the app opens maximized (`with_maximized`), so the column shows at once; 1100 x 720 stays the size
  when un-maximized
- **which material**: the first one, until a material's name in the table is clicked (left click; the right-click
  menu of task 042 stays); the shown one's name is in inverse video. The pick is kept while the app runs (not saved)
- **view**: orthographic, auto-framed on the material's bounds (its bounding sphere fills 90 % of the view's smaller
  side, so it fits at any angle), starting a little from the character's right and from above. Drag turns it
  (about the up axis, tilt limited to straight above / below), Shift+drag or a middle drag moves it, scrolling over
  it zooms (the page does not scroll meanwhile), a double-click frames it again. A picked material starts framed
  (task 118: turning about the focused part, zoom toward the pointer, F frames again, see "built (task 118)").
  Keyboard: the view is focusable (outlined while focused); the arrow keys turn it (they don't move the focus while
  it has it), `+` / `-` zoom, Home frames it again. Screen readers get "Preview of <material>", the ⓘ text as its
  description, and the angles and zoom as its value
- **drawing**: egui's painter, no GPU callback (the app has none): each edge is a 1 px quad of one mesh, darker the
  farther it is (depth cue, 40 % at the back). The mesh is kept while the material, view, size, colours and data
  revision stay the same, so a still preview costs nothing per frame; at most ~50 000 edges (generation.md,
  material preview)
- **no preview**: "No preview yet. Read the files again to make it." when the cache has no file (cleared, or a
  project derived before this version: the next derive reads the model again); "This material is on no faces of
  the model." for a material no face uses (an unused slot)
- size and line width in `Metrics` (`preview_size` 240 x 260, `preview_line_width`); colours from the palette
  (accent, muted)
- the view (drawing, camera, pointer and keys, the column layout) is shared with the placement preview of task 050:
  `views::wire_view`
- **texture** (task 051): a switch at the top of the box, `[ Wireframe | Texture ]` (Wireframe at first, kept while
  the app runs). Texture fills the material's faces with its base colour texture (the one the table shows it using
  now, the user's choice included), loaded off the UI thread at up to 1024 px (the thumbnail cache, with repeating
  sampling so UVs past 0..1 tile), with the faint model still around it. egui has no depth buffer: the triangles are
  sorted back to front and each is shaded flat by how much it faces the viewer (45 % at the edge), which is enough to
  read the shape. Beside the switch: "no base colour texture: shaded only" (faces in the text colour), "loading the
  texture…", or why the file could not be read. A preview file from before has no faces: "No faces to fill yet.
  Read the files again to see them filled." (the next derive reads the model again for it). Decided: only the base
  colour; normal maps or lighting would not help to recognise the part
- **whole avatar** (task 053): a second switch left of the first, `[ Material | Whole avatar ] [ Wireframe | Texture ]`
  (Material at first, kept while the app runs; the switches and the note stay on one line, the note cut short with
  the rest on hover, so the view never jumps). Whole avatar frames the whole model (every material's bounds) with a
  camera of its own, so switching back and forth keeps both views; the title reads "Preview · whole avatar".
  Wireframe: the picked material's edges in purple on the faint model (picking another material keeps the camera).
  Texture: every material's faces, each with its own base colour texture (plain grey without one), all triangles
  sorted back to front together so materials overlap rightly; a new egui mesh starts wherever the texture changes
  in that order. No edges in that mode (the faces hide the model). Beside the switches: "loading the textures…", or
  how many could not be read

### built (task 062): mesh preview
- **what**: the Meshes & variants page has the Textures page's preview too (asked for after using it there: "same
  concept"). The same box, view, column rule and look switch (`wire_view`; `config::mesh_preview`), titled
  "Preview · <mesh>", with `[ Mesh | Whole avatar ] [ Wireframe | Solid | Texture ]` (Mesh and Wireframe at first,
  kept while the app runs, apart from the Textures page's)
- **where**: on a wide page the column on the right of the whole page (the Base / variants list and the picked
  entry's settings on its left); narrower, under the meshes table of the Base or the variant
- **which mesh**: the first, until a mesh's name in the Base's or a variant's meshes table is clicked (inverse video
  while shown, as the Textures page's materials). The pick stays when another entry of the list is picked
- **Mesh**: the mesh's edges in the accent colour on the faint model (Solid: its faces in the accent colour;
  Texture: its faces with each material's base colour texture), framed on the mesh
- **Whole avatar**: what the Base or the variant picked in the list keeps, framed on the whole model with a camera
  of its own (kept across Base and variants, so switching between them compares them from the same angle); the
  title reads "Preview · <Base or variant>". Kept: not Off in the Base, and in a variant Unchanged or Decimated (a
  decimated copy stands in for its mesh). Wireframe: the other kept meshes' edges in grey, the picked one in the
  accent colour; Solid: their faces the same way; Texture: every kept mesh with its textures. The meshes left out
  are only in the faint model behind, so a variant's removed parts show as ghosts
- **Decimated** (task 079): a toggle after the look switch, `[ Decimated ]`, off at first (kept while the app
  runs). Off, every mesh shows all its faces (which parts are there, as before). On, each mesh the Base or the picked
  variant decimates shows with its faces simplified to that entry's ratio (the Base's decimation; in a variant the
  decimated copy's, from the full mesh), in the Mesh and the Whole avatar view and every look; the edges are then
  the triangles'. An estimate made in the app (generation.md, material preview: decimated), not Blender's result;
  the box's tip says so. Off at first because it costs a simplification per mesh and ratio (cached, so dragging a
  ratio only redoes that mesh)
- **note** beside the switches: "not in <variant>" when the picked mesh is removed (or Off in the Base); else the
  textures' note in Texture
- **data**: the meshes come out of the material preview's file (generation.md, material preview: meshes), picked
  again only when the data revision, the mesh or the kept meshes change. "No preview yet…" with "Read files again"
  as on the Textures page; "This mesh has no faces in the preview." for a mesh without faces

### built (task 081): PhysBones preview
- **what**: the PhysBones page has the other pages' preview box (`config::physbone_preview`, the view of
  `wire_view`), in a column on the right of a wide page, under the content on a narrow one. Asked for to see where a
  collider ends up in Resonite
- **shows**: the faint model, every bone as a line from its parent's head to its own (a bone with no child gets a
  5 cm stub along its axis), in grey; the picked chain's bones (root and below, without the left-out ones and what
  is below them) in the accent colour, with the chain's colliders (in #00c7ff since task 119, first in the info
  colour); a picked collider: its bone in the accent colour and the collider. Title "Preview · <root bone or collider>"; framed on what is highlighted (at
  least 24 cm across), a new pick frames it again
- **`[ VRChat | Resonite ]`** (only when the project is built for both; else the one target): VRChat draws a sphere
  as three circles, a capsule as its outline and the circles at its end caps, a plane as a 15 cm square with its
  normal; Resonite a capsule as the row of spheres the package gets (`resonite::bones::capsule_centres`, the same
  code) and no plane. Note beside the switch: "left out for Resonite: <colliders>"; on data read before the bones
  had axes, "Read files again to place offsets on the bones' own axes."
- **axes**: an offset is in the bone's own axes as both targets read them (mapping.md, dynamic bones; the lines are
  `wireframe::rig`)

### built: previews leave Off meshes out
- **what**: a mesh set to Off in Meshes & variants (the Base's `[ On | Off ]`, task 083) is not drawn in any 3D
  preview, from the frame after the switch (a drag to paint shows it while the button is held). Asked for after 083:
  the switch did not change what the previews drew. On brings it back at once
- **where**: the Textures page's material preview (the material's edges and faces, the whole avatar, the faint model
  behind), the Meshes & variants preview (the whole avatar kept it out already; now the faint model behind and the
  whole avatar's frame too), the PhysBones preview's faint model, and the Inputs tab's placement preview (the main
  model and the additional models, by their merged mesh names)
- **how**: one filtered wireframe, `AppState::shown_wireframe` (`ModelWireframe::without_meshes`: each material
  without the Off meshes' parts, the faint context thinned again from what is left), made again when the revision
  or `excludedMeshes` changes and the same as the whole one while nothing is Off; the placement's files are
  filtered with `Wireframe::without_meshes` and cached with the Off list. The previews' content keys take in the Off
  list (`Ctx::off_key`), so a cached drawing is redone. A material only Off meshes use has no faces left ("This
  material is on no faces of the model."; the Textures page hides such materials anyway, task 072)
- **picked Off mesh**: the Meshes & variants preview still shows a picked Off mesh alone in its Mesh view (out of the
  whole wireframe, `Ctx::all_meshes`), with the note "not in Base", so it can be told what it is before turning it on;
  the whole avatar leaves it out. An additional model whose meshes are all Off: the placement preview says "Every mesh
  of <file> is Off in Meshes & variants, so the preview leaves it out."
- **not filtered**: Hidden meshes (task 082) are in the avatar, starting off: every preview draws them, as the
  previews show what the avatar has, not its start state. A variant's Removed meshes stay as before: left out of that
  variant's whole avatar, faint behind it. Decimated keeps its own switch in the Meshes & variants preview (task 079)

### built (task 050): additional models placed
- **spacing**: the models in the Additional models box have half a section gap, a thin line and another half gap
  between them, and a gap before "Add models…" (they ran together with three rows each)
- **offset**: a third row per model, "Offset ⓘ [X] [Y] [Z] Reset": three sliders in centimetres (dragging covers
  ±50 cm, typing up to ±10 m, one decimal), Blender's axes (X to the model's left, Y to its back, Z up; the ⓘ says
  so), Reset only while one is set. Saved in `inputs.json` like the mode, so it marks the inputs to be read again
  (the merge and the export use it, generation.md, additional models). Decided: a translation only; rotation and
  scale were left out (a piece in another scale or turned is better fixed in its file)
- **placement preview**: a box "Placement · <file>" drawn like the material preview: the main model faint, the other
  additional models dimmer, the shown one in the accent colour, each moved by its offset as it is changed (live,
  before reading again; the view is framed on the model and the shown piece when the piece is picked, and does not
  jump while the offset changes). On a wide page it is the column on the right of the Inputs tab (the same rule as
  the material preview); narrower, it sits in the Additional models box under the models. Shown: the first model,
  or the one whose name was clicked or whose settings were changed last; with several, its name is in the accent
  colour. A model not read yet: "<file> was not read yet. Read the files again to see it here."; no main model's
  file: "No preview yet. Read the files to make it."
- the wireframes are each file's own, as the derive wrote them (`wireframe::for_input`, every material together,
  thinned to the context's 20 000 edges), read again when the data revision or an input's hash changes

### built (task 054): Wireframe, Solid and Texture in both previews
- **switch**: the placement preview on the Inputs tab has the switch `[ Wireframe | Solid | Texture ]` at the top of
  its box (Wireframe at first, kept while the app runs). The material preview's `[ Wireframe | Texture ]` became the
  same three-way switch (decided: it fell out of the shared code for free, and a plain fill shows the part's shape
  without a texture's pattern in the way). One control and one note row for both: `wire_view::look_switch`,
  `wire_view::switch_row` (the note on one line, cut short with the rest on hover, so the view never jumps) and
  `wire_view::textures_note` ("loading the textures…", or how many could not be read); the keys `preview-*`
- **placement, Solid**: every material's faces of the main model and of every read additional model (each moved by
  its offset), all triangles sorted back to front together, no edges (the faces hide them). The main model and the
  other additional models in the light grey text colour, the shown one in the accent colour, so it stays apart
- **placement, Texture**: each material's faces with its base colour texture, plain grey without one (the shown
  model's untextured faces stay in the accent colour). The textures are the ones the Textures page shows: the
  derive's automatic assignment with the user's choices of `avatar.json` applied (`textures::assign::assign`,
  made again when the derived data or the texture choices change), else the derive's own `assignments`; an
  additional model's materials are found by their merged names (its clashing names renamed as the last derive did).
  Beside the switch: "loading the textures…", how many could not be read, or "no base colour textures found yet:
  shaded only" when none is assigned (e.g. before textures were added)
- **material preview, Solid**: the material's faces in the accent colour (its wireframe's colour) on the faint model;
  with Whole avatar every material's faces in the light grey. No note in Solid
- a preview file from before the faces were written (main model or the shown additional model) shows, in Solid and
  Texture, "No faces to fill yet. Read the files again to see them filled." with the "Read files again" button;
  Wireframe still works with it
- the placement's data (`state::Placement`): per file the thinned wire as before plus each material's faces
  (`PlacedModel`), read once per revision / input hash like the wire

### built (task 052): "Read files" where it is asked for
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

### built (task 060): one input read again
- every input's row that was read has a `[ Read again ]` button (a bracketed button like `[ Change… ]`, not quiet text:
  it did not read as a button; left of `[ Change… ]`, both right after what was read;
  only `✕` sits at the row's right edge, so the buttons stay near the file on a wide window): the model, each additional
  model, each texture input, the Unity project; the textures box has "Read textures again" (every texture input) at
  the right of its add buttons when there are two or more. Not shown before an input was read: its row says "not
  read yet" and "Read files" is the way in
- the same action is in a right-click menu on the row: on the file's name and on the row's empty space. A texture
  input's name and picture keep their texture menu (task 042), so on those rows it is the empty space; the menu's
  target is sensed under the row's own widgets (the row's place from the last frame), so it takes no click from them
- what it does (doc/generation.md): the input is read even when its file is unchanged; every other input keeps what
  was read before, even when its file changed since (it is read by the next "Read files again"). A loose texture
  file or folder reads all of them (ingest groups across them). An input with nothing earlier to keep (just added,
  cache cleared, read by an older app version) is read too, with an info message saying so
- decided: a button per row rather than only "Read files again" with checkboxes: the common case is one file the
  user just re-exported (a `.spp`, the model), and the right-click menu is there for those who look for it

### built (task 071): which collections are read
- **inputs**: under the model's row (and each additional model's), only for a `.blend` whose last read found two or
  more collections holding meshes or armatures directly, a quiet `[ Collections: 3 of 5 ▸ ]` with an ⓘ; clicked, the
  tree opens under it (`▾`), one checkbox per collection, indented by depth, with what it holds (`2 meshes, 1
  armature`, muted) and `excluded in Blender` (muted) on those excluded in the outliner. A collection whose parent is
  left out is greyed out (its hover says why) and counts as left out. The count is of the collections read
- a changed checkbox is saved in `inputs.json` right away and marks the inputs to be read again ("Read files again",
  also after opening the project again); the tree shown is the last read's, so it stays while the inputs changed
- not in the Avatar setup: the meshes of a collection left out are not in the model, so the editors list them as no
  longer in the model, like a mesh removed from the file

### built (task 061): what a read changed
- after a read, the messages about what it changed in the merge with the additional models come first in the drawer:
  renames, bones now added or now matched, settings moved to a new name, settings that name something gone (texts
  in `locales/en/model.ftl`, `warn-read-*`; rules in generation.md, what a read changed, and config.md, names).
  They are kept with the derived data until the next read, so they can be looked at later
- no dialog: a read changes nothing the user has to answer; the moves are done and listed, the rest is in the
  editors as "no longer in the model" as before

### built (task 057): the toggles' menu as a tree
- **the list is the menu** (`views/config/toggles.rs`, the tree logic in `views/config/menu_tree.rs` with unit
  tests): the top menu first (its name, "top menu"), its entries, then each submenu indented under its parent with
  a `▸` / `▾` to close / open it (the top is always open) and its own entries. Entries are the toggles (in the
  user's list order; since 2026-12-16 a toggle on one shape key is one of them), then the sliders of Shape keys
  ("slider"); toggles come before the submenus of the same level. The submenus are `menu.submenus` plus every path
  a toggle or slider names, with their parents (`menu_tree::levels`, parents first); a slider with no menu of its
  own is in its key's Blender section's submenu, as the writers place it
- **pick a level**: the top, a submenu, or an entry (an entry's level is its own). "Add toggle" and "New submenu"
  under the tree add on the picked level (hover says which); a new submenu is named "Submenu" ("Submenu 2" when
  taken), stored in `menu.submenus` and picked, ready to rename. `[ ▴ ] [ ▾ ]` move the picked toggle among the
  toggles of its own level (display order only, as before)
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
  where it has none. Delete moves its entries and submenus up into its parent (`menu_tree::delete_level`, no
  question: nothing is lost, and a submenu named like one in the parent merges with it)
- **toggle**: as before, but Menu is a dropdown of the levels ("Example (top)", "Outfits / Winter", with a search
  field) instead of free text; the shape key editor keeps its free-text Menu field. A slider picked in the tree
  shows its label and Menu dropdown (since task 058 all its settings). Putting a slider whose key is in a Blender
  section on the top stores the menu `/` (doc/config.md, toggles), on its own section an empty menu
- no undo: the app has no undo; every edit is saved at once as in the other editors (`AppState::set_config`).
  Since task 069 the Toggles part has its own undo (built (task 069))
- plural forms: `Ctx::tr_count` passes `$count` as a number, so `[one]` matches ("1 action", "1 entry"; with the
  count as text Fluent always took the other form, "1 actions")
- no mockup was made: the tree follows the list / detail layout of the other parts

### built (task 058): guessed toggles editable and deletable, the delete button, keys in the tree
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
- **delete button**: a red `[ Delete ]` right after the ⓘ of the box's title (`Section::delete`,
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
  or Name of a submenu / the top menu), Escape picks the top menu again (clears the selection). Alt+↑ / Alt+↓ still
  move the picked toggle

### built (task 078): cyclers
- **add**: `+ Add cycler` next to `+ Add toggle` under the tree, and in the right-click menu (a cycler icon with a
  plus). A new cycler is named "Cycler" (numbered when taken) with three options: "Off", which
  sets nothing and is the start option (a new cycler turns nothing on by itself; it can be renamed or removed like
  any option), "Option 1" and "Option 2". It is on the picked level like a new toggle
- **tree row**: a cycler icon (three quarters of a ring with an arrow head) and the note "n options"; it moves,
  copies, pastes, duplicates, deletes and undoes like a toggle (it is one in the config)
- **detail**: the box (tip: what a cycler is for, the glove example, VRChat's submenu) with Label, Menu, "Starts
  with" (a dropdown of the options), Made for; the VRChat / Resonite columns (Saved); then **Options**: one box per
  option with its Name (an error line when empty or the same as another), `[ ▴ ] [ ▾ ]` to move it (the start
  option stays the same option) and `×` to remove it (not the last one: a toggle without options is a toggle),
  then its actions in the toggle's action row (kind, mesh, key / slot, a single **Value** slider for a key,
  **Shown** for a mesh, "shows" a material), `+ Add action` (a shape key on the last action's mesh), and under the
  options `+ Add option`. The Options tip says what an option that doesn't set something gets (doc/mapping.md,
  cyclers). An option without actions says "This option sets nothing of its own: everything is at its default."
- **results**: VRChat's toggles list and Resonite's context menu show a cycler as one row, "cycler, n options,
  starts at <option>"
- not done: turning an existing toggle into a cycler (a new cycler and its options are set up by hand); a start
  option per variant

### built (task 128): takeovers
- **add**: `+ Add takeover` next to `+ Add cycler` under the tree, and in the right-click menu (the takeover icon
  with a plus). A new takeover is named "Takeover" (numbered when taken), takes nothing, starts off and comes last
  in the takeovers' order; it is on the picked level like a new toggle
- **tree row**: the takeover icon (a filled switch over an outlined one, `Icon::Takeover`), its start checkbox under
  **Default** like a toggle's, and in grey what it takes (task 099 / 102 details): a toggle it forces with the
  switch icon and its label, a group as "group <name>" with the switch icon, meshes, keys and materials as a
  toggle's. It moves, copies, pastes, duplicates, deletes and undoes like a toggle
- **detail** (`views/config/toggles/takeover.rs`): the box (tip: what a takeover does, the bikini example) with
  Label, Menu, Starts, Made for; the VRChat / Resonite columns (Saved); then **Takes over**: one row per target, the
  action row of toggles and cyclers with two more kinds: `[ Group of toggles | Toggle | Show / hide mesh | Set shape
  key | Swap material ]`, then for a group its name (the exclusive groups in use) and `forced [ Off | On ]`, for a
  toggle its label (toggles with actions only) and `forced [ Off | On ]`, for a mesh the mesh and **Shown**, for a
  key mesh, key and **Value**, for a material mesh, slot and "shows" material; `×` removes one; `+ Add target` adds
  a group (the first one in use) as the first target, else a mesh (the last target's). The tip says a forced
  toggle can still be pressed and remembers its state. Then **Order**: every takeover in the takeovers' order,
  "1. Bikini", the picked one in the accent colour with `[ ▴ ] [ ▾ ]` to move it (the others are renumbered 0, 1,
  2, ...); the tip says the higher one wins where two take the same thing. Decided over dragging in the tree: the
  tree's order is the menu's, the takeovers' order is another one
- **preview** (task 103): what it takes as a toggle would show it: the meshes it shows or hides, its keys Off (the
  key's default value) and On (the takeover's value), a forced toggle as its actions at that state
- renaming a toggle renames it in the takeovers that force it
- not done: greying out a forced toggle's button (doc/mapping.md, takeovers)

### built (task 068): the toggles tree's look
- **rows** (`widgets::tree_row`): `[▾][icon] name (n)`, the note on the right as before (a toggle's action count,
  "shape key", "slider", "top menu"). The picked row is in inverse video **without** the `▸` that `list_item` puts
  in front of the current row: in the tree `▸` / `▾` are only a submenu's open / close arrow (bug fixed
  2026-12-06: a picked submenu read as `▸ Submenu`, like a closed one). The other lists (variants, PhysBones,
  colliders, the setup list) keep `list_item` with its `▸`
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
  mark), a switch (Toggles), a bone (PhysBones), a picture (Textures), a head and shoulders (Resonite; the list is
  18 px wider for them). Buttons carry one inside their brackets (`widgets::button_icon`, `primary_icon`,
  `ghost_icon`, `danger_icon`): read / read again two arrows in a circle, picking a model or file a file, texture
  files a picture, a folder (choose / open) a folder, Build packages a box, Settings a gear, delete a bin. Section
  titles have one where the box is about one kind of thing (`Section::icon`): meshes, textures, packages, the
  variant / avatar boxes, menus (folder), actions (switch), cycler options, PhysBone chains, a shape key's details.
  Small things (`+ Add …` links, `✕`, `[ ▴ ]`) keep their glyphs

### built (2026-12-16): shape key toggles are ordinary toggles
- before, picking Toggle for a shape key (and the default rules' guess) stored the toggle on the key, a second kind
  of toggle with its own tree icon, editor and copy rules. Now it is a toggle in `toggles` with one shape key action
  (doc/config.md, shape key purposes): the Toggles page lists, edits, copies, moves and deletes it like any other
  (switch icon, "n actions", actions can be added). Shape keys still shows it on the key's row (Made for, Saved,
  Hide faces) and in the box under the table; both edit that same toggle
- its values come from the key's name: the last "on" / "off" word, at any separator or camelCase (`Jacket_off`,
  `ShirtOff`, `Hat On`); "off": off 1, on 0, starts on
- an older `avatar.json` is converted when the project opens (labels and Blender sections kept, variants' start
  states follow)

### built (task 069): the toggles tree edited like a file tree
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
- **paste** goes into the picked submenu or the top menu (last there), or right after the picked toggle in the
  user's list order (after a picked slider: last among its level's toggles, which come first).
  **Duplicate** puts the copy right after the original: a toggle in the list order, a submenu after the original
  (and what is in it) in `menu.submenus`. Copies get free names: a number the name ends in is dropped first, so a
  copy of "Hat 2" is "Hat 3", not "Hat 2 2" (`menu_tree::copy_name`); a pasted submenu likewise. The copy is picked.
  Variant start states are not copied (a copy starts as its toggle says)
- **drag and drop**: press a row (not the top menu) and drag. On an entry's row the upper half drops before it, the
  lower half after it; on a submenu's row the upper third drops before it (in its parent), the rest into it (last);
  on the top menu's row into the top. An accent line shows before / after, an accent outline into; the dragged
  row is greyed and its name follows the pointer. A toggle dropped next to a toggle takes that place in the list
  order; sliders follow the shape keys' order, so for them only the level changes. A submenu
  dropped next to a submenu takes that place among its siblings (the siblings then get `menu.submenus` entries, so
  their order can be stored); it never goes into itself or a submenu inside it, and a level that has its name
  already gets it numbered (dragging never merges, unlike renaming). Let go elsewhere: nothing changes
- **undo** (`toggles::State`): the config before each change made in the Toggles part (the tree and the picked
  entry's settings), at most 200 steps; Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y walk them. Typing in one field, and anything
  done while the pointer is held (a drag, a slider), is one step. A change made anywhere else (another part, reading
  the files again, the targets) makes the history start again, so an undo never takes back something that wasn't
  done here. Not saved; undo in other parts is not part of this. The delete question stays (built (task 058))

### built (task 110): Bones, a default system per target and overrides
- the page is **Bones** (was PhysBones; the setup list's entry). Mockup: doc/mockups `?tab=bones`
- the targets decide the default system: VRChat a target (alone or with Resonite) → VRChat's PhysBone, only
  Resonite → Resonite's Dynamic Bone. No switch per chain
- a chain: the top box holds what both platforms use: Root bone, Sits under, Type `[ Hair | Tail | Ears | Skirt |
  Breast | Custom ]` with Detect, Bones left out, Colliders, and with Resonite a target "Resonite: One chain per
  child". Then the default system's box, its fields in the component's own order so a value is found the same way
  in Unity or Resonite (decided 2026-12-19): **PhysBone** as VRChat's inspector, Transforms (several children),
  Forces, Limits on the left, Collision, Stretch & squish, Grab & pose, Options on the right (Stiffness greyed in
  Simplified, Max angle and Rotation only with a limit); **Dynamic Bone** as Resonite's `DynamicBoneChain`, Forces
  (inertia, inertia force, damping, elasticity, stiffness, simulate end bones) and Collision on the left, Gravity,
  Stretch and Grab on the right
- with both targets a closed **Dynamic Bone override** box follows, only its title and a checkbox in it (the
  section's `check`, `widgets::Section::check`); ticked it opens with the values worked out from the PhysBone (the
  first time; after that the values it had), which the chain then uses instead; unticked it closes, its values kept
  in the config but not used, and the chain is worked out again. The list row says
  "· override" after the chain's note
- a changed value makes the type Custom; picking a type on a Custom chain opens "Use the <type> preset?" with
  Override PhysBones (VRChat), Override Dynamic Bones (Resonite), Override both (only the targets'), Cancel
- a collider: Name and Bone; with VRChat its Shape, Radius, Height and Offset; with both targets and a shape that
  doesn't map exactly (a capsule, a plane), or one already overridden, a closed **Dynamic Bone collider override**
  that opens on the spheres worked out (a table: #, Radius, Offset X Y Z, ✕; + Add sphere). Only Resonite: the
  **Spheres** table is the collider (worked out from its shape until first changed). A sphere maps 1:1: no override

### built (task 113): curves and Resonite's per bone settings
- every PhysBone field that takes a curve in VRChat (Pull, Spring / Momentum, Stiffness, Gravity, Gravity falloff,
  Immobile, Max angle X / Z, Rotation X / Y / Z, Radius, Stretch motion, Max stretch, Max squish) has a ∿ button
  after its value (`physbones::curve_toggle`, read out as "<field> curve"). On: the field has a curve, flat at first,
  and its editor opens on the next row: a graph from the root (left) to the end (right), 0 to 1 up; drag a point,
  double-click to add one; presets Flat, Ramp up, Ramp down, Ease (task 116 added Unity's key menu, below, and
  dropped "Remove curve": the ∿ switch turns a curve off and keeps it). Off: the curve is kept but not used
  (`PbCurve::off`), on again brings it back. Rotation has
  one ∿ per axis on a row under its values. A greyed field (Stiffness in Simplified) greys its curve too
- the Dynamic Bone box (override or the only system) ends in **Per bone**: each bone of the chain below the root,
  its radius modifier (from the PhysBone's Radius curve at the bone's place along the chain until changed) and
  Collide (read out as "<bone> collides"); a changed row is stored (`DynamicBoneSettings::bones`)

### built (task 116): Unity's key and tangent controls in the curve editor
- asked for 2026-12-19 ("more curve controls, just like Unity's"); `views/config/curve_editor.rs`
- **pick and drag**: a click on a key picks it (drawn larger, in the accent colour); a click on empty space drops
  the pick. Drag a key to move it (it stays between its neighbours). The picked key shows a tangent handle (a thin
  line out to a small square) on each smooth side (Clamped Auto, Auto, Free; Unity shows them for the auto modes
  too); dragging one makes that side Free: not broken, both sides take the slope, broken only that side
- **right-click on a key** (it gets picked): Delete key (greyed while it is the only one: "A curve keeps at least one
  key."), Edit key… (Time and Value fields under the graph for the picked key, until the pick is dropped), then
  ticked as Unity ticks them: Clamped Auto, Auto, Free Smooth, Flat (Free Smooth at slope 0), Broken; then Left
  tangent ▸ / Right tangent ▸ / Both tangents ▸, each with Free, Linear, Constant (picking one breaks the key, as in
  Unity; a smooth side left as it was becomes Free with its slope). The submenus are `list_edit::Menu::submenu`,
  the ticked rows `Menu::check` (read out as checkable menu items)
- **right-click on empty space**: Add key there; double-click adds one too. A key added in the editor is Clamped
  Auto on both sides (Unity's default); keys of older projects stay Linear (straight lines)
- **presets**: Flat, Ramp up, Ramp down are straight lines; Ease is now a real smooth curve (Free, slope 2 out of
  the root, 0 into the end: 2t − t²). The help tip under them says what the mouse does
- not done: weighted tangents (Unity's weight handles), several keys picked at once, zooming the graph; values
  stay 0 to 1 as before

### built (task 114): the Bones preview's weight paint by depth
- **what**: with a chain picked, a **Depth** slider sits on its own row under the preview's switches (0 the root,
  then each level below it; it snaps to whole depths, arrow keys step it), with "<depth> · <bones at that depth>"
  beside it. The faint model's lines take the weight paint of exactly those bones (not the ones above or below):
  grey with no weight, up to #ffd700 at full weight, in 8 steps (an edge's weight is the mean of its two ends').
  Asked for to see which part of the mesh each level of a chain moves. Shown on both platforms; a picked collider
  or nothing picked has no slider
- **data**: the weights come from the preview file (generation.md, bone weights); a file from before says "Read
  files again to see the weight paint." beside the slider, in the warning colour (asked for 2026-12-19: data is
  missing, not a remark)

### built (task 115): Resonite's chain simulated in the Bones preview
- **what**: on Resonite (the switch, or a Resonite-only project) the picked chain is simulated as Resonite's
  `DynamicBoneChain` moves it (`wireframe::swing`): gravity and the local force bend it, the colliders push it out,
  and while the avatar dances (task 117) it lags and swings by its Inertia, Inertia force, Damping, Elasticity and
  Stiffness. The chain's bones are drawn where the simulation has them, and the model's lines weighted to them
  follow (each bone aimed at its only child, as Resonite turns it). Standing still, the chain settles. (First built
  with a "Swing" checkbox that slid the avatar sideways; replaced by the dances the same day)
- **VRChat is not simulated** (decided 2026-12-19 by the user): on VRChat the chain moves rigidly with its parent
- **how**: written from studying how Resonite's own build steps a chain (the user allowed it; our own code, nothing
  copied): parents first; the root follows its bone; Inertia carries the root's movement; the goal is the rest
  offset turned by the root's rotation at the parent's new place; spring, damping (never past a stop), Inertia force
  times the root's velocity, gravity; then the Stiffness distance, the colliders' spheres (moving with their bones),
  the length from the parent, and a speed cap of twice what the bone moved. Fixed steps of 1/60 s (Resonite steps
  once a frame), at most 6 a frame. Resonite's vectors turn into the preview's axes as `(x, y, z) -> (-x, -z, y)`.
  Not simulated: grabbing, and the players' own colliders (head, hands, body)

### built (task 117): the Bones preview's dances, whole model, bone dots
- **dances**: beside the platform switch, a dropdown of slow dances (Sway, Step, Twist, Wave) and `[ ▶ Play ]` /
  `[ ❚❚ Pause ]` (painted icons); paused mid-dance, "Rest pose" puts the avatar back. A dance turns a few humanoid
  bones (hips, spine, chest, head, arms, legs; found as the additional models find them, `humanoid_bones`) about
  their heads and shifts the hips, procedurally (`wireframe::dance`); every bone below follows. The model moves with
  the bones by its weights (linear blend of the four, as the targets skin it); a point with no weight stays (a
  bone-parented hat does not follow). Played on both platforms; only Resonite simulates the chain (task 115). The
  view holds still (framed on the rest pose) while the avatar moves. Replaced the Swing checkbox (asked for
  2026-12-19: "some slow dance animations that you can play")
- **whole model**: the model is drawn with every edge the preview file has (the materials joined, the meshes Off
  left out), not the 20 000-edge faint copy the other previews put behind, slightly stronger than that copy; the
  weight paint colours it. The preview file keeps up to 250 000 edges a material (generation.md, size)
- **bone dots**: a dot on every bone's head, where it is now: the picked chain's (or collider's bone) bigger in the
  accent colour, the others small and grey

### built (task 118): preview camera
Asked for 2026-12-19: "rotation should be focused around the currently focused parts, like bone, or model, material
selection", and better camera controls. One camera for every 3D preview (`wire_view`, `wireframe::View`):
- **pivot = the focus**: a scene has a `focus` (default: its `frame`) and the view always turns about the focus's
  centre, also after moving or zooming. Bones: the picked chain's bones or collider; Textures: the material (whole
  avatar: the model); Meshes & variants: the mesh (whole avatar: the model); Toggles: what the toggle changes; the
  new slot's preview: the model (moving the slot out of it does not move the pivot under the handle); the placement
  preview: the main model (else the additional one where it was read), so changing the offset does not move the
  view. A fresh view is still framed on `frame`; turning about another point keeps the picture (`View::with_pivot`
  moves the pan to make up for it)
- **a new focus, same subject** (e.g. Depth picks other bones): the pivot glides to its centre in 0.25 s (eased out,
  `wireframe::Glide`), so the new focus comes to where the pivot was on the screen; zoom and angles stay. A new
  subject still gets a fresh view
- **zoom toward the pointer**: the point under the pointer stays under it (`View::zoom_at`); the wheel is eased by
  egui over a few frames; a pinch or Ctrl+scroll zooms too. `+` / `-` zoom toward the middle in a glide
- **pan**: Shift+drag or a middle drag, exact under the pointer (as before)
- **framing again**: a double-click, F (the Blender / Unity habit) or Home glide to the focus framed (default
  angles, zoom 1). F works without clicking into the preview first: while the pointer is over it, or whenever no
  text field takes the keys, so picking a row in a list and pressing F frames what was picked (2026-12-20)
- a drag, scroll or arrow key during a glide stops it where it is (turning about the focus from there), so nothing
  jumps. The hint texts name the controls

### built (task 119): collider gizmos, colliders in #00c7ff
Asked for 2026-12-19: "colliders should have editor gizmos, and should be visualized. all collider related
visualizer colors should be #00c7ff", then "they should be editable in both" (the collider's and the chain's
views) and "add toggles for the preview: colliders visibility, bone radius visibility".
- **colour**: everything about colliders in the Bones preview is #00c7ff (`collider_gizmo::COLLIDER_COLOR`): their
  lines on both platforms (Resonite's spheres too) and their handles. The bones keep the accent colour and grey
- **visualized**: the shown colliders (the picked collider, or the picked chain's) at full strength; the avatar's
  other colliders faintly (#00c7ff at 30 %), so you see what else is there (with nothing picked: all of them faint).
  A collider not on the chain does not touch it; it is drawn only as a reference
- **handles** (`config::collider_gizmo`, a `wire_view::Overlay` with the bone dots): each editable collider shown
  has a centre handle (a hollow circle). One is the **active** collider: the picked collider, or in a chain's view
  the one last touched (else the chain's first). It has a filled centre, a move arrow along each of its bone's own
  axes as the targets read the offset (X mirrored, `rig::Frame`; an axis seen end-on has none), lettered X, Y, Z
  (the arrows share the colour), a round radius handle on its outline up and to the right (a sphere or capsule),
  and for a capsule a ring at its end along the bone's Y for the height. Only the active collider's arrows show so
  that the handles of colliders on one bone don't pile up; a click or press on another one's centre makes it the
  active one (the press does not move it). A dragged handle is drawn bigger
- **a drag**: an arrow changes the offset along that axis, the radius handle the radius (at least 2 mm; a capsule's
  height grows with it so it stays at least twice the radius), the height ring the height (the end follows the
  pointer, so the height changes twice the drag; never below twice the radius). The handle takes the pointer before
  the view turns; the view keeps its frame and focus while dragging (no glide after the collider), and after
  letting go it glides to the new focus (task 118). The edit goes into the config as a field's would, the
  collider's numbers on the page follow, and the part's history records after the preview: one undo step a drag
- **not edited**: on Resonite, a collider with its own spheres (`resoniteSpheres`, task 110) and a plane (left out)
  get no handles: the handles edit the shape's values (VRChat's), and the spheres are edited in their table. No
  turning: the config has no collider rotation
- **names**: each handle is named for screen readers ("Edit <collider>", "Move <collider> along X", "Radius of
  <collider>", "Height of <collider>"; a hover-only node over the handle, so the view keeps the pointer)
- **`☑ Colliders`** (on) and **`☐ Bone radius`** (off) in the switch row, kept while the app runs (not saved).
  Colliders off hides the collider lines, the faint others and the handles. Bone radius (a chain picked) draws the
  chain's bones with the radius they collide with, in the accent colour at 45 % (the bones', not a collider's):
  VRChat a capsule along each bone segment (a bone to each child in the chain, the radius of the segment's first
  bone: VRChat treats a bone as a capsule to its child), a bone with no child a sphere at its head; the radius is
  the PhysBone's Radius times the Radius curve at the bone's place along the chain (depth / deepest depth).
  Resonite a sphere a bone (Resonite's bones are spheres): `BaseBoneRadius` times the bone's radius modifier
  (`resonite::bones::bone_values`), where the simulation has the bone, the virtual tips included with
  SimulateTerminalBones (`Swing::bone_spheres`). Both follow the dance

### built (task 120): motion-capture dances in the Bones preview
Asked for 2026-12-20: real dance clips (motion capture), not only the procedural ones.
- **dropdown**: the dance dropdown has two headings: "Simple" (Sway, Step, Twist, Wave, task 117) and "Motion
  capture": Slow dance 1, Slow dance 2, Lambada, Salsa, Chicken dance, Bear dance, Idle sway, Waiting (names
  translatable, `physbone-dance-<id>`). Play / Pause, Rest pose, the model moving by its weights and Resonite's
  chain simulation work the same with a clip; a clip loops (its end runs into its start)
- **clips**: 8 to 15 s each, from the CMU Graphics Lab Motion Capture Database (free for all uses, credited in
  `assets/animations/NOTICE.md`), retargeted onto the avatar's humanoid bones, an A-pose avatar included; the
  dancer's travel across the floor is taken out so the avatar stays in the view, the sway and turns stay.
  Format and retargeting: generation.md, material preview, dance clips. 100STYLE was considered and left out (only
  as archives of gigabytes)

### built (task 077): PhysBones, Del and a right-click menu
- **Del** deletes the picked chain or collider, as its `Delete` button does (no question, as before; Ctrl+Z brings it
  back), and picks the entry shown after it in its list, else the one before it. Not while a text field has the
  keyboard (a collider's name, a slider's number), a dropdown or menu is open
- **right-click** a chain's or collider's row: it is picked, and a menu like the toggles tree's (task 069) has Copy
  settings, Paste settings, Duplicate, Delete, each with its key (Ctrl+C, Ctrl+V, Ctrl+D, Del; Cmd on macOS), which
  also work on the picked entry without the menu. No "add" rows: the list's own Add chain / Add collider stay
- **copy settings** keeps the whole chain or collider in the PhysBones part (not on the system clipboard: a chain is
  only pasted onto another chain of this avatar). **Paste settings** onto a chain takes the copied type, movement
  values and whatever else a chain gains later (the copy is the whole entry); the chain keeps its root bone, the bones
  left out under it and its colliders, and becomes the user's. Onto a collider it takes the shape, size and offset;
  the collider keeps its name and bone. A chain's settings don't paste onto a collider nor the other way round: the
  row is greyed with the reason on hover, as is Paste while nothing was copied
- **duplicate** puts the copy right after the original in the list order and picks it: a chain on the same root bone
  (the user's), a collider under a free name (`Hips 2`, as toggle copies are named)
- **menu key / Shift+F10** opens the menu of the focused row, or of the picked one when nothing has the focus; it
  then sits under the row, its first row has the focus (Tab moves, Enter picks, Escape closes) and the focus
  goes back to the row. The toggles tree gets the same, the menu being shared (`views/config/list_edit.rs`)
- **undo**: Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y as in the toggles tree, for every change made in PhysBones (the same
  history: one step per field typed in or pointer drag, started again by a change made elsewhere, not saved)
- no drag and drop of chains (the move buttons and Alt+↑ / Alt+↓ stay)

### built (task 095): "Add toggle" in a mesh's or shape key's right-click menu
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
      labelled after the key without its last on / off / toggle word (`Jacket_off` -> `Jacket`), its values from
      the name (`Jacket_off`: 1 while off, 0 while on). It starts in the state whose value is nearer the key's
      default value (task 075), so the avatar loads as now. The key gets the purpose Toggle; whatever it had
      (slider, viseme, ...) is replaced, as picking Toggle in its dropdown does
- **not twice**: while a toggle exists that does nothing but switch that mesh (one mesh action, not a cycler) or move
  that key, the row is greyed and says which toggle on hover. A toggle that does more (an outfit hiding several
  meshes) doesn't count: a toggle of the mesh's own is still added
- the toggle is an ordinary one: the Toggles page edits, moves and deletes it like any other

### built (task 096): a mesh's toggle icon
- **where**: in the meshes table of Meshes & variants (the Base and a variant), after a mesh's name (and its "from"
  note), when toggles show or hide the mesh: a toggle with a mesh action on it, or a cycler with an option that
  sets it (`quick_toggle::toggles_of_mesh`). Toggles the Toggles page hides (every mesh they act on is Off, task
  072) don't count. A mesh no toggle acts on has no icon
- **the icon** (`widgets::icon_link`): the switch icon (the cycler icon for a cycler), muted, the accent colour on
  hover or focus, reachable with Tab and Enter. The hover names the toggle: "Edit the toggle Outfit on the Toggles
  page"; with several it names them all
- **a click**: opens the Toggles page with that toggle picked, the submenus it is in opened, scrolled into view
  (`toggles::State::reveal`). With several toggles, the click opens a menu of them first (as a right-click menu
  looks, `list_edit::click_menu`); picking one goes there
- the page change goes through `Ctx::open_toggle`, which the config view reads after drawing, as "Read files again"
  does through `read_clicked`

### built (task 103): the toggle preview
- under a picked toggle's settings on the Toggles page (a cycler's too), a preview box "Preview · <toggle>" with
  the model faint behind (`views/config/toggle_preview.rs`). The box takes the rest of the side panel: its full
  width and the visible height under the settings (at least the usual inline preview size, decided 2026-12-19):
    - a toggle that only shows or hides meshes (or a cycler): one view, every mesh it shows or hides in the accent
      colour
    - a toggle that moves shape keys: two views side by side, **Off** and **On**: each key's mesh (light grey) with
      its keys at their off and on values, the edges a key moves in the accent colour, and the meshes the toggle
      shows in that state in the accent colour. Both views are framed alike (on everything the toggle changes, in
      either state), so they compare; each turns on its own
- nothing for a toggle that changes nothing the preview draws (no actions set up, only material swaps)
- the shapes come from the derive's preview file (generation.md, material preview, shape keys); a key the file has
  no shape of (a file written before, a key gone) shows "The preview has no shapes for Body.Smile yet" with a
  "Read files again" button instead of the views
- the views turn, move and zoom like the other previews; Off meshes are left out (Ctx::wireframe)

### built (tasks 097, 099, 102): what a toggle changes, in grey after its name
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

### built (task 106): each toggle's Starts in the tree
- every toggle row of the toggles tree ends in its start checkbox (ticked: on when the avatar loads; the same value
  as Starts in its settings; task 111 made it a checkbox, was `[ Off | On ]`), under a muted **Default** heading
  over the column, every box at the same x; a cycler (its start is an option) and a slider have none. The tree keeps
  that width on the right (`toggles::starts_width`); the name and details fit in the rest. A box has no visible
  label (so all of them paint together) and is read out as "<toggle> starts on"
- a click flips one toggle; pressing a box and dragging up or down paints its new value over every row passed (the
  checkboxes' drag to paint, task 059), one undo step and one save for the whole drag

### built (task 100): the side list is resizable
- the list on the left of Meshes & variants, Toggles and PhysBones (`config::split`) has a handle on its right edge:
  dragged (resize cursor, an accent line while hovered or dragged) it makes the list wider or narrower, between
  180 points and 720 (at most 70% of the page); Left / Right move it by 16 while the handle has the focus; a
  double-click puts the usual width back. Saved in the settings once the button is let go, per project and per
  page (task 105, `sideListWidths`: project id -> page key -> width), so each project's Toggles list keeps its own
  width; a page never dragged has the usual width

### built (task 101): several toggles picked and moved together
- in the toggles tree Ctrl+click (Cmd on macOS) adds an entry to the ones picked together or takes it away;
  Shift+click picks the entries from the picked one to the clicked one, in the order the tree shows them. Picked
  together they have a light background (the last one clicked is the picked one, in inverse video, its settings
  on the right); under the tree "n picked · drag one to move them all". A plain click picks one again, as do
  Escape and picking a submenu
- dragging one of them moves them all: in the tree's order, the first where it is dropped, each next one after
  the one before (into a submenu: all of them there). They can't be dropped onto one of themselves. One undo step.
  The drag shows `Name +n` by the pointer
- submenus aren't picked together; the other commands (copy, delete, ...) still act on the picked one only. Adding
  or deleting entries, undo and redo end the selection

### built (task 096): a mesh's toggle icon
- **where**: in the meshes table of Meshes & variants (the Base and a variant), after a mesh's name (and its "from"
  note), when toggles show or hide the mesh: a toggle with a mesh action on it, or a cycler with an option that
  sets it (`quick_toggle::toggles_of_mesh`). Toggles the Toggles page hides (every mesh they act on is Off, task
  072) don't count. A mesh no toggle acts on has no icon
- **the icon** (`widgets::icon_link`): the switch icon (the cycler icon for a cycler), muted, the accent colour on
  hover or focus, reachable with Tab and Enter. The hover names the toggle: "Edit the toggle Outfit on the Toggles
  page"; with several it names them all
- **a click**: opens the Toggles page with that toggle picked, the submenus it is in opened, scrolled into view
  (`toggles::State::reveal`). With several toggles, the click opens a menu of them first (as a right-click menu
  looks, `list_edit::click_menu`); picking one goes there
- the page change goes through `Ctx::open_toggle`, which the config view reads after drawing, as "Read files again"
  does through `read_clicked`

### built (task 097): what a toggle changes, as icons in the toggles tree
- a toggle's row (a cycler's too, and a shape key slider's) keeps its icon on the left (switch, ring, slider) and
  gets muted icons at its right end, after the note, for what it changes: a wire cube for meshes shown or hidden,
  the shape key diamond for keys moved, a ball with a shine (`Icon::Material`) for materials swapped. Each kind
  once, in that order, so they form a column down the tree; a cycler's come from its options' actions
  (`toggles::kind_icons`). Submenus have none
- the kinds' names ("Shows or hides meshes", ...) are in the row's accessibility description after the note, and on
  hover over the icons (`widgets::tree_row`'s `kinds`)

### built (task 098): tables sorted by a click on a column's header
- a left click on a sortable column's header sorts the table by it ascending, the next click descending, the next
  puts the rows back in their own order (the model's). A click on another column's header starts it at ascending.
  The sorted column's name is in the text colour with an accent `▴` / `▾` triangle in the gap after it (drawn,
  not text, so the column never changes width); the others look as before (muted). Reported as column headers
  with their sort direction. Per table, kept while the app runs, not saved (`views/config/sort.rs`)
- text is compared without case and with numbers by value (`Hair 2` before `Hair 10`); equal values keep their own
  order
- which columns: only those the table doesn't edit, so rows don't move while the user drags a slider or paints
  switches (doc/ui.md, tables: drag to paint)
    - Meshes & variants, the Base's and a variant's meshes: Mesh, Triangles
    - Shape keys: Shape key, within each mesh / section group (the groups stay in model order)
    - Textures, sizes per texture: Texture, Used by, Source size, Memory (VRChat). A size or format picked moves its
      row once when the table is sorted by memory
- not (yet): the lists edited like a file tree (Toggles, PhysBones), which have their own order the user moves rows
  in; the results and validation tables

### built (task 070): the menu colour's formats
- the colour row of the top menu and of a submenu: swatch (picker), the text field, ✕, a `[ HEX | RGB | HSV ]`
  switch, ⓘ. The field shows the stored colour in the chosen format and reads what is typed in it; the placeholder
  says how to write it (`#rrggbb`, `r, g, b`, `h, s%, v%`). `avatar.json` keeps `#rrggbb` whatever the format
- HEX: with or without `#`, also the short `#rgb` (`f80` is `#ff8800`), any case. RGB: three numbers 0–255. HSV: hue
  0–360, saturation and value 0–100 (`%` and `°` may be typed). Commas or spaces between, `rgb( … )` / `hsv( … )`
  around them are fine (`views/config/colour.rs`)
- text that is no colour in the chosen format shows how to write it under the field and leaves the colour as it
  was; while the field has the keyboard the text stays as typed, afterwards it shows the stored colour again.
  Emptied: the platform's default colour. Before, text that was no colour was stored as typed
- the format is HEX on every start (not saved, like the messages filter)

### built (task 059): drag to paint the joined choices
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

### built (task 072): meshes that are Off hide their setup
- a mesh set to Off in Meshes & variants (the Base) hides what only belongs to it in the other parts; its settings
  stay in `avatar.json` and show again, unchanged, when it is turned on (rules in doc/config.md, meshes that are Off)
- Shape keys: the mesh's groups are left out; its visemes and eyelids no longer mark other keys' choices as taken.
  Toggles: entries that only act on Off meshes are left out of the tree (a submenu only they make is not shown);
  moving an entry up or down passes over them. In a toggle that is shown, an action on an Off mesh keeps its mesh
  (listed in the dropdown, which otherwise offers only meshes that are on) and says "Off in Meshes & variants".
  PhysBones: chains that only move Off meshes are left out (move buttons pass over them). Textures and the Resonite
  part's shaders: materials only Off meshes use are left out. A variant's toggle start states: toggles only on Off
  meshes are left out, their start states kept (not listed as gone)
- each of these parts says how many entries it hides ("2 entries hidden ⓘ" since task 073; the ⓘ and the note's
  hover say they only belong to meshes that are Off and that the settings are kept). The "no longer in the model"
  lists are unchanged: they check against the whole model, so hidden entries are never offered for removal
- the messages drawer leaves out warnings about an Off mesh, its shape keys or a material only Off meshes use;
  Statistics counts only the chains and toggles that are built

### built (task 107): toggles on what the model lost are archived
- a toggle, cycler or slider whose actions act on a mesh, shape key or material that is no longer in the model, and
  on nothing else that is (the rest only on meshes that are Off), is archived: left out of the toggles tree like an
  entry on Off meshes (a submenu only archived entries make is not shown, moves pass over them), its settings kept
  in `avatar.json`. It is back, unchanged, once the model has what it acts on again (`menu_tree::item_archived`)
- an action not set up yet (no mesh or key picked) is not missing, and nothing is archived before the model is read.
  A toggle that still acts on something in the model stays, its missing names marked "(not in the model)"
- under the tree "2 entries archived ⓘ" (the hover says why and that the settings are kept), next to the count of
  entries hidden for Off meshes, which no longer counts archived ones
- out: the outputs are unchanged (what they do with a missing name is as before); other parts keep their own
  "no longer in the model" handling

### built (task 073): short hidden note, unused files box, no stale materials
- the note of hidden entries (`Ctx::hidden_note`) is short, "51 entries hidden", followed by an ⓘ ([`widgets::tip`]);
  the reason (only meshes that are Off use them, their settings are kept) is the ⓘ's hover and the note's
- Textures, **Unused files**: a [`Section::collapsible`] box, closed by default (a one-line box: `▸ Unused files ⓘ 3`);
  the count of unused files is in the warning colour. Closed, its rows (thumbnails, names, "Use for…") are not drawn
  at all, so a project with many loose files costs nothing until it is opened. Open or closed is kept for the
  session (`textures::State`), not saved
- Textures and the Resonite part no longer list "These materials are set up but no longer in the model". The
  settings of such a material (its texture choice, its Resonite shader) stay in `avatar.json` and are used again
  when the material comes back in the model. The other "no longer in the model" lists (meshes, shape keys, first
  person) stay
- those "no longer in the model" lists (`config::stale_list`) are [`Section::collapsible`] boxes too, closed by
  default (`▸ Meshes set up but no longer in the model 4`, the title and count in the warning colour); open, each
  name has its remove button. Open or closed is kept for the session per list (egui memory), not saved


### built (task 093): fixed names, a slot per box
- decided with the user (2026-12-18): the standard's variable names can't be edited, that is the point of the
  standard; the name is plain text. Instead each context box has "Add to [ ... ]" under "Write these": **Each on its
  part** (default: a bone's variable on the bone, a material's on its slot), **A new slot** (a name field follows,
  `Variables` at first; made under the root, boxes naming the same slot share it) or any slot of the avatar (the
  custom spaces' slot list: root, Systems, the context menu, proxies, meshes, bones). Read out as "Add to:
  <context>". The variables still point at their parts; the material drivers stay on the meshes
- (task 108, decided 2026-12-19) **New slot** is the default and first in the list (`Variables`, left out of the
  project file while unchanged); **Each on its part** is written as `{"type":"own"}`. Renamed: "A new slot" ->
  "New slot", "The avatar's root" -> "Avatar root" (also in the custom spaces' slot list). The Target column says
  what a variable points at in a few words ("Blendshape (shared)", "Head proxy - viseme analyser", "Lip sync -
  strength", "Wearer (when worn)")
- the last column is "Target"
- no Status column (the user): the first column says it. A switched row has its checkbox (hover: Written / Off); a
  row that needs a value has a warning `!` (hover: fill in its field under Target); a row that can't be written has
  a muted `–` read out as "Not supported" (hover: why); a value row that is written a green `√`. The proposals'
  table drops the column too (every proposal is not written). Custom space variables the same: `√`, or `!` with the
  problem on hover, in the first column

### built (task 094): variables set up in the Target column, a new slot placed in a preview
- asked for by the user (2026-12-18): every variable that can be set up has its field where it is listed, under
  Target
- **colours** (`colorX`: the menu colour, `Color.Primary` / `.Secondary` / `.Tertiary`, a custom space's colour):
  a `#rrggbb` text field and egui's colour button beside it (`colour::hex_field`), both editing the same text; the
  field is in the warning colour while it holds no colour, empty is unset (the picker then starts white). Read out
  as "<variable> value" and "<variable> value picker"
- **slots** (`Booper`, `MenuToggles`): a dropdown "Not set" / "A new slot" / the avatar's slots (the custom spaces'
  list). A new slot shows the slot picker (task 127, below; its path starts as the variable's name), the
  position sliders (`X cm` ..., ±50 cm dragged, 10 m typed) and rotation sliders (`X °` ...), and **Place in
  preview**. A custom space's `Slot (new)` has the same fields and button
- **Proposals**: the box (still closed at first) has "Write these" and "Add to" like the contexts, then the table
  `mark | Variable | Type | Target` in the wiki's order: the writable ones as the other rows (`!` until set, `√`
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

### built (task 127): one slot picker for new slots and targets
- asked for by the user (2026-12-21): every place that picks where a NEW slot goes, or a TARGET something is added
  to (variables, components), uses one control, `widgets::SlotPicker` (`widgets/slot_picker.rs`;
  `views/config/custom_spaces.rs::pick_slot` gives it the avatar's slot list and the texts). A slot that is only
  referenced (a custom `Slot` variable, `Booper` / `MenuToggles` pointing at a slot of the avatar, the toggles'
  mesh dropdowns) keeps the plain dropdown. Future fields: ask the user which one they get
- **the control**: `[■][ Avatar root ▾ ] / [ path ]`
  - **colour**: a square in the colour of the slot the picker makes, crossed while it has none (the default); a
    click opens egui's colour picker and **No colour**. Written as Resonite's rich text tag on that slot's name,
    `<color=#rrggbb>Name</color>` (checked on wiki.resonite.com/Text_formatting, 2026-12-21: `<color=…>` takes
    `#rrggbbaa` with the alpha optional, `#rgb` and colour names; the app writes `#rrggbb`). Only the slot the path
    ends in is coloured; the ones made along the way get plain names. Shown only while the picker makes a slot:
    always for a new slot, for a target while its path is not empty
  - **slot**: the searchable dropdown of the avatar's slots (root, Systems, the context menu, proxies, meshes,
    bones), the avatar root by default
  - **path**: the slots below the picked one, `/` between levels; each that is not there is made when the package
    is written (once: pickers naming the same path share it). No prefix field (dropped by the user: the dropdown
    already says where the path starts)
  - under the row: for a **new slot** an error while the path is empty ("A new slot needs a name: type it after the
    slash"; the field's line in the warning colour; nothing is written: the box's variables, the slot variable or
    the custom variable say "needs a name"); for a **target** an info note while the result is the avatar root
    ("Components are better not added to the avatar root: …")
  - read out as "<what> colour" (value `#rrggbb` or "No colour") and "<what> path"; the dropdown by its value
- **where**: a standard box's and a custom space's **Add to** (`[ New slot | Each on its part | A slot of the avatar ]`
  then the picker: New slot as a new slot, `Variables` under the root by default and left out of the project file
  while unchanged; A slot of the avatar as a target, the avatar root until another is picked); `Booper` /
  `MenuToggles` on **New slot** and a custom space's `Slot (new)` (a new slot, the path the variable's name at
  first); the placement window under the view
