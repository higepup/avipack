# resonite checks
Dev testing only (testing.md, task 029): load a generated `.resonitepackage` in the user's running Resonite and get
a JSON report of what Resonite made of it, through ResoniteLink. The app's own optional live link
(doc/resonite_link.md) is checked by hand, see "the live link" at the end.

## files
| File | What |
| --- | --- |
| `crates/core/examples/resonite_test_package.rs` | builds packages from a model with the app's own code (022 / 023) |
| `crates/core/examples/resonite_package_dump.rs` | decodes a package into the JSON the check compares against (`tests/resonite/dump.rs`, with the test-only reader `tests/resonite/mod.rs`): the data tree, its type table, and per MeshX asset the vertex / submesh counts, bone and blendshape names |
| `test/resonite/check.mjs` | the workflow: Node 22 or newer, no dependencies (Node's built-in `WebSocket`) |
| `crates/core/tests/resonite_check.rs` | offline: the dump of the reference package, and `check.mjs --self-test` on it when `node` is installed |

## run
```
cargo run -p avipack-core --example resonite_test_package -- <model> <out> --name "Avipack Test"
cargo run -p avipack-core --example resonite_package_dump -- "<out>/Avipack Test.resonitepackage" test.dump.json
node test/resonite/check.mjs --url ws://localhost:<port> --dump test.dump.json --report test.report.json
```
- the port is the one Resonite shows when ResoniteLink is turned on; it changes between sessions, so ask the user
  (testing.md). Before a first live run, tell the user what the package adds to the world
- **ResoniteLink can't import a package**: its protocol (0.13) only imports textures, cubemaps, meshes and audio
  (`importTexture2DFile`, `importMeshRawData`, ...), nothing loads a `.resonitepackage` or a model file. So the
  script asks the user to drop the package into the world, which is also what users do and the real test of
  Resonite's loader. It waits (`--timeout`, default 600 s) for a new child of Root with the package's record name,
  then waits until the item has the package's slot count. Only an item with exactly the package's slots is
  written to and removed; two new slots of that name, or one that doesn't match (another tool rebuilding a slot of
  the same name meanwhile, e.g. `Avipack References` from the 021 / 023 script), are left alone and reported.
  Don't run it with a package whose name a slot in the world already has while something rebuilds that slot
- then it compares, exercises, writes the report and removes the item (`--keep` leaves it). It only reads the
  world, writes the item's own menu state fields (set back afterwards) and removes the slot it waited for, never
  anything else. Exit code 0 when nothing failed, 1 with failures, 2 when the run itself failed
- `<report>.world.json` keeps the item as ResoniteLink returned it; `--world <file>` (instead of `--url`) runs the
  comparison again on it without Resonite. `--self-test` compares the package with itself (the parser and the
  menu state finder, no world)
- the `resonite-world` skill / resolink-mcp project is not needed: the script speaks the ResoniteLink protocol
  itself (`getSlot`, `updateComponent`, `removeSlot`)

## what is checked
Both trees are turned into one form and every slot, component and member gets a location by path
(`/Item/Model/Body#SkinnedMeshRenderer.Materials[1]`; siblings with the same name `~n`, components of the same type
`[n]`), so ids don't matter:
- every slot and component of the package is in the world (extra ones: info)
- every reference points at the same location (a reference to an id the package doesn't hold, e.g. Xiexe's
  default shadow ramp, must point outside the item in the world too)
- every value is the same (vectors and colours as arrays, floats to 1e-4), list lengths are the same. Expected
  differences (`EXPECTED_DIFFS`, listed in the report): the item root's position / rotation / scale (Resonite places
  the dropped item) and asset URLs (`@packdb:///<sha256>` becomes `local://...`); for an avatar (task 038) also the
  protection's user (the importing user), `VRIKAvatar.Enabled` (off until worn) and the transforms of slots a
  `DynamicBoneChain` moves
- members ResoniteLink doesn't return are counted as info (`ExplicitLocalBounds`, `ContextMenuItemSource`'s
  `Pressed` / `Pressing` / `Released`, `DynamicBoneChain.CurrentStretchRatio`)
