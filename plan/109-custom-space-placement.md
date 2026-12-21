# 109 custom spaces: pick where the variables go
status: done
depends: 089, 108

## goal
A custom space's variables can be put where the user picks, as a standard box's: a new slot (default
`Variables`), each on its part, or a slot of the avatar.

## scope
- in: `CustomSpace.placement` (schema), the "Add to" picker in each space's box (shared with the standard's), the
  writer puts the variable components there; one new slot shared by every box and space naming it
- out: moving the `DynamicVariableSpace` itself (it stays on the root, so every variable finds it)

## done when
- core test: by default every variable is on `Variables`, still pointing at its part; on Systems when picked
- UI test: the default is left out of the file; picking Systems slot writes it
- docs updated; fmt, clippy, workspace tests pass

## spec
- doc/resonite_avatar.md: custom spaces; doc/config.md; doc/ui/resonite_pages.md: task 089
