# 093 avatar standard: fixed names, a slot per box
status: done
depends: 088, 089

## goal
The standard's variable names can't be edited (that is the point of the standard). Each context box picks the slot
its variables are added to instead. The custom spaces' type dropdown shows Resonite's type names in their colours.

## scope
- in: names fixed (old renames read and ignored), `placement` per context (each on its part / a new slot by name /
  a slot of the avatar), the writer placing the variable components there, the "Add to" dropdown per box
- in: no Status column, the status as the first column's checkbox or mark with hover text ("Not supported" for
  not written); the last column "Target"; the shape key row says what it targets next to Remove; dropdown items and the
  field can be coloured, used for the custom variable types
- out: anything in Resonite itself (task 092)

## done when
- a box's variables are written on the picked slot, shared new slots made once, drivers untouched (unit test)
- an old project's rename is ignored (unit tests); the page has no name fields and sets a placement (UI test)
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/ui.md: fixed names, a slot per box
- doc/resonite_avatar.md: avatar standard (names)
- doc/config.md: Resonite avatar standard
