# 111 toggle preview: the key mesh whole; start checkboxes under "Default"
status: done
depends: 103, 106

## goal
Two fixes from the user's feedback: the toggle preview showed a shape key's mesh as scattered lines (its edges were
thinned to 20 000), and the toggles tree's `[ Off | On ]` start switch is a checkbox under a "Default" heading.

## scope
- in: the derive's preview file keeps every edge of a key mesh (format version 6; a version 5 file is read again)
- in: the tree's start checkbox, its heading, drag to paint
- out: the faint context model and the material wires (still an even spread; a simplified mesh instead was offered
  and put off)

## done when
- a UI test: the start checkboxes line up, a click flips one, a drag paints them, one undo restores the drag
- doc/generation.md and doc/ui.md updated; fmt, clippy, workspace tests pass

## spec
- doc/generation/material_preview.md: material preview, shape keys; doc/ui/toggles.md: task 106
