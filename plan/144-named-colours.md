# 144 Resonite's named colours in every colour picker
status: done
depends: 070, 094, 127

## goal
Asked for by the user (2026-12-22): the standard colours of wiki.resonite.com/Text_formatting are a grid in the
colour pickers; a click picks the colour, and a slot's tag is written with its name (`<color=purple>Name</color>`).
The name of the slot that is made is shown in that colour, in the field after the colour.

## scope
- in: one table of the names in core (basic names, the `group.name` palette; `clear` left out)
- in: one colour popup for every colour field (free picker, swatches; the current one marked, keyboard reachable)
- in: a slot's colour stored as a name or `#rrggbb`; old projects load unchanged, an unknown name is no colour
- in: other colour fields (menu, `colorX` variables) store the swatch's hex: none of them ends in a Resonite text
  tag, and Unity's names mean other colours
- in: the last part of the slot picker's path and the placement window's title drawn in the slot's colour, on a
  backing when it can't be read on the background
- out: names typed into the hex fields; colours of slots that are only referenced

## done when
- core and link tests: the name in the tag, unknown names, tags with a name stripped; the hex fields take no names
- UI tests: a swatch stores the name for a slot and hex elsewhere, by mouse and keyboard; only the last path part is
  coloured
- the live check in `doc/testing/resonite.md` is written down (not run yet)

## spec
`doc/ui/resonite_pages.md` "one slot picker for new slots and targets" and "the colour popup", `doc/ui/toggle_editor.md`
"the menu colour's formats", `doc/config/resonite.md` "slot picker"
