# 117 Bones preview: dances, the whole model, bone dots
status: done
depends: 114, 115

## goal
The Bones preview plays slow dances on the avatar (the model moving with its bones by the weights, the chain
simulated on Resonite), draws the model with every edge, and puts dots on the bones' heads. The "Read files again"
weight note is in the warning colour.

## scope
- in: `wireframe::dance` (procedural dances on humanoid bones, posing, linear blend skinning); the simulation takes
  the pose (root turning, colliders on their bones) and gives the chain bones' transforms; the preview file keeps
  up to 250 000 edges a material (format version 8)
- in: dropdown + Play / Pause (painted icons) + Rest pose; the whole model with the weight paint; dots
- out: VRChat simulation; dances from animation files; camera changes (focus orbit, zoom to pointer: later)

## done when
- core tests: turns and skinning; every dance moves the rig and children follow; the simulation's goals turn with
  the root and its transforms move the model
- UI test: a dance moves the model, Rest pose puts it back, VRChat simulates nothing, Resonite's chain moves
- docs updated; fmt, clippy, workspace tests pass

## spec
- [ui/bones_preview.md](../doc/ui/bones_preview.md) task 117, task 115; [generation.md](../doc/generation.md) material
  preview, size
