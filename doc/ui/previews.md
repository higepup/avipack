# 3D previews
Part of the UI docs ([index](../ui.md)): the material preview, the mesh preview, Wireframe / Solid / Texture, Off meshes left out, the preview camera and its lens, perspective or orthographic (shared by every 3D preview).

## material preview (task 049)
- **what**: in Avatar setup › Textures, a box "Preview · <material>" shows the faces the material is on as a
  wireframe in the accent purple, with the rest of the model in a very faint muted colour behind it for context
  (decided: without it a small part such as an eye or a strap floats in empty space and is hard to place). Materials
  are often called `Material.002`; seeing the part tells which texture it needs
- **size**: the line at the preview's left is dragged to resize it, for each page on its own (task 151, shell.md "pages
  with a preview")
- **where**: on the right of the page, always, at its full height, and it never scrolls; the materials table, the unused
  files and the output / advanced settings scroll on its left (task 137, shell.md "pages with a preview"; before: under
  the table on a narrow page, [history](../history/ui_shell.md))
- **window**: the app opens maximized (`with_maximized`), so the column shows at once; 1100 x 720 stays the size
  when un-maximized
- **which material**: the first one, until a material's name in the table is clicked (left click; the right-click
  menu of task 042 stays); the shown one's name is in inverse video. The pick is kept while the app runs (not saved)
- **view**: perspective or orthographic (task 152, see "perspective and orthographic" below), auto-framed on the material's bounds (its bounding sphere fills 90 % of the view's smaller
  side, so it fits at any angle), starting a little from the character's right and from above. Drag turns it
  (about the up axis, tilt limited to straight above / below), Shift+drag or a middle drag moves it, scrolling over
  it zooms (the page does not scroll meanwhile), a double-click frames it again. A picked material starts framed
  (task 118: turning about the focused part, zoom toward the pointer, F frames again, see "preview camera (task 118)" below).
  Keyboard: the view is focusable (outlined while focused); the arrow keys turn it (they don't move the focus while
  it has it), `+` / `-` zoom, Home frames it again. Screen readers get "Preview of <material>", the ⓘ text as its
  description, and the angles and zoom as its value
- **drawing**: egui's painter, no GPU callback (the app has none): each edge is a 1 px quad of one mesh, darker the
  farther it is (depth cue, 40 % at the back). The mesh is kept while the material, view, size, colours and data
  revision stay the same, so a still preview costs nothing per frame; at most ~50 000 edges (generation/material_preview.md,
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
  sorted back to front and shaded by how much they face the viewer (45 % at the edge), which is enough to
  read the shape; since task 165 by the model's own normals, see "the model's own shading" below. Over the view's corner: "no base colour texture: shaded only" (faces in the text colour), "loading the
  texture…", or why the file could not be read. The texture is the base colour file that gets written (task 156: its
  opacity map in alpha, EXR colours converted, its max size), Unity's when both targets have one; PBS Specular's own
  albedo is black on metal, so there the source is shown. No other map is drawn. A preview file from before has no faces: "No faces to fill yet.
  Read the files again to see them filled." (the next derive reads the model again for it). Decided: only the base
  colour; normal maps or lighting would not help to recognise the part
- **whole avatar** (task 053): a second switch left of the first, `[ Material | Whole avatar ] [ Wireframe | Texture ]`
  (Material at first, kept while the app runs). Whole avatar frames the whole model (every material's bounds) with a
  camera of its own, so switching back and forth keeps both views; the title reads "Preview · whole avatar".
  Wireframe: the picked material's edges in purple on the faint model (picking another material keeps the camera).
  Texture: every material's faces, each with its own base colour texture (plain grey without one), all triangles
  sorted back to front together so materials overlap rightly; a new egui mesh starts wherever the texture changes
  in that order. No edges in that mode (the faces hide the model). Over the view's corner: "loading the textures…", or
  how many could not be read

## mesh preview (task 062)
- **what**: the Meshes & variants page has the Textures page's preview too (asked for after using it there: "same
  concept"). The same box, view, place and look switch (`wire_view`; `config::mesh_preview`), titled
  "Preview · <mesh>", with `[ Mesh | Whole avatar ] [ Wireframe | Solid | Texture ]` (Mesh and Wireframe at first,
  kept while the app runs, apart from the Textures page's)
- **where**: on the right of the page, as on the Textures page (the Base / variants list and the picked entry's settings
  on its left)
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
  the triangles'. An estimate made in the app (generation/material_preview.md, material preview: decimated), not Blender's result;
  the box's tip says so. Off at first because it costs a simplification per mesh and ratio (cached, so dragging a
  ratio only redoes that mesh)
- **note** over the view's corner: "not in <variant>" when the picked mesh is removed (or Off in the Base); else the
  textures' note in Texture
- **data**: the meshes come out of the material preview's file (generation/material_preview.md, material preview: meshes), picked
  again only when the data revision, the mesh or the kept meshes change. "No preview yet…" with "Read files again"
  as on the Textures page; "This mesh has no faces in the preview." for a mesh without faces

## Wireframe, Solid and Texture in both previews (task 054)
- **switch**: the placement preview on the Inputs tab has the switch `[ Wireframe | Solid | Texture ]` at the top of
  its box (Wireframe at first, kept while the app runs). The material preview's `[ Wireframe | Texture ]` became the
  same three-way switch (decided: it fell out of the shared code for free, and a plain fill shows the part's shape
  without a texture's pattern in the way). One control and one note for both: `wire_view::look_switch`,
  `wire_view::switch_row` with `Under::note` (one line over the view's bottom left corner, cut short with the rest on
  hover: the previews are narrow by default (task 151), where a note in the row of switches took a line of its own and
  moved the view when it came or went; the pointer still turns the view through it) and `wire_view::textures_note` ("loading the textures…", or how many could not be read); the keys `preview-*`
- **placement, Solid**: every material's faces of the main model and of every read additional model (each moved by
  its offset), all triangles sorted back to front together, no edges (the faces hide them). The main model and the
  other additional models in the light grey text colour, the shown one in the accent colour, so it stays apart
- **placement, Texture**: each material's faces with its base colour texture, plain grey without one (the shown
  model's untextured faces stay in the accent colour). The textures are the ones the Textures page shows: the
  derive's automatic assignment with the user's choices of `avatar.json` applied (`textures::assign::assign`,
  made again when the derived data or the texture choices change), else the derive's own `assignments`; an
  additional model's materials are found by their merged names (its clashing names renamed as the last derive did).
  Over the view's corner: "loading the textures…", how many could not be read, or "no base colour textures found yet:
  shaded only" when none is assigned (e.g. before textures were added)
- **material preview, Solid**: the material's faces in the accent colour (its wireframe's colour) on the faint model;
  with Whole avatar every material's faces in the light grey. No note in Solid
