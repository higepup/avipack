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
  the pick. Drag a key to move it (it stays between its neighbours). The picked key shows a tangent point (at
  the end of a thin line) on both sides: a square while smooth (Clamped Auto, Auto, Free), for Linear a triangle
  towards the neighbour, for Constant an upright bar, level with the key (task 153; Unity draws none for the last
  two). Dragging one makes that side Free: on a smooth key that is not broken both sides take the slope, else only
  that side. The outer side of the first and last key has no effect: its point is there only while it is smooth and
  the graph has room for it. A point that would leave the graph or cover a key or the other point sits nearer or is
  turned (`handle_points`)
- **double-click changes the type** (task 153): Free → Linear → Constant → Free, a smooth side counting as Free. On a
  tangent's point only that side, breaking the key as the menu does; on a key both sides, always equal afterwards
  (different ones take the type after the left one's; the first key goes by its right side, the only one with an
  effect). Back to Free, a key is what Free Smooth makes of it: not broken, after Constant level. While the pointer
  stays where it is, double-clicking on goes on with the same tangent although its point has moved. One undo step
  each. A key and a point name their type and the next one on hover
- **right-click on a key** (it gets picked): Delete key (greyed while it is the only one: "A curve keeps at least one
  key."), Edit key… (Time and Value fields under the graph for the picked key, until the pick is dropped), then
  ticked as Unity ticks them: Clamped Auto, Auto, Free Smooth, Flat (Free Smooth at slope 0), Broken; then Left
  tangent ▸ / Right tangent ▸ / Both tangents ▸, each with Free, Linear, Constant (picking one breaks the key, as in
  Unity; a smooth side left as it was becomes Free with its slope). The submenus are `list_edit::Menu::submenu`,
  the ticked rows `Menu::check` (read out as checkable menu items)
- **right-click on empty space**: Add key there; double-click there adds one too. A key added in the editor is Clamped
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
- no drag and drop of chains (Up / Down move the picked one, [shell.md](shell.md), lists)

## in-game values, Take and Send (task 132)
Decided with the user 2026-12-22: syncing is not a separate box on the In-world avatar page but sits on the Bones
page, next to the values it syncs. Drawn by the live link (`views/link/inline.rs`) through the config views' own
hook (`views/config/in_game.rs`, the `InGame` trait: core types and egui only), so the Bones page names nothing of
the link (a test checks `views/config/` never names `avipack_link`). Shown only while connected, with an avatar
picked and compared (In-world avatar > Compare), and only for Resonite's Dynamic Bone values.
- **top of the page** while compared: `[ ⇩ Take all ]` (every chain that differs: its in-game values into the
  project, one undo step; greyed when nothing differs: "Nothing differs from the game."), `[ ⇧ Send all ]` (as
  Sync all was: every chain that differs, every chain only in the project; greyed when nothing differs), `[ ⟳
  Refresh ]` (reads the avatar again, greyed while reading), then muted "In the game: 1 differ · 2 same". All
  greyed while anything is read, built, planned or written. A Send all's confirm, progress and report show under
  it (and a chain's when that chain is not the picked one)
- **under a chain's top box**: `[ ⇩ Take ]` (greyed with the reason: the game has no such chain, nothing differs)
  and `[ ⇧ Send ]` (writes the chain: change, add when the game lacks it, replace when its bones changed; the
  confirm "Write to the avatar in Resonite" and the report under it, unchanged from task 126), then "Same in the
  game" (in-game colour), "Differs in the game" (warning), "Not in the game: Send adds it." or "Not in the game."
  (muted). A chain with one chain per child matches every child chain (by their root bones, core's `chain_roots`)
- **icons**: painted (`widgets/tree.rs`): `Icon::Take`, an arrow coming down into a tray; `Icon::Send`, an arrow
  going up out of it. Both buttons carry the icon and the word
- **the in-game value** after each Dynamic Bone field (the override box or the only-Resonite box; the values, the
  gravity / local force as `x, y, z`, every per bone radius and collide), in `Palette::in_game` (#00c7ff, both
  modes): shown only when it differs from the app's value (the comparison's equality: floats within 1e-4),
  compared with the value the app shows now, so an edit or a Take changes it at once without a new read. When the
  same, a small dot in that colour (hover and screen readers: "Same in the game"). A value the world drives:
  "driven" (hover: not compared, not taken), not clickable. Hover on a value: "In the game: <value>. Click to take
  it into the project."; a click writes it into the field (one undo step, the normal edit path: a changed value
  makes the chain Custom). Read out as a button "In the game: <value>"
- **Take** writes into the system the chain uses for Resonite: with VRChat a target the Dynamic Bone override
  (opened and ticked if it was closed; its values start from the worked-out ones), with only Resonite the Dynamic
  Bone box. Per bone it stores the radius and collide that differ from what the table shows. A different bone list
  is not taken (the bones come from the model; the chain's Send replaces it). The chain becomes Custom and the
  user's. With the override closed no in-game values show (the PhysBone's values are VRChat's): Take still works
- **Only in the game**: a group (in-game colour, ⓘ) at the end of the chain list, one row per chain the world has
  and the project not (its root bone; host slot path on hover) with `[ ⇩ Take ]` (adds a project chain: that root,
  the bones under it the world's chain does not list left out, its values as the Resonite system's; greyed with
  "<bone> is not in the model" when a bone is missing) and `[ ⇧ Send ]` (removes it from the avatar; its box under
  the row)
- the values update on Refresh (here or on the In-world avatar page), right after a Send (the write path reads
  again) and, since task 136, whenever a chain is opened: picking a chain in the list (or opening the page with it
  picked) re-reads just that chain's `DynamicBoneChain` and bone slots from Resonite and compares again; opened
  again within 2 s of its last read (a Refresh counts) it keeps its values (doc/resonite_link/read.md, the targeted
  re-read). After the chain's state (and score): muted "reading…" while that takes longer than 300 ms; "not read
  again" in the warning colour when it failed (the old values stay; hover: Resonite's words, Refresh reads the
  whole avatar). No polling. A Send first brings the project's side up to date with the config: the tree is built again
  from the read data, no Blender export (doc/resonite_link/compare_sync.md)
## match scores and Match with… (task 135)
Decided with the user 2026-12-21 (doc/resonite_link.md, matching for the comparison): chains are found after a
rename, each with a score.
- **top line**: the counts end with how well the module matched: "In the game: 1 differ · 1 same · 92 % matched"
  (doc/resonite_link.md, matching for the comparison, says how it is worked out)
- **under a chain's top box**, after its state: "72 % match" for a guess (in-game colour; warning colour below
  90 %; hover: found by a guess, the path differs in the game, check before Send) or "linked by hand" (muted;
  hover: kept until another avatar is picked or the link connects again); nothing for an exact match. A chain not
  found ("Not in the game: Send adds it.") or guessed gets `[ Match with… ▾ ]`: the chains in the game, best guesses
  first, "Tail · 72 %"; picking one links them for the session and compares again at once
