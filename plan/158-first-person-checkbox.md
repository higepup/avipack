# 158 first person: one checkbox per mesh
status: done
depends: 040, 048, 141, 154

## goal
Agreed with the user (2026-12-22): Auto | Hide | Show per mesh in Resonite > Avatar > First person becomes one checkbox,
"Show on my head in first person", off by default. Hide did the same as Auto: the head bone is scaled to nothing, which
only hides what is weighted to the head.

## scope
- in: the box per mesh and per copy; a copy follows its original until its own box is changed
- in: `resonite.firstPerson` keeps its format; `hide` in older files counts as unchecked, `show` as checked
- in: the hint, the docs
- out: the live link (it neither compares nor syncs this yet)

## done when
- tests: older values load; a copy follows, overrides and follows again; a checked mesh is not in the head's
  `RenderTransformOverride`; the boxes through the window
- snapshots with a checked mesh and a copy looked at

## spec
`doc/ui/resonite_pages.md` "the Avatar page", `doc/config/resonite.md` "avatar setup", `doc/resonite_avatar.md` "what
needs a new user setting"
