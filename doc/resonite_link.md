# live link to Resonite (ResoniteLink)
The one live connection the app has: it connects to the user's running Resonite through ResoniteLink, the user picks
an avatar that is in the world, the app reads it, refreshes it on demand and compares it with what the project would
build for Resonite. Later, one module at a time, it can also sync parts of the project onto that avatar, so a change
does not always need a new package import. The package path stays the main path and does not depend on any of this.

Decided 2026-12-20 (replaces the decision in [task 035](../plan/035-resonitelink-setup.md), whose research still
holds: permissions, protocol, risks).

## rules
- **separate from the package code.** Everything live lives in its own crate `crates/link` (`avipack-link`) and its
  own UI folder `crates/app/src/views/link/`, with its own state, jobs and strings (`locales/en/link.ftl`).
  `avipack-core` never depends on it; the link crate reads the project only through core's public API (the config,
  derived data and the Resonite writer's output as a value). Removing the crate and its view folder must leave the
  rest of the app building and working
- **module by module.** Connection, avatar picking, reading and comparison come first (tasks 121-124). Each area
  that can be compared or synced (list below) is its own module under `link::modules`, behind one trait, added in its
  own task. Nothing is synced before a module's task adds it. Dynamic bones is the first sync (task 126, the user's
  pick); it also brings the write path every later module uses (plan, guard, one batch, read back and check)
- **each module secluded.** A module holds its own diff and its own sync, behind the one trait; modules never call
  each other. Shared, and only these: the connection, one read of the avatar per refresh (every module looks at the
  same read), matching by slot path, and the guard that limits writes to the picked avatar. Every field belongs to
  exactly one module, so two syncs never write the same thing: e.g. a shape key weight a toggle drives belongs to
  toggles (shape key values skips driven weights), a material's texture slots belong to textures and its other
  values to materials. The owner of each kind of field is listed in the module table below
- **read only until a sync module says otherwise.** Tasks 121-124 never write to the world: no probes, no temporary
  slots, no ids written onto the avatar. From task 126 a module writes only its own fields, only after the user
  confirms the listed changes, in one batch per sync (built (task 126), below)
- **no avatar id.** The app does not mark avatars. The user picks the avatar from the avatars in the world every
  session; the app keeps the picked slot's ResoniteLink id for that session only. Refresh reads the same id again; if
  it is gone (respawned, removed, new session), the app says so and shows the picker
- **only the picked avatar.** Reads start at the picked slot (plus the assets it references); later, writes are
  limited to that subtree, checked before sending
- **the user saves.** ResoniteLink cannot save to the inventory; the app never saves, equips or spawns anything

## conditions (shown in the UI, not fixable by the app)
- the user hosts the session as Builder or Admin, the world allows ResoniteLink, and the user switches it on in each
  session (Dash > Session > Settings > Enable ResoniteLink), which shows the port
- the user types that port (Resonite picks a new one each start); discovery through Resonite's UDP announce on port
  12512 is a later option, not checked on the desktop client yet
- `ws://localhost:<port>` only (the announced LAN address is refused); the desktop app on the same PC as Resonite
  (a later texture sync imports files by path, read on the Resonite machine)
- ResoniteLink is a beta with no authentication; the app shows the Resonite and ResoniteLink versions it connected
  to and warns when they differ from the ones it was checked with

## layers in `avipack-link`
| Module | Holds |
| --- | --- |
| `protocol` | request / response types (JSON), typed values (`$type`), references |
| `queue` | sans-I/O request queue: message ids, one request at a time, matching responses, timeouts, failing what is in flight when the socket drops |
| `socket` | the WebSocket (`tungstenite`), on its own thread; the only part with I/O |
| `connection` | state machine: disconnected / connecting / connected (session data) / lost (retry every few seconds) |
| `step` | sans-I/O readers (one request at a time) and the driver that runs one over the connection |
| `avatars` | listing the avatars in the world and the picked one |
| `drives` | which members drive what they point at, from Resonite's definitions, cached per connection |
| `live` | the read avatar in core's keyed form (`avipack_core::resonite::expected`): slots, components, members, the outside assets it references, the driven keys; refresh |
| `compare` | the comparison: rows per module (same, differs, only in the project, only in the world, not comparable) |
| `write` | the write path every sync uses (task 126): plan, guard, one batch, read again and check, the report |
| `modules::<area>` | one per area: its own compare and (dynamic bones on) its own sync |
| `fake` | an in-memory Resonite for tests (answers the protocol from a slot tree) |

