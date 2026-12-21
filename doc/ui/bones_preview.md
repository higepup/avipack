# Bones preview
Part of the UI docs ([index](../ui.md)): the Bones preview: bones and colliders per platform, weight paint by depth, Resonite's chain simulated, dances and motion-capture clips, bone dots, collider gizmos.

## Bones preview (task 081)
- **what**: the PhysBones page has the other pages' preview box (`config::physbone_preview`, the view of
  `wire_view`), in a column on the right of a wide page, under the content on a narrow one. Asked for to see where a
  collider ends up in Resonite
- **shows**: the faint model, every bone as a line from its parent's head to its own (a bone with no child gets a
  5 cm stub along its axis), in grey; the picked chain's bones (root and below, without the left-out ones and what
  is below them) in the accent colour, with the chain's colliders (in #00c7ff since task 119, first in the info
  colour); a picked collider: its bone in the accent colour and the collider. Title "Preview · <root bone or collider>"; framed on what is highlighted (at
  least 24 cm across), a new pick frames it again
- **`[ VRChat | Resonite ]`** (only when the project is built for both; else the one target): VRChat draws a sphere
  as three circles, a capsule as its outline and the circles at its end caps, a plane as a 15 cm square with its
  normal; Resonite a capsule as the row of spheres the package gets (`resonite::bones::capsule_centres`, the same
  code) and no plane. Note beside the switch: "left out for Resonite: <colliders>"; on data read before the bones
  had axes, "Read files again to place offsets on the bones' own axes."
- **axes**: an offset is in the bone's own axes as both targets read them (mapping.md, dynamic bones; the lines are
  `wireframe::rig`)

## weight paint by depth (task 114)
- **what**: with a chain picked, a **Depth** slider sits on its own row under the preview's switches (0 the root,
  then each level below it; it snaps to whole depths, arrow keys step it), with "<depth> · <bones at that depth>"
  beside it. The faint model's lines take the weight paint of exactly those bones (not the ones above or below):
  grey with no weight, up to #ffd700 at full weight, in 8 steps (an edge's weight is the mean of its two ends').
  Asked for to see which part of the mesh each level of a chain moves. Shown on both platforms; a picked collider
  or nothing picked has no slider
- **data**: the weights come from the preview file (generation/material_preview.md, bone weights); a file from before says "Read
  files again to see the weight paint." beside the slider, in the warning colour (asked for 2026-12-19: data is
  missing, not a remark)

## Resonite's chain simulated (task 115)
- **what**: on Resonite (the switch, or a Resonite-only project) the picked chain is simulated as Resonite's
  `DynamicBoneChain` moves it (`wireframe::swing`): gravity and the local force bend it, the colliders push it out,
  and while the avatar dances (task 117) it lags and swings by its Inertia, Inertia force, Damping, Elasticity and
  Stiffness. The chain's bones are drawn where the simulation has them, and the model's lines weighted to them
  follow (each bone aimed at its only child, as Resonite turns it). Standing still, the chain settles. (First built
  with a "Swing" checkbox that slid the avatar sideways; replaced by the dances the same day)
- **VRChat is not simulated** (decided 2026-12-19 by the user): on VRChat the chain moves rigidly with its parent
- **how**: written from studying how Resonite's own build steps a chain (the user allowed it; our own code, nothing
  copied): parents first; the root follows its bone; Inertia carries the root's movement; the goal is the rest
  offset turned by the root's rotation at the parent's new place; spring, damping (never past a stop), Inertia force
  times the root's velocity, gravity; then the Stiffness distance, the colliders' spheres (moving with their bones),
  the length from the parent, and a speed cap of twice what the bone moved. Fixed steps of 1/60 s (Resonite steps
  once a frame), at most 6 a frame. Resonite's vectors turn into the preview's axes as `(x, y, z) -> (-x, -z, y)`.
  Not simulated: grabbing, and the players' own colliders (head, hands, body)

## dances, whole model, bone dots (task 117)
- **dances**: beside the platform switch, a dropdown of slow dances (Sway, Step, Twist, Wave) and `[ ▶ Play ]` /
  `[ ❚❚ Pause ]` (painted icons); paused mid-dance, "Rest pose" puts the avatar back. A dance turns a few humanoid
  bones (hips, spine, chest, head, arms, legs; found as the additional models find them, `humanoid_bones`) about
  their heads and shifts the hips, procedurally (`wireframe::dance`); every bone below follows. The model moves with
  the bones by its weights (linear blend of the four, as the targets skin it); a point with no weight stays (a
  bone-parented hat does not follow). Played on both platforms; only Resonite simulates the chain (task 115). The
  view holds still (framed on the rest pose) while the avatar moves. Replaced the Swing checkbox (asked for
  2026-12-19: "some slow dance animations that you can play")
