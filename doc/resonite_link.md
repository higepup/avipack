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
  slots, no ids written onto the avatar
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
| `avatars` | listing the avatars in the world and the picked one |
| `live` | the read avatar: slots, components, members, outside assets it references; refresh |
| `compare` | the comparison: rows per module (same, differs, only in the project, only in the world, not comparable) |
| `modules::<area>` | one per area: compare now, sync later |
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

### removing the link
`avipack-core` does not depend on `avipack-link` (only the app does). The link is the crate `crates/link`, the view
folder `crates/app/src/views/link/`, `locales/en/link.ftl` and `crates/app/src/ui_tests/link.rs`; the app's hooks
are one line each: the dependency in `crates/app/Cargo.toml`, `mod link` / `ViewId::Link` / the `link` field and its
arm in `views/mod.rs`, `ViewId::Link` in the layout's Avatar setup centre, `views.link.update` in `main.rs`,
`mod link` in `ui_tests.rs`, and `SetupTab::Link` (its key, its row in `setup_nav.rs`, its early return in the
config view). Checked once by hand in task 121: with those removed the workspace builds and its tests pass.

## reading (what was learned elsewhere, to check in task 123)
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
Both sides are matched by slot path below the avatar root (names joined by `/`, repeated sibling names numbered),
then by component type and its index among that type on the slot. A package avipack built lines up exactly; an
avatar imported another way lines up only where names match, and the rest shows as "only in the project" / "only
in the world".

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
| dynamic bones (task 126, the first sync) | chains: values, bones, radius modifiers, their collider lists, drives | write values, add chains, remove a picked one |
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
