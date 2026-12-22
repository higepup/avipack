# resonitepackage format
What a `.resonitepackage` holds, learned from a package exported from Resonite (task 021) and from the
serializers in Resonite's own assemblies (`Elements.Core.DataTreeConverter`, `Elements.Assets.MeshX`, read
with .NET reflection, nothing decompiled into the repo). The writer (task 022) follows this; the reader in
`crates/core/tests/resonite/mod.rs` decodes every part and `crates/core/tests/resonite_reference.rs` checks the
reference package against it. What makes the package a wearable avatar (the Avatar Creator's components) is in
[resonite_avatar.md](resonite_avatar.md).

## reference package
`crates/core/tests/fixtures/resonite/`:

| File | What |
| --- | --- |
| `avipack-references.resonitepackage` | exported by hand from **Resonite 2026.11.26.1331** (ResoniteLink 0.13.1.0) on 2026-11-30, 23.5 KB (first export: 2026.11.25.1420 on 2026-11-28, without the task 023 additions) |
| `avipack-references.dump.txt` | the decoded main record as JSON (key order kept) and a summary of both meshes; regenerate with `UPDATE_RESONITE_DUMP=1 cargo test -p avipack-core --test integration resonite_reference::` |
| `source/avipack-references.ts` | the ResoniteLink script that built the item (run from the resolink-mcp project: copy it to `src/scripts/`, `npx tsx src/scripts/avipack-references.ts ws://localhost:<port> <texture folder>`; `--remove` deletes the slot) |
| `source/make_textures.py` | writes the 64 px PNGs the script imports (byte-identical to the packed ones) |

The item is one root slot `Avipack References`:
- `Model/Body`: `StaticMesh` + `SkinnedMeshRenderer` (5 submeshes, 5 materials, 6 bones, 3 blendshapes:
  `Chest_Shrink_toggle`, `Belly_Bulge`, `Unused_Zero` that moves nothing) + `DynamicBlendShapeDriver`;
  `Model/Accessory`: second skinned mesh, 1 bone
- `Model/Armature`: `Hips > Spine > Chest`, `Hips > Tail1 > Tail2 > Tail3`; `DynamicBoneChain` on `Tail1`
  (bones `Tail2`, `Tail3`, two static colliders), `DynamicBoneSphereCollider` on `Hips` and `Spine`
- `Assets/Textures`: 14 `StaticTexture2D` (sRGB colour maps, linear data maps, `IsNormalMap` on the normal map);
  `Assets/Materials`: `XiexeToonMaterial` cutout with every map, `PBS_Metallic` opaque, `PBS_Specular` alpha,
  `PBS_DualSidedMetallic` alpha clip, `PBS_DualSidedSpecular` opaque, `XiexeToonMaterial` double-sided
- `Context menu`: `RootContextMenuItem` > `ContextMenuItemSource` + `ContextMenuSubmenu`; items `Accessory`,
  `Chest shrink` (`ValueField<bool>` + `ButtonToggle`), `Belly bulge` (`ValueField<float>` +
  `ButtonValueShift<float>`, delta 0.1, 0-1, wrap around)
- task 023 additions: `Model/Hat A`, `Model/Hat B` (the accessory mesh again) toggled as the exclusive group `Hats`
  (submenu `Context menu/Hats`: per item `ValueField<bool>` + `ButtonValueSet<int>`; in `Toggle logic` a
  `ValueField<int>`, per item `ValueEqualityDriver<int>`, `BooleanValueDriver<int>` on `SetValue`, `ValueCopy<bool>`,
  `BooleanValueDriver<bool>` on the hat's `Active`), the toggle `Body swap` (`AssetMultiplexer<Material>` on Body's
  `Materials[1]`, `BooleanValueDriver<int>` on its `Index`), and on every toggle item a `BooleanValueDriver<colorX>`
  on the item's `Color` (red / green) with a `ValueCopy<bool>`
- `Toggle logic`: `ValueCopy<bool>` -> `BooleanValueDriver<bool>` (Accessory slot `Active`), `ValueCopy<bool>`
  -> `BooleanValueDriver<float>` (blendshape driver value), `ValueCopy<float>` (slider -> blendshape driver value)

The meshes came in through ResoniteLink's `importMeshRawData` (its `importMeshJSON` refuses any UV channel
in this version: "UV channel 0 is already configured with 0 dimensions"), not through Resonite's model
importer. A mesh made that way keeps a blendshape that moves nothing (`Unused_Zero` is in the MeshX and in
`BlendShapeWeights`); dropping such keys is what the model importer does, so the writer may keep or drop them,
as long as it matches by name (mapping.md).

