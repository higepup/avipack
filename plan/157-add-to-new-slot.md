# 157 "Add to" is always a new slot
status: done
depends: 109, 127, 145

## goal
Asked for by the user (2026-12-22): the row above a standard box's and a custom space's variables has no option picker
in front; it is always a new slot, `Add to [colour] [ Avatar root ▾ ] / [ Variables ]`.

## scope
- in: the dropdown New slot / Each on its part / A slot of the avatar and the ⓘ removed; the label's hover says what the
  slot is
- in: `Placement` removed from the config, a placement is a `SlotPick`; older files read as new slots
- out: `Booper` / `MenuToggles`, a custom variable's `Slot (new)`, the Assets page

## done when
- core tests: each older form reads as described and is written in the new form; the variables are on the slot picked,
  also below another slot than the root
- UI test: the row has one dropdown, its edits reach the project file, the default is left out of it
- snapshots of a standard box and a custom space, wide and narrow, looked at

## spec
`doc/ui/resonite_pages.md` "one slot picker for new slots and targets", `doc/config/resonite.md` "slot picker"