- a preview file from before the faces were written (main model or the shown additional model) shows, in Solid and
  Texture, "No faces to fill yet. Read the files again to see them filled." with the "Read files again" button;
  Wireframe still works with it
- the placement's data (`state::Placement`): per file the thinned wire as before plus each material's faces
  (`PlacedModel`), read once per revision / input hash like the wire

## the model's own shading (task 165)
Asked for 2026-12-23: "we should probably respect the faces shading in the preview renderer". Before, every triangle was
flat, so a smooth model looked faceted.
- **what**: in Solid and Texture smooth faces are smooth, flat ones flat, sharp edges sharp and custom normals count, as
  Blender shows the model. In every preview that fills faces: Textures, Meshes & variants (Decimated too), the
  placement preview on Inputs, the new slot's window. Toggles and Bones draw lines only, so shape keys, poses and
  dances move no shaded face; a preview that fills moved faces one day has to move the normals too
- **light**: the same rule as before, 45 % edge-on to 100 % facing the viewer, but worked out at each corner from its
  normal (in perspective along the line from the camera to that corner); egui spreads the corners' colours over the
  triangle. Decided against a GPU callback: this looks right without one
- **both sides**: a face seen from behind counts its normals the other way, so open meshes, mirrored and turned over
  faces are as bright as others. A corner whose normal points away from the viewer on a face that is seen is at the
  45 %, not bright again
- **cut triangles** (texture in perspective, behind the camera): the light is spread evenly over the whole triangle's
  surface, so the pieces show what the whole would
- **without normals** (a preview file from before): flat, as before, until the files are read again; nothing asks for it
- **limit**: the triangles are still sorted by their middle, so of two that cross or are long and close the hidden one
  can show; with a smooth model it stands out a little more than when all were flat
- **cost**: the picture is made on the CPU when the view changes; 100 000 triangles take some 10 ms, as before (a
  smooth model a little less, as it has fewer points to work out; a flat one about a tenth more)

## previews leave Off meshes out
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

## preview camera (task 118)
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

## perspective and orthographic (task 152)
Asked for 2026-12-22: "add perspective view to previews, add a toggle for it, [perspective | orthographic], make
perspective default".
- **switch**: `[ Perspective | Orthographic ]` after each 3D preview's other switches (`wire_view::lens_switch`): Textures,
  Meshes & variants, Toggles, Bones, the placement preview on Inputs, the new slot's window. A row too long for a
  narrow preview goes on in the next line, a switch never broken in two; at the usual width each switch has a line
- **one choice** for every preview, kept in `settings.json` (`previewLens`, left out while it is perspective; an unknown
  value counts as perspective). While a frame is drawn it is in the egui context (`wire_view::with_lens`), so a new
  preview needs only the switch
- **the camera** (`wireframe::View`, `Lens`): both lenses show the plane through the pivot that faces the viewer at the
  same scale. So switching keeps the angle, the pivot and its size, a framed part fills the view about the same, and
  moving and zooming use the same sums; in perspective the point under the pointer stays under it exactly at the
  pivot's depth, and nearly so in front of it and behind it
- **field of view**: 36° across the view's smaller side (the framed part spans about 32°), so the perspective does not
  depend on how tall the preview's column is
- **zooming in** brings the camera nearer, down to 1.2 radii from the pivot (about zoom 2.9); from there on the lens gets
  longer instead. Decided: a camera that only moves ends up inside the model when zoomed in on a detail, one that only
  gets longer makes every close look flat
- **behind the camera**: with a small part framed the rest of the model can reach past the camera. Edges and faces are
  cut at a tenth of the camera's distance; dots and handles behind it are not drawn
- **textures**: egui spreads a texture evenly over a triangle's pixels, without a depth, which is wrong in perspective.
  A triangle whose texture would be off by more than 0.75 px along an edge is halved there until it is not
  (`wire_view::add_textured`). A dense model needs next to no extra triangles, a large flat box some dozens
- **handles**: the arrows, the radius and the height handle move their point along its direction by what keeps it under
  the pointer at its own depth (`Projector::slide`); it stops before the camera and far behind the pivot. Sizes in
  pixels (arrows, rings, dots, lines) are the same in both
