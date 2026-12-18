# 089 custom variable spaces: the user's own spaces and variables
status: done
depends: 087, 091

## goal
On the Avatar Standards tab, a section of its own lets the user add dynamic variable spaces (such as `AvatarExt`)
and variables under them, so worn systems find the avatar's attachment points and settings by name.

## scope
- in: add / rename / remove a space (none by default: a new project has no custom space); per space add / rename / remove variables
- in: what a variable holds: a slot (dropdown of the avatar's slots, or a new slot under one with position and
  rotation), a value (on/off, number, whole number, text, colour), a renderer, a material
- in: writer: one `DynamicVariableSpace` per space on the root, the variables as in doc/resonite_avatar.md
- in: config and schema; names cleaned with the standard's rule, duplicates flagged
- in: types shown in Resonite's type colours (doc/resonite_avatar.md, type colours)
- out: reading the variables from a system (no Extensions page, 090 dropped), sharing a space between projects (later: copy from a project)

## done when
- a new project has no custom space and writes none (unit test)
- a space with a slot, a new slot, a value, a renderer and a material variable is written and resolves (unit tests)
- the section adds, edits and removes spaces and variables (UI test)
- a worn system finds a custom slot variable in Resonite (doc/testing/resonite.md): moved to
  [092](092-standard-live-check.md) (Resonite was not installed where 089 ran)
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/resonite_avatar.md: the standard page and custom spaces; custom spaces beside the standard
- doc/config.md, doc/ui.md
