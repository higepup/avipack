# 114 Bones preview: the weight paint by depth
status: done
depends: 081, 113

## goal
With a chain picked, the Bones preview has a Depth slider that snaps to each level of the chain; the faint model's
lines take the weight paint of the bones at exactly that depth, grey to #ffd700.

## scope
- in: the preview file's bone weights (format version 7, `wireframe::Weights`: per point the four largest,
  normalised), written by `avipack_wireframe.py`, kept through thinning, merging (additional models' bones renamed)
  and the faint context
- in: the Depth slider row and the colour steps in `config::physbone_preview`
- out: deforming the model by the simulation (task 115 moves the bones only)

## done when
- core tests: weights round trip, append (bones joined by name), thinning; the Blender derive test reads real weights
- UI test: the slider changes which lines are painted
- docs updated; fmt, clippy, workspace tests pass

## spec
- [ui/bones_preview.md](../doc/ui/bones_preview.md) task 114; [generation.md](../doc/generation.md) material preview, bone weights
