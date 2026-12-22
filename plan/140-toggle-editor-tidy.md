# 140 toggle editor: order and delete buttons first, aligned labels, no empty boxes
status: done
depends: 078, 128, 137, 139

## goal
Asked for by the user (2026-12-22): the picked toggle, cycler or takeover on the Toggles page is easier to read.

## scope
- in:
    - a cycler option without actions shows no grey line about it any more
    - a label and the text in the field beside it stand on one baseline, in every place with the shared text field
    - a cycler option's row starts with its buttons: red `[ Delete ]`, `[ ▴ ]`, `[ ▾ ]`, then Name and the field;
      in a takeover's Order box the up / down buttons are at the start of the row too
    - a platform's box (VRChat, Resonite) is only there when it has a setting in it
- out: the `✕` of an action or target row; the Resonite pages (task 141)

## done when
- UI tests: label and field text aligned, the order of an option's row, no Resonite box for a toggle while a
  slider keeps its Resonite step
- the cycler, takeover, toggle and slider snapshots show it; `cargo test -p avipack` passes

## spec
`doc/ui/toggle_editor.md` "cyclers", "takeovers", "what only one platform uses"; `doc/ui/toggles.md`
