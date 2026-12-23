# 169 adding an exclusive group with a button
status: done
depends: 148

## goal
A toggle's exclusive group is typed in peace and added on purpose (reported by the user 2026-12-23: each letter was
added at once, and there was no button to add).

## scope
- in: the row "Exclusive groups" of a picked toggle: the field, `[ + Add ]`, Enter, Escape, names it has already, undo
- out: the chips, the list's column, how groups work

## done when
- letters typed one by one add nothing, without groups, with some, and with another toggle of the same label (the cause:
  the typed name was kept by label, and went to the first toggle with it)
- the button and Enter add, Enter keeps the keyboard in the field; a name not added stays until another row is picked
- a name in use in another case is that group; one the toggle has already is said to be there
- the page's other text fields keep the keyboard while typing

## spec
`doc/ui/toggle_editor.md` "exclusive groups"
