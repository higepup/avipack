# 167 colliders compared, taken and sent over the live link
status: done
depends: 126, 132, 135, 136

## goal
The second module that syncs over ResoniteLink (picked by the user 2026-12-23): the dynamic bone colliders of the
avatar in the world next to the project's on the Bones page, with Take and Send like the chains.

## scope
- in: `link::modules::colliders` (compare, match, plan), adding and removing slots in the write path, pairs of components
  in the shared matching, the Bones page's values and buttons, the counts on the In-world avatar page
- out: the chains' collider lists (dynamic bones writes them), every other collider type, turning on a switched-off slot,
  moving a collider to another bone by Take

## done when
- the writer's own tree compares all the same, a row per sphere; radius, offset, bone and on / off differ per field
- Send writes in place where it can, adds and replaces where it must, and removes one only in the game only when picked
- after an add or a replace the confirm and the row name each chain that needs a Send, and that Send repairs its list
- Take after Send gives the project's own values back; one only in the game becomes a project collider, or says why not
- nothing is owned by two modules; other colliders are never listed
- checked in Resonite: open, by hand (doc/testing/resonite.md, colliders)

## spec
`doc/resonite_link/colliders.md`, `doc/resonite_link/compare_sync.md`, `doc/ui/bones.md` "colliders in the game",
`doc/testing/resonite.md` "colliders (task 167)"
