# Textures page
Part of the UI docs ([index](../ui.md)): thumbnails and the lightbox, the texture match text, texture size / format, right-click assignment, unused files.

## texture thumbnails
- one size everywhere (`Metrics::thumbnail_size`, `Ctx::thumbnail_target`) and one gap between two side by side
  (`Metrics::thumbnail_gap`): the materials table and the size table look the same (task 139)
- a small preview wherever textures are listed: texture file inputs, the maps the automatic match uses per
  material, the maps of a user override
- **a used texture is shown as the engine gets it** (task 156, asked for by the user): thumbnail, hover preview and
  lightbox show the file the repacking would write (generation/textures.md, texture repacking), with its packing,
  conversions, defaults and max size, not the source. That is the Textures table, single maps, the size table and
  Statistics' slots. Shown as they are: the Inputs tab, unused files, menu icons, and a map no shader of the project
  has a slot for
  - the thumbnail and hover show Unity's file, Resonite's when Unity gets none; a row of the size table its own file,
    Statistics each platform's. The lightbox gets `[ Unity | Resonite ]` before the channel switch when the engines
    get different files; one file for both names both
  - several maps packed into one file (metallic, roughness) show the same picture: each keeps its own thumbnail, as its
    texture menu is about that source
  - hover: "Body_PoiyomiPacked.png · Unity · 2048 × 2048 px" (the written size), the picture, "Made from:" and the
    source paths. Lightbox: the written file's name, size, engine (when there is no switch) and role, and under them
    "Made from: metallic.png, roughness.png" (full paths on hover)
  - a metallic + smoothness map with smoothness 0 (alpha 0 in many Painter exports) is solid in Unity (Poiyomi keeps
    smoothness in green; alpha is 1) and only the checkerboard in Resonite's RGBA (smoothness is alpha there); no
    texture type gets a drawing of its own, the channel switch shows the colours
  - GPU compression (BC / DXT, crunch) and what the engines do on import (mipmaps, normal map swizzle) are not simulated
- decoded and shrunk off the UI thread (`avipack_core::textures::ingest::thumbnail`, also PSD and EXR, EXR clamped
  as stored), kept per path and size as egui textures; a checkerboard while loading and behind transparency, a
  crossed-out box with the error on hover when the file can't be read. After a derive each file is checked again (size, modification time) and
  decoded again when it changed. A written file is made in memory (`repack::preview`), cached under its layout, source
  files (checked the same way) and max size, and made again when one changes; while only the max size changed the
  picture before stays. Nothing is written to disk
- larger 2D previews (task 074), every thumbnail: hovering shows the path (a used texture: see above) and the texture up to 192 points on its
  longer side (`Metrics::texture_preview_size`) in the tooltip, next to any text the place adds (role and file in
  the Textures table). A left-click (or Enter / Space while focused) on a clickable thumbnail (Textures table,
  single maps, Unused files, Inputs tab) opens the **lightbox**: a modal over the dimmed app with the file name,
  its size in pixels (`16 × 16 px`) and role when the derived data knows it, a close button, and the texture as
  large as 90 % of the window allows (aspect kept, small ones enlarged) on the checkerboard. Escape, a click
  outside or the close button closes it. A right-click keeps opening the texture menu (task 042). The larger
  images come from the same cache, decoded off the UI thread at the next power of two of the shown size (64 to
  4096 px), so a resize or a second look decodes nothing again; the checkerboard with "Loading preview…" shows
  meanwhile
- channels in the lightbox (task 149): `[ RGBA | RGB | R | G | B | A ]` beside the title, under it when the window is
  too narrow. Every texture is drawn the same way and has the same switch, whatever its role; it starts at RGBA each
  time the lightbox opens. RGBA: colours with transparency on the checkerboard, as in the thumbnails. RGB: colours
  solid, alpha ignored. One letter: that channel as solid grey, 0 black, full white. The values are the stored ones,
  without colour conversion. A is disabled, with the reason on hover, for a file without an alpha channel.
  Why: a map can keep data in alpha (smoothness), and alpha 0 hides its colours in RGBA
  - the shrunk pixels are kept only while the lightbox is open, so a switch converts them off the UI thread and
    decodes nothing; only when the large image was still cached from an earlier look, the first switch decodes the
    file once more. Thumbnails and the hover preview have no switch
  - the window is as wide as the picture, or as the title or switch over it when that is wider (the picture centred)

