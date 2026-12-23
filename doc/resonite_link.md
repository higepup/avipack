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
  each other. Since task 132 each module's rows show on its own page through a module API (doc/resonite_link/compare_sync.md)
  and a thin adapter in `views/link/inline.rs`; the config views know only their own hook trait. Shared, and only these: the connection, one read of the avatar per refresh (every module looks at the
  same read; task 136: a page showing an item re-reads only the ids its module names, `Module::ids_for`, into that read), the matching of slots (task 135: one matcher, each module adds its evidence), and the guard that limits writes to the picked avatar. Every field belongs to
  exactly one module, so two syncs never write the same thing: e.g. a shape key weight a toggle drives belongs to
  toggles (shape key values skips driven weights), a material's texture slots belong to textures and its other
  values to materials. The owner of each kind of field is listed in the module table below
- **read only until a sync module says otherwise.** Tasks 121-124 never write to the world: no probes, no temporary
  slots, no ids written onto the avatar. From task 126 a module writes only its own fields, only after the user
  confirms the listed changes, in one batch per sync (task 126, [resonite_link/compare_sync.md](resonite_link/compare_sync.md))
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
| `live` | the read avatar in core's keyed form (`avipack_core::resonite::expected`): slots, components, members, the outside assets it references, the driven keys; refresh; the targeted re-read of the ids behind what a page shows, put into the read by id (`live/patch.rs`, task 136) |
| `compare` | the comparison: the slot matching (`compare/matching.rs`, task 135), rows per module (same, differs, only in the project, only in the world, not comparable) with their match scores |
| `write` | the write path every sync uses (task 126): plan, guard, one batch, read again and check, the report |
| `modules::<area>` | one per area: its own compare and (dynamic bones, colliders) its own sync |
| `fake` | an in-memory Resonite for tests (answers the protocol from a slot tree) |

Decided in task 121 (2026-12-20): the link's code is written new for avipack, under the repo's MIT license. The
owner's separate avideck project (a ResoniteLink avatar editor) is read only as a reference for protocol facts and
pitfalls (the message limit, `null` for left-out fields, error answers keeping their response type, one request at
a time); no code is copied from it.

### what is built (one file per part)
- [resonite_link/connection.md](resonite_link/connection.md): what tasks 121 and 122 built: the connection, the avatar list
- [resonite_link/read.md](resonite_link/read.md): what task 123 built: the read of the picked avatar, its sizes and times; the targeted re-read of what a page shows (task 136)
- [resonite_link/compare_sync.md](resonite_link/compare_sync.md): what tasks 124, 126, 132 and 135 built: the comparison, dynamic bones, the first sync and the write path every sync module uses, the module API the pages show it through (Take, Send), matching after renames
- [resonite_link/colliders.md](resonite_link/colliders.md): what task 167 built: the colliders module, and how the chains' lists stay right

### removing the link
`avipack-core` does not depend on `avipack-link` (only the app does). The link is the crate `crates/link`, the view
folder `crates/app/src/views/link/`, `locales/en/link.ftl`, `crates/app/src/ui_tests/link.rs` (and the project
cache's `link/` folder the comparison exports into); the app's hooks
are one line each: the dependency in `crates/app/Cargo.toml`, `mod link` / `ViewId::Link` / the `link` field and its
arm in `views/mod.rs`, the `ViewId::Config` arm of `Views::show` that hands the config views the link's hook (task
132: without it they get none and show no in-game values; `views/config/in_game.rs` is theirs and stays),
`ViewId::Link` in the layout's Avatar setup centre, `views.link.update` in `main.rs`,
`mod link` in `ui_tests.rs`, and `SetupTab::Link` (its key, its row in `setup_nav.rs`, its early return in the
config view). Checked once by hand in task 121: with those removed the workspace builds and its tests pass.

## reading (what was learned elsewhere; what tasks 122 and 123 built on it is in the files above)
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
The project's side is what the package for the chosen variant would contain (the Resonite writer's slot tree). Both
sides are a core `expected::KeyedTree` keyed by slot path below the avatar root (names joined by `/`, repeated
sibling names numbered `Name[1]`, `Name[2]`), then by component type and its index among that type on the slot (the
live side built in task 123, see there). A slot a slot picker coloured (task 127) is keyed by the name Resonite
stores, rich text tag included (`<color=#rrggbb>Name<\/color>` in a path), the same on both sides.

