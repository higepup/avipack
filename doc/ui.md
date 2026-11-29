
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

Built (task 034): the target switches are their own view at the top of the centre (`views/targets.rs`), above the
inputs; the last one that is on can't be turned off. Chosen before the first derive, they are saved in an
`avatar.json` that holds nothing but the targets; such a file counts as no config yet, so the first derive still
fills it from the default rules (keeping the targets). Unity off: the Unity project input is hidden but kept (not
read, its `inputs.json` record unchanged, so it comes back when Unity is turned on; switching Unity with a Unity
project given marks the inputs as changed), a Unity project dropped meanwhile is refused; the editors hide UV tile
discard, saved parameters, viseme / eyelid purposes (a key that has one keeps it) and the Unity max sizes. Resonite
off: no Resonite tab, no slider step, no plane-collider note. Per toggle / slider a "Made for" row with one checkbox
per target (locked where the user sets up that platform's toggles) and a note where it is left out; variants offer
only the targets that are on and mark start states of toggles not built for them. Result views (026) follow the
same rule (`OpenProject::targets`)
- show the config that the user can edit
- the meshes picked for export, with a checkbox per mesh to exclude it
- texture output: unity max size (default 2048), per texture or for all
- per slider: the step size used for the resonite cycling value (default 0.1 over 0-1, see mapping.md)

Built (task 025, `crates/app/src/views/config/`):
- shown once the inputs were read. A project without `avatar.json` gets it from the default rules (config.md) right
  after its first derive; reading the inputs again never changes the config. "Start over" (asks once more) replaces
  it with the default rules' guess. What the rules point out is listed with the warnings (not stored)
- every change is saved to `avatar.json` at once (no save button)
- an `avatar.json` that can't be read (a broken hand edit) is never overwritten: the editors are off and the error
  is shown, with a button that replaces it with the default rules' guess
- one tab per part: meshes (export checkbox, decimation with the triangles left, mesh copies), shape keys (per mesh,
  grouped by section, a filter; purpose, viseme / eyelid, toggle and slider settings incl. the Resonite step; a
  viseme or eyelid used by two keys is marked), toggles (label, menu, exclusive group typed or picked from the
  existing ones, actions: show/hide mesh or copy, set shape key, swap the material of a slot), variants (name, Unity /
  Resonite, meshes / copies removed, per toggle the start state: as in the base, or forced; shape key toggles are
  `<mesh>/<key>`),
  PhysBones (chains: root, kind, preset, values, bones left out, colliders; colliders: bone, shape, offset),
  textures (per material: automatic with what was found, chosen by the user (texture set and / or single maps by
  role), or none; Unity max size for all and per file name, loose files), Resonite (shader for all and per material)
- choices come from the derived data. A name in the config the inputs no longer have stays selected and is shown
  as "not in the model"; settings for meshes / keys / materials that are gone are listed with a remove button
- renaming a toggle or collider carries its references along (variant start states, chain colliders); editing a
  chain marks it as the user's (`origin: user`)
- groups start closed (task 033): shape key meshes and sections, a variant's removed meshes and toggle start states,
  a chain's bones. Opening hundreds of rows at once made the first try slow; a shape key filter opens the groups
  with matches
- variants (task 033): one "Remove" checkbox per mesh and copy; a kept copy whose original is removed is marked
  "shown instead of <mesh>" (config.md, variants). Renaming a copy keeps it removed in the variants
- unique names (toggle labels, variants, copies, colliders) are checked in place, an error line under the field; the
  file is still saved
## warnings
- their own panel under the centre (resizable), with its own scroll area: a long list never grows the page. Only the
  rows in view are drawn, one line each (the full text on hover); the translated rows are kept until the derived
  data or the language changes

## texture thumbnails
- a small preview wherever textures are listed: texture file inputs, the maps the automatic match uses per
  material, the maps of a user override
- decoded and shrunk off the UI thread (`avipack_core::textures::ingest::thumbnail`, also PSD and EXR, EXR clamped
  as stored), kept per path and size as egui textures; a spinner while loading, a crossed-out box with the error
  on hover when the file can't be read. After a derive each file is checked again (size, modification time) and
  decoded again when it changed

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

## design (in progress)
Mockups: [mockups/](mockups/README.md) (`doc/mockups/index.html`). Not built into the app yet. Decided so far:
- **layout**: no project column; projects on a start screen (cards) and in a project menu in the top bar. The open
  project has four tabs: Inputs, Avatar setup, Validation, Build. No Next / Back buttons; only real actions (e.g. "Read
  files again"). Avatar setup lists its parts (Meshes, Shape keys, Toggles, Variants, PhysBones, Textures; Resonite
  under Platforms) down the left, so longer translated names fit
- **platforms**: "Make for" with VRChat and Resonite chips in the top bar (clickable, off = outlined and struck
  through). No platform logos: neither VRChat nor Resonite clearly allows their use in a third-party app (Resonite
  calls its icon files protected property); revisit only with written permission
- **platform-specific settings** sit in their own column (or box) per platform, after the shared ones. Shape keys:
  key, purpose, a VRChat | Resonite switch, then a VRChat column and a Resonite column with what only that platform
  uses (viseme, saved, hide faces / slider step); a platform that doesn't apply is greyed out in the switch
- **warnings**: a tab or list entry shows a badge only for warnings that can be fixed there, counted where the fix
  is (an unused texture counts under Textures, not Inputs). Messages fold into a drawer at the bottom with counts per
  kind. The bottom bar only shows while a step runs (progress, Cancel); no "done" or "saved" text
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
  mesh is Unchanged, Decimated or Removed. Triangles before / after and a total per entry. No separate meshes or mesh
  copies editor: the data model stays (Base Decimated = the mesh's `decimation`, Base Off = `excludedMeshes`, a variant's
  Decimated = a mesh copy with decimation that the variant shows instead of the original, Removed = `removed`); the
  editor creates and names the copies itself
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
- texture match text in plain words: "Body in Example.spp · same name", "Hair_1 · similar name, check this"; no
  percentages. The names compared are the material's (from the model) and the texture set's (Painter texture set, or
  a file name without its role suffix: `Body_BaseColor.png` -> `Body`)
- validation, textures: per material where its textures come from and, per platform, the shader and which of its texture
  slots are filled (thumbnails); a map the shader has no slot for, or a slot with no map, is greyed and struck
  through with the reason on hover
