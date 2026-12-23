# history: toggles (UI)
What the UI once had and replaced; not read by default. The current state is in [ui/toggles.md](../ui/toggles.md).

## what a toggle changes, as icons at the row's end (task 097; replaced by the grey details of tasks 099 / 102)
- a toggle's row (a cycler's too, and a shape key slider's) keeps its icon on the left (switch, ring, slider) and
  gets muted icons at its right end, after the note, for what it changes: a wire cube for meshes shown or hidden,
  the shape key diamond for keys moved, a ball with a shine (`Icon::Material`) for materials swapped. Each kind
  once, in that order, so they form a column down the tree; a cycler's come from its options' actions
  (`toggles::kind_icons`). Submenus have none
- the kinds' names ("Shows or hides meshes", ...) are in the row's accessibility description after the note, and on
  hover over the icons (`widgets::tree_row`'s `kinds`)

## the toggle preview under the settings (task 103; replaced by task 137)
- the preview was a box under the picked toggle's settings: one view for a toggle or cycler that shows or hides meshes,
  two views side by side, Off and On, for one that moves shape keys; sliders had none. Now it is on the right of the
  page with one view and a switch for the state ([ui/toggle_editor.md](../ui/toggle_editor.md))

## one exclusive group per toggle (until task 148)
- the group was a text field with a "Pick" dropdown beside it, written into the toggle letter by letter; the start states
  followed once the field was left. A comma in the name made several groups on VRChat and one on Resonite

## start states and the preview without the menu's logic (tasks 103, 106; replaced by task 150)
- the start boxes were each toggle's stored `defaultOn` alone: several of an exclusive group could be ticked. Resonite
  then started with the first one only, VRChat with all of them on
- the preview drew only the picked entry's own meshes and keys, whatever else was on; a takeover as a toggle with its
  targets as actions, off its meshes the opposite of what it sets

## submenus after the entries (until task 168)
- a level showed its toggles, then its sliders in the shape keys' order, then its submenus, ordered only among
  themselves. A submenu dropped before or after an entry went last; Up / Down didn't move sliders and submenus; dropping
  on a submenu's row had no "after"
