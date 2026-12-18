# 090 extensions page: read the variables a system uses
status: dropped
depends: 089

## decision
Dropped 2026-12-18 by the user: no Extensions page. A system's variables are added to a custom space by hand
(task 089).

## goal
An Extensions page where the user picks a system and sees the variables it reads in a custom space (such as
`AvatarExt`), with their types, and sets them up on the avatar: assign a slot, a value, a renderer or a material.

## scope
- first decide how a system is picked: a `.resonitepackage` exported from Resonite (needs a package reader:
  Brotli + BSON decode; fits the spec) or a live pick through ResoniteLink (breaks "never connected", see 035)
- in: find the space names and variable names the system binds to, and their types; mark the ones the avatar
  already has; add the missing ones to the avatar's custom space (089) for the user to assign
- out: changing the system itself (input files are never written)

## done when
- the user's reworked system read in lists its variables with types (unit test on a fixture)
- the page adds them to the avatar's space and shows which are still unassigned (UI test)
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/resonite_avatar.md: the standard page and custom spaces
- doc/resonite_package.md
