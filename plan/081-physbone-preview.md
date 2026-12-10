# 081 PhysBones: a preview of the chain, its bones and colliders, as Unity or Resonite gets them
status: done
depends: 023, 062, 076

## goal
The PhysBones page gets the 3D preview the Meshes & variants and Textures pages have: the bones, the picked
chain's bones highlighted, and the colliders where they sit, with a `[ Unity | Resonite ]` switch: Unity draws a
capsule as a capsule and a plane as a plane, Resonite the row of spheres a capsule becomes and no plane (dropped).
So a collider's offset and axis can be checked before building.

## scope
- in: the derive writes each bone's rest axes (`Bone::axes`), so offsets and a capsule's axis can be placed
- in: core builds the bones and colliders as line wires (`wireframe::rig`), the capsule's spheres shared with the
  Resonite writer
- in: the preview column on the PhysBones page (`config::physbones`), under the content on a narrow page
- out: dragging colliders in the preview; showing the Resonite per-child split (076) in the preview

## done when
- core tests: a bone's frame places an offset collider (X mirrored, as both targets import it), a capsule along
  the bone's Y, Resonite spheres the same as the writer's, a plane only for Unity
- derive test: the bones have axes
- UI test: the preview shows for a chain and a collider, the switch changes what is drawn, a plane says it is left
  out for Resonite
- doc/ui.md, doc/mapping.md (the offset's axes), doc/generation.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/mapping.md: dynamic bones, colliders; doc/ui.md: PhysBones, mesh preview (task 062); doc/generation.md:
  derive
