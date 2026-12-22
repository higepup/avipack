# 154 long lists stay smooth
status: done
depends: 089, 098, 147

## goal
Asked for by the user (2026-12-22): "long lists are laggy, like the Armature-Bones in Avatar Standards". Long lists are
smooth everywhere in the app, not only there.

## scope
- in:
    1. what a frame of each page costs with a large avatar, measured before and after
    2. a shared helper that builds only the rows in view, used by the lists that can get long
    3. what pages work out from the project is kept until the project, the config or the language changes
- out: the look of the lists, the Toggles tree's rows, how long the texture assignment itself takes

## done when
- the pages look the same as before (snapshots at the start, middle and end of the long lists)
- tests: a list scrolled anywhere is laid out, with the same widget ids, as if every row was drawn, but few are; an
  edit, undo or another avatar shows at once; a text being typed and an open menu survive scrolling away
- frame times before and after

## spec
[architecture.md](../doc/architecture.md) "UI" (per-frame cost, long lists)
