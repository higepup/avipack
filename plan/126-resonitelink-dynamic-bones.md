# 126 ResoniteLink: sync dynamic bones (the first sync module)
status: done
depends: 124

## goal
The first module that writes to the world: the app compares the picked avatar's dynamic bone chains with what the
project would build for Resonite and, after the user confirms, writes the differences onto the avatar, so a change
to a PhysBone or its Resonite values no longer needs a new package import. Asked for by the user (2026-12-20).

## scope
- in: `modules::dynamic_bones` in `avipack-link`: owns every `DynamicBoneChain` on the avatar (its values, `Bones`,
  per-bone radius modifiers and collide, its list of colliders, the `OrigPosition` / `OrigRotation` drives); not the
  collider components themselves (the colliders module, later): a chain naming a collider the world lacks reports it
  and leaves it out
- in: compare: chains matched by their bone's slot path (and `resonitePerChild` children); rows: same, values differ
  (each field with project / world values), only in the project, only in the world
- in: sync, per row or all: write values, add a missing chain on its bone (with its drives), remove a chain only
  when the user picks that row (a chain built in the world is never removed by "sync all")
- in: the first write path, shared by later modules: plan every operation first; the guard (every target inside the
  picked avatar or made in this run, else nothing is sent); one `dataModelOperationBatch` per sync so a chain never
  shows half written; read again and check every written value; a failure reported with what was and was not written
- in: UI in `views/link/`: the module's rows in the comparison, Sync buttons, a confirm listing what will change,
  the result; a note that the user saves the avatar in Resonite
- out: colliders (own module), every other module, undo inside the app (the user can undo in Resonite or not save)

## done when
- tests against the fake: the writer's own tree compares all same; a changed value, a missing chain and an extra
  chain show as their kinds; sync writes exactly the planned operations in one batch; the guard refuses a target
  outside the avatar; a failed write is reported; after a sync the comparison is all same
- checked once in Resonite on an avatar avipack built: change a chain's values and add one in the app, sync, the
  chains swing with the new values (doc/testing/resonite.md: how)
- fmt, clippy, workspace tests pass

## spec
- [resonite_link.md](../doc/resonite_link.md) rules, modules; [mapping.md](../doc/mapping.md) physbones -> resonite
  dynamic bones

## decisions (the user, 2026-12-21)
- a chain whose bone list changed is replaced (removed and added again in the same batch), not edited in place
- after switching a chain to one chain per child, "Sync all" replaces the old root chain by itself; the confirm lists it
- a collider the world lacks is reported on the chain's row and left out; the colliders module comes right after
- bones a removed chain no longer moves are put back to their rest pose (from the project's model)
- defaults taken without asking (say if one is wrong): values the world drives (e.g. the user's own ProtoFlux) are left alone; components are added with every value the
  package writes, not Resonite's defaults; rest-pose changes stay import only
- prep: branch `worktree-agent-a19f8f399e441c914` (commit 7bfe9f6), `prep/126/` (NOTES.md, LIVE_CHECK.md, drafts)
