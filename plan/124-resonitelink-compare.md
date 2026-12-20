# 124 ResoniteLink: compare the avatar with the project
status: done
depends: 123

## goal
The app compares the read avatar with what the project would build for Resonite (the chosen variant) and lists the
differences per module. The first module is meshes and materials; every later area comes as its own module task.

## scope
- in: `compare` and the module trait in `avipack-link` (compare now, a sync step added by later modules); the
  project's side from core's Resonite writer as a value for the chosen variant, without writing a package
- in: `modules::meshes` (meshes present and active, material slots, shader per material)
- in: the comparison view in `views/link/`: variant picker, rows per module (same, differs, only in the project,
  only in the world, not comparable), a count per module; Refresh reads and compares again
- out: sync of anything; the other modules (each its own task, list in resonite_link.md)

## done when
- tests: the fake loaded with the writer's own tree compares all same; a removed mesh, a changed shader and an
  extra slot show as their kinds; a variant without a mesh compares against its own tree
- checked once on a real avatar avipack built, before and after a change made in Resonite
- fmt, clippy, workspace tests pass

## spec
- [resonite_link.md](../doc/resonite_link.md) matching, modules