Decided in task 121 (2026-12-20): the link's code is written new for avipack, under the repo's MIT license. The
owner's separate avideck project (a ResoniteLink avatar editor) is read only as a reference for protocol facts and
pitfalls (the message limit, `null` for left-out fields, error answers keeping their response type, one request at
a time); no code is copied from it.

### built (task 121): the connection
- `protocol`: `Request::RequestSessionData` (more requests come with the tasks that use them); `Response` keeps
  `$type`, `sourceMessageId`, `success`, `errorInfo` and the other fields as JSON (`null` reads as left out);
  `SessionData` (`resoniteVersion`, `resoniteLinkVersion`, `uniqueSessionId`). `CHECKED_LINK_VERSION` (0.13.1.0) is
  the ResoniteLink the code was written against; another one connects, the page shows a note. Typed values
  (`$type` on members) come with reading (task 123)
- `queue`: message ids `avipack-<n>`, counting on across reconnects so an old answer never matches a new request;
  one request in flight; answers matched by `sourceMessageId` (an answer with the id that can't be read fails the
  request, one without a matching id is ignored and counted); a timeout per request (30 s by default, 10 s for the
  session data); on a dropped socket the request in flight and every waiting one fail as dropped. Time is passed in
- `socket`: the `Connector` / `Socket` traits (the real one and the fake); the real one opens `ws://localhost:<port>`
  (each local address in turn, 3 s each, handshake 5 s) on its own thread, 1 GiB message and frame limit, reads
  with a 10 ms timeout so queued messages go out between reads, closes in order when dropped, and calls a wake
  callback (egui's repaint) after each event
- `connection`: `Disconnected` → `Connecting` → `Connected` (session data `Waiting` / `Known` / `Unknown` when the
  question failed; the connection stays) → `Lost` (`Dropped` when it was open, `NotReached` when it never opened:
  ResoniteLink off, another port), retried every 3 s until it is back or the user disconnects. Each connection asks
  `requestSessionData` first; `Event::Session { same_session }` compares its `uniqueSessionId` with the previous
  connection's (task 122 keeps the picked avatar only in the same session); `Event::Dropped` when an open
  connection drops
- `fake`: one port, ResoniteLink on / off, answering or not, failing every request, dropping its connections, a new
  session; it records the requests it got. Answers `requestSessionData`; anything else fails as unsupported until a
  task teaches it

### built (task 122): the avatars in the world
- `protocol`: `Request::GetSlot` / `GetComponent` (and the definition requests of task 123), `Request::from_value`
  for the fake; `Response::take_slot` / `take_component` read `data` into `Slot` / `Component` (members stay JSON;
  `null` reads as left out); `Response::bytes` is the size of the answer's text; `is_type` matches a full type
  name by its short name (generic arguments ignored); `LinkError::is_not_found` for Resonite's
  `... not found.` answers
- `step`: the readers are sans-I/O (`Step::Send` / `Waiting` / `Done`, `Reader::complete`); `step::Driver` runs one
  over the connection, one request at a time, each frame (the app) or until done (`step::run`, tests)
- `avatars`: `AvatarFinder` reads `getSlot("Root", 0, false)`, then each child of `Root` with depth -1 and no
  component data (components still come with id and type), one at a time. A child that answers "not found" is
  skipped and counted (`not_read`); any other failure fails the refresh (no partial list). `classify`: an avatar is
  the outermost slot with `AvatarRoot` or `BipedRig`, depth first in child order, nothing below it searched; below
  a child of `Root` with `UserRoot` it is worn by that user (`user_name`: `User <noparse=N><name> (<tag>)` → the N
  characters after the tag, else the slot name without `User ` and ` (...)`), elsewhere standing (`path`: the slot
  names from below `Root`). Worn avatars first, then standing ones in walk order. Mesh count:
  `SkinnedMeshRenderer` + `MeshRenderer` in the subtree. `into_parts` also hands back the world tree it read
  (task 123 places outside assets with it). `Picked` (slot id, name, `uniqueSessionId`) and `check_picked`: gone
  when the id is not in the list or the session differs
- the app (`views/link/world.rs`): every connection whose session is known reads the list; a new session forgets
  the list and the picked avatar (saying so), a reconnect to the same session keeps the pick and reads the list
  again; Disconnect forgets all. While anything is read, Refresh list and Pick are greyed (one read at a time)
- the test world: `crates/link/tests/fixtures/world.json` (1 MB, the `data` of `getSlot("Root", -1, true)`), with
  `tests/fixtures/responses/` the literal answer shapes it was checked against. `Root`'s children: `Light`,
  `Ground` (not avatars); a user `User <noparse=8>TestHost (ID2B00)` wearing an Avatar Creator avatar (from the
  `humanoid-creator` reference package) beside its controllers; a user wearing nothing; `Assets` with the worn
  avatar's and the imported model's `<name> - Assets` slots (the same name twice); `Avipack Humanoid`, a standing
  avatar exactly as avipack's writer builds it (avatar setup, voice, the avatar standard); `Test Avatar`, the
  writer's full sample (materials, menu with toggles, an exclusive group and a slider, toggle logic, two dynamic
  bone chains, colliders) without avatar setup, so not offered; `Props/Shelf/Avipack Humanoid.glb`, an imported
  model with only a `BipedRig`. On `Root` itself a `StaticTexture2D` the worn avatar's first material uses. Built
  from avipack's own package output and the reference packages by `crates/link/tests/fixtures/build_fixtures.py`
  (its docstring says how); value `$type`s and reference target types are guessed where a package does not say
  them, slot names, the tree, component types and order and which member points at which are exact
