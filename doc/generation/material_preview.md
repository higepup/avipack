# Material preview data
Part of the generation docs ([index](../generation.md)): the preview file the derive writes (wireframe, faces, meshes, decimated, shape keys, bone weights, dance clips), its cache and reuse.

## material preview (task 049)
The Textures part shows the faces each material is on as a wireframe (ui/previews.md, material preview), so a material
without a telling name can be recognised. The geometry comes from the derive step, not the export.
- **source**: the derive script (`derive.py`, module `avipack_wireframe.py`) writes it last, after the model data, for
  the meshes picked for export: each object's evaluated mesh with its modifiers **except armatures**, every armature in its rest position (a mirrored
  half shows whole, rest pose; the basis shape, no shape key mixed in), world space, metres (scene unit scale), Blender
  axes (Z up, front at -Y). Per material: the unique edges of the faces using its slot (quads stay quads, faces of
  empty slots are left out; a slot index past the last slot counts as the last, like Blender), the vertices they use,
  every mesh with the material together. Numpy, vectorised (a 100k-face model takes well under a second); without
  numpy an empty file is written and the derive goes on
- **size**: a material with more than 250 000 edges (`wireframe::MAX_EDGES`) keeps 250 000, evenly spread over its
  list (a sample, not a decimation). Until format version 8 the cap was 30 000; raised 2026-12-19 because the Bones
  preview draws the model whole as its subject (with the weight paint) and the 30 000 looked scattered on a dense
  body. The other views draw the whole model faintly as context, thinned to 20 000 edges (`CONTEXT_EDGES`)
- **surface** (task 051, the textured preview): per material also its faces as triangles (Blender's loop
  triangles) with the render UV map (the one marked for rendering, else the first; none = UV 0, 0): one vertex per
  face corner used, so UV seams stay apart. A material with more than 60 000 triangles (`wireframe::MAX_TRIANGLES`)
  is simplified to about 57 000: its objects get a temporary Decimate modifier (collapse; an object with several such
  materials takes the smallest ratio) and are evaluated once more, and only those materials' surfaces are taken from
  that pass (their edges and the other materials stay as read). Only what is still over keeps an even spread.
  Decided 2026-12-16: the even spread alone left holes all over a dense body (the background showed through as
  black triangles). Format version 4 (the layout of 3) marks these files, so older ones are read again
