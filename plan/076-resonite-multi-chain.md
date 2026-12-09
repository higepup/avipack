# 076 PhysBones: one Resonite dynamic bone chain per child
status: todo
depends: 023, 034

## goal
A chain in PhysBones gets a checkbox "Resonite: one chain per child" (off by default). With it on, the Resonite
output puts a dynamic bone chain on each child bone of the chain's root instead of one chain on the root: root
Front with children Hair, Hair.004, Hair.009, … gives a DynamicBoneChain on Hair, one on Hair.004, and so on, each
with the chain's settings and colliders, and none on Front. In Resonite that is cheaper than one big chain.

## scope
- in: an optional flag on `PhysBoneChain` (left out of JSON when off, schema updated); the checkbox in the chain's
  editor, shown only when the project targets Resonite; the Resonite writer splits the chain; children in
  `ignoredBones` get no chain; a child with no children of its own gets a chain all the same (as a single bone)
  unless doc/mapping.md says Resonite needs more
- in: whatever the Resonite side counts per chain (Validation / performance, warnings) counts the split chains
- out: VRChat / Unity: the PhysBone stays one component on the root, unchanged; the flag is ignored there

## done when
- core unit tests: a chain with the flag gives one Resonite chain per child (ignored children skipped, settings and
  colliders on each), without it one chain as before; the Unity prefab is the same with and without the flag
- a UI test: the checkbox shows for a Resonite target, sets the flag; it is not there for a Unity-only project
- doc/config.md, doc/mapping.md (dynamic bones) and doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/config.md: PhysBones, targets; doc/mapping.md: dynamic bones; doc/ui.md: PhysBones
