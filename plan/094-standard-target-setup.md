# 094 avatar standard: set variables up in the Target column, place custom slots in a preview
status: todo
depends: 093

## goal
Every variable that can be set up is set up where it is listed, in its Target column, with the field that fits its
type. Proposals that need only a value or a slot become writable.

## scope
- in: colours (`colorX`: the menu colour, `Color.Primary` / `.Secondary` / `.Tertiary`, custom colour variables): a
  `#rrggbb` field and a colour picker next to it, both editing the same value
- in: slots (`Booper`, `MenuToggles`, custom slot variables): a slot selector of the avatar's slots, or a **custom
  slot**: named, placed under a slot with position and rotation, set in a preview window of the avatar (the whole
  avatar preview, task 053) with move / rotate gizmos on the new slot; the numbers stay editable beside it
- in: the proposals that then can be written: `Booper` (slot), `MenuToggles` (slot), `Color.*` (colorX); unset they
  stay "not written", set they are written like the standard's own (config, writer, tests)
- in: the custom spaces' new slot uses the same placement preview
- out: proposals that need components or assets the app doesn't make (`IsBooped`'s button, fonts, the user
  expansion, the name list, renderer spatial variables): they stay "Not supported" with the reason
- first decide: the gizmo (an egui gizmo crate such as `transform-gizmo-egui`, or drawn by the app on the existing
  preview); record the choice in doc/architecture.md

## done when
- each listed type has its field in Target and writes what it sets (unit tests); unset writes nothing
- a custom slot can be placed in the preview and its position / rotation are saved (UI test)
- the in-Resonite check goes into task 092
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/resonite_avatar.md: the standard page and custom spaces; avatar standard
- doc/ui.md: fixed names, a slot per box; material preview (the whole avatar)