- **normals** (task 165, the model's own shading): format version 9 gives each surface its vertices' normals, 3 x `i16`
  (6 bytes) each: Blender's evaluated corner normals (`Mesh.corner_normals`, after the modifiers), so smooth and flat
  faces, sharp edges and custom normals come out right, for `.blend`, FBX and glTF alike. World space (inverse
  transpose, so a stretched object is right), on the side the triangle's winding gives: turned over for a mirrored
  object, and for a face whose corners all point clearly to its back. Face corners of one vertex with the same UV and
  normal are now one vertex, which makes a smooth model's file smaller (100 000 triangles: 6.7 MB before, 4.0 MB now)
  and a flat one's larger (7.9 MB). A material simplified to `MAX_TRIANGLES` takes the normals Blender's Decimate gives
  it. All zero: no normal, the triangle is shaded flat. A version 8 file still reads, flat, and the next derive reads
  the model again (`is_current`)
- **meshes** (task 062, the mesh preview on the Meshes & variants page): per material also which object each
  stretch of its edges and triangles comes from, in order (`MeshPart`: object name, where its edges and triangles
  end after the thinning; the even spread keeps the order, so each stretch is the picks inside it). The merge renames
  an additional model's clashing mesh names (`AdditionalModel::meshes`) as it does its materials.
  `ModelWireframe::meshes` picks the meshes asked for out of every material. A file before version 3 has none: a
  material then counts as on every mesh that has it in a slot (right unless meshes share it), until the next derive
  reads the model again (`is_current`)
- **decimated** (task 079, the mesh preview's Decimated switch): the app simplifies a mesh's preview faces to its
  ratio itself (`wireframe::decimated`, meshoptimizer's quadric edge collapse through the `meshopt` crate), every
  material of the mesh together; face corners at the same place with the same UV and material are welded first, so
  UV seams and material borders stay seams (not the normals: flat faces share no corner and could not be simplified; each
  corner left takes the nearest to its triangle's side of the normals its place had, and a triangle left between
  corners of flat faces is flat); the result is triangles, the edges are theirs (welded by place, a seam
  draws one line), thinned to `MAX_EDGES`. Decided against running Blender's collapse for the preview: a Blender
  start per ratio tried takes seconds, the app's simplification milliseconds. Its triangles are like Blender's, not
  the same; a material over `MAX_TRIANGLES` is simplified from the preview's already simplified faces
- **shape keys** (task 103, the toggle preview on the Toggles page): format version 5 adds, after the materials, each
  picked mesh with shape keys (`wireframe::KeyMesh`): its own vertices (the mesh data, **no modifiers**, so a
  mirrored half shows as a half), world space in the rest pose (the object's evaluated world matrix while the
  armatures rest), every one of its edges (decided 2026-12-19: the preview's focused mesh is shown whole; version 5
  kept an even spread of 20 000 and showed it as scattered lines, so format version 6 has them all and a version 5
  file is read again),
  and per key (not the reference key) the vertices it moves and by how much at value 1, against its relative key
  (moves under 1e-6 m left out). Read straight from the key blocks (`foreach_get`), so no evaluation per key: a
  mesh with a hundred keys adds milliseconds. The merge renames and moves an additional model's key meshes as its
  materials. Decided against shaping the material wires: they are thinned and simplified, so their vertices no
  longer match the mesh's. A version 4 file is read again (`is_current`); until then the preview says the shapes
  are missing
- **bone weights** (task 114, the Bones preview's weight paint): format version 7 gives each material, after its
  meshes, its points' bone weights (`wireframe::Weights`): the bone names (vertex groups named after a bone of an
  armature in the scene; other groups are left out) and per point the four largest weights scaled to add up to 255,
  as the targets keep four, normalised. Read from the evaluated mesh (modifiers but the armature, as the edges; a
  mirror's mirrored groups come along), carried through the thinning, the merge (an additional model's bones renamed
  to the main armature's, `AdditionalModel::bones`) and the faint context. A version 6 file is read again
  (`is_current`); until then the preview asks for it
- **dance clips** (task 120, the Bones preview's motion-capture dances; `wireframe::clip`): files in
  `assets/animations/<id>.avclip`, embedded with `include_bytes!` (sources and terms in
  `assets/animations/NOTICE.md`, not the app's MIT license). Format (version 1): `AVCL`, version, fps (30), frame
  count, then per humanoid bone (Hips, Spine, Chest, UpperChest, Neck, Head, shoulders to hands, upper legs to toes;
  stored by its index in `clip::BONES`) its rest head relative to the hips and, for a chain's last bone, the
  direction it points; then per frame the hips' shift (3 `i16`, 1/8192 hips height) and per bone a quaternion as the
  three smallest parts in 15 bits each (6 bytes). About 4 KB a second. A rotation is the bone's **world** turn from
  the source's rest pose, in the rest pose's Blender axes; the shift is in hips heights (the hips' height above the
  feet's joints), centred sideways (the travel over 1.5 s taken out, round the loop, so the dancer stays in view)
  and 0 for standing. **Retargeting** (`clip::pose`): each of the avatar's humanoid bones (`humanoid_bones`, as the
  procedural dances) is first turned by the shortest turn from its rest direction to the source bone's (the
  direction to the next humanoid bone both rigs have, e.g. upper arm to lower arm; a hand, head or toes by its own
  Y axis against the clip's direction, else as its parent was made up), then by the clip's world turn, about its
  head, the head carried by its parent; so an A-pose avatar plays a T-pose capture with its arms where the source's
  were. A bone the clip or the rig lacks goes with its parent; the hips' shift is scaled by the avatar's hips
  height. Not kept: the twist about a bone's own axis when the rest poses' bones are twisted differently, fingers,
  foot contact (feet can slide or float a little on other proportions). **Made** by the dev tool
  `cargo run -p avipack-core --example dance_clips -- <bvh dir>` (`clip::bvh`: BVH read as text, Y up, facing +Z,
  turned into Blender axes; resampled to 30 fps; the 8 to 15 s loop in a part of the file whose end best matches
  its start, the last 0.3 s faded into the frames before the start; turned to face forward on average). The BVH
  files are not in the repo
- **not the export's GLB**: decided against reusing it. The GLB only exists during a build (generation removes its
  cache files), is made only for Resonite, and comes after decimation; the preview is needed right after the first
  derive. An extra Blender run just for the preview would cost seconds on every derive; writing it during derive's
  own run costs little
- **file**: per model input (main and each additional model), `<cache>/preview/<hash>.wire` named by its
  `inputs.json` hash (storage.md, cache), in a small binary format (`avipack_core::model::wireframe`: `AVWF`, version,
  then per material its name, positions as f32 and edges as u32 pairs; version 2 adds the surface: vertices as
  position + UV, 5 x f32, and triangles as 3 x u32, since version 9 followed by its normals (count, 3 x i16 each); version 3 adds the meshes: per part its name and where its edges
  and triangles end, u32 each; little endian; versions 1 and 2 are still read, without what they lack); not
  in `derived.json` (a
  large model gives megabytes of numbers). Reading checks every count against the file's length and every index
  against the positions
- **reuse**: the file is part of the model's result: an unchanged model (or additional model) whose file is gone
  or of an older version (`wireframe::is_current`, task 051: so the textured view gets its faces)
  (cache cleared) is read in Blender again, like an unchanged `.spp` whose export is gone. After a derive, files of
  inputs that are no longer there (or changed) are deleted (`wireframe::prune`)
- **additional models**: each file's wireframe is read with its materials renamed as the merge renamed them
  (`AdditionalModel::materials`); a piece keeps its place (world space), so it lines up with the main model.
  `wireframe::for_model` puts them together; a material name that comes twice gets both parts
- test: `crates/core/src/model/wireframe/tests.rs` (format, broken files, thinning, merging, framing and the camera),
  `crates/core/tests/blender_derive.rs` (the real script: materials, edge counts, mirror applied, world positions)
