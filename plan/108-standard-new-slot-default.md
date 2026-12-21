# 108 avatar standard: a new slot by default, short labels
status: done
depends: 093, 094

## goal
The avatar standard's variables go on a new slot `Variables` under the root unless the user picks another place,
and the standard page reads shorter: "New slot", "Avatar root", and Target texts of a few words.

## scope
- in: `Placement::Own` for "each on its part"; a context not listed means the new slot `Variables`; the "Add to"
  dropdown lists New slot first; renamed labels; short Target texts
- out: older projects keep no record of having chosen "each on its part" (it was the unlisted default): they get the
  new slot when written again

## done when
- core test: with no place set, the variables are on `Test Avatar/Variables`, not on their parts
- UI test: the default is left out of the file, "Each on its part" is written as `own`
- schema updated; doc/config.md, doc/resonite_avatar.md, doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui/resonite_pages.md: task 093; doc/config.md: Resonite avatar standard