- **menu states**: the `Value` of every `ValueField<bool|float|int>` a `Button*` component targets (`ButtonToggle`,
  `ButtonValueShift`, `ButtonValueSet` of an exclusive group). Bool: flipped; float: max and middle; int: every
  `SetValue` of its buttons and -1, or for a cycler (`ButtonValueShift<int>`, task 078) every option from `Min` to
  `Max`, which must change something. A toggle in several exclusive groups (task 148) is on only while all of them hold its
  index, so with one group's value go the ones its button writes into the others. After each step the whole item is read again and diffed against the start
  (slot transforms left out: dynamic bones move them); blendshape weight changes carry the blendshape's name from
  the package's MeshX. A bool / float state that changes nothing, a weight index without a name, or a state that
  isn't back at the start afterwards is a failure
- **cleanup**: the item is gone and Root's other children are the same; children that came or went on their own and
  are not persistent (Resonite's import `ProgressBar`) are listed, not failures

The report (`--report`): `summary` (hierarchy with each slot's components, meshes with their materials, bone and
blendshape counts and the package mesh's blendshape names, materials with their textures and blend / culling
settings, textures, dynamic bone chains, colliders, menu items), `expectedDiffs`, `info`, `exercise` (per state the
changes of each step, and what was not restored), `cleanup`, `failures`.

## results (Resonite 2026.11.25.1420, ResoniteLink 0.13.1.0, 2026-11-30)
- reference package (`tests/fixtures/resonite/avipack-references.resonitepackage`): 39 slots, 45 components, every
  reference and value as in the package. Accessory hides its slot, Chest shrink sets `Chest_Shrink_toggle` to 1,
  Belly bulge sets `Belly_Bulge` to 1 / 0.5 (through `DynamicBlendShapeDriver`, by name); all restored. The slot
  removed was the dropped package (exactly its 39 slots, without the `Hat A` / `Body swap` slots of the item 023's
  script builds under the same name). Root had 15 children before and 12 after: three others went away during the
  run, not through the script (its only `removeSlot` is the item), and that first version did not record their
  names; another session reported `Avipack References` and `Example 022 test` missing around then. Since then the
  report lists every Root child that came or went
- a package from the test humanoid (`test/unity/make_humanoid.py` with `reference: true`, task 022's writer: meshes
  and placeholder materials, no menu): 38 slots, 9 components, no failures; Body has 26 bones and its 20
  blendshape weights, every renderer its material
- task 023's writer (its in-progress commit `f5f8a54`, before the merge), the test humanoid with test textures
  (`--textures`) and, set by hand, toggles Hat (mesh, starts on), Glasses (mesh + shape key `LookUp`), Smile
  (shape key), slider Cheeks, a material swap (not built, `warn-resonite-material-swap`) and two colliders on the
  Tail chain: 56 slots, 51 components, no failures. Every toggle and the slider drive the right slot / blendshape
  by name and go back; three XiexeToon materials (Body cutout with normal and metallic-gloss maps, Hat opaque with
  emission, Glasses cutout), normal map `IsNormalMap`, data maps linear; the Tail `DynamicBoneChain` (2 bones,
  values per mapping.md) with the sphere on Hips and the capsule as 3 spheres. The look (textures, shading) is not
  checked by the script: run with `--keep` and look at it
- task 038's avatar setup, the test humanoid (`humanoid.glb` of the 038 fixtures, `Avipack Avatar Test 4`): 116
  slots, 100 components, no failures; VRIK started, `VRIKAvatar` on when worn, one head override. Worn on desktop
  in a fresh world: follows the user, both hands and walking work; first person needs the head's scale override
  (doc/resonite_avatar.md). In a world with earlier broken drops the left hand and the legs did not work, also with
  the Avatar Creator's package: test avatars in a fresh world
- task 038 on Example (`SmaoyedMale.fbx`, no textures, `Example 038b`): 18 meshes, 39 menu items, 8 dynamic bone
  chains, the avatar setup from the humanoid mapping. Worn on desktop in a fresh world: both hands follow, the legs
  step, the head is hidden in first person. Not yet tried in VR
- in VR (user, after task 039): the head was not hidden in first person. The head's `RenderTransformOverride` had
  its `Enabled` driven by `AvatarUserViewHeadOverride._overrideEnabled`, which is false in VR; unlinking that drive by
  hand hid the head. Task 048 writes the override enabled and undriven (doc/resonite_avatar.md, first person in VR).
  Checked by the writer test (`setup_matches_the_creators`: enabled, `_overrideEnabled` empty, nothing else refers to
  the field) and by reading `AvatarUserViewHeadOverride` / `RenderContextOverride` in the installed
  `FrooxEngine.dll`. **To check by hand**, with a package written after 048: worn in VR the head is hidden in the
  wearer's view (and in a mirror / camera it shows); on desktop it is still hidden; a second user (or a second
  client) sees the head
