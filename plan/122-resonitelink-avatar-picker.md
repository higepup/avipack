# 122 ResoniteLink: pick an avatar in the world
status: done
depends: 121

## goal
Once connected, the app lists the avatars in the user's world (standing in the world and worn, with the wearer's
name) and the user picks one. Read only.

## scope
- in: `avatars` in `avipack-link`: read `Root` at depth 0, then each child separately; avatars are slots with
  `AvatarRoot` or `BipedRig`; worn avatars under `UserRoot` slots; the picked slot's id kept for the session only
- in: the picker in `views/link/` (name, where it is, worn by whom, mesh count); Refresh list; when the picked
  avatar is gone, say so and show the picker again
- out: writing anything (no probes, no id on the avatar); reading the avatar in full (123)

## done when
- tests against the fake: standing and worn avatars found, other slots skipped, a deep world read in parts; the
  picked avatar disappearing shows the picker
- checked once in a real world with two avatars (one worn): not done in the task (no Resonite at hand); the
  steps are in doc/testing/resonite.md, "the live link"
- fmt, clippy, workspace tests pass

## spec
- [resonite_link.md](../doc/resonite_link.md) rules, reading