- **Send's confirm**: changes on chains found by a guess below 90 % are listed apart, under "Found by a guess,
  check before you write:" (warning colour), each with "(72 % match)"; Write sends them with the rest
- **Take on a chain only in the game** whose root and bones below it equal a project chain's takes the values into
  that chain (selected), never adds a second one, and links the two for the session, so the chain shows matched
  right after (before task 135 it added a duplicate)

## colliders in the game (task 167)
The same hook, buttons, colours and refresh as the chains above (doc/resonite_link/colliders.md says what is compared).
- **second line at the top**, only while either side has colliders: `[ ⇩ Take all colliders ]` `[ ⇧ Send all colliders ]`
  "Colliders in the game: 3 same · 1 differ · 80 % matched" (each sphere counted; the hint says so). The Refresh above
  is for both
- **under a collider's box**: `[ ⇩ Take ]` `[ ⇧ Send ]` and "Same in the game", "Differs in the game", "Not in the game:
  Send adds it.", "1 of 3 spheres are not in the game: Send adds them.", "Not comparable", "No chain uses it, so it is
  not on the avatar." or "It has no spheres in Resonite, so there is nothing to compare.", then the score and "Match
  with…" (one sphere at a time: the first not found, else the first guessed). The state follows the values on the page,
  so it says "Same" right after a Take
- **in-game values** after each radius and offset of the spheres' table (the override, or the collider itself with only
  Resonite), clickable as at a chain. While the table is not shown, a line for each that differs: "radius: 0.1 here, 0.2
  in the game", with "Sphere 2, …" when there are several. Below: another bone, switched off, and "The chain on Tail has
  to be told about it: …" until that chain was sent
- **Take** opens and ticks the Dynamic Bone collider override (VRChat's own collider stays); one undo step
- **Colliders only in the game**: a group after the collider list, one row per sphere (its slot's name; path on hover)
  with Take (adds a sphere collider, ticked on the chains that use it in the game; greyed with the reason) and Send
  (removes it from the avatar, after the confirm)
- a changed bone or number of spheres builds the project's side again by itself, so values stand at the right sphere
