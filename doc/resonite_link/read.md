# Reading the picked avatar
Part of the live link docs ([resonite_link.md](../resonite_link.md), which holds the rules, conditions, layers, reading, matching, the project's side and the modules): what task 123 built: the read of the picked avatar, its sizes and times; what task 136 added: the targeted re-read of what a page shows.

## reading the picked avatar (task 123)
- `live::AvatarReader` (sans-I/O): `getSlot(<picked>, -1, true)`; "not found" ends it as `ReadError::Gone` (the
  app says the avatar is gone and reads the list again). Then the outside assets (below), then the definitions of
  the avatar's component types the connection's cache does not hold (`drives`). `Collected::build` is pure; the
  app runs it on a thread of its own and polls for it, the requests go through the socket's thread, so the window
  never waits
- **one keyed form for both sides** (decided 2026-12-20 with the main session): the read is a core
  `expected::KeyedTree`, built with core's own rules (`child_paths`: `Name`, `Name[1]`, ..., `\` escapes; the root's
  name is no part of any path; slots parent before child; components keyed by full type and index among that type
  on the slot; members `Solver.spine.Initiated`, `Materials[1]`, `Bones[Hips]`; a list or dictionary holds its count
  and its elements are their own entries; a sync object has no entry of its own). So `avipack-link` depends on
  `avipack-core` (never the other way). The slot's own fields are `Name`, `Active`, `Position`, `Rotation`,
  `Scale`, `Tag`, `OrderOffset` (ResoniteLink's `name`, `isActive`, ...; `parent` and `isPersistent` are left out
  as on the project's side). Values: ResoniteLink's `$type` gives the `Ty` (`enum` with its `enumType`, `T?`,
  `T[]`, `dictionary<…>`); vectors and quaternions become their numbers in `x, y, z, w` order, colours `r, g, b,
  a` and the profile, whole numbers of a float type floats (JSON writes `0`), a bounding box's `min` / `max` as
  `Min` / `Max`; references become the key of their target (`Val::Ref`), a target that was not read stays
  `Val::Dangling(<id>)`
- **driven values**: `LiveAvatar::driven`, a set of keys beside the tree (the smallest change: `KeyedTree` has no
  driven mark). The value read stays in the tree, so the summary still sees e.g. which material a driven material
  slot shows; the comparison skips these keys. Decided by the user (2026-12-20): kept and marked, not left out
- **drive information comes from Resonite** (decided by the user 2026-12-20; no fixed table):
  `getComponentDefinition` per closed component type (`flattened`), and `getSyncObjectDefinition` for the sync
  objects they hold (a dynamic bone chain's `Bones` elements); a member whose definition type is `FieldDrive<>`,
  `RefDrive<>` or `DriveRef<>` drives what it references (`[*]` in a drive path stands for every list element or
  dictionary key). Cached per connection (a new connection asks again, a second read asks nothing); a type
  Resonite gives no definition of drives nothing (`hints.without_drive_info`). On the test world the first read of
  the standing avatar asks about 120 definitions (one round trip each), later reads none
- **outside assets**: a reference out of the avatar whose `targetType` is an `IAssetProvider<…>` is followed;
  shader assets are not (decided in the prep: every material points at shaders elsewhere; the material's own type
  says enough). When the avatar list's world tree places the target on a slot, that slot is read once
  (`getSlot(<slot>, 0, true)`), else `getComponent`; what a followed asset references is followed too; each id and
  slot once, at most 200 requests (`MAX_OUTSIDE_REQUESTS`, then `hints.limit_reached`). Only components reached
  from the avatar are kept, in `LiveAvatar::outside`, keyed with the `slot` `[outside]<absolute path from Root,
  Root included>` (`[outside]Root/Assets/X - Assets`, index among that type on that slot, the unused ones counted)
  or `[outside]` alone when read by id (index among the by-id reads of that type, in first-reference order). An
  avatar path never starts with `[`, so the two never meet. Other references out of the avatar (the wearing user,
  `_originalParent`, eye and voice sources) are not followed: `Val::Dangling` and `hints.unfollowed`
- **left out**: run-time members (`live::RUN_TIME_MEMBERS`: VRIK's solver, foot offsets, the eye manager's look
  target, the view override, a chain's stretch and grabber, the protection's user) and the slots Resonite adds
  under the hands while worn (`Grabber`, `InteractionLaser`, with what is below; not counted in sibling numbering)
- **the away indicator**: while the wearer is away Resonite puts the away material in every slot of a renderer's
  `Materials` and keeps the real list in the `SimpleAwayIndicator`'s `_oldMaterials`. The read puts the real
  targets back (the renderer's elements keep their own ids, so their drives stay marked), reads `_oldMaterials` as
  empty and sets `hints.away`
- `live::Summary`: meshes (`SkinnedMeshRenderer` + `MeshRenderer`), distinct materials the renderers use, toggles
  (menu items with `ContextMenuItemSource` and `ButtonToggle` or `ButtonValueSet<…>`), sliders and cyclers
  (`ButtonValueShift<…>`), `Avatar/…` bool variables, dynamic bone chains and their bones, outside assets, not
  read, driven, bytes and requests
- sizes on the test world (the fake): avipack's standing humanoid 1 request for the avatar (its assets are on its
  own slots), about 620 KB with the first read's definitions; the worn Avatar Creator avatar 3 (the avatar, its
  `<name> - Assets` slot, `Root` for a shared texture). Real numbers: to be noted at the live check

## the targeted re-read of what a page shows (task 136)
Asked for by the user (2026-12-21): values a page shows next to the app's must be fresh from Resonite when the page
shows them (on the Bones page with one breast chain open, opening the other re-reads the other's values).
ResoniteLink has no change subscription (only request / response; upstream ResoniteLink #63 and #133 are open), so
this is a read when shown, not observing; no polling (the user's choice).
- **what counts as showing** (`views/link/refresh.rs`): an item drawn this frame and not the frame before (the app
  starts a frame before the pages draw). Items: the chain open on the Bones page (by its Resonite root bones: picked
  in the list, or the page opened with it picked), the meshes table of the compared variant (Meshes & variants
  opened), the count lines on the In-world avatar page (every module's items). The chains under "Only in the game"
  are not opened items: they are read again with the In-world counts or a Refresh
- **the reuse window**: 2 s (`refresh::WINDOW`): an item shown again within 2 s of its last re-read, or of the last
  full read (a full read counts for every item), keeps the values it has. Nothing is re-read while a full read, a
  sync (planned or under way), a Send waiting for the project's side or the project's side being built is under
  way; the item counts as shown all the same
- **what is read**: the modules say which world ids an item needs, `Module::ids_for(cx, row)` (doc/resonite_link/compare_sync.md):
  dynamic bones the matched chain's `DynamicBoneChain` and the slots of the bones it lists (their `Position` /
  `Rotation`); meshes a mesh's slot (`Active`), its renderer and the material components it uses (outside the
  avatar too). One item's ids go out in one `dataModelOperationBatch` of `getComponent` and `getSlot` (depth 0, no
  component data) operations (`live::PatchReader`, sans-I/O, duplicates dropped); one item after another
- **the patch** (`LiveAvatar::patched`): what came back replaces those keys in the last read by id: a slot's own
  fields, a component's members (its member ids anew, a list may have grown), inside the avatar or an outside
  asset; then the driven values are marked again from the drive paths the read kept (`LiveAvatar::drive_paths`).
  Every other key, the ids and so the matching stay; the comparison runs again on the patched read (matching
  included, so it stays the same), without looking at the project again (only a new full read does that,
  `LiveRead::full_at`). A sync checks its write against the next full read, never a patched one
- **falls back to a full read** when an id answers "not found" (`PatchError::Gone`), or what came back no longer
  fits the read (`PatchError::Changed`): a renamed slot (its path would change), a component of another type, a
  reference to something the read does not hold (a material swapped for one not read), or the wearer away (the
  away indicator's swap is undone by a full read only)
- **markers** next to the item (doc/ui/bones.md, doc/ui/meshes.md): muted "reading…" while a re-read runs longer
  than 300 ms (a quick one does not flash); on a failure (Resonite's error, a timeout, the connection dropped) the
  old values stay and "not read again" in the warning colour shows, Resonite's words on hover, until the item's
  next re-read or a full read
- the fake answers `getSlot` / `getComponent` inside a batch as on their own. Not checked live yet: whether
  Resonite's batch takes reads (doc/testing/resonite.md, the live link)
