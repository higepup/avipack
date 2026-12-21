# Meshes & variants
Part of the UI docs ([index](../ui.md)): the Base and variants, On / Off, Full / Decimated, Visible / Hidden, Quest variant, a mesh's toggle icon, meshes that are Off across the pages, the hidden-entries note, the "no longer in the model" lists.

## meshes and variants (design)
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

## meshes & variants (task 037)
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

## a mesh's toggle icon (task 096)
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

## meshes that are Off hide their setup (task 072)
- a mesh set to Off in Meshes & variants (the Base) hides what only belongs to it in the other parts; its settings
  stay in `avatar.json` and show again, unchanged, when it is turned on (rules in doc/config/targets_variants.md, meshes that are Off)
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

## the hidden-entries note and the "no longer in the model" lists (task 073)
- the note of hidden entries (`Ctx::hidden_note`) is short, "51 entries hidden", followed by an ⓘ ([`widgets::tip`]);
  the reason (only meshes that are Off use them, their settings are kept) is the ⓘ's hover and the note's
- Textures and the Resonite part no longer list "These materials are set up but no longer in the model". The
  settings of such a material (its texture choice, its Resonite shader) stay in `avatar.json` and are used again
  when the material comes back in the model. The other "no longer in the model" lists (meshes, shape keys, first
  person) stay
- those "no longer in the model" lists (`config::stale_list`) are [`Section::collapsible`] boxes too, closed by
  default (`▸ Meshes set up but no longer in the model 4`, the title and count in the warning colour); open, each
  name has its remove button. Open or closed is kept for the session per list (egui memory), not saved

## the in-game state (task 132)
While the live link has compared an avatar (doc/ui/bones.md, in-game values), the meshes table of the compared
variant (the Base, or that variant's own table) shows the mesh as it is in the game, read only (the meshes module
has no sync: turning a mesh on needs a new import), in `Palette::in_game` (#00c7ff):
- after **On / Off**: "off" / "on" when the world has the mesh or not otherwise than the project; a dot when the
  same ("Same in the game")
- after **Visible / Hidden** (while On): "hidden" / "shown" when the world's slot active and renderer enabled say
  otherwise; the dot when the same; "driven" when a toggle in the world drives it
- after the mesh's **name**: a small diamond when its material slots, materials or shaders differ, the details on
  hover ("shader of material 1: XiexeToonMaterial in the project, PBS_Metallic in the world")
- under the table: muted "Only in the game: <names>" for meshes only the world has
- nothing is clickable: no Take / Send on this page
- fresh when shown (task 136): showing the compared variant's table (opening Meshes & variants) re-reads every
  mesh's slot, renderer and materials from Resonite and compares again, unless they were read within 2 s (a
  Refresh counts; doc/resonite_link/read.md, the targeted re-read). After the counts line under the table: muted
  "reading…" while that takes longer than 300 ms, "not read again" (warning colour, Resonite's words on hover) when
  it failed; the old state stays
## match scores and Match with… (task 135)
- under the table, muted, before "Only in the game": "In the game: 3 same · 1 only in the project · 95 % matched"
  (the meshes module's counts and match score; hover: what the number means)
- after a mesh's name (with the diamond): "72 % match" for a mesh found by a guess (in-game colour, warning below
  90 %) or "linked by hand"; a mesh the project has and the game not, or found by a guess, gets `[ Match with… ▾ ]`
  (the meshes in the game, best guesses first with their score; for the session only). Still nothing to Take or
  Send here