## texture match text (design)
- texture match text in plain words: how it matched first, then what (task 139): "same name · Body in
  Example.spp", "similar name, check this · Hair_1", "only some words match, check this · single files" (word
  matching, task 046), "chosen · Hair"; no
  percentages. The names compared are the material's (from the model) and the texture set's (Painter texture set, or
  a file name without its role suffix: `Body_BaseColor.png` -> `Body`)

## textures (task 037)
- **textures**: a material's "Chosen" starts from the set that was found; "Single maps (n)…" opens its maps editor in
  the table. Unused files are the loose texture files no material uses (with "Use for…" when their role is known),
  in a box that opens with its `▸` (task 073).
  VRChat max size: 512 / 1024 / 2048 / 4096 as joined choices plus a dropdown with every Unity size (moved into
  Texture size / format by task 080, below)

## Texture size / format (task 080)
- a section of the Textures page under the unused files (`views/config/texture_sizes.rs`), for every target (it was
  "Max size" for Unity only): "Max size for all" (512 / 1024 / 2048 / 4096 joined, a dropdown with every size),
  "Compression for all" (Auto / Small / Balanced / High quality / Uncompressed joined, task 129; for every target,
  High quality too; "Compressed (as before)" / "High quality (as before)" added only while an old project's value
  uses them, doc/config/textures.md, textures) and the checkbox "Crunch for smaller downloads" (`crunch`), then a table
  of the textures the avatar uses: the files the repacking writes (`textures::size::used`, the same plan the output
  and the estimate use), not the input files, so a packed map is one row and a texture used by several materials is
  one row. A texture only materials of Off meshes use is not listed (the hidden-entries note counts it)
- per row: a checkbox at the very left, under "Select all" (task 139), the thumbnail of the file (a click
  opens it large), the file name, "Material" (those using it), "Source size", the max size (a dropdown: "For all (2048 px)" then every size), "Result size", the size it is
  written at, centred in its column (accent colour when it is scaled down), the compression (dropdown, task 129: "For all: Auto (DXT1 / BC1)" then every intent offered,
  each with the concrete format this texture gets in parentheses: one name when both platforms agree ("High
  quality (BC7)", "Auto (DXT1 / BC1)": DXT1 and BC1 are one format), both where they differ ("Auto (Unity BC4 ·
  Resonite BC1)"), only its own platform's for a texture only one platform uses or a one-platform project ("Auto
  (DXT1)"); crunched adds "crunched", an old project's Resonite side reads "automatic, crunched";
  `views/config/texture_sizes.rs::concrete`) and, with VRChat a target, its
  memory in VRChat (PC) as the performance rank counts it ("≈0.17 MB"). "For all" removes the row's own value
- mass edit: "Select all" and the row checkboxes select rows; with a selection, "n selected:", "Set the size…" and
  "Set the compression…" (the same entries, the intents without a format since the rows differ, applied to every selected row at once, "For all" resets them) and "Clear the
  selection". The selection is the view's (by file name), not saved; rows that disappear leave it
- under the table "3 textures · ≈0.67 MB in VRChat (PC)": the rows' memory, without Poiyomi's own textures (they
  are in the Statistics tab's number). The Statistics tab's VRChat box shows the texture memory on its own row ("Texture memory"),
  so the effect of an edit is seen there too
- the previews (material, whole avatar, Meshes & variants, Inputs placement) load a base colour no larger than its
  file's max size (Unity's file when both targets have one; at most 1024 as before), so a texture set to 256 px
  looks as blurry as it will

## textures by right-click (task 042)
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
  opens the single maps to change the role; the grouping itself is unchanged (generation/textures.md, image gathering)

## Unused files (task 073)
- Textures, **Unused files**: a [`Section::collapsible`] box, closed by default (a one-line box: `▸ Unused files ⓘ 3`);
  the count of unused files is in the warning colour. Closed, its rows (thumbnails, names, "Use for…") are not drawn
  at all, so a project with many loose files costs nothing until it is opened. Open or closed is kept for the
  session (`textures::State`), not saved
- a texture set no material uses is listed there too, before the files (task 160): the warning's text and "Use for…",
  which gives the whole set to a material. The count is of both; closed, the box has a warning triangle
