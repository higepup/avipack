# 165 the 3D previews show the model's own shading
status: done
depends: 051, 054, 079, 152

## goal
Asked for by the user (2026-12-23): "we should probably respect the faces shading in the preview renderer". Every
triangle was shaded flat, so smooth models looked faceted.

## scope
- in: Blender's corner normals in the preview file (smooth and flat faces, sharp edges, custom normals), a new format
  version; the filled previews shade each corner by them, in both lenses, textured or not
- in: mirrored and turned over faces as bright as others; cut and decimated triangles; files from before shown flat
- out: moved faces (the Toggles and Bones previews draw lines only), a depth buffer or a GPU callback, other lights

## done when
- tests: flat, smooth and sharp faces and a mirrored object through Blender from `.blend`, FBX and glTF; a material
  simplified for its size stays smooth; the corners' shading from both sides, turned over and without normals; cut
  triangles; the Decimated switch's normals; a file from before reads and the model is read again
- snapshots of smooth, flat, sharp, custom, mirrored and turned over parts looked at, before and after
- the time to draw 100 000 triangles and the file's size compared with before

## spec
- [ui/previews.md](../doc/ui/previews.md) "the model's own shading"
- [generation/material_preview.md](../doc/generation/material_preview.md) "surface", "normals", "decimated"