- `fake`: answers `getSlot` (depth and component data cut as Resonite does, children below the depth as
  references with `null` fields), `getComponent` anywhere in the world, the two "not found" shapes, and the
  definitions (made up from the world's components, the drive members from a table); `set_world`, `edit_world`,
  `remove_slot`, `set_gone` (an id answers "not found"), `request_log`

### built (task 123): reading the picked avatar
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

### built (task 124): the comparison
- `compare`: `Module` (`id`, `owns(key, tree)`, `compare(cx)`; task 126 adds the sync on the same trait),
  `compare::modules()` lists every module in page order, `compare_all(project, live)` runs them on one read. A
  module gives `Row`s: kind (`Same`, `Differs`, `OnlyInProject`, `OnlyInWorld`, `NotComparable`), the subject (the
  slot's name) and slot path, per differing field a `FieldDiff` (the field's Fluent key and number, the project's
  key, both values as `Shown`), the fields that are driven in the world, a note (Fluent key) for not comparable.
  `Counts` per module. Strings are the app's (`locales/en/link.ftl`: `link-field-*`, `link-module-<id>`, the notes)
- **value equality** (`same_value`): types must match where both are known (`float4` is not `floatQ`); floats within
  1e-4, relative above 1 (Resonite prints a float's largest value, an empty bounding box, with fewer digits);
  named parts (a bounding box's `Min` / `Max`) in any order (ResoniteLink's objects have none); references by
  their target's key; `empty` and curves never the same
- **driven fields are not compared**: a key in `LiveAvatar::driven` is listed on its row as driven, not as a
  difference (a mesh's `Active` a toggle drives). Decided here: a driven material slot that shows the project's
  material (same slot name) still has its shader compared, since the avatar standard's material variables
  (`DynamicReferenceVariableDriver`) drive every material slot of a package avipack built; when another material
  shows (a toggle's swap), only "driven" is said
- **ownership**: one owner per field, by `owns` over a tree (either side's); a test runs every module over the
  writer's trees and the reads of the fixture world's avatars and fails on a key owned twice. A field a driver in
  the world drives is still owned by the module of the field (meshes owns `Active`); the driver's own components
  belong to their module (toggles). A sync (task 126 on) never writes a driven key: the guard checks it
- `modules::meshes`: a mesh is a slot with a `SkinnedMeshRenderer` or `MeshRenderer`, matched by path. Per mesh:
  `Active`, the renderer's `Enabled` and type, the material slot count, per slot the material's slot name and
  shader (the material component's short type). A material outside the avatar (`[outside]Root/…`) is named by its
  slot's last name; one read by id (`[outside]` alone) has no name, so only its shader is compared; a material the
  read could not follow (`Val::Dangling`, past the limit) makes the row not comparable unless something else
  differs. Owns: mesh slots' `Active`, renderers' `Enabled`, `Materials`, `Materials[i]`, each used material
  component itself (its type). The mesh asset is not compared (see the open question in testing/resonite.md)
- slots that are no module's (an extra empty slot in the world) show nowhere for now; a later read-only module may
  list them
- `fake::avatar_slot(tree)` / `world_with(slot)`: a keyed tree (the writer's own, from `expected`) as the slot JSON
  ResoniteLink sends, ids `Fake_<n>`; read back it gives the same tree value for value (tested), so tests load the
  fake with exactly what a package would bring in
- the app (`views/link/compare.rs`, `project.rs`): the project's side needs the Resonite GLB and the repacked
  textures, and the generation removes its own when done, so the link exports and repacks into
  `<project cache>/link` itself (headless Blender, the Resonite target only) on a thread of its own, then builds
  `expected` for the variant. Kept while a fingerprint of the model path, the derived data and the config stays the
  same; another variant only builds the tree again. Behind `ProjectSource` (`BlenderSource`; tests read the GLB
  as it is). Compare starts it; after that every new read (Refresh) checks the fingerprint and compares again

### built (task 126): dynamic bones, the first sync, and the write path
The write path (`write`), shared by every later sync module; a module adds only its `plan` on the `Module` trait
(`syncs()` true):
1. **plan** (`Module::plan(cx, pick, ids)`): from the same comparison the rows show, every operation of the sync
   (`write::Op`: `addComponent` with an id the app chose, `updateComponent`, `removeComponent`, `updateSlot`),
   grouped into `Change`s (what the confirm lists: add, remove, replace, set with each value world → project, rest
   pose), the `Expect`s the check after it looks at, and the rows left out with the reason (`Skipped`). `Pick::All`
   is "Sync all", `Pick::Rows` the rows the user picked. Batch order: removes, slot updates, updates of what is
   there, adds, updates of what was just added
2. **guard** (`write::guard::check`): every id an operation names (its target, every reference target, every list
   element id) is in the read of the picked avatar (`LiveAvatar::ids`, outside assets not counted) or added earlier
   in the same batch; an add's own id starts `avipack-` (never `Reso_`) and is new; nothing names what an earlier
   operation removed; no driven value is written and no reference points at one (a second drive), unless a
   component removed earlier in the batch drove it. One violation and nothing is sent
3. **one batch** (`write::batch`, `Request::DataModelOperationBatch`): operation `i` goes out as `<messageId>-<i>`;
   the `batchResponse`'s `responses` are read per operation (`Done`, `Failed` with Resonite's words, `Unknown`), by
   `sourceMessageId` and else by position; an add whose `entityId` is not the id sent counts as failed
4. **read again and check** (`write::check`): the avatar is read again (the same read as Refresh) and every expected
   value compared (as the comparison does; references by the id the read gives their target; a driven value is
   not compared); then the comparison runs again on that read
5. **report** (`write::report`): per change Written (every operation done and read back as planned), Failed
   (Resonite's words, values that read back otherwise), Unknown (no answer, nothing read back) or NotSent (refused)

Ids the app makes are `avipack-<run>-<n>` (run: the app's start time in hex); Resonite remembers them for the
ResoniteLink session only, which is all a sync needs.

`modules::dynamic_bones`:
- **owns** every `DynamicBoneChain` (all its members) and the `Position` / `Rotation` of every bone a chain lists;
  not the collider components (the colliders module)
- **compare**: a chain is matched by its host slot and its first bone. Values compared: core's
  `DynamicBoneSettings` by Resonite member name (`VALUES`, 26 members; the writer's fixed members such as
  `UseLocalUserSpace`, `GrabPriority`, the spaces and the vibration enums are written on add, never compared). Per
  bone, when the bone list is the same: `RadiusModifier`, `Collide`, and whether the entry's `_posDrive` /
  `_rotDrive` point at the bone's own `Position` / `Rotation`; a different bone list is one field (the bones) and
  a note that a sync replaces the chain. The collider list as a set (an empty entry names none), against the
  project's colliders the world has; a collider the world lacks is a note. A rest pose (`OrigPosition` /
  `OrigRotation`) that differs is a note only (import only). A driven value is listed as driven
- **sync**, the user's decisions (2026-12-21): a value the world drives is left alone; a chain whose bone list
  changed is replaced (removed and added in the same batch); Sync all writes every row that differs and adds every
  chain only in the project, never removes a chain only in the world, except one the project's added chains take
  over (they share bones and one's root is in the other: the old root chain after switching to one chain per
  child, and back), which it replaces and the confirm lists; a world-only chain is otherwise removed only when its
  row is synced; a chain is added with every value the package writes, its enum values (`HandCollisionVibration`,
  `GrabVibration`, `GravitySpace.Default`, `SimulationSpace.Default`, with the enum type as the read names it) in
  an update of the new chain right after the add, so a refused enum type leaves the chain in; a bone a removed
  chain let go that no chain moves after the sync goes back to its rest pose from the project's model
  (`updateSlot`); a chain is not added on bones another chain that stays moves (the row is left out: "Sync all
  replaces it, or remove that chain first"), nor on bones something else drives
- an added chain's bones keep the world's rest pose: the replaced chain's entry, else the bone as it stands when
  nothing drives it, else the project's
- an update writes only the values that differ; a bone change writes every `Bones` entry by its id with
  `BoneSlot`, `RadiusModifier`, `Collide` (and the drives where they don't move the bone); a collider list is
  written over the world's list in place (writing lists, below)
- **writing lists** (seen in the owner's avideck, to check live): an element sent with an id takes that element's
  place and the elements not sent between go (an id behind the place is refused); one without an id sets the
  element at the place or is added past the end; elements after the last one sent stay; a list can't be emptied
  (one empty entry stays). The fake does the same
- the fake (`fake/batch.rs`) applies a batch to its world in order (an operation that fails changes nothing, the
  later ones still run), answers `newEntityId` / `response` per operation, gives what it adds ids of its own, and
  can refuse operations whose JSON contains a text (`refuse_operations_with`)
- not checked live yet: the batch's answer shape, whether later operations run after a failed one, adds with
  client ids and filled `Bones` (doc/testing/resonite.md, the dynamic bones sync)

### removing the link
`avipack-core` does not depend on `avipack-link` (only the app does). The link is the crate `crates/link`, the view
folder `crates/app/src/views/link/`, `locales/en/link.ftl`, `crates/app/src/ui_tests/link.rs` (and the project
cache's `link/` folder the comparison exports into); the app's hooks
are one line each: the dependency in `crates/app/Cargo.toml`, `mod link` / `ViewId::Link` / the `link` field and its
arm in `views/mod.rs`, `ViewId::Link` in the layout's Avatar setup centre, `views.link.update` in `main.rs`,
`mod link` in `ui_tests.rs`, and `SetupTab::Link` (its key, its row in `setup_nav.rs`, its early return in the
config view). Checked once by hand in task 121: with those removed the workspace builds and its tests pass.

## reading (what was learned elsewhere; what tasks 122 and 123 built on it is above)
- list avatars by reading `Root` at depth 0, then each child separately (one deep read of `Root` is too large:
  83.5 MB in a world with two users and about 90 children of `Root`; per child about 90 reads, 35 MB, 6 s);
  avatars are slots with `AvatarRoot` or `BipedRig`; worn avatars sit under a `UserRoot` slot (its name is the user)
- decided 2026-12-20 (the user): models with only a `BipedRig` (imported, not set up as an avatar) are listed,
  marked "not set up"; they block nothing: chain, collider, material and toggle modules work on any rigged model,
  only the modules that need the avatar setup's components (face, first person) report those parts as missing.
  Avatars worn by other users are listed too, with the wearer's name (read only, no probe)
- read the picked avatar with `getSlot` depth -1 with component data (about 2 MB for a full avatar); meshes,
  materials and textures often sit outside it (`Root/Assets/...`) and are followed by id with `getComponent`, with a
  limit; the WebSocket needs a message limit well above 64 MB for large reads
- shape key names are not readable without a probe: the comparison takes them from the project's derived data
  (avipack knows each mesh's keys and their order), matched to the renderer by the mesh's slot name
- assets themselves (mesh data, pixels) are not readable

## matching for the comparison
The project's side is what the package for the chosen variant would contain (the Resonite writer's slot tree).
Both sides are matched by slot path below the avatar root (names joined by `/`, repeated sibling names numbered
`Name[1]`, `Name[2]`), then by component type and its index among that type on the slot; both are a core
`expected::KeyedTree` (the live side built in task 123, see there). A package avipack built lines up exactly; an
avatar imported another way lines up only where names match, and the rest shows as "only in the project" / "only
in the world". A slot a slot picker coloured (task 127) is keyed by the name Resonite stores, rich text tag included
(`<color=#rrggbb>Name<\/color>` in a path), the same on both sides, so a colour changed in the world shows as a
different slot.

## the project's side
In core, pure, no link code: `resonite::package_tree(model, config, variant, sources)` builds the tree the package
for a variant (`None`: the base avatar) would contain, through the same `build_avatar` the package writer uses,
and writes nothing (`planned_for` finds the variant's planned package; none when Resonite is not a target or the
variant is not built for it). `resonite::expected::expected(...)` turns that tree into a `KeyedTree`:
- every slot by path below the avatar root (the root's name is not part of any path), names joined by `/`; a
  repeated sibling name keeps the first one plain and numbers the rest `Name[1]`, `Name[2]` in child order; `\`,
  `/` and `[` in a name are escaped with `\`
- the slot's own fields (`Name`, `Active`, `Position`, `Rotation`, `Scale`, `Tag`, `OrderOffset`), then its
  components keyed by full type (`[FrooxEngine]FrooxEngine.SkinnedMeshRenderer`) and index among that type on the
  slot, each with its members by path: sync objects `Solver.spine.Initiated`, list elements `Materials[1]` (the
  list itself holds its count), sync list elements `Bones[0].RadiusModifier`, dictionary entries `Bones[Hips]`
- references as the key of what they point at (slot, component or member), never the package's IDs, so they
  compare with the live avatar's
- every value with its Resonite type (`expected::Ty`, named as ResoniteLink's `$type`: `float3`, `floatQ`,
  `colorX`, `enum` with its enum type, `int?`, `reference`, `list`, `empty`). The BSON tree does not hold the
  types: the value's shape decides most (a bool, an int, a float, two or three floats, a colour, a URL, a
  reference to an ID in the tree, a delegate is a `reference`, a null with no other type is a `reference` with no
  target); four floats are a `floatQ` unless the component's generic argument is `float4`; the rest (strings that
  are enums, nullables, `empty` outputs, curves) come from `expected::TYPES`, taken from a ResoniteLink 0.13.1 read
  of an avatar. Tests keep every value of the writer's trees typed (the full sample, the humanoid with the avatar
  setup, the standard and custom spaces); a new member the writer adds that the shape does not decide fails them
  and goes into the table. `empty` (outputs) and curves are not shown by ResoniteLink and never compared

## modules (each its own task, in this order unless decided otherwise)
| Module | Compares (and owns) | Sync (later) |
| --- | --- | --- |
| meshes and materials (task 124) | meshes present, active, material slots and shaders | - |
| dynamic bones (task 126, the first sync) | chains: values, bones, radius modifiers, their collider lists, drives; the bones' transforms | write values, add chains, replace one whose bones changed, remove a picked one (built) |
| toggles and menu | `Avatar/<name>` variables, drivers, context menu tree | add / change / remove |
| shape key values | default weights, only those no toggle, slider or cycler drives | write weights |
| sliders, cyclers | float / int variables and their drivers | add / change / remove |
| colliders | collider components on bones | add / move / resize |
| materials | shader and values, except texture slots | switch shader, write values |
| textures | which texture each material slot uses, size and format | import files, assign |
| face | visemes, eyes, face tracking | write drivers |
| first person, protection | hidden meshes, protection | write |
| avatar standard, custom spaces | dynamic variables | add / change / remove |

Needs a new package import, never synced: geometry (decimation, UV discard, baked shape keys, additional models,
collections), bones and the rig, turning a mesh the world does not have On.
