# The comparison and the write path
Part of the live link docs ([resonite_link.md](../resonite_link.md), which holds the rules, conditions, layers, reading, matching, the project's side and the modules): what tasks 124, 126, 132 and 135 built: the comparison, dynamic bones, the first sync and the write path every sync module uses, the module API, matching after renames.

## the comparison (task 124)
- `compare`: `Module` (`id`, `owns(key, tree)`, `compare(cx)`; task 126 adds the sync on the same trait; task 135
  `evidence` and `pins`; task 136 `ids_for(cx, row)`, the world ids a targeted re-read of a row reads:
  doc/resonite_link/read.md), `compare::modules()` lists every module in page order, `compare_all(project, live)` matches
  the read to the project (`align`, task 135, below) and runs them on it. `Context` holds the project's tree, the
  aligned read and the `Matching` (`Context::of(project, &aligned)`). A
  module gives `Row`s: kind (`Same`, `Differs`, `OnlyInProject`, `OnlyInWorld`, `NotComparable`), the subject (the
  slot's name) and slot path, per differing field a `FieldDiff` (the field's Fluent key and number, the project's
  key, both values as `Shown`), the fields that are driven in the world, a note (Fluent key) for not comparable.
  `Counts` per module. Strings are the app's (`locales/en/link.ftl`: `link-field-*`, `link-module-<id>`, the notes)
- **value equality** (`same_value`): types must match where both are known (`float4` is not `floatQ`); floats within
  1e-4, relative above 1 (Resonite prints a float's largest value, an empty bounding box, with fewer digits); a
  rotation (`floatQ`, also in an array) equal to its negation, which turns the same way (task 134: a half turn, as of
  a leg bone pointing down, has `w` near 0, and whether Blender writes `q` or `-q` is float noise);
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
- `modules::meshes`: a mesh is a slot with a `SkinnedMeshRenderer` or `MeshRenderer`, matched by path (on the aligned read, task 135). Per mesh:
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
- the app (`views/link/compare.rs`, `project.rs`): the project's side is built from the read data alone
  (`resonite::stand_in::Project`, task 134; doc/resonite_link.md, the project's side) on a thread of its own, in
  milliseconds: no Blender export, no repack (until task 134 the link exported and repacked into
  `<project cache>/link`, which an older project still has: it is deleted). Built again when a fingerprint of the
  derived data and the config changes, or for another variant. A read from before task 134 shows "Read files again"
  (warning colour) instead. Compare starts it; after that every new read (Refresh) checks the fingerprint and
  compares again. UI tests whose derived data is made up give a GLB to build from instead (`Comparison::use_glb`)

## dynamic bones, the first sync, and the write path (task 126)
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

A batch can also add and remove slots (`Op::AddSlot`, `Op::RemoveSlot`, task 167). The order is: components removed,
slots removed, slots and components updated, slots added, components added, updates of what was added. The guard
checks an added slot's id like a component's and refuses to remove a slot that would not be empty.

Ids the app makes are `avipack-<run>-<n>` (run: the app's start time in hex); Resonite remembers them for the
ResoniteLink session only, which is all a sync needs.

`modules::dynamic_bones`:
- **owns** every `DynamicBoneChain` (all its members) and the `Position` / `Rotation` of every bone a chain lists;
  not the collider components (the colliders module, [colliders.md](colliders.md)), only the lists that name them
- **compare**: a chain is matched by its host slot and its first bone (on the read aligned to the project's paths, task 135). Values compared: core's
  `DynamicBoneSettings` by Resonite member name (`VALUES`, 26 members; the writer's fixed members such as
  `UseLocalUserSpace`, `GrabPriority`, the spaces and the vibration enums are written on add, never compared). Per
  bone, when the bone list is the same: `RadiusModifier`, `Collide`, and whether the entry's `_posDrive` /
  `_rotDrive` point at the bone's own `Position` / `Rotation`; a different bone list is one field (the bones) and
  a note that a sync replaces the chain. The collider list as a set (an empty entry names none), against the
  project's colliders the world has (found by the colliders' pairs, `Context::counterpart`, wherever they
  sit); a collider the world lacks is a note to send it first. A rest pose (`OrigPosition` /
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

## the module API the pages use, and Take (task 132)
Syncing moved onto each module's page (doc/ui/bones.md, in-game values, Take and Send; doc/ui/meshes.md, the
in-game state). Each module gives the pages its rows in a form they can show next to the app's values, from the
same comparison (same order and indices as `Module::compare`):
- `modules::dynamic_bones::in_game(cx) -> (Vec<InGameChain>, Vec<ProjectOnly>)`: every chain the world has (matched
  or only in the world: its row, kind, root bone = the row's subject, host slot, per value an `InGame` (`Value` as
  read, `Driven`, `Missing`), its bones with radius and collide, whether the bone list differs) and every project
  chain the world lacks (its row and root). A page finds a project chain's world chains by root bone (core's
  `bones::chain_roots`: one, or one per child)
- the module knows Resonite's member names and core's fields: `FIELDS` maps each core `DynamicBoneSettings` field
  by its JSON name (`inertia`, `inertiaForce`, …, `gravity`) to its member (`Inertia`, …; the same 26 as `VALUES`,
  tested). `InGameChain::value(core)`, `take_field(core, &mut DynamicBoneSettings)`, `take_bone`, and
  `take(&mut d, bones)` (every value and, while the bone list is the project's, every bone's radius / collide that
  differs from what the page shows) are the **edit**: the page only applies it (into the system the chain uses for
  Resonite) and its undo is the config's normal one. `AppValue` / `same` compare an app value with the in-game one
  with the comparison's equality; a driven or missing value is never taken
- `modules::meshes::in_game(cx) -> Vec<InGameMesh>`: per mesh by name whether the world and the project have it,
  whether it shows in the world (slot active and renderer enabled), whether that is driven, and the row's other
  fields (material slots, materials, shaders, renderer type) as details. Read only
- the app keeps both with the comparison's result (`views/link/compare.rs`, `Compared`), drawn through
  `views/link/inline.rs`, which implements the config views' hook (`views/config/in_game.rs`); the config views
  name no link type (tested). The comparison and a sync step every frame (`LinkState::update`), so the values
  update whatever page is shown
- **Send** (`Comparison::request_send`: all, a project chain's root bones, or a world-only chain) first checks the
  project's side against the config (an edit or a Take on the Bones page changed it), then plans on the current
  comparison (`Pick::All`, or the rows of those roots) and opens the confirm where it was asked for. (Task 132
  kept the export across a PhysBones change; since task 134 there is no export, the tree is simply built again)


## matching after renames, scores, manual links (task 135)
The rules and the scoring are in doc/resonite_link.md, matching for the comparison. What it changed here:
- `compare::align(project, live, links, modules) -> Aligned { world, matching }`: the app aligns once per
  comparison (`views/link/compare.rs`, with the session's links) and keeps the `Aligned` in `Compared`; the rows,
  the pages' values and a Send's plan all use it (`Syncs::act` gets it for `Action::Plan`). The guard and the check
  after a write use the plain read (same ids). Tests that build a `Context` by hand without aligning use
  `Matching::default()`, which counts every slot exact
- modules set `Row::score` on matched rows from `cx.matching` (meshes: the mesh slot; dynamic bones: the chain's
  host and bones, `Score::combine`, the lowest); `ModuleResult::score` is `compare::module_score`. Dynamic bones'
  plan puts the score on its changes (`Change::score`: a set or replace the row's, an add the slots it goes onto, a
  rest pose the bone's); the confirm (`views/link/sync.rs`) lists the changes whose score is a guess below 90 %
  apart, under "Found by a guess, check before you write:", with the score
- evidence: dynamic bones gives a chain host's bone names, meshes a renderer's type and material names
  (`material:<name>`, the material slot's last name, outside the avatar too)
- manual links: `compare::candidates(module, rows, cx, project_row)` (the module's rows with a world side, scored by
  `Matching::candidate`, best first) for the dropdown; `compare::links_for(module, cx, project_row, world_row)` the
  links (world slots by their path as read, `Matching::read_path`). The app keeps them in `Comparison::links`,
  cleared when `World::generation` changes (every pick, every connection, Disconnect), and compares again when they
  change (`Comparison::link`)
- the pages' API: `InGameChain::score`, `InGameMesh::score` and `InGameMesh::row`
- **Take on a chain only in the game** whose root and bones below it equal a project chain's (the page's
  `existing_chain`, the hook's `Existing`) takes the in-game values into that chain (from its current values) and
  never adds a second one (before task 135 it always added one: a duplicate whenever the matching had missed the
  project's chain); it also links the two for the session, so the chain shows matched right after
- tests: `modules/dynamic_bones/tests.rs` (a renamed content root, an inserted and a removed slot, two candidates,
  a flagged guess sent, a manual link), `compare/matching.rs` (names, scores), the UI test
  `renamed_paths_still_match_with_a_score_and_take_links_instead_of_adding` (scores on the pages, a link by hand,
  Take into the existing chain, links cleared on reconnect)
