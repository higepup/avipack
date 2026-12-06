# 059 tables: drag to paint the joined choices
status: done
depends: 025, 037

## goal
Setting many rows of a table to the same choice is one drag instead of one click per row: pressing a part of a
joined choice `[ Full │ Decimated │ Off ]` and dragging up or down the column sets every row passed to that part.

## scope
- in: the shared widget (`widgets::seg`), so every table that uses it paints: Meshes (Base and variants), shape
  keys, PhysBones, Resonite, texture sizes
- in: the part first pressed is the one painted; only rows with the same parts in the same column take part; a part
  disabled in a row is skipped there; a plain click works as before
- in: the whole drag is one save of `avatar.json` (held while the button is down, saved on release)
- out: painting the flag switches (`seg_toggles`, VRChat | Resonite: each part flips, there is no one value to paint);
  checkboxes and dropdowns; scrolling the list while dragging past its edge; undo (the app has none)

## done when
- UI tests: a drag over several rows sets them all (also rows skipped between two frames), a click still sets one,
  a disabled part is skipped, a drag over the Meshes table saves once when let go
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 059)
- doc/architecture.md: widgets
