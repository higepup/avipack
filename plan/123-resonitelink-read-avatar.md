# 123 ResoniteLink: read the picked avatar, refresh
status: done
depends: 122

## goal
The app reads the picked avatar (slots, components, members, the outside assets it references) into a value the
comparison and later modules use, shows a short summary, and reads it again on Refresh.

## scope
- in: `live` in `avipack-link`: the read (depth -1 with component data on the picked slot), following references
  to outside assets by id with a limit, slot paths and component keys as in resonite_link.md "matching", run-time
  values left out (driven fields marked as driven)
- in: the summary in `views/link/` (meshes, materials, toggles found, dynamic bone chains, read time and size),
  Refresh, the time of the last read; reading runs as a job, the window stays responsive
- out: comparing (124), writes, assets' data (not readable)

## done when
- tests against the fake: a read builds the expected paths and keys, outside assets followed and capped, refresh
  picks up a change made in the fake
- checked once on a real avatar avipack built (read time and size noted in the doc): not done in the task (no
  Resonite at hand); the steps are in doc/testing/resonite.md, "the live link"
- fmt, clippy, workspace tests pass

## spec
- [resonite_link.md](../doc/resonite_link.md) reading, matching
