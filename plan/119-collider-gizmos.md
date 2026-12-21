# 119 Bones preview: collider gizmos, colliders in #00c7ff
status: done
depends: 081, 117, 118

## goal
Colliders are edited in the Bones preview with handles (move along the bone's axes, radius, a capsule's height),
in a collider's view and in a chain's, and everything about colliders is drawn in #00c7ff; the avatar's other
colliders show faintly. Two checkboxes show or hide the colliders and the picked chain's bone radius.

## scope
- in: `collider_gizmo` (the handles as a `wire_view::Overlay`, combined with the bone dots); edits go into the
  config like a slider's, one undo step a drag (the part's history is recorded after the preview); the view holds
  its frame while a handle is dragged; the handles are named for screen readers
- in: the chain's view: a centre handle per collider, move / size handles on the active one (the last touched)
- in: "Colliders" (on) and "Bone radius" (off) checkboxes, kept while the app runs; the bone radius as VRChat
  (capsules along the bone segments, Radius × Radius curve) and Resonite (spheres a bone, `BaseBoneRadius` × the
  bone's radius modifier, simulated places, virtual tips) use it; core `rig::bone_capsules` / `bone_spheres`,
  `Swing::bone_spheres`
- out: handles for a collider's own Resonite spheres and for a plane on Resonite (none shown); turning a collider
  (the targets have no collider rotation in the config)

## done when
- core tests: bone radius capsules and spheres; the simulation's bone spheres; a drag's change (offset, radius,
  height never below twice the radius)
- UI test: the handles are named; a move and a radius drag change the saved collider, Ctrl+Z undoes one drag a step;
  the same in a chain's view, and a click on another collider's centre makes it the active one; Colliders off hides
  the collider lines and handles; Bone radius adds lines on both platforms
- docs updated; fmt, clippy, workspace tests pass

## spec
- [ui/bones_preview.md](../doc/ui/bones_preview.md) task 119, task 081; [mapping.md](../doc/mapping.md) dynamic bones
