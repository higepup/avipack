# unity serialized formats
What the Poiyomi material writer (task 018) and the prefab writer (019) must write, copied from files Unity 2022.3.22
wrote itself (task 036). The reference files are in `crates/core/tests/fixtures/unity2022-reference/` (README there:
versions, what each file shows); they are rebuilt with `test/unity2022/reference_build.py` (doc/testing/unity.md).
Built against VRChat Avatars / Base SDK 3.10.6, VRCFury 1.1526.0, Poiyomi Toon 10.0.31. Unity 6 writes the same,
with the few differences under Unity 6 at the end.

All files are Unity text YAML: `%YAML 1.1`, `%TAG !u! tag:unity3d.com,2011:`, then one document per object,
`--- !u!<class id> &<file id>` (` stripped` appended for a stand-in). References are `{fileID: <id>}` inside the file,
`{fileID: <id>, guid: <guid>, type: 3}` to another asset (`type: 2` for a material / native asset). The document
order does not matter (Unity writes them in its own order).

## file ids
Code: `avipack_core::unity::fileid`. Tests: `crates/core/tests/unity2022_reference.rs` against the fixtures.

| What | Id |
| --- | --- |
| object inside a model, `fileIdsGeneration: 1` | `xxHash64("Type:<class>-><name><n>")` as signed 64-bit (`model_file_id`); class `GameObject`, `Transform`, `SkinnedMeshRenderer`, `MeshRenderer`, `MeshFilter`, `Mesh`, `Animator`; the root object (and its Transform, Animator) is named `//RootNode`, whatever the file is called; `n` counts earlier objects of the same class and name (0 when unique; the order of duplicates was not checked). Checked on all 69 objects of the reference model |
| Mesh inside a model, `fileIdsGeneration: 2` | the same rule (`Type:Mesh->Body0`) |
| GameObject / Transform / component inside a model, `fileIdsGeneration: 2` | not derived (see below) |
| the model's prefab (a prefab variant's `m_SourcePrefab`), its Avatar | `100100000`, `9000000` (task 017) |
| prefab (main object, for a variant's `m_SourcePrefab`) | `100100000` |
| material | `2100000`, `.meta` `NativeFormatImporter` with `mainObjectFileID: 2100000` |
| texture | `2800000` |
| shader | `4800000` |
| MonoBehaviour class in a DLL (`m_Script`) | first 4 bytes of `MD4("s\0\0\0" + namespace + class name)`, little-endian `i32` (`dll_script_file_id`) |
| MonoBehaviour class in a `.cs` file | `11500000` with the script's GUID |
| stand-in of a prefab instance's object | `(instance id ^ source object id) & 0x7FFFFFFFFFFFFFFF` (`prefab_instance_object_id`): also the id a variant uses for that object, whether or not the file holds the stand-in |
| own objects (added components, the PrefabInstance) | any unique 64-bit id; Unity picks random ones |

### hashed model ids (`fileIdsGeneration: 2`)
Unity's default since 2019.3, and what the app's `.meta` (017) writes today. Found:
- the ids depend only on the object's class and its place in the model, not on the file, its GUID, path or contents:
  two different FBX files with the same hierarchy (the 028 test model and the reference model) got the same ids, even
  for the root, whose name differs, and for Body, whose mesh differs. A copy of the same FBX at another path got the
  same ids
- not derived: xxHash64, MD4, MD5, SHA-1, SHA-256, FNV-1a, MurmurHash64A and Unity's `Hash128` of the name, the path
  below the root (`/`, `|` separators, with and without `//RootNode`, with indices per segment), with `Type:<class>->`
  / `<class>:` / class-id prefixes and index suffixes, UTF-8 and UTF-16; seeded and XOR-combined with the parent's
  id; the FBX node UIDs. About 1 million combinations (`reference_build.py` keeps a reduced search, `hashSearch` in
  the report)
- an `internalIDToNameTable` written into the `.meta` is honoured only for Meshes; GameObjects, Transforms and
  SkinnedMeshRenderers keep their hashed ids (66 entries written, 3 used)

**Decision (for 019): the model `.meta` uses `fileIdsGeneration: 1`** with an `internalIDToNameTable` entry for
every GameObject, Transform, SkinnedMeshRenderer and Mesh holding the rule's own id (`model_file_id`); the root is
left out (an entry for it is not used; its ids follow the rule with `//RootNode`). Checked in 2022.3: Unity uses every
id of the table (an arbitrary table id too, 66 of 68 entries; the two misses were the root), keeps the table in the
`.meta` byte for byte, the humanoid avatar stays valid, and the prefab references the FBX's objects by exactly these
ids. With the table the reader resolves every name (below), and the ids stay ours even if a later Unity changes its
generation 1 rule. Names must be unique per class among the model's objects (bone and mesh object names can collide;
019 / the export must check); the reference writes the table in the FBX's node order (Model nodes, then meshes).

Built in 019 (`unity::model_ids`, `ModelImport::with_name_table`): the table lists the armature object and every bone
(GameObject, Transform), every mesh object (GameObject, Transform, SkinnedMeshRenderer, or MeshFilter + MeshRenderer
for a mesh that is neither skinned nor has shape keys) and every Mesh, each with `model_file_id(class, name, 0)`; a
test checks it equals the 66 entries Unity used on the reference model. Unique names: `unity_names` renames a mesh
(or clone) named like a bone or the armature to `<name>_mesh` (then `_mesh2`, ...), and the armature object named
like a bone to `<name>_armature`; bones keep their names. Only the Unity FBX carries those names: the export renames
the objects while it writes the FBX and back before the GLB, and maps the re-imported names back for its check. In
2022.3 and Unity 6 the test avatar's `Tail` mesh (next to a `Tail` bone) imports as `Tail_mesh`, and every
reference to it resolves.

