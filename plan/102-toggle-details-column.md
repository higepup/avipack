# 102 toggles tree: the details in one column, icon first
status: done
depends: 099, 100

## goal
The grey details of the toggles tree start at the same x on every row, as `type-icon name`, so they read as a
column.

## scope
- in: one column for the whole tree (every submenu), after the longest entry name with its indent, capped so the
  details keep part of the width; names cut with `…` where they'd run into it, in full on hover
- out: aligning the submenu rows' notes

## done when
- a UI test finds the details of a short and a long name, and of an entry in a submenu, at the same x
- doc/ui.md describes it
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: the toggles tree (tasks 097, 099), the resizable side list (task 100)
