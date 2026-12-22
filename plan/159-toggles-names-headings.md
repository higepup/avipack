# 159 Toggles page: no name above the Label field, column headings in the top menu's row
status: done
depends: 058, 068, 148, 150

## goal
Asked for by the user (2026-12-22): the picked entry's name in its box's top line is redundant, the list and the Label
field have it. There is always a top menu, so its row needn't say "top menu"; the column headings go in that row.

## scope
- in: toggle, cycler, takeover, slider and submenu boxes start with the ⓘ and `[ Delete ]`; screen readers still get
  the name
- in: "Exclusive groups", "Forced" and "Default" in the top menu's row, each on one line over its column; the line
  above and the text "top menu" gone
- out: the top menu's own box (its title is not a name), other pages' boxes

## done when
- test: headings inside the row at three widths, a click on one picks the row, the name is not drawn in the box
- snapshots of the list (top row normal and picked, usual and narrow) and of the box of each kind looked at

## spec
`doc/ui/toggles.md` "the list works like the menu in game", `doc/ui/toggle_editor.md` "guessed toggles editable and
deletable"
