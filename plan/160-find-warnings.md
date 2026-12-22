# 160 warnings counted by the badges are marked and found with a click
status: done
depends: 107, 154

## goal
Asked for by the user (2026-12-22): the setup list says "3" and "5" warnings, but nothing on the pages shows which rows
they are about.

## scope
- in: a warning triangle on every row a warning is about, the reason on hover; on what is folded around it too; a line
  over the page for a warning without a row
- in: a click on a badge goes to the first such row, further clicks to the next
- in: toggles, sliders, cyclers and takeovers acting on a mesh, shape key or material the model doesn't have are marked
  right after an edit, without a build
- in: warnings of the last build that were fixed since are no longer shown; the archived toggles and the unused texture
  sets are listed
- out: live checks for the other build warnings; the collapsed setup list's dots

## done when
- tests: every warning fixed in the setup has a place; a badge's number is the number of marked places, each reached by
  the jump; the live check follows an edit and is not counted twice after a build; the jump reaches rows in a folded
  submenu, in the archived list and far out of view
- snapshots of marked toggles, a folded submenu, a marked action, unused sets and the jump looked at

## spec
`doc/ui/shell.md` "warnings are marked where they are fixed", `doc/config/toggles.md` "actions on what the model doesn't
have", `doc/ui/toggles.md` "toggles on what the model lost are archived"