- task 039's face (voice, visemes, eyes, face tracking): not run in Resonite. The session that built it had no
  Resonite installed; the components and their links were checked against the creator's reference only
  (doc/resonite_avatar.md, the face). For the run: the eye pivots' `Rotation`, the driven blend shape weights
  (visemes, blink, face tracking) and the voice range visual's `Scale` / `EmissiveColor` move at run time and need
  to be expected differences in `check.mjs`; by hand: the mouth follows the voice, the avatar blinks and looks at
  other users, and a model with ARKit-named keys follows face tracking (with hardware)
- task 078's cycler (2026-12-10, Resonite 2026.12, ResoniteLink on the session's port): the test humanoid
  (`humanoid.glb` of the 038 fixtures) with `--config` holding one cycler "Face" (smile: Smile 1, Cheeks 0.5;
  cheeks: Cheeks 1, Hat hidden; plain: Hat's slot 0 shows the Glasses material), 123 slots, 130 components. The
  script stepped the option to 1 and 2: each step changed exactly the option's fields (Hat `Active`, the Smile /
  Cheeks weights through the `DynamicBlendShapeDriver`, Hat's `Materials[0]`, the label "Face: cheeks" / "Face:
  plain"), unset keys went to their default 0, and everything was back at the start afterwards; the item was
  removed cleanly. The 46 failures of that run were not the cycler's: VRIK solver values, bone transforms and
  `Grabbable._lastParent*` (the avatar's IK ran in that world, which the 038 runs didn't see), the voice outputs'
  `MaxScale` (written `null`, read back as `Infinity`), and the driven Smile / Cheeks renderer weights, written 0
  while the driver set the start option at once. The writer now starts a driven key's renderer weight at its
  driver's start value (toggles, sliders and cyclers); the other differences are left for the avatar setup's checks

## the live link (tasks 121-126): checked by hand
The tests run against `avipack_link::fake`; once per change of the link (and per new ResoniteLink version), check it
against a real Resonite:
1. start Resonite on the same PC, open a world you host as Builder or Admin (your home), then Dash > Session >
   Settings > Enable ResoniteLink; note the port it shows
2. start the app (`cargo run -p avipack`), open any project with Resonite as a target, Avatar setup > Resonite >
   In-world avatar; type the port, Connect
3. expected: "Connected to port n" and the Resonite and ResoniteLink versions as the Session settings show them;
   a note only when ResoniteLink is not 0.13.1.0
4. switch ResoniteLink off in the session: "The connection was lost. Trying again in n s…", then "Resonite was not
   reached on port n…" every 3 s; switch it on again (same port if Resonite keeps it, else type the new one):
   connected again. Disconnect: "Not connected", and Resonite's session settings show no client
5. a wrong port: "Resonite was not reached on port n" and retries, never connected
6. note the Resonite and ResoniteLink versions and the result in a results section like the one above


The avatar list (task 122), in the same session:
7. have two avatars in the world: wear one, and spawn another one standing (a package avipack built is best); if a
   friend can join, have them wear one too. Optionally an imported model with a humanoid rig that is not set up
8. after connecting, the box "Avatars in your world" lists them: the worn one as "Worn by <your name>" (check the
   name is read right out of the user slot's name, `User <noparse=N><name> (<tag>)`), the standing one "In the
   world" (or "In the world, under <parents>"), each with its mesh count; the imported model "not set up";
   nothing else (no props, no lights, no user without an avatar)
9. Pick the standing one, delete it in Resonite, Refresh list: "The avatar you picked (<name>) is no longer in the
   world", the list without it. Pick another, then restart the session (or Resonite): after reconnecting, the same
   note
10. note the time the list took in a busy world (many users / inspectors open); the dev numbers were about 6 s
    and 35 MB for about 90 children of `Root`

The read of the picked avatar (task 123):
11. pick a standing avatar avipack built: the box "Picked: <name>" shows its meshes, materials, toggles, sliders,
    dynamic bone chains as the project has them; note "Read in" (time, size, requests: the first read asks
    Resonite for the definitions of every component type, so it is the slowest; Refresh again and note the second)
12. change something in Resonite (switch a mesh's slot off, change a chain's Damping), Refresh: the summary and
    "Last read" follow (Damping shows in the comparison of task 124)
13. pick your worn avatar: the assets outside it are read (the note under the grid); go away (take the headset off
    or switch the desktop window away) and Refresh: "The wearer was away…", materials count unchanged
14. pick an Avatar Creator avatar and a model that is not set up; delete the picked one in Resonite and Refresh:
    the gone note, the list again
15. note the times and sizes in resonite_link/read.md (task 123, sizes) and any definition answer that does not
    have the shape the code expects (`drives.rs`: `members`, `$type`, `type.type`, `elementDefinition`)

The comparison with the project (task 124), on an avatar avipack built:
16. build the project (Build tab), drop its base package into the world, pick it, Compare (Variant: Base avatar):
    the first time "Exporting the model in Blender for the comparison…", then "Meshes and materials n same", every
    mesh Same, "Driven in the world: material 1, …" on the meshes the avatar standard drives. Note how long the
    export took and anything that is not Same (a mismatch between the writer and Resonite's import: write it down
    with the slot path from the row's hover)
17. in Resonite: switch a mesh's slot off, give a material another shader (swap the material component), delete a
    mesh's slot, add a slot with a MeshRenderer under the avatar; Refresh: the hidden mesh "Differs: active: on in
    the project, off in the world", the shader "shader of material 1: XiexeToonMaterial in the project,
    PBS_Metallic in the world", the deleted one "Only in the project", the added one "Only in the world". Refresh
    compares at once (no new export while the project is unchanged)
18. a mesh a toggle switches: flip the toggle in Resonite, Refresh: the mesh stays Same, "Driven in the world:
    active"
19. drop a variant's package that removes a mesh, pick it: against Base avatar that mesh is "Only in the project";
    pick the variant in the dropdown: all same
20. change something in the project (a material's shader in Resonite > Avatar), Refresh: the export runs again
    and the row shows the difference
21. a worn Avatar Creator avatar: rows only where the slot paths match avipack's (`Model/<mesh>`), the rest only in
    one side; note what the materials' rows say (outside assets, by slot name)
22. open question to settle here: does the imported mesh asset keep the package's `@packdb:///<sha256>` hash in
    its URL (`resdb:///<sha256>`, `local://…`)? Note the `StaticMesh.URL` the read shows (resonite_link.md)

The dynamic bones sync (task 126). First a developer probe of the protocol, against a test slot under `Root`,
never an avatar (a small live test like the 029 workflow; print each raw request and answer, remove the slot at
the end):
23. build `Avipack 126 probe` under Root: `B0 > B1 > B2 > B3` (each 0.2 m below the last, a small box mesh so it
    shows), a `DynamicBoneSphereCollider` (Radius 0.05) on a child `C` of `B0`
24. one `dataModelOperationBatch` with `addComponent DynamicBoneChain` on `B0`, `data.id = avipack-probe-0`, every
    value the writer writes, `Bones` = B1, B2, B3 with `OrigPosition` / `OrigRotation` read from the slots,
    `RadiusModifier`, `Collide`, `_posDrive` / `_rotDrive` = each slot's `position` / `rotation` field id,
    `StaticColliders` = the collider. Expected: `batchResponse` with one `newEntityId` whose `entityId` is
    `avipack-probe-0`; `getComponent avipack-probe-0` gives every member as sent; B1-B3 swing and settle (move `B0`
    with `updateSlot` a few times; B2's position changes and reads driven). Note whether the inner responses carry
    `sourceMessageId` `<batch>-<i>` and come in order
25. an `updateComponent` of the new chain with only the enum members (`HandCollisionVibration`, `GrabVibration`
    "None"; `GravitySpace.Default`, `SimulationSpace.Default` "WorldRoot") with the short `enumType` the read shows
    (`VibratePreset`, `DefaultSpace`). If Resonite refuses them, note the full type names it wants (the sync then
    reports the chain's change as not written as planned while the chain itself is in; fix `expected::TYPES` or
    the write)
26. print the read chain's members with their `$type`s next to a chain from an avipack package import (029's test
    package): every `$type` as the writer's (`GrabPriority` int, the bools and floats)
27. a batch of one `updateComponent` with `Bones` = the three entries by id, each with its `BoneSlot` (same target)
    and `RadiusModifier` 0.5 on the second: the drives still linked, the bones still move
28. a batch of `updateComponent` on `Reso_DEADBEEF` (missing), then `updateComponent Elasticity 150` on the chain:
    both responses; does the second run (read `Elasticity`)? Is anything undone?
29. a batch `removeComponent avipack-probe-0`, `addComponent avipack-probe-1` (same bones): the bones swing again
30. a batch `removeComponent avipack-probe-1`; move `B0`, read B1-B3: do they keep the last driven value? Then
    `updateSlot` each back to its rest pose: back
31. `StaticColliders` written to two entries, then one, then none (one empty entry stays); read after each
32. drive `Elasticity` with a `ValueCopy` from a `ValueField<float>`: the read marks it driven
33. remove the probe slot; Root's other children unchanged

Then the user's check through the app (the task's done-when), on an avatar avipack built (spawned from its package
or worn). Since task 132 Take and Send sit on the Bones page (each chain under its box; Take all / Send all /
Refresh at the top), the In-world avatar page only connects, picks, compares and shows one count line per module:
34. connect, pick the avatar, Compare: the In-world avatar page says "Dynamic bones: n same" (if not, note the
    counts; open → Bones and note the chains that differ: a bug in the read or the expected tree)
35. → Bones: every Dynamic Bone value has a small blue dot (#00c7ff) after its field (same in the game), the
    chain says "Same in the game". In the app change one chain's Resonite values (Elasticity, Gravity) and turn on
    one more PhysBone chain the avatar does not have yet: the changed fields show the game's value in blue next to
    the app's at once (no read needed); the new chain says "Not in the game: Send adds it"
36. Send on the changed chain: the confirm under it lists "Change the chain on …" with each value old → new;
    Write. The result says the change was written and read back; the blue values turn into dots. Send all: the
    confirm lists "Add the chain on …"; Write; the chain now says "Same in the game"
37. in Resonite: grab and shake the avatar or wear it and move: the changed chain swings with the new values (lower
    Elasticity: looser), the new chain swings. Inspector: the new `DynamicBoneChain` on the chain's bone, its Bones
    list filled, the drives set, its enum values as an imported chain's
38. Take: change Elasticity on a chain in Resonite's inspector, Refresh on the Bones page: the game's value shows
    in blue next to the app's; click it: the app takes it (Ctrl+Z gives the old one back). Change two values in
    Resonite, Refresh, Take on the chain: both taken in one step (one Ctrl+Z undoes both); with VRChat a target
    too the Dynamic Bone override opens, ticked. Change a value on two chains, Refresh, Take all: both taken, one
    Ctrl+Z
39. switch a chain to one chain per child (Resonite: one chain per child bone) in the app, Refresh: the old chain
    under "Only in the game" at the end of the chain list, the chain's Send then lists the removal and the adds;
    after it the child chains swing. Ignore a bone of a chain in the app: Send lists "Replace the chain on …" and
    "Put <bone> back at its rest pose"; after it the bone hangs at rest and the chain swings
40. add a `DynamicBoneChain` by hand on some bone in Resonite; Refresh: it is under "Only in the game". Its Take
    adds a chain to the project with the game's values (greyed with "<bone> is not in the model" for a bone the
    model lacks); its Send says remove; after it it is gone and its bones are back at rest
41. drive a chain's Elasticity with your own ProtoFlux or a ValueCopy: "driven" in blue after Elasticity (not
    clickable); change Elasticity in the app: Send leaves it alone, Take does not take it
42. the guard: nothing outside the avatar changed (another object in the world, e.g. a mirror's components, the
    same before and after)
43. save the avatar in Resonite yourself to keep the change (the app never saves); respawn it: the changes are in
44. Meshes & variants (read only): turn a mesh's slot off in Resonite, Refresh: its Visible shows "hidden" in blue;
    a mesh the world lacks shows "off" in blue after its On; a material with another shader shows a blue diamond
    after the mesh's name with the details on hover; a mesh only in the world is listed under the table; a toggled
    mesh says "driven". Nothing there is clickable
45. note the Resonite and ResoniteLink versions, how long a sync took, and anything that differed in
    resonite_link/compare_sync.md (tasks 126, 132)
46. fresh when shown (task 136): with two chains (e.g. both breasts), open one on the Bones page, change the other's
    Elasticity in Resonite's inspector, wait 2 s, open the other in the app: its new value shows in blue without a
    Refresh. Does Resonite's `dataModelOperationBatch` take `getComponent` / `getSlot` operations (the answer has a
    `componentData` / `slotData` per operation)? If not, note Resonite's error (the chain shows "not read again")
47. open the first chain again at once: nothing is read (no "reading…"); remove the second chain's component in
    Resonite, open it after 2 s: the whole avatar is read again and the chain is under "Only in the project"
48. Meshes & variants: switch a mesh's slot off in Resonite, wait 2 s, open the page: it shows "hidden" without a
    Refresh

Not done yet: tasks 121 to 126 and 132 were built without a Resonite to check against.

### colliders (task 167)
With an avatar imported from the app's package, a chain with a sphere collider on the bone (no offset), one with an
offset and a capsule; Bones page, after Compare:
49. nothing changed: every collider "Same in the game", the capsule too; the body's and hands' own colliders are not
    listed
50. in the inspector change a `DynamicBoneSphereCollider`'s Radius and move another one's slot; pick each on the page: the
    in-game values show after the re-read. Take both, Ctrl+Z, then Send: Resonite has the project's values, the chain
    still collides, its `StaticColliders` still names them
51. scale a collider's own slot to 2: the page shows twice the radius. Does the sphere in the game (Show Visuals) really
    grow with the slot's scale? If not, `Place::scale` is wrong
52. add a collider in the app, tick it on a chain, Send the collider: a new slot under the bone with the component; the
    confirm and the row name the chain. Send the chain: it collides, the row's note is gone. This is the first
    `addSlot` in a batch: note the answer's shape
53. give the collider on the bone itself an offset, Send: the old component is gone, a new slot is there. Does the chain's
    list show an empty entry (null) before the chain's Send, and the right collider after it?
54. a collider made by hand on a bone: under "Colliders only in the game"; Take adds it to the project and its chain; Send
    removes it, its slot too when nothing else was on it (`removeSlot` in a batch), and nothing else
55. drive a collider's Radius: "driven", never written; a Send that would replace it is refused with the reason
56. rename a collider's slot, Refresh: found with a score; "Match with…" links it by hand
57. note the versions and what differed in doc/resonite_link/colliders.md, not checked live

## takeovers (task 128): checked by hand
Built without a Resonite to check against; the writer's semantics are tested offline by running the drivers over
the written package (`takeovers_take_over_while_on_and_give_back_while_off`, `resonite_writer`). Once in Resonite:
1. a project with two toggles of one exclusive group `clothes` (Shirt shows a Shirt mesh and swaps a material,
   Pants shows a Pants mesh), a slider on a key (Tummy), and two takeovers: **Bikini** (order 1: the group
   `clothes` forced off, a Bikini mesh shown, Tummy at 1) and **Top** (order 0: Tummy at 0.5). Build, drop the base
   package into a world you host
2. Shirt on, Tummy slider at 0.2; Bikini on: Shirt and Pants hidden, the Bikini shown, the material back to its
   own, Tummy at 1; Shirt's button stays green (its own state)
3. while Bikini is on, press Pants: it goes green (its own state), nothing shows; Bikini off: Pants shows (the group
   made Shirt off), Tummy back at 0.2
4. Bikini and Top on: Tummy at 0.5 (Top is higher); Top off: 1; both off: the slider's own value
5. a takeover that starts on: the package shows its values when it loads
6. Inspect the takeovers' slots under `Toggles`: the multiplexers in front of each field, none of them driving a toggle's own state
   `ValueField<bool>`; no "driven twice" field
7. note the Resonite version and the result here (mapping.md, takeovers, "not checked in Resonite yet")

## several exclusive groups (task 148): checked by hand
Built without a Resonite to check against; offline the written buttons and drivers do what the app's list does. Once in
Resonite:
1. a project with four toggles that each show a mesh: Shirt (group `Tops`), Pants (`Bottoms`), Dress (`Tops`, `Bottoms`),
   Shoes (`Shoes`), all starting off. Build, drop the base package into a world you host
2. the open question first: Dress on (one press runs both `ButtonValueSet` on its button's slot). Under `Toggles`
   the `ValueField<int>` of `Tops` and of `Bottoms` both hold Dress's index; the Dress shows
3. Shirt and Pants on: both show together, no Dress. Dress on: both go off. Shirt on: Dress goes off, Pants stays off
4. now `Bottoms` still holds Dress's index: press Dress: it goes on with one press and Shirt off. Press Dress again: off, and
   nothing comes back. Press it once more: on
5. Dress on, then Pants, then Dress (now `Tops` still holds it): on with one press
6. Shoes changes none of the others at any point, and none of them changes Shoes
7. a third group for Dress (`Shoes`): Dress also turns Shoes off and Shoes turns Dress off; repeat 4
8. a takeover that forces `Tops` off: on, Shirt and Dress are hidden, Pants still works; off, what was on shows again
9. press fast and as another user in the session: never two of one group on
10. note the Resonite version and the result here (mapping.md, toggles, "not checked in Resonite yet")

## texture compression (task 129): checked by hand
Built without a Resonite to check against; the writer's members are tested offline
(`texture_compression_reaches_resonite`, `resonite_writer`). Once in Resonite:
1. a project with textures (a base colour with alpha, one without, a normal map, an occlusion or outline mask),
   compression Auto, crunch off. Build, drop the base package into a world you host
2. Inspect each `StaticTexture2D` under `Assets/Textures`: `PreferredFormat` as the Textures page's parentheses
   say (`BC3_LZMA` / `BC1_LZMA` / `BC3nm_LZMA` with `IsNormalMap` / `BC1_LZMA` for the mask), `CrunchCompressed`
   off; the asset's inspector (or the texture's info) shows the format it loaded as. The textures look right on the
   avatar (the normal map shades, the mask still masks)
3. again with crunch on: `BC1_Crunched` / `BC3_Crunched` / `BC3nm_Crunched`, `CrunchCompressed` on, a smaller
   download, the same look apart from crunch's loss
4. High quality: `BC7_LZMA`, normal map `BC3nm_LZMA`; Uncompressed: `Uncompressed` on, no `PreferredFormat`
5. an old project (saved before task 129): `PreferredFormat` empty and `CrunchCompressed` on, as before
6. note the Resonite version and the result here (doc/config/textures.md, textures, "not checked in Resonite yet")

## named colours (task 144): checked by hand
Built without a Resonite to check against; the names written are tested offline. Once in Resonite:
1. Avatar Standards: "Add to" of Meshes on a new slot `Meshes` in the swatch `hero.cyan`, of Bones on `Bones` in
   `purple`, of Materials on `Materials` in a freely picked colour. Build, drop the base package into a world you host
2. the inspector's slot names: `Meshes` is light blue (#61d1fa), `Bones` violet (#8000ff, not the darker HTML purple),
   `Materials` in the picked colour; none shows its tag as text
3. each stored name (the slot's Name field) is `<color=hero.cyan>Meshes</color>`, `<color=purple>Bones</color>`
4. connect with ResoniteLink and compare: the three slots are matched to the project's
5. note the Resonite version and the result here

## asset slots (task 147): checked by hand
Built without a Resonite to check against; the tree, the references and what the drivers do are tested offline. Once in
Resonite:
1. wear a package with the defaults: head, hands, hips and feet follow (desktop and VR, with trackers when there are
   any), voice, lip sync and first person work, also after taking it off and wearing it again. This is the open question:
   the proxies are under `Proxies`, not right on the root
2. press every kind of item: a toggle, an exclusive group (and off again), a slider, a cycler, a takeover over a group
3. the inspector shows `Assets/Textures`, `Assets/Materials`, `Proxies`, and under `Toggles` a slot per item in its menu's
   folders and one per group with only a `ValueField<int>`; no `Toggle logic`. Saved to the inventory and spawned again
   it still works
4. Materials, Textures and Toggles on a bone; Proxies on the avatar root with an empty name: all as in 1 and 2
5. an avatar imported with an older package (`Toggle logic`, the proxies on the root) still compares as before over
   ResoniteLink: no new differences for its meshes and chains
6. note the Resonite version and the result here (resonite_avatar.md, proxies, "not checked in Resonite yet")