- **whole model**: the model is drawn with every edge the preview file has (the materials joined, the meshes Off
  left out), not the 20 000-edge faint copy the other previews put behind, slightly stronger than that copy; the
  weight paint colours it. The preview file keeps up to 250 000 edges a material (generation/material_preview.md, size)
- **bone dots**: a dot on every bone's head, where it is now: the picked chain's (or collider's bone) bigger in the
  accent colour, the others small and grey

## collider gizmos, colliders in #00c7ff (task 119)
Asked for 2026-12-19: "colliders should have editor gizmos, and should be visualized. all collider related
visualizer colors should be #00c7ff", then "they should be editable in both" (the collider's and the chain's
views) and "add toggles for the preview: colliders visibility, bone radius visibility".
- **colour**: everything about colliders in the Bones preview is #00c7ff (`collider_gizmo::COLLIDER_COLOR`): their
  lines on both platforms (Resonite's spheres too) and their handles. The bones keep the accent colour and grey
- **visualized**: the shown colliders (the picked collider, or the picked chain's) at full strength; the avatar's
  other colliders faintly (#00c7ff at 30 %), so you see what else is there (with nothing picked: all of them faint).
  A collider not on the chain does not touch it; it is drawn only as a reference
- **handles** (`config::collider_gizmo`, a `wire_view::Overlay` with the bone dots): each editable collider shown
  has a centre handle (a hollow circle). One is the **active** collider: the picked collider, or in a chain's view
  the one last touched (else the chain's first). It has a filled centre, a move arrow along each of its bone's own
  axes as the targets read the offset (X mirrored, `rig::Frame`; an axis seen end-on has none), lettered X, Y, Z
  (the arrows share the colour), a round radius handle on its outline up and to the right (a sphere or capsule),
  and for a capsule a ring at its end along the bone's Y for the height. Only the active collider's arrows show so
  that the handles of colliders on one bone don't pile up; a click or press on another one's centre makes it the
  active one (the press does not move it). A dragged handle is drawn bigger
- **a drag**: an arrow changes the offset along that axis, the radius handle the radius (at least 2 mm; a capsule's
  height grows with it so it stays at least twice the radius), the height ring the height (the end follows the
  pointer, so the height changes twice the drag; never below twice the radius). The handle takes the pointer before
  the view turns; the view keeps its frame and focus while dragging (no glide after the collider), and after
  letting go it glides to the new focus (task 118). The edit goes into the config as a field's would, the
  collider's numbers on the page follow, and the part's history records after the preview: one undo step a drag
- **not edited**: on Resonite, a collider with its own spheres (`resoniteSpheres`, task 110) and a plane (left out)
  get no handles: the handles edit the shape's values (VRChat's), and the spheres are edited in their table. No
  turning: the config has no collider rotation
- **names**: each handle is named for screen readers ("Edit <collider>", "Move <collider> along X", "Radius of
  <collider>", "Height of <collider>"; a hover-only node over the handle, so the view keeps the pointer)
- **`☑ Colliders`** (on) and **`☐ Bone radius`** (off) in the switch row, kept while the app runs (not saved).
  Colliders off hides the collider lines, the faint others and the handles. Bone radius (a chain picked) draws the
  chain's bones with the radius they collide with, in the accent colour at 45 % (the bones', not a collider's):
  VRChat a capsule along each bone segment (a bone to each child in the chain, the radius of the segment's first
  bone: VRChat treats a bone as a capsule to its child), a bone with no child a sphere at its head; the radius is
  the PhysBone's Radius times the Radius curve at the bone's place along the chain (depth / deepest depth).
  Resonite a sphere a bone (Resonite's bones are spheres): `BaseBoneRadius` times the bone's radius modifier
  (`resonite::bones::bone_values`), where the simulation has the bone, the virtual tips included with
  SimulateTerminalBones (`Swing::bone_spheres`). Both follow the dance

## motion-capture dances (task 120)
Asked for 2026-12-20: real dance clips (motion capture), not only the procedural ones.
- **dropdown**: the dance dropdown has two headings: "Simple" (Sway, Step, Twist, Wave, task 117) and "Motion
  capture": Slow dance 1, Slow dance 2, Lambada, Salsa, Chicken dance, Bear dance, Idle sway, Waiting (names
  translatable, `physbone-dance-<id>`). Play / Pause, Rest pose, the model moving by its weights and Resonite's
  chain simulation work the same with a clip; a clip loops (its end runs into its start)
- **clips**: 8 to 15 s each, from the CMU Graphics Lab Motion Capture Database (free for all uses, credited in
  `assets/animations/NOTICE.md`), retargeted onto the avatar's humanoid bones, an A-pose avatar included; the
  dancer's travel across the floor is taken out so the avatar stays in the view, the sway and turns stay.
  Format and retargeting: generation/material_preview.md, material preview, dance clips. 100STYLE was considered and left out (only
  as archives of gigabytes)
