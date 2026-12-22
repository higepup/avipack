# 145 slot picker: always colour, slot and name
status: done
depends: 127, 144

## goal
Asked for by the user (2026-12-22): the slot picker is `[colour][slot]/[name]`. A slot is always picked (the avatar root
by default), the name has a default, so the bare avatar root is never the default. The avatar root with an empty name
gets a warning triangle at the end of the row: "Avatar Root is not recommended as a target" on hover.

## scope
- in: the row always whole; the colour square disabled while the name is empty
- in: a default name in every place: "A slot of the avatar" starts as `Variables`, a new slot of a variable without a
  name as `Variable` (the others had one)
- in: "path" is called "name"; `/` for deeper levels keeps working
- in: the triangle instead of the info note; the row fits narrow windows
- in: Avatar Standards targets that are only text (nothing to change) are muted
- out: saved projects: a target stored as the bare root stays and shows the triangle

## done when
- UI tests: the triangle only for the avatar root with an empty name, default names in each place, the square disabled
  while the name is empty, the triangle in view at 900, 640 and 480 wide
- snapshots of the Avatar Standards page looked at, wide and narrow

## spec
`doc/ui/resonite_pages.md` "one slot picker for new slots and targets", `doc/config/resonite.md` "slot picker"
