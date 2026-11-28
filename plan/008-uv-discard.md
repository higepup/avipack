# 008 UV discard layer
status: todo
depends: 006

## goal
Build the Poiyomi UV tile discard layer in memory at export, from the toggles that hide parts.

## scope
- in: tile assignment per hide toggle (max 15 tiles), statistics (part sizes, overlaps, partly moved faces) as warnings
- out: the Poiyomi material side (018)

## done when
- the exported FBX has a `UVDiscard` layer with the expected tiles; the source file is untouched

## spec
- references/blender/uv_discard.py
- doc/mapping.md: toggles (no tile discard in Resonite)