Since task 135 (decided with the user 2026-12-21: users rename parts of the path, e.g. the slot above the armature,
and then nothing lined up) the slots are **matched heuristically** before any module compares: one shared matcher
in `compare` (`compare::align`, `compare/matching.rs`), generic over the two keyed trees; the modules only supply
evidence (`Module::evidence`) and never call each other. Passes, each on what earlier ones left:
1. **by hand**: the user's links for this session (below), 100 %
2. **exact path**: 100 %
3. **name**: the same name (case and rich text tags aside; a `.001` suffix counts, Blender numbers a chain's bones
   so), level by level from the root, best candidates first. Scored 0-1 as 0.35 name (1 the same, 0.85 the same
   but for case or tags) + 0.30 place (1 when the parent is matched to the candidate's parent; else, from the
   nearest matched ancestor: above the candidate 0.75 to 0.9 by how alike the ancestors' names are, so a renamed,
   inserted or removed slot in between costs little; not above it, half that likeness) + 0.10 component types
   (multiset Jaccard) + 0.15 the modules' evidence (a chain host's bone names; a mesh's material names and renderer
   type; Jaccard) + 0.10 the children's names (Jaccard). Taken from 0.6
4. **renamed parents**: a slot at least half of whose matched children sit under one world slot is that slot
   (scored as in 3, so its new name counts against it)
5. **evidence**: slots with components (a renamed mesh or chain host) whose types match at least half, scored as in
   3 with the name's likeness (letter pairs) instead of its equality, from 0.6

**Toggle logic** has the names of the meshes and bones it is about (a toggle `Tail`; mapping.md, toggles), so passes 3
and 5 hold it back (task 147, `Matching::may_pair`): a project slot whose components are all logic (`ValueField`,
`ValueCopy`, `BooleanValueDriver`, `ValueEqualityDriver`, `ValueMultiplexer`, `AssetMultiplexer`) only pairs with a world
slot that shares a component type, type argument included; a logic folder (no components, only logic below it, not a
bone a mesh is skinned to) only with a world slot that has no components, is no such bone, has logic below it and a
child of the same name. An avatar from an older package (all logic on `Toggle logic`, the proxies on the root) compares
as before: meshes and chains are where they were.

A guess scores at most 99 %; every guess is scored again once every parent is known. A thing made of several slots
(a chain: its host and bones) scores the lowest of them. The read is then re-keyed into the project's paths
(`Aligned`: matched slots take the project's path, an unmatched one keeps its name under its parent's new path,
marked `[~]` where that is a project path; references, driven keys and ids follow), so every module compares and
plans exactly as before on paths that line up. The ResoniteLink ids stay the read's: the write guard checks them
against the read, unchanged. What does not match at all still shows as "only in the project" / "only in the game".

- **scores**: per row (`Row::score`, `None` for one side only) and per module (`ModuleResult::score`, the mean of
  the matched rows' scores where the fewer of "only in the project" and "only in the game" count 0: things that
  could have been a pair; `None` when there is nothing to match). Shown next to each module and, below 100 %, per
  item (doc/ui/bones.md, doc/ui/meshes.md, doc/ui/in_world.md)
- **guesses below 90 %** (`GUESS_THRESHOLD`; a constant for now) are sent but flagged: the plan's changes carry the
  score (`Change::score`) and the confirm lists them apart with it before Write
- **components** (task 167): several of one type can sit on one slot, so a module can also pair components
  (`Module::counterparts`, resonite_link/colliders.md) once the slots are matched; every module sees the pairs
  (`Context::counterpart`), and a manual link can pin two components instead of slots
