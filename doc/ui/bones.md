# Bones page (PhysBones)
Part of the UI docs ([index](../ui.md)): chains and colliders, the default system per target and overrides, curves and the curve editor, per bone settings, Del and the right-click menu.

## PhysBones (design)
- PhysBones: each chain shows where its root bone sits (the path down from the hips, its parent highlighted; "under
  Head" in the list), so a wrongly guessed bone is easy to spot
- PhysBones: Kind and Preset are one field, "Type" (hair, tail, ear, skirt, breast, other): picking a type sets the
  movement values to its defaults. The app's guess is the default; "Detect" puts the type and every value back
  to it and is greyed out while nothing differs from the guess (ⓘ explains)

## PhysBones (task 037)
- **PhysBones**: the guess Detect goes back to is the default rules' chain on the same root bone (so a chain taken
  from the Unity project goes back to its Unity values), else the type the bone name suggests with its preset;
  Detect also puts the chain's origin back. Colliders are edited in the same list (name, bone, shape, size,
  offset as X / Y / Z sliders). With Resonite a target the chain has a "Resonite" row under Type with the
  checkbox "One chain per child" (ⓘ: each bone directly under the root that has bones under it gets its own dynamic bone chain, cheaper;
  VRChat keeps one PhysBone; task 076); a Unity-only project does not show it