### types outside the reference
Types the writer uses that are not in the reference package (so `components_follow_the_reference_package` does not
cover them), with the members Resonite 2026.12 shows for them over ResoniteLink (read on 2026-12-10 with
`avipack-probe-types.ts` from the resolink-mcp project, which adds each type to a temporary slot, prints its
members and removes the slot). The writer writes them in this order; `cycler_types_have_the_members_resonite_has`
checks it:

| Type | Members (after `UpdateOrder`, `Enabled`) |
| --- | --- |
| `ValueMultiplexer<T>` (`bool`, `float`, `string`) | `Target` (drive), `Index` (int), `Values` (list of `T`), `AllowWriteBack` (bool) |
| `ButtonValueShift<int>` | as `ButtonValueShift<float>` with ints: `TargetValue`, `Delta`, `Min`, `Max`, `WrapAround`, `MaxIsExclusive` |
| `ValueCopy<int>` | as `ValueCopy<bool>`: `Source`, `Target`, `WriteBack` |
| `DynamicVariableSpace` (task 087) | `SpaceName` (string), `OnlyDirectBinding` (bool) |
| `DynamicReferenceVariable<T>` (`Slot`, `SkinnedMeshRenderer`, `IAssetProvider<Material>`) | `VariableName` (string), `Reference` (a reference to `T`), `OverrideOnLink` (bool) |
| `DynamicReferenceVariableDriver<IAssetProvider<Material>>` | `VariableName`, `Target` (drive: a renderer's `Materials` element), `DefaultTarget` (a reference) |
| `DynamicField<string>` | `VariableName`, `TargetField` (the root slot's `Name` member), `OverrideOnLink` |
| `DynamicReferenceVariable<T>` (task 088: `User`, `IWorldAudioDataSource`, `IEyeDataSourceComponent`, `IMouthTrackingSourceComponent`, `VisemeAnalyzer`, `IField<float>`) | as above |
| `DynamicValueVariable<T>` (task 088: `string`, `bool`, `float`; task 089 also `int`, `colorX`) | `VariableName`, `Value` (`T`), `OverrideOnLink` |
| `DynamicField<T>` (task 088: `bool`, `float`, `colorX`) | `VariableName`, `TargetField` (a field of `T`), `OverrideOnLink` |
| `DynamicValueVariableDriver<float>` (task 088) | `VariableName`, `Target` (drive), `DefaultValue` |
| `ReferenceEqualityDriver<User>` (task 088) | `TargetReference` (a reference member), `Reference`, `Target` (drive: bool), `Invert` |
| `ReferenceField<User>` (task 088; like `ValueField<T>`, not on the wiki) | `Reference` |
| `VolumeMeter` (task 088) | `Smoothing`, `Power` (float), `Method` (`VolumeMeterMethod`, written `Volume`), `Source` (`IAudioSource`), `Volume` (float, output) |
| `CommonAvatar.AvatarMouthDataSourceAssigner` (task 088) | `TargetReference` |

The task 087 and 088 rows come from the Resonite wiki's component pages (2026-12-17 and 2026-12-18), not from
ResoniteLink: **to check** with
`avipack-probe-types.ts` in Resonite. Type names are written like the reference's generics: engine types in full
(`DynamicReferenceVariable<[FrooxEngine]FrooxEngine.IAssetProvider<[FrooxEngine]FrooxEngine.Material>>`), primitives
bare (`DynamicField<string>`).

To have them in the reference too, add a cycler to 021's script and export the item again.

## ZIP layout
A plain ZIP (the reference is written by .NET):

| Entry | Compression | Content |
| --- | --- | --- |
| `Assets/<sha256>` | stored | every asset, named by the lowercase hex SHA-256 of its bytes; identical files are stored once (two of the 14 textures had the same PNG) |
| `Metadata/<sha256>.bitmap` | deflate | JSON image metadata (`width`, `height`, `mipMapCount`, `baseFormat`, `bitsPerPixel`, `channelCount`, `colorData`, `alphaData`, average colours, `metadataVersion` 5); only present for the one texture that came from Resonite itself (Xiexe's default shadow ramp), so it is optional |
| `R-Main.record` | deflate | the record, JSON, last entry |

Order: assets, then the main asset, then `R-Main.record`. Imported PNGs are packed **byte for byte as given**
(not re-encoded), so the writer puts its PNG files in unchanged.

### `R-Main.record`
```json
{"id": "R-Main", "ownerId": "U-…", "assetUri": "packdb:///<main asset sha256>",
 "version": {"globalVersion": 0, "localVersion": 0, "lastModifyingUserId": null, "lastModifyingMachineId": null},
 "name": "Avipack References", "description": null, "recordType": "object", "ownerName": null, "tags": null,
 "path": null, "thumbnailUri": null, "lastModificationTime": "2026-11-28T15:25:45.8211206Z",
 "creationTime": "…", "firstPublishTime": null, "isDeleted": false, "isPublic": false, "isForPatrons": false,
 "isListed": false, "isReadOnly": false, "visits": 0, "rating": 0, "randomOrder": 0, "submissions": null,
 "assetManifest": [{"hash": "<sha256>", "bytes": 275}, …], "migrationMetadata": null}
```
- `assetManifest` lists every `Assets/` entry except the main asset, with its size
- `ownerId` is the exporting user; what Resonite does with another user's id on import is to check (task 029);
  the writer needs a value there (e.g. a fixed placeholder)
- no thumbnail in the reference (`thumbnailUri` null)

## main asset: data tree
`FrDT` (4 ASCII bytes), `int32` version (0; a higher version is refused as "too new"), one byte compression,
then the BSON document compressed with it. Compression: 0 none, 1 LZ4, 2 LZMA (7z), **3 Brotli** (what the
export uses). Resonite's `LoadAuto` only accepts 1, 2 and 3, so the writer must compress (Brotli: the `brotli`
crate, already a dev-dependency).

BSON types used: document, array, string, `int32` (int fields, list `Type` indices), `int64` (`OrderOffset`
only), double (every `float` / `double` field and vector component; floats are widened, `0.1f` reads
`0.10000000149011612`), bool, null. Top level, in this order:

| Key | Content |
| --- | --- |
| `VersionNumber` | the Resonite version that wrote it (`"2026.11.26.1331"`; the writer writes the reference's, `record::RESONITE_VERSION`) |
| `FeatureFlags` | `{"ColorManagement": 0, "ResetGUID": 0, "ProtoFlux": 0, "TEXTURE_QUALITY": 0, "TypeManagement": 0, "ALIGNER_FILTERING": 0, "PhotonDust": 0, "Awwdio": 0, "NetCore": 0, "RESONITE_LINK": 0}` (int32 each); presumably which data upgrades are already applied, so they must be written as in the reference |
| `Types` | array of the full type names used (`[FrooxEngine]FrooxEngine.SkinnedMeshRenderer`, `[FrooxEngine]FrooxEngine.ValueField<bool>`, …); components refer to them by index |
| `TypeVersions` | type name -> int32 version for types above version 0 (here `XiexeToonMaterial: 2`) |
| `Object` | the root slot |
| `Assets` | components outside the slot tree that something in it references (here the default shadow-ramp `StaticTexture2D` of the Xiexe materials), each `{"Type": <index>, "Data": {…}}` |

### IDs
Every slot, component and synced member has an `ID`, a GUID string. The export renumbers them as
`%08x-0000-0000-0000-000000000000` counting up from 0 (root slot `00000000-…`); the order follows Resonite's
reference resolution, not the tree order, and an ID only has to be unique inside the record. References are
the target's ID as a string (`null` for none); an ID that is not in the record (the root's `ParentReference`)
is left unresolved. The writer can number its own IDs the same way.

### slots
```json
{"ID": "…", "Components": {"ID": "…", "Data": [<component>, …]},
 "Name": {"ID": "…", "Data": "Body"}, "Tag": {"ID": "…", "Data": null}, "Active": {"ID": "…", "Data": true},
 "Persistent-ID": "…", "Position": {"ID": "…", "Data": [x, y, z]}, "Rotation": {"ID": "…", "Data": [x, y, z, w]},
 "Scale": {"ID": "…", "Data": [1.0, 1.0, 1.0]}, "OrderOffset": {"ID": "…", "Data": 0 (int64)},
 "ParentReference": "<ID of this slot's own parent field>", "Children": [<slot>, …]}
```
The hierarchy is the `Children` nesting; `ParentReference` is the ID of the slot's parent sync member, not the
parent slot. The exported root keeps the world position it had; the writer can write zero.

### components
`{"Type": <index into Types>, "Data": {"ID": "…", "persistent-ID": "…", "UpdateOrder": {"ID", "Data": 0},
"Enabled": {"ID", "Data": true}, <members>}}`. Note `persistent-ID` (lowercase) here and `Persistent-ID` on
slots; components in the top-level `Assets` list have `"persistent": {"ID", "Data": true}` instead.

Every member is written, with its default when unset, in the type's member order (see the dump). Member
encodings:

| Member kind | Encoding |
| --- | --- |
| value field | `{"ID", "Data": v}`: numbers, bools, strings; `float2/3/4` and `floatQ` as arrays; `colorX` as `[r, g, b, a, "sRGB" \| "Linear"]`; enums as their name (`"Cutout"`, `"Off"`); nullable as the value or `null`; `Uri` as `"@packdb:///<sha256>"` for packed assets (`@` prefix); `BoundingBox` as `{"Min": [..], "Max": [..]}` |
| reference / asset ref / field drive | `{"ID", "Data": "<target ID>"}` (`SkinnedMeshRenderer.Mesh` -> the `StaticMesh` component, `Materials[i]` -> material component, `Bones[i]` -> bone slot, `BooleanValueDriver.TargetField` / `ValueCopy.Target` -> the driven member, `ValueCopy.Source` / `ButtonToggle.TargetValue` -> the source member) |
| list | `{"ID", "Data": [<element>, …]}`, each element itself `{"ID", "Data": v}` |
| list of sync objects | `{"ID", "Data": [{"ID", "<member>": {"ID", "Data"}, …}]}` (`DynamicBlendShapeDriver.BlendShapes`, `DynamicBoneChain.Bones`) |
| nested sync object | `{"ID", "<member>": {"ID", "Data"}, …}` (`DynamicBoneChain.GravitySpace`, `SimulationSpace`) |
| delegate / sync delegate | `{"ID", "Data": {"Target": null}}` (`ContextMenuItemSource.Pressed`) |
| non-persistent member | only `"<Name>-ID": "…"` (`XiexeToonMaterial._regular-ID`, `DynamicBoneChain.VisualizeColliders-ID`) |

Drives are stored on the driver: `DynamicBlendShapeDriver.BlendShapes[i]._drive` holds the ID of the driven
`SkinnedMeshRenderer.BlendShapeWeights[j]` element (matched by name when loaded). The driven fields keep their
plain values. Whether Resonite needs every member and the `-ID` entries, or fills missing ones with
defaults, is not known yet: task 022 checks a reduced record against Resonite (task 029).

### assets
- textures: `StaticTexture2D.URL` = `@packdb:///<sha256>` of the PNG; colour space in `PreferredProfile`
  (`sRGB` / `Linear`), `IsNormalMap`, wrap modes, `Uncompressed`, `CrunchCompressed`, mip settings as members;
  `PreferredFormat` (a nullable `TextureCompression`, written as its name, `BC1_LZMA`) replaces Resonite's
  automatic format (task 129)
- meshes: `StaticMesh.URL` = `@packdb:///<sha256>` of a MeshX file (below)
- the materials point to the texture components (`MainTexture`, `NormalMap`, …) and the shaders (`_regular`,
  `_outline`, `_shader`) are non-persistent, so a material is just its component

## MeshX
Little-endian, .NET `BinaryWriter` conventions (strings: 7-bit varint length + UTF-8; varints: 7-bit
groups, a negative int written as its 64-bit two's complement, 10 bytes). From `MeshX.Encode`:

| Part | Encoding |
| --- | --- |
| magic | string `"MeshX"` |
| version | int32 `7` |
| flags | uint32: bit 0 normals, 1 tangents, 2 colours, 3 bone bindings (reference: `0b1011`) |
| counts | varints: vertices, submeshes, bones, blendshapes, UV channels |
| UV dimensions | one byte per channel (2, 3 or 4) |
| colour profile | enum as string (`"Linear"`): the colour space of the vertex colours. The writer always writes `Linear` and the colours as linear values (the GLB's `COLOR_0`, linear by glTF's rule, unchanged); a mesh without a colour attribute has no colours flag |
| encoding | one byte: 0 plain, 1 LZ4 (reference), 2 LZMA |
| body | the rest, encoded as above |

The vertex colours are linear, so a vertex-colour material (`PBS_VertexColor*`) is set to `VertexColorInterpolationSpace` = `Linear` to match (not yet checked in Resonite). The app's own materials leave `UseVertexColors` off.

LZ4 body: lz4net `LZ4Stream` chunks, each varint flags (bit 0 compressed; the reference has 3), varint
original length, varint compressed length when compressed, then an LZ4 block (or the raw bytes). Plain
(encoding 0) is the simplest for the writer; whether Resonite loads a plain MeshX is to check (task 029).

Body, in order (per vertex unless noted):
1. positions `float3`, normals `float3`, tangents `float4` (w = handedness), colours `color` (4 floats), each
   only when flagged
2. bone bindings: 4 bone indices as varints (unused -1) then 4 weights `float`
3. UVs: per channel, `dimension` floats per vertex
4. submeshes: topology name (`"Triangles"` / `"Points"`), varint count (triangles / points), then the int32
   indices (3 per triangle). Front faces as in Unity: `(p1 - p0) x (p2 - p0)` points along the normal
5. bones: name string, bind pose `float4x4` as 16 floats `m00 m01 … m33` (row-major, translation in
   `m03 m13 m23`; the inverse of the bone's transform in mesh space)
6. blendshapes: name string, varint flags (bit 0 normal deltas, 1 tangent deltas), varint frame count, per
   frame: weight `float` (1.0) and position deltas `float3` per vertex, then normal / tangent deltas (`float3`)
   when flagged

The renderer's `Bones` list maps the MeshX bone indices to slots (same order); `BlendShapeWeights` has one
float per MeshX blendshape, in MeshX order.

## writer
Code: `avipack_core::resonite` (task 022): `plan`, `build`, `build_avatar` (023), `write_all`; `glb` (reads the export's GLB), `meshx`,
`record` (the tree, IDs), `bson`, `package` (ZIP, record, data tree). Tests: `crates/core/tests/resonite_writer.rs`
(a GLB built in the test, written, decoded with the reader above and compared with its source; the structure
compared with the reference package), `resonite_blender.rs` (a GLB from the real Blender export: bone heads and
mesh bounds where Blender has them, bind poses the inverse of the bone slots). Dev tool:
`cargo run -p avipack-core --example resonite_test_package -- <model> <out dir> [--name <avatar>] [--textures
<file or folder>]... [--shader xiexe|metallic|specular] [--config <avatar.json>]` (derive, repack, export and
write, like the app will).

- **packages**: the base avatar `<avatar>.resonitepackage` and one per variant built for Resonite,
  `<avatar>-<variant>.resonitepackage` (root slot and record named `<avatar> (<variant>)`); nothing when Resonite is
  not a target. A variant's package leaves out every mesh and clone `AvatarConfig::removed_for` lists (its own
  removals and meshes a left-out toggle hides at start); a clone's slot is active when `clone_shown`; shape keys a
  left-out toggle bakes, and keys with a `defaultValue` no built toggle or slider drives (task 075), are the
  renderer's start `BlendShapeWeights`; every other element is 0
- **hierarchy**, as in the reference: root > `Assets` > `Textures` (one slot per `StaticTexture2D`), `Materials` (both the
  defaults of the slots picked on the Assets page, task 147)
  (one slot per glTF material, see components below; a submesh without material uses `Default`, a white
  `PBS_Metallic`); root > `Model` > the armature node (the joints' ancestors and the joints, local rest TRS) and one slot
  per mesh (`StaticMesh` + `SkinnedMeshRenderer`, `Bones` the joint slots in skin order, one material per submesh).
  A mesh without skin (a plain child of the armature) gets a renderer without bones and a MeshX without bone
  bindings. Every member of these components is written, in the reference's order (the test compares the keys).
  Checked in Resonite (2026-11-29, Example): loads upright and facing forward, not mirrored; `BlendShapeWeights`
  move the right parts; rotating bones deforms the mesh. The `StaticMesh` next to each `SkinnedMeshRenderer` is
  how Resonite's own export holds it (the renderer's `Mesh` points at it), not a leftover
- **axes**: glTF (right-handed, Y up, +Z forward) to Resonite (left-handed like Unity): X mirrored (points,
  normals, deltas, bind poses `S M S`, rotations `(x, -y, -z, w)`), triangle winding reversed, `v' = 1 - v`
- **MeshX**: version 7, LZ4 body in 1 MiB `LZ4Stream` chunks (flags 3 as in the reference; a chunk that does not
  shrink is stored with flags 0), positions, normals, tangents (computed from UV 0, `w` with Unity's convention
  bitangent = cross(normal, tangent) * w; the GLB has none), 4 bone influences sorted by weight (unused: -1, 0),
  every UV channel (2D), one submesh per glTF primitive, bind poses from the inverse bind matrices, every shape key
  (also those that move nothing, matched by name anyway) with normal deltas when any is non-zero
- **record**: `ownerId` is the placeholder `U-<identifier>`, times from the caller (the record's only
  non-deterministic part), every other field as in the reference; ZIP entries with a fixed time stamp, so the
  same input gives the same package
- **templates or code (decided)**: code. On the user's avatar (20 meshes, 336 bones, 270 k triangles, release
  build) a package took 550 ms: GLB read 200 ms, MeshX encode 235 ms, the rest of the tree 19 ms, BSON 6.5 ms,
  BSON + Brotli 38 ms. Parsing the reference tree as JSON (what any template needs before filling it in) already
  takes 0.5 ms, and filling and encoding would stay; the tree is under 5 % of the time either way, so templates
  can't be meaningfully faster, and code keeps every member typed and the IDs in one place
- **still to check in Resonite** (task 022's done-when, then 029): that the package loads with the bones and
  shape keys working, that the placeholder `ownerId` is accepted, that the members left at their defaults load

### components (task 023)
`build_avatar` = `build` with `materials::RepackMaterials`, then `toggles` and `bones` (rules in mapping.md). Every
component type written is in the reference package, with every member in the reference's order and its default
unless set; `resonite_writer.rs` checks the members at every level (nested sync objects and list elements too) and
the wiring by ID. `write_all(glb, config, Sources { derived, repack }, out, time, cancel)` returns the paths and the
writer's warnings (`warn-resonite-*`, `locales/en/resonite.ftl`, Resonite-only in `targets::RESONITE_WARNINGS`).
- **materials**: one per material, the shader from `resonite.materialShaders` / `resonite.shader` (the repack
  result's when it has the material). Textures: one `StaticTexture2D` per repacked file (shared files once), named
  after the file, `sRGB` for colour layouts (`Layout::srgb`), else `Linear`, `IsNormalMap` for the normal map, PNG
  bytes unchanged. Compression from the file's intent (task 129, `textures::size::resonite_format`; doc/config/textures.md,
  textures): `PreferredFormat` the concrete format (`BC1_LZMA`, `BC3_LZMA`, `BC3nm_LZMA`, `BC7_LZMA`; with crunch
  `BC1_Crunched`, `BC3_Crunched`, `BC3nm_Crunched`), `CrunchCompressed` only when crunched (task 080 crunched every
  texture), `Uncompressed` for Uncompressed (then `PreferredFormat` null and `CrunchCompressed` on, as before). An
  old project's legacy intents write `PreferredFormat` null and `CrunchCompressed` on, as before. Xiexe's `ShadowRamp`: the reference points it at Resonite's default ramp, a component in the
  top-level `Assets` list holding a texture Resonite made; the writer makes its own similar ramp
  (`materials::shadow_ramp_png`, 256 x 16 gray, dark half 0.5, soft edge, up to white; clamped, uncompressed) as a
  slot under `Assets/Textures`, so no Resonite asset is shipped
- **slots found by name** (`Tree::child_named`): `Systems` and a slot picker's path take a child of that name that is there
  already, but never the slot of a material, texture, toggle, menu folder or group (`Tree::add_item`): with materials
  right on the root, one called `Proxies` is not the proxies' slot, which is made beside it
- **TypeVersions**: `XiexeToonMaterial: 2` whenever the type is written (record::TYPE_VERSIONS)
- **toggles**: the buttons on a `Context menu` slot under the root as in the reference (not on the avatar root slot
  itself), the logic under `Toggles`, a slot per item in its menu's folders and one per exclusive group (task 147, by
  default; the reference has it all on one `Toggle logic` slot); the root item is labelled with the top menu's name, else the avatar's name (mapping.md, menus; menu icons are not written: no sprite type in the reference)
- **dynamic bones**: on the bone slots; colliders with an offset or several spheres get child slots of the bone.
  Each `Bones` entry's `_posDrive` / `_rotDrive` reference the bone slot's `Position` / `Rotation` members. The
  reference has them null (built through ResoniteLink, never checked moving), and such a chain does not move: the
  drives are not made at runtime
- exclusive groups, material swaps and the item colours: added to the reference item and exported again
  (2026-11-30); built as in mapping.md, toggles
- **checked in Resonite** (2026-11-30): task 029's live check (2026.11.25.1420) of a test package: every toggle,
  slider, material and the dynamic bone chain as written. The reference item's groups, swap and colours by hand in
  2026.11.26.1331. A package written for 2026.11.25.1420 (Example) loads in 2026.11.26.1331, so a package for an
  older version still loads (the newer Resonite upgraded nothing visible)
- **meshes** (checked 2026-11-30, a test in the world through ResoniteLink): Resonite's front faces follow Unity's
  rule (`(p1 - p0) x (p2 - p0)` along the normal) and V runs up, as the writer converts from glTF; Example's MeshX
  has every triangle wound with its normals, outward normals, and bone slot x bind pose = the renderer's transform
  for every bone. What looked like flipped culling and scrambled textures was alpha blending (mapping.md, materials)