The reader (`unity::project`) resolves objects of a project's own generation 2 models only where the `.meta` has a
name table; otherwise PhysBones on such bones are left out with `warn-unity-bone-unresolved` and one
`warn-unity-model-hashed-ids` per model, and renderer slots keep the material without the renderer's name.

## prefabs
### base prefab = prefab variant of the model
`PrefabUtility.SaveAsPrefabAsset` on an instance of the FBX saves a prefab variant of the model (asset type
`Variant`). The file holds:
- one `PrefabInstance` (`!u!1001`), `serializedVersion: 2`, `m_Modification` (`serializedVersion: 3`):
    - `m_TransformParent: {fileID: 0}`
    - `m_Modifications`: list of `target` (`{fileID: <FBX object id>, guid: <FBX>, type: 3}`), `propertyPath`,
      `value`, `objectReference` (`{fileID: 0}` when unused). Unity always writes the root Transform's
      `m_LocalPosition.x/y/z`, `m_LocalRotation.w/x/y/z`, `m_LocalEulerAnglesHint.x/y/z` and the root GameObject's
      `m_Name`. Materials: `m_Materials.Array.data[<slot>]` on the renderer, `value` empty, `objectReference` the
      material (`{fileID: 2100000, guid: ..., type: 2}`). Hidden object: `m_IsActive` `0` on the GameObject.
      Blendshape weight: `m_BlendShapeWeights.Array.data[<index>]`
    - `m_RemovedComponents: []`, `m_RemovedGameObjects: []`, `m_AddedGameObjects: []`
    - `m_AddedComponents`: per added component `targetCorrespondingSourceObject` (the FBX GameObject's id),
      `insertIndex: -1`, `addedObject: {fileID: <the component's id in this file>}`
    - `m_SourcePrefab: {fileID: 100100000, guid: <FBX>, type: 3}`
- a stand-in for every FBX object something in the file references (the GameObjects that got components, the
  Transforms and renderers the components point at): `--- !u!1 &<id> stripped` (`!u!4` Transform, `!u!137`
  SkinnedMeshRenderer) with only `m_CorrespondingSourceObject` (the FBX object), `m_PrefabInstance` and
  `m_PrefabAsset: {fileID: 0}`; the id by the rule above
- the added components as full documents, `m_GameObject` pointing at the GameObject's stand-in; references to model
  objects (PhysBone `rootTransform`, eye bones, `VisemeSkinnedMesh`) point at stand-ins in the same file

### variant prefab
A variant of the base holds only its `PrefabInstance`: `m_SourcePrefab: {fileID: 100100000, guid: <base prefab>,
type: 3}`; modifications target objects by their id in the base prefab (`guid` the base): a stand-in id (computed
with the base's PrefabInstance id, also for objects the base has no stand-in for) or an added component's own id
(e.g. a PhysBone override `pull` on the base's PhysBone document id). The root GameObject's `m_Name` and the
root Transform values are written again.

**Removed GameObjects** (task 033's variant design): `m_RemovedGameObjects` lists `{fileID: <id in the base>,
guid: <base>, type: 3}`. Checked in 2022.3.22: `Object.DestroyImmediate` on a child of a prefab instance works in the
editor (no exception), the variant saves, and after a forced reimport the object is gone from the variant and still
in the base.

The `.prefab.meta`: `PrefabImporter` with `externalObjects: {}`, empty `userData`, `assetBundleName`,
`assetBundleVariant`.

### the writer (task 019)
Code: `avipack_core::unity::prefab` (`prefabs`, `add_to_package`; component YAML in `prefab/components.rs`). Tests
(`prefab/tests.rs`) compare every component's fields and their order with the reference avatar's (and the VRCFury
`Toggle` / action classes Unity wrote), the id rules, and what the Base and a variant hold.
- files: `<avatar>.prefab` (the Base) and `<avatar> <variant>.prefab` per variant built for Unity, next to the FBX;
  the root's `m_Name` is the file name
- ids: the FBX's objects by the generation 1 rule; stand-ins by the stand-in rule; the PrefabInstances, the added
  components and VRCFury's `rid`s by a hash of what they are (`stable_id`: `component\0<file>\0<key>` with keys
  such as `descriptor`, `physbone\0<root bone>`, `collider\0<name>`, `toggle\0<label>`, `key\0<mesh>/<key>` for a slider; a toggle on one shape key is a `toggle\0<label>` since
  2026-12-16, so a project from before gets new ids for those once), so
  every export writes the same ids and a reimport keeps references to them
- renderer slots are **not** the Blender slots: Unity orders a mesh's submeshes by the first face that uses each
  material, and makes none for a material no face uses (checked in 2022.3.22 with generated FBX files, both with and
  without material import). Blender's FBX exporter makes one material of slots holding the same one, and gives faces
  of an empty or missing slot to the first material. `export.py` (`submeshes`) reports the resulting order per mesh
  (`ExportedMesh::submeshes`, Blender slot per submesh); materials, material swaps and cyclers go through it
  (`Cx::fbx_slot`). The faces themselves are not reordered (that could change custom normals)
- Base: modifications for the root Transform and name, `m_IsActive 0` for meshes inactive at rest, every
  renderer slot's Poiyomi material (slot = Unity's submesh, see below), blendshape rest weights (the off
  value x 100 of a built toggle's key, 0 for a slider, the baked value of a left-out toggle's key, else the key's
  `defaultValue` x 100, task 075); removals for what
  left-out toggles remove (`m_RemovedGameObjects` on the FBX's ids; not checked in Unity yet, the test avatar has no
  such toggle); added components: the descriptor on the root, each PhysBone on its root bone,
  each collider on its bone; added objects for the VRCFury toggles (below). Rest state: every toggle off (VRCFury applies on states, also `defaultOn`), so a mesh a
  toggle turns on is inactive, one it turns off active; a clone is off unless `enabled`; a mesh hidden in Blender that
  no toggle drives stays inactive
- descriptor: visemes from the config's viseme keys (the mesh of the first one; `-none-` for a missing viseme,
  `lipSync: 0` without visemes), eyelids `eyelidType: 2` with the blink key's index and -1 for looking up / down
  (VRChat has one blink shape; per-eye and lower-lid keys are not used), eye look with the humanoid eye bones, view
  position from `rules::avatar_setup` turned into the root's space (`[-x, z, -y]`)
- PhysBone: the chain's values, ignored bones, its colliders; `allowCollision` 1 with self collision, else 2 with
  `allowSelf: 0`; a chain root without children gets `endpointPosition (0, 0.1, 0)` (its length is not known);
  the chain's curves (task 113, below), the rest the component's defaults
- toggle objects (`MenuObjects`): nothing of VRCFury is on the root. One empty object `Toggles` is added to the root
  (`Toggles 2` when the model has an object of that name there), in it one object per submenu and one per toggle or
  slider holding its one VRCFury component, nested like the menu (`Toggles/Clothes/Hat`; a cycler is an object with
  one per option). The top menu is not a level of its own, and a `/` in a label is `-` in the object's name. The menu
  features are all on `Toggles`, because the colour renames have to go innermost first and the hierarchy's order is
  outermost first. Siblings are in first-use order, so VRCFury's component order (depth first) keeps the config's
  order in every menu. Only the `Toggles` Transform is in `m_AddedGameObjects` (target: the source's root Transform);
  the rest are normal GameObject / Transform documents linked by `m_Children` / `m_Father`, their components in the
  GameObject's `m_Component` and not in `m_AddedComponents`. Without toggles there is no object
- VRCFury: one component per toggle / slider built for Unity, menu path `<menu>/<label>` (with a top menu look,
  `<top>/<menu>/<label>`, and menu features for icons, colours and order: mapping.md, menus; a slider's menu without
  one is its key's Blender section, its label without one the key name); actions `ObjectToggleAction`
  (mode 0 turn on / 1 turn off), `BlendShapeAction` on the one renderer, `MaterialAction` (`mat` is a GUID wrapper:
  `version: 1`, `objRef`, the rest empty), and for UV tile discard a `MaterialPropertyAction` (`version: 2`, Float,
  `renderer2` the mesh's GameObject) setting `_UDIMDiscardRow<r>_<c>` to 1 or 0 when the toggle's on and off values
  differ in hiding. VRCFury's own `PoiyomiUVTileAction` sets 0 for on and 1 for off, the opposite of a toggle whose
  key hides faces when on, so it is not used. Poiyomi's locked shader keeps only properties marked animated, so the
  material (018) gets `stringTagMap` `_UDIMDiscardRow<r>_<c>Animated: 1` for every animated tile (VRCFury warns about
  animated Poiyomi properties without it)
- variant: a prefab variant of the Base (only its PrefabInstance and the stand-ins its components need). Removed meshes
  in `m_RemovedGameObjects` by their id in the Base; modifications for what differs from the Base's rest state (a
  clone shown in place of its removed source is active and takes the source's rest weights); every component whose
  content differs from the Base's (start states, actions moved to the clone, the descriptor's face mesh on the clone)
  is removed (`m_RemovedComponents`, its id in the Base) and added again with the variant's content, owned by the
  variant's stand-in of the same object (`targetCorrespondingSourceObject` its id in the Base: the root, or the
  toggle's object, so a re-added toggle keeps its place in the menu). The object of a toggle left with nothing to
  act on is removed (`m_RemovedGameObjects`; a submenu left empty goes as a whole)
- checked in 2022.3.22 and 6000.0.85f2 (import check `--build`, test avatar: Base and a variant that removes Body and
  the Tail mesh, a decimated copy of Body in Body's place): both prefabs import as prefab variants of their source,
  no missing scripts, the removed objects are gone, the copy is active with Body's rest weights, every component and
  serialized value as written (references resolve to the right objects, also the re-added ones on the copy). The
  upload's preprocessing (`VRCBuildPipelineCallbacks.OnPreprocessAvatar`) builds both: VRCFury's menu (`Clothes/Hat`,
  `Blink`, `Face/Smile` as radial, `No tail` only in the Base), saved parameters with the start states (Hat 1 in the
  variant), the FX controller, and no VRCFury component left. **PipelineManager**: the SDK adds it in that
  preprocessing, so the prefab doesn't need one. **Upload check** (019, by hand in Unity 2022.3.22 with SDK
  3.10.6, VRCFury 1.1526.0, Poiyomi 10.0.31): the Base and the variant pass the SDK builder and work in game
  (descriptor, view position at the eye bones, lip sync, eye look, every toggle and slider, tile discard, the tail
  PhysBone, the variant's copy and start states); the builder needs the model's Read/Write on (017's `.meta` now
  sets it). Not checked: uploads from Unity 6 (VRChat doesn't support them yet), and a project without the SDK or
  VRCFury (both test projects have them; the package holds no scripts, only `m_Script`
  references, which Unity shows as missing scripts when their GUID is not in the project)

## components
VRChat's components live in DLLs, VRCFury's in a `.cs` file:

| Component | `m_Script` guid (file) | fileID |
| --- | --- | --- |
| `VRCAvatarDescriptor` | `67cc4cb7839cd3741b63733d5adf0442` (`VRCSDK3A.dll`) | `542108242` |
| `VRCPhysBone` | `2a2c05204084d904aa4945ccff20d8e5` (`VRC.SDK3.Dynamics.PhysBone.dll`) | `1661641543` |
| `VRCPhysBoneCollider` | same DLL | `-1631200402` |
| VRCFury (`VF.Model.VRCFury`) | `d9e94e501a2d4c95bff3d5601013d923` (`VRCFury.cs`) | `11500000` |

Every MonoBehaviour starts with `m_ObjectHideFlags: 0`, `m_CorrespondingSourceObject` / `m_PrefabInstance` /
`m_PrefabAsset` `{fileID: 0}`, `m_GameObject`, `m_Enabled: 1`, `m_EditorHideFlags: 0`, `m_Script`, `m_Name:` (empty),
`m_EditorClassIdentifier:` (empty), then the class's fields in declaration order. The fixtures have every field;
what to know about them:

**Avatar Descriptor** (on the root): `ViewPosition` (root space; the reference has eyes at `(0, 1.66, 0.08)` and
the view 3 cm in front), `lipSync: 3` (VisemeBlendShape), `VisemeSkinnedMesh` (the face renderer),
`VisemeBlendShapes` (15 names, descriptor order), `enableEyeLook: 1`, `customEyeLookSettings`: `leftEye` / `rightEye`
(Transforms), `eyelidType: 2` (Blendshapes), `eyelidsSkinnedMesh`, `eyelidsBlendshapes` as packed little-endian
`int32` hex (`0f0000001000000011000000` = blendshape indices 15, 16, 17: blink, looking up, looking down). The other fields keep the values a component added from script gets (`MouthOpenBlendShapeName:
Facial_Blends.Jaw_Down`, `portraitCameraRotationOffset {x: 0, y: 1, z: 0, w: -0.00000004371139}`, empty animation
layers, `autoFootsteps` / `autoLocomotion` 1, colliders `state: 0`). No `PipelineManager` was added; the SDK adds it
in the upload's preprocessing (019), so the writer leaves it out.

**PhysBone**: `version: 1`, `integrationType: 0` (Simplified), `rootTransform`, `ignoreTransforms` (list),
`endpointPosition`, `multiChildType`, the values (`pull`, `spring`, `stiffness`, `gravity`, `gravityFalloff`,
`immobile` + `immobileType`, `radius`, `maxStretch`, `maxSquish`, `stretchMotion`, limits, `grabMovement`), each with
an `...Curve` (`AnimationCurve`: `serializedVersion: 2`, `m_Curve` keys with `serializedVersion: 3`, `time`,
`value`, slopes, `tangentMode`, `weightedMode`, weights; `m_PreInfinity: 2`, `m_PostInfinity: 2`,
`m_RotationOrder: 4`; no curve is `m_Curve: []`). Each key is written with its tangents (task 116): `inSlope` /
`outSlope` as its modes give them (`PbCurve::slopes`: Linear the neighbouring segment's slope, an end key its one
segment's, a single key 0; Free the stored slope; Auto across the two neighbours; Clamped Auto the same but 0 at a
highest or lowest point and at the ends, and at most 3 times the flatter neighbouring segment so it does not
overshoot; Constant `Infinity`, as Unity writes a step), `tangentMode` = broken (bit 0) | left mode << 1 | right
mode << 5 with Unity's numbers Free 0, Auto 1, Linear 2, Constant 3, Clamped Auto 4 (Clamped Auto both sides: 136,
Unity's default; a key with a Linear or Constant side, or two different sides, is written broken as Unity's editor
does: Linear both sides 69), `weightedMode: 0`, both weights `0.33333334` (weighted tangents are not supported). A
curve switched off, or none, is written empty. The reader takes `time`, `value`, the slopes and `tangentMode`
back (an infinite slope is Constant, an unknown mode Free with the slopes; a key with `tangentMode: 0` whose slope
is its segment's, as files from before task 116 have them, is Linear on that side); an empty `m_Curve` is no
curve. `allowCollision`, `allowGrabbing`, `allowPosing`: 0 false,
1 true, 2 other (then `collisionFilter` / `grabFilter` / `poseFilter`: `allowSelf`, `allowOthers`,
`contentTypes: -1`). `colliders`: list of collider component references.

**PhysBone collider**: `rootTransform: {fileID: 0}` (its own Transform), `shapeType` 0 sphere / 1 capsule /
2 plane, `insideBounds`, `radius`, `height`, `position`, `rotation` (quaternion), `bonesAsSpheres`, the
`globalCollision...` fields, `_globalCollisionSerializationVersion: 1`.

**VRCFury** (toggles and sliders): one component per toggle (the reference has them on the root, the writer puts each
on its own object). `version: 3`,
`unityVersion: 2022.3.22f1`, `vrcfuryVersion: 1.1526.0`, `somethingIsBroken: 0`, `config: {features: []}` (written
as a block), `content: {rid: <n>}`, and `references` (`version: 2`, `RefIds`: one entry per `[SerializeReference]`
object: `rid`, `type: {class: Toggle, ns: VF.Model.Feature, asm: VRCFury}`, `data`). The rids are any unique 64-bit
numbers. `Toggle` `data`: `version: 3`, `name` (the menu path, `Clothes/Hat`), `state.actions` (list of `rid`s),
`saved`, `slider`, `defaultOn`, `defaultSliderValue`, exclusive tags, the transition / local states (`actions: []`),
`icon` (`version: 1`, empty), etc. Actions: `ObjectToggleAction` (`version: 1`, `obj` the GameObject, `mode: 0`
turn on) and `BlendShapeAction` (`version: 0`, `blendShape` name, `blendShapeValue: 100`, `renderer`,
`allRenderers: 0`); both have `desktopActive`, `androidActive`, `localOnly`, `remoteOnly` 0. A slider is a toggle
with `slider: 1`. A cycler (task 078; mapping.md, cyclers) is one toggle per option with a shared exclusive tag
(`enableExclusiveTag: 1`, `exclusiveTag`) and `exclusiveOffState: 1` on its start option (VRCFury turns that toggle
on whenever every other toggle of the tag is off); other toggles write `exclusiveOffState: 0`. A toggle in several
exclusive groups has their names in `exclusiveTag` with `, ` between them (task 148).
VRCFury upgrades older `version`s on load; writing the current ones avoids that.

**VRCFury menu features** (task 056, mapping.md, menus): one component per feature on the `Toggles` object, the same header as a
toggle with `type: {class: <Feature>, ns: VF.Model.Feature, asm: VRCFury}`. Fields from VRCFury 1.1526.0's sources
(`Runtime/Model/Feature/*.cs`; `version` is the feature's `GetLatestVersion`, -1 would also mean "latest"); not in
the reference avatar and not checked in Unity yet:
- `SetIcon` (`version: 1`): `path` (menu path, VRCFury's `/` split with `\/` for a literal slash), `icon` a
  `GuidTexture2d` like `MaterialAction`'s `mat`: `version: 1`, `fileID: 0`, `guid:`, `id:` empty, `objRef: {fileID:
  2800000, guid: <texture>, type: 3}`
- `MoveMenuItem` (`version: 3`): `fromPath`, `toPath`
- `ReorderMenuItem` (`version: 0`): `path`, `position` (index in its menu; negative counts from the end)

The menu icons are PNG textures under `Menu icons/` in the avatar folder (`prefab::add_menu_icons`, importer:
`meta::menu_icon_meta`).

How the reference was built (dev only, `test/unity2022/Editor/AvipackReference.cs`): VRChat and VRCFury types are
not compiled against (VRChat's DLLs and VRCFury's `VRCFury` / `com.vrcfury.api` assemblies are not auto-referenced),
so the types are found by full name, `AddComponent(Type)` adds them, VRChat fields are set through `SerializedObject`
by their serialized names, and VRCFury through its public API (`com.vrcfury.api.FuryComponents.CreateToggle`, then
`SetMenuPath`, `SetSlider`, `GetActions().AddTurnOn / AddBlendshape`) called by reflection.

## takeovers
Task 128 (doc/mapping.md, takeovers; code `unity::prefab::takeover`). Read from VRCFury 1.1526.0's sources and
checked with the import check's `--build` in 2022.3.22 (doc/testing/unity.md, takeovers):
- **layer order**: VRCFury runs its builders by `FeatureOrder`, then by the component's place in the hierarchy
  (`FeatureBuilderAction.CompareTo`: order, then service number), and `ToggleBuilder` adds one FX layer per toggle
  (`fx.NewLayer(name)`, an `Off` state with no motion, the `On` state with the actions' clip). So a toggle lower in
  the hierarchy gets a later layer. Full Controller runs at `FeatureOrder.FullController`, before the toggles
  (`Default`), so its layers would come first: not usable for something that has to win over the toggles. The
  takeovers' toggles are on `Toggles/Takeovers/<label>`, made after every other toggle's object, the lowest in the
  takeovers' order first. Built: FX layers `Defaults, Clothes/Hat, No tail, Face/Smile, Bikini, LayerToTreeService`
- **Write Defaults**: VRCFury picks off for the generated avatar (work log "Only managed layers -> OFF counts ()
  mode (Disabled)": no FX states of its own to count) and gives empty states its `noop` clip
  (`FixEmptyMotionService`): the takeover's `Off` state writes nothing, so the layers before it decide
- **the layer-to-tree optimizer** (`LayerToTreeService`, `FeatureOrder.LayerToTree`) merges two-state toggle layers
  into one direct blend tree layer, added on top of every layer and Write Defaults on (its fields always written).
  It leaves a layer alone when a later layer animates the same property ("Shares animations with other layers"), and
  a layer with an exit-time transition ("Contains a transition using exit time"). The takeover's toggle has
  `hasExitTime: 1` (VRCFury's "Run animation to completion": the on state leaves through an exit time of 1 on its
  one-frame clip), so it stays a layer; the toggles under it that share its properties stay layers too. Built:
  `Bikini - Not Optimizing (Contains a transition using exit time)`, `Clothes/Hat - Not Optimizing (Shares
  animations with other layers: Bikini)`, `Blink - OPTIMIZED`
- **the clip**: VRCFury sets the rest pose from every action's off state (`RestingStateService.
  ApplyImplicitRestingStates`: `ObjectToggleAction`'s off is the opposite object state) and throws when two
  components want different rest values for one property ("VRCFury was told to set the resting pose of a property
  to two different values"). A takeover hiding a mesh a toggle shows would be exactly that, so the takeover does not
  use `ObjectToggleAction`; its one action is `AnimationClipAction` (`version: 0`, the action flags, `clip`: a
  `GuidAnimationClip` like `MaterialAction`'s `mat`, `objRef: {fileID: 7400000, guid: <clip>, type: 2}`), which
  has no off state. The clip (`Takeovers/<prefab> <label>.anim`, `NativeFormatImporter` with `mainObjectFileID:
  7400000`; `prefab::clip_meta`) is a text `AnimationClip` (`serializedVersion: 7`, 60 samples per second, not
  looping, one frame long): float curves `m_IsActive` (class 1) and `blendShape.<key>` (class 137, x 100), PPtr
  curves `m_Materials.Array.data[<Unity slot>]` (class 137, the material's `.mat`), each with keys at 0 and 1/60,
  in `m_FloatCurves` / `m_PPtrCurves` and the float ones again in `m_EditorCurves`; `m_ClipBindingConstant` empty
  (Unity and VRCFury read the curves). Paths start with `/` and the mesh's FBX name: VRCFury resolves a path with a
  leading `/` from the avatar root (`AnimationBindingUtils.ResolveTarget`), not from the toggle's object, whose
  ancestors could have a child of the same name. A variant whose clip is the same as one made before (the Base's)
  uses that one; a variant that puts a clone in a mesh's place gets its own
  (`Takeovers/<variant prefab> <label>.anim`). The GUIDs come from the package (`Input::clip_guids`, filled by
  `add_to_package`)
- not checked: the takeover in VRChat itself (pressing it in game), Unity 6, and an avatar with its own Write
  Defaults on FX states

## Poiyomi materials
- `Material`, `serializedVersion: 8`, `m_Shader: {fileID: 4800000, guid: e9f30272e2d12c945851329f504df73d, type: 3}`
  (`.poiyomi/Poiyomi Toon`, `Packages/com.poiyomi.toon/_PoiyomiShaders/Shaders/10.0/Toon/Poiyomi Toon.shader`),
  `m_ValidKeywords` (sorted), `m_InvalidKeywords: []`, `m_LightmapFlags: 4`, `m_CustomRenderQueue`,
  `stringTagMap: {RenderType: ...}`, `disabledShaderPasses: []`, `m_LockedProperties:` (empty),
  `m_SavedProperties` (`serializedVersion: 3`: `m_TexEnvs` with `m_Texture`, `m_Scale`, `m_Offset`; `m_Ints: []`;
  `m_Floats`; `m_Colors` `{r, g, b, a}`), `m_BuildTextureStacks: []`. A material created in the editor lists every
  shader property (3902 floats, 147 textures, ~180 KB)
- **a minimal material is enough**: a hand-written `.mat` with only `_MainTex`, `_Mode`, `_Cull`, `_Cutoff`, `_Color`,
  the render queue and the RenderType tag loads with exactly those values, every other property at the shader's
  default, the shader supported. Unity re-saves it in full when the editor saves assets (values unchanged), which
  is fine for a package. The shader importer's default textures (`_ToonRamp`, LUTs, ...) are not filled into such a
  file, but all of them are also `nonModifiableTextures` of the shader, which Unity applies anyway
- **rendering preset `_Mode`** (0 Opaque, 1 Cutout, 9 TransClipping, 2 Fade, 3 Transparent, 4 Additive, 5 Soft
  Additive, 6 Multiplicative, 7 2x Multiplicative): Poiyomi's editor (Thry) applies the preset's `on_value_actions`
  from the property's display name; a writer has to do the same: `render_queue` (2000 opaque, 2450 cutout, 2460
  trans clipping, 3000 the rest), `render_type` tag (`Opaque`, `TransparentCutout`, `Transparent`) and the floats
  `_AlphaForceOpaque`, `_BlendOp`, `_BlendOpAlpha`, `_Cutoff`, `_SrcBlend`, `_DstBlend`, `_SrcBlendAlpha`,
  `_DstBlendAlpha`, `_AddSrcBlend`, `_AddDstBlend`, `_AddSrcBlendAlpha`, `_AddDstBlendAlpha`, `_AlphaToCoverage`,
  `_ZWrite`, `_ZTest`, `_AlphaPremultiply`, `_OutlineSrcBlend`, `_OutlineDstBlend`, `_OutlineSrcBlendAlpha`,
  `_OutlineDstBlendAlpha`, `_OutlineBlendOp`, `_OutlineBlendOpAlpha`. The values per preset are in the shader source
  (line `_Mode("Rendering Preset--{on_value_actions:[...]}")`); 018 ships them for 10.0.31. The reference: Body
  cutout, Hat opaque, Glasses fade
- **keywords**: a property with `[ThryToggle(KEYWORD)]` that is on needs its keyword (`_EnableEmission` 1 ->
  `_EMISSION`). The keywords of the shader's enum defaults (`VIGNETTE_MASKED`, `_LIGHTINGMODE_FLAT`,
  `_RIMSTYLE_POIYOMI`, `_RIM2STYLE_POIYOMI`, `_STOCHASTICMODE_DELIOT_HEITZ`, `_STYLIZEDREFLECTIONMODE_UNITYCHAN`)
  Unity sets on its own when it loads a material without them
- texture slots used by the reference: `_MainTex` (with a tiling `m_Scale`), `_BumpMap` (+ `_BumpScale`),
  `_OutlineMask` (+ `_EnableOutlines`), `_EmissionMap` (+ `_EnableEmission`, `_EmissionColor` HDR,
  `_EmissionStrength`); double-sided is `_Cull: 0` (2 = back, the default)
- materials are not locked (Thry's shader optimizer runs at upload; `_ShaderOptimizerEnabled: 0`)

### the writer (task 018)
Code: `avipack_core::unity::poiyomi` (`materials`, `PoiyomiMaterial::to_yaml`, `add_to_package`; preset table in
`presets.rs`). Tests check the table and every property / keyword against an excerpt of the 10.0.31 shader
(`crates/core/tests/fixtures/poiyomi-10.0.31`) and the written values against Unity's own Body / Hat / Glasses.
- one `.mat` per material a slot of an exported mesh holds or a toggle swaps in, at `Materials/<name>.mat`
  (file-system safe, unique ignoring case; `m_Name` is that file name, as Unity keeps it), `.meta`
  `NativeFormatImporter`; its textures (the repacking result, generation/textures.md) at `Textures/<file>` with their
  TextureImporter `.meta`. GUIDs are the package's (derived, or the Unity project's for the same path)
- written: the header and lists as Unity writes them, `m_ValidKeywords` (only the app's, sorted), the preset's
  render queue and `RenderType`, `m_TexEnvs` of the filled slots (scale 1, offset 0), `m_Floats` sorted, no
  colours (`_Color` stays white)
- preset: Opaque; with the base colour's alpha used (`OutputFile::alpha_used`) Fade when Blender blends the
  material (`BLENDED` / legacy `BLEND`), else Cutout with the preset's `_Cutoff` 0.5. `_Cull` 0 double-sided, 2
  otherwise (written also when it is the default)
- sections turned on by their slot: packed metallic map -> `_MochieBRDF` 1 + `MOCHIE_PBR`, and
  `_MochieMetallicMultiplier` 1 (its default 0 multiplies the map away; the smoothness multiplier is already 1);
  emission map -> `_EnableEmission` 1 + `_EMISSION`, `_EmissionStrength` 1 (default 0); parallax
  stays off (no height maps for now: generation/textures.md); outline mask -> `_EnableOutlines` 1
  (width and colour defaults); AO map -> keyword `PROP_LIGHTINGAOMAPS` (its property is a `TextureKeyword`, and
  unlike the other `PROP_*` keywords the shader samples it only with the keyword, also unlocked). The packed
  map's channel defaults (R metallic, G smoothness, B reflection, A specular) and AO's R strength 1 match the
  repacked layouts
- UV tile discard (008): a material of a mesh (or clone) with a discard layer gets `_EnableUDIMDiscardOptions` 1 +
  `POI_UDIMDISCARD`, `_UDIMDiscardUV` the layer's channel, mode vertex (default), and `_UDIMDiscardRow<r>_<c>` 1
  for the tiles hidden **at rest**. Decision for 019: the prefab's rest state is every toggle off (VRCFury
  applies a toggle's on state through its actions, also for `defaultOn`), so a tile is hidden at rest when a
  toggle built for Unity has its key's off value above 0, or a toggle left out of Unity keeps the key above 0
  (`Baked::discarded`). 019 sets the blendshape rest weights to the off values the same way and animates the tile
  properties next to the blendshape (VRCFury material property action); the tiles it animates are tagged
  `<property>Animated: 1` (`TileDiscard::animated`). Meshes with different channels or rest
  tiles sharing a material: the first mesh's settings and `warn-unity-material-discard-shared`. Per variant the
  rest tiles are the base avatar's (a material can't differ per prefab variant without its own copy)
- not done: taking over settings of the Unity project's existing materials (the reader has them, 015), colour /
  strength choices in the UI, Poiyomi Pro
- checked in Unity 2022.3.22 and Unity 6000.0.85f2 with Poiyomi 10.0.31 (the import check's test package has Body: cutout, normal,
  tile discard; Hat: opaque, packed metallic, emission, AO, outline mask): shader found and supported,
  render queue, `RenderType`, keywords, textures and every written float as written (the check reads every
  float property of the material)

## Quest materials
Task 032. Code: `avipack_core::unity::quest` (`QuestMaterial`, `materials`, `add_to_package`); tests
`unity/quest/tests.rs`. Read from the VRChat Base SDK 3.10.6 in the test project
(`Packages/com.vrchat.base/Runtime/VRCSDK/Sample Assets/Shaders/Mobile/`): Toon Standard's properties, keywords and
editor (`GUI/ToonStandardEditor.cs`).
- shader **VRChat/Mobile/Toon Standard** (`ToonStandard/ToonStandard.shader`, GUID
  `e765db0afa7ecfc44ade2e4e2491f65a`), VRChat's mobile toon shader and the closest to Poiyomi among the allowed ones
  (Toon Lit has only `_MainTex`; Standard Lite is PBR). Opaque only (its blend modes are commented out), `RenderType
  Opaque`, queue 2000; its editor turns sections on with local keywords
- one `.mat` per Poiyomi material when a Quest variant is built, at `Materials/Quest/<the Poiyomi file name>.mat`,
  `NativeFormatImporter` like the others; written only with what differs from the defaults, like the Poiyomi ones.
  The textures are the Poiyomi material's repacked files (no new files): base colour `_MainTex`; normal `_BumpMap` +
  `USE_NORMAL_MAPS`; Poiyomi's packed metallic map as `_MetallicMap` (`_MetallicMapChannel` 0, R) and `_GlossMap`
  (`_GlossMapChannel` 1, G smoothness), `_MetallicStrength` / `_GlossStrength` 1, + `USE_SPECULAR`; emission
  `_EmissionMap` with `_EmissionColor` white (its default black would hide the map; emission is always compiled
  in); occlusion `_OcclusionMap` (`_OcclusionMapChannel` 0) + `USE_OCCLUSION_MAP`; `_Culling` 0 double-sided, else 2
  (ShaderLab's `Int`, like the channels, is a float property: written in `m_Floats`; in `m_Ints` Unity ignored
  them, found in the Android import check); `_Ramp` = the SDK's `ShadowRampRealisticSoft.png` (GUID
  `636cf1b5dfca6f54b94ca3d2ff8216c9`), the ramp its editor's reset sets (the shader default is white, i.e. no
  shading); `m_EnableInstancingVariants: 1` (VRChat asks for GPU instancing on mobile materials)
- lost on Quest: transparency (a Cutout / Fade Poiyomi material is opaque: `warn-unity-quest-transparency`), the
  outline mask (`warn-unity-quest-maps-dropped`, info; the outline version of Toon Standard is PC only), UV tile
  discard (Poiyomi only: the Quest variant's toggles have no material property action, `warn-unity-quest-uv-discard`,
  info; the shape key still moves)
- the Quest prefab variant (`prefab`, the same writer as the other variants): a modification
  `m_Materials.Array.data[<slot>]` with the Quest material on every slot of every renderer it keeps (also where the
  material name is the Base's), and every toggle with a material swap re-added with the Quest material
- checked in Unity 2022.3.22 on Android (import check `--quest --android --build`, 285 checks, VRChat SDK 3.10.6,
  VRCFury 1.1526.0, Poiyomi 10.0.31): the Quest materials load with the shader supported and every texture, keyword
  and float as written; the Quest prefab imports as a variant of the Base with the Quest materials on its renderers;
  the upload's preprocessing builds it with VRCFury's menu, only `VRChat/Mobile/Toon Standard` on the built copy and
  no "Invalid Mobile Materials" dialog, while the Base and the PC variant get that dialog on Android (as they
  should). Not checked: a real upload to VRChat from Android, Unity 6 on Android, the SDK's mobile performance stats

## Unity 6
The same reference avatar built by Unity 6000.0.85f2 (task 015: `reference_build.py --unity-version 6` on the
Unity 6 copy of the test project, same SDK / VRCFury / Poiyomi versions; small fixture
`crates/core/tests/fixtures/unity6-reference`, test `unity6_reference.rs`). Compared with the 2022.3 files, with
Unity's random object ids and GUIDs mapped onto each other:
- **the same**: every component document and field (descriptor, PhysBone, colliders, VRCFury with its
  `[SerializeReference]` data), the `m_Script` GUIDs and fileIDs, the stand-ins and their id rule, the variant's
  overrides and `m_RemovedGameObjects`; the model ids of both generations (all 68 objects, also the hashed
  generation 2 ids), the generation 1 rule, the name table cases (generation 2 + table: only Meshes; generation 1:
  every entry but the root); the package's `.meta` files (also the generation 1 one with its table) stay as
  written; a minimal hand-written material loads with the same values; the VRChat SDK's performance stats and
  ratings of all four prefabs (the Profiler's runtime size of each texture is 216 bytes larger, the SDK's texture
  memory is the same)
- **property paths with brackets are quoted**: `propertyPath: 'm_Materials.Array.data[0]'`,
  `'m_BlendShapeWeights.Array.data[18]'` (2022.3: plain). Both are the same YAML string; Unity 2022.3 and 6 read
  either, the reader parses YAML, so a writer can keep the plain form
- **VRCFury's `unityVersion`** is the editor that saved the component (`6000.0.85f2`); a writer keeps
  `2022.3.22f1` (VRCFury only records it)
- **materials** end with `m_AllowLocking: 1` after `m_BuildTextureStacks` (new in Unity 6, material variant
  locking); every other key, value, keyword, render queue and tag is the same. A material without it loads in
  Unity 6 with the default (checked with the minimal material), so the writer leaves it out

Nothing in the reader or the writers' formats changes for Unity 6: one package keeps serving both editors.