## Bones, a default system per target and overrides (task 110)
- the page is **Bones** (was PhysBones; the setup list's entry). Mockup: doc/mockups `?tab=bones`
- the targets decide the default system: VRChat a target (alone or with Resonite) → VRChat's PhysBone, only
  Resonite → Resonite's Dynamic Bone. No switch per chain
- a chain: the top box holds what both platforms use: Root bone, Sits under, Type `[ Hair | Tail | Ears | Skirt |
  Breast | Custom ]` with Detect, Bones left out, Colliders, and with Resonite a target "Resonite: One chain per
  child". Then the default system's box, its fields in the component's own order so a value is found the same way
  in Unity or Resonite (decided 2026-12-19): **PhysBone** as VRChat's inspector, Transforms (several children),
  Forces, Limits on the left, Collision, Stretch & squish, Grab & pose, Options on the right (Stiffness greyed in
  Simplified, Max angle and Rotation only with a limit); **Dynamic Bone** as Resonite's `DynamicBoneChain`, Forces
  (inertia, inertia force, damping, elasticity, stiffness, simulate end bones) and Collision on the left, Gravity,
  Stretch and Grab on the right
- with both targets a closed **Dynamic Bone override** box follows, only its title and a checkbox in it (the
  section's `check`, `widgets::Section::check`); ticked it opens with the values worked out from the PhysBone (the
  first time; after that the values it had), which the chain then uses instead; unticked it closes, its values kept
  in the config but not used, and the chain is worked out again. The list row says
  "· override" after the chain's note
- a changed value makes the type Custom; picking a type on a Custom chain opens "Use the <type> preset?" with
  Override PhysBones (VRChat), Override Dynamic Bones (Resonite), Override both (only the targets'), Cancel
- a collider: Name and Bone; with VRChat its Shape, Radius, Height and Offset; with both targets and a shape that
  doesn't map exactly (a capsule, a plane), or one already overridden, a closed **Dynamic Bone collider override**
  that opens on the spheres worked out (a table: #, Radius, Offset X Y Z, ✕; + Add sphere). Only Resonite: the
  **Spheres** table is the collider (worked out from its shape until first changed). A sphere maps 1:1: no override

## curves and Resonite's per bone settings (task 113)
- every PhysBone field that takes a curve in VRChat (Pull, Spring / Momentum, Stiffness, Gravity, Gravity falloff,
  Immobile, Max angle X / Z, Rotation X / Y / Z, Radius, Stretch motion, Max stretch, Max squish) has a ∿ button
  after its value (`physbones::curve_toggle`, read out as "<field> curve"). On: the field has a curve, flat at first,
  and its editor opens on the next row: a graph from the root (left) to the end (right), 0 to 1 up; drag a point,
  double-click to add one; presets Flat, Ramp up, Ramp down, Ease (task 116 added Unity's key menu, below, and
  dropped "Remove curve": the ∿ switch turns a curve off and keeps it). Off: the curve is kept but not used
  (`PbCurve::off`), on again brings it back. Rotation has
  one ∿ per axis on a row under its values. A greyed field (Stiffness in Simplified) greys its curve too
- the Dynamic Bone box (override or the only system) ends in **Per bone**: each bone of the chain below the root,
  its radius modifier (from the PhysBone's Radius curve at the bone's place along the chain until changed) and
  Collide (read out as "<bone> collides"); a changed row is stored (`DynamicBoneSettings::bones`)

## Unity's key and tangent controls in the curve editor (task 116)
- asked for 2026-12-19 ("more curve controls, just like Unity's"); `views/config/curve_editor.rs`
- **pick and drag**: a click on a key picks it (drawn larger, in the accent colour); a click on empty space drops
  the pick. Drag a key to move it (it stays between its neighbours). The picked key shows a tangent handle (a thin
  line out to a small square) on each smooth side (Clamped Auto, Auto, Free; Unity shows them for the auto modes
  too); dragging one makes that side Free: not broken, both sides take the slope, broken only that side
- **right-click on a key** (it gets picked): Delete key (greyed while it is the only one: "A curve keeps at least one
  key."), Edit key… (Time and Value fields under the graph for the picked key, until the pick is dropped), then
  ticked as Unity ticks them: Clamped Auto, Auto, Free Smooth, Flat (Free Smooth at slope 0), Broken; then Left
  tangent ▸ / Right tangent ▸ / Both tangents ▸, each with Free, Linear, Constant (picking one breaks the key, as in
  Unity; a smooth side left as it was becomes Free with its slope). The submenus are `list_edit::Menu::submenu`,
  the ticked rows `Menu::check` (read out as checkable menu items)
- **right-click on empty space**: Add key there; double-click adds one too. A key added in the editor is Clamped
  Auto on both sides (Unity's default); keys of older projects stay Linear (straight lines)
- **presets**: Flat, Ramp up, Ramp down are straight lines; Ease is now a real smooth curve (Free, slope 2 out of
  the root, 0 into the end: 2t − t²). The help tip under them says what the mouse does
- not done: weighted tangents (Unity's weight handles), several keys picked at once, zooming the graph; values
  stay 0 to 1 as before

## Del and a right-click menu (task 077)
- **Del** deletes the picked chain or collider, as its `Delete` button does (no question, as before; Ctrl+Z brings it
  back), and picks the entry shown after it in its list, else the one before it. Not while a text field has the
  keyboard (a collider's name, a slider's number), a dropdown or menu is open
- **right-click** a chain's or collider's row: it is picked, and a menu like the toggles tree's (task 069) has Copy
  settings, Paste settings, Duplicate, Delete, each with its key (Ctrl+C, Ctrl+V, Ctrl+D, Del; Cmd on macOS), which
  also work on the picked entry without the menu. No "add" rows: the list's own Add chain / Add collider stay
- **copy settings** keeps the whole chain or collider in the PhysBones part (not on the system clipboard: a chain is
  only pasted onto another chain of this avatar). **Paste settings** onto a chain takes the copied type, movement
  values and whatever else a chain gains later (the copy is the whole entry); the chain keeps its root bone, the bones
  left out under it and its colliders, and becomes the user's. Onto a collider it takes the shape, size and offset;
  the collider keeps its name and bone. A chain's settings don't paste onto a collider nor the other way round: the
  row is greyed with the reason on hover, as is Paste while nothing was copied
- **duplicate** puts the copy right after the original in the list order and picks it: a chain on the same root bone
  (the user's), a collider under a free name (`Hips 2`, as toggle copies are named)
- **menu key / Shift+F10** opens the menu of the focused row, or of the picked one when nothing has the focus; it
  then sits under the row, its first row has the focus (Tab moves, Enter picks, Escape closes) and the focus
  goes back to the row. The toggles tree gets the same, the menu being shared (`views/config/list_edit.rs`)
- **undo**: Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y as in the toggles tree, for every change made in PhysBones (the same
  history: one step per field typed in or pointer drag, started again by a change made elsewhere, not saved)
- no drag and drop of chains (the move buttons and Alt+↑ / Alt+↓ stay)
