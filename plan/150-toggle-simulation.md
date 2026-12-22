# 150 the Toggles list behaves like the real toggles
status: done
depends: 103, 106, 128

## goal
Asked for by the user (2026-12-22): the list of all toggles respects how toggles work and simulates it, exclusive groups,
takeovers and the rest, so ticking what is on by default is also a way to test the logic. The list says which
exclusive group a toggle is in, the editor what the toggle turns off.

## scope
- in: one function in core that works out what is on, for the list, the preview and both writers' start states
- in: at most one toggle of an exclusive group starts on, on both platforms; older projects read by the same rule,
  without being rewritten
- in: what a takeover forces, shown next to the toggle's own state
- in: the column "Exclusive groups", the line "Turns off: ..." under the group's field
- out: several groups per toggle (the core function and the column take a list already); the preview's width

## done when
- unit tests: groups, a takeover over a group and a toggle, two takeovers, giving back, several on in an older project,
  the same start states on both platforms
- UI tests: ticking in the list, joining a group, the column, the line, a forced toggle
- snapshots of the page looked at, wide and narrow

## spec
`doc/config/toggles.md` "what is on", `doc/ui/toggles.md` "the list works like the menu in game", `doc/ui/toggle_editor.md`
"the toggle preview", `doc/mapping.md` "toggles", "takeovers"