- **manual links**: "Match with…" on a project item not found or guessed lists the module's items in the game, best
  guesses first with their score (`compare::candidates`); picking one makes links (`compare::links_for`: the slots
  the module pins, `Module::pins`: a mesh slot; a chain's host and its bones in order), kept in the app for the
  session only (cleared when another avatar is picked or the link connects again; there is no avatar id). A link
  scores 100 % and shows as "linked by hand"; a new link replaces any of the same slots
- out: persisting links; matching by geometry (ResoniteLink can't read mesh data)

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

**From the read data, no export** (task 134, `resonite::stand_in`): the link builds this tree without Blender. The
writer reads from the export's GLB only the skeleton nodes (name, children, rest transform) and per mesh its name,
the material of each primitive, its joints and morph target names, plus the MeshX for `StaticMesh.URL`. The
stand-in is a `glb::Model` with exactly those parts and empty meshes, made from `derived.json`: the model's `glb`
(doc/config/basics.md, the GLB's shape: the turn-around, each bone's exact rest rotation, per mesh skinned, the
slots with faces, the morph targets, unweighted vertices) and the config (the export's mesh list with the clones,
baked keys left out). `stand_in::Project` adds the derived data with the texture assignments applied and the
repack **plan** as a repack with no files: shaders and texture slots as the package has them, no texture is read
or written. What Blender's glTF exporter does that it mirrors is in `stand_in.rs` and plan/134. A model read before
task 134 has no `glb`: the link says "Read files again", and the next read reads it (doc/generation/model_file.md,
unchanged model).
- **left out of the comparison by design**: `StaticMesh.URL` (the geometry's hash; ResoniteLink can't read mesh
  data either) and, until a textures module needs them, what the texture files decide: the `Assets/Textures` slots,
  the materials' texture references and what depends on the pixels (a material's blend / alpha mode from the base
  colour's alpha, `Alpha::of_file`). Material types (the shader, double-sided) are right
- a test (`crates/core/tests/resonite_stand_in.rs`, and the additional models' export in `blender_additional.rs`)
  builds the tree from the stand-in and from the real export's GLB for Blender's test models (the rigged `.blend`
  with bone-parented, plain-child, hidden, excluded and decimated meshes, a decimated and an exact clone, a baked
  key and a variant; the same scene as FBX and GLB; a model facing +Y; names, same-material, empty and missing
  slots, muted and self-relative keys, unweighted vertices; the humanoid with four additional models) and finds
  them equal key for key, value for value (floats within 1e-4, a rotation equal to its negation: see compare_sync.md,
  value equality), `StaticMesh.URL` excluded. Not covered: a mesh with no faces (taken to have no glTF mesh), a
  modifier the export leaves out because it changes the vertex count for a key, a decimation that removes every
  face of a material, an armature scaled unevenly (the rest rotations follow Blender's own transform, so it
  should hold, untested)

## modules (each its own task, in this order unless decided otherwise)
| Module | Compares (and owns) | Sync (later) |
| --- | --- | --- |
| meshes and materials (task 124) | meshes present, active, material slots and shaders | - (shown read only on Meshes & variants, task 132) |
| dynamic bones (task 126, the first sync) | chains: values, bones, radius modifiers, their collider lists, drives; the bones' transforms | write values, add chains, replace one whose bones changed, remove a picked one (built); on the Bones page with Take into the project (task 132) |
| toggles and menu | `Avatar/<name>` variables, drivers, context menu tree | add / change / remove |
| shape key values | default weights, only those no toggle, slider or cycler drives | write weights |
| sliders, cyclers | float / int variables and their drivers | add / change / remove |
| colliders (task 167) | `DynamicBoneSphereCollider`s (all members) and the transform of a slot that is there only for one; no other collider types, not the chains' lists ([resonite_link/colliders.md](resonite_link/colliders.md)) | write values, add, replace, remove a picked one (built); on the Bones page with Take |
| materials | shader and values, except texture slots | switch shader, write values |
| textures | which texture each material slot uses, size and format | import files, assign |
| face | visemes, eyes, face tracking | write drivers |
| first person, protection | hidden meshes, protection | write |
| avatar standard, custom spaces | dynamic variables | add / change / remove |

Needs a new package import, never synced: geometry (decimation, UV discard, baked shape keys, additional models,
collections), bones and the rig, turning a mesh the world does not have On.
