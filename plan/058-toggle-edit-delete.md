# 058 toggles: edit and delete guessed toggles, delete button, keys in the tree
status: done
depends: 057

## goal
Every entry of the Toggles part's menu tree can be edited and deleted, also the shape key toggles and sliders the
default rules guessed; the delete button sits next to the name, and the tree answers the usual keys.

## scope
- in: a shape key toggle or slider picked in the tree shows all its settings (label, menu, start, values, built
  for, VRChat saved / hide faces, Resonite step), not only label and menu
- in: deleting one sets its key's purpose to `ignored`, which no re-derive undoes (the default rules only run on the
  first read and on "Reset avatar setup…")
- in: Delete of a toggle, shape key toggle, slider or submenu as a red `[ Delete ]` right after the ⓘ of its box's
  title, instead of the quiet word at the right end of the title line
- in: keys in the tree while no text field has the keyboard: Delete deletes the picked entry or submenu, F2 puts the
  keyboard in its name field, Escape picks the top menu again
- in: deleting a toggle, shape key toggle or slider asks first (its settings are lost; the app has no undo);
  deleting a submenu does not (nothing is lost, as in task 057)
- out: the delete buttons of other parts (variants, PhysBones, colliders keep the title line's right end); undo

## done when
- a UI test: a guessed toggle's start, values and built-for edited and saved; deleted with the button (asked first,
  Cancel keeps it), its key `ignored`, still `ignored` after reading the files again
- a UI test: the toggle's `[ Delete ]` is on the title row right after its ⓘ
- a UI test: Delete in the tree asks and deletes the picked toggle, deletes a picked submenu at once; F2 focuses
  the name; Escape picks the top
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 057), built (task 058)
- doc/config.md: data model (shape key purposes, menu)
