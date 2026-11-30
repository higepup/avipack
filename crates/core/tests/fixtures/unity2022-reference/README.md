# Unity 2022.3 reference avatar (task 036)

Files written by Unity itself, the formats the Poiyomi material writer (018) and the prefab writer (019) copy
(doc/unity_formats.md). The folder is laid out as a small Unity project, so the Unity project reader runs on it
(`tests/unity2022_reference.rs`). Dev testing only.

Made with `test/unity2022/reference_build.py` (doc/testing/unity.md, reference avatar) on a copy of the test project:

| | Version |
| --- | --- |
| Unity | 2022.3.22f1 (Windows, batchmode) |
| VRChat Avatars SDK / Base SDK | 3.10.6 (VCC) |
| VRCFury | 1.1526.0 |
| Poiyomi Toon | 10.0.31 (Thry editor 2.74.4) |

The input is the app's own output: `cargo run -p avipack-core --example unity_test_package -- <out> --reference`
(Blender humanoid with a tail chain, the 15 visemes, eyelid and toggle keys, meshes Body / Hat / Glasses; the app's
FBX export and `.meta` files). Rebuilding changes most ids and the material GUIDs (Unity picks random ones).

## files
| Path | What it shows |
| --- | --- |
| `Assets/Avipack/AvipackReference/AvipackReference.fbx` (+ `.meta`) | the app's FBX (145 KB) and its ModelImporter `.meta` (`fileIdsGeneration: 2`), as the app wrote them; Unity left every `.meta` of the package unchanged |
| `.../Textures/*.png` (+ `.meta`) | the app's textures (64 px) and TextureImporter `.meta` files |
| `.../Materials/Body.mat` | Poiyomi Toon, rendering preset Cutout (`_Mode` 1 with the preset's render queue, tag and blend values), textures in `_MainTex` (tiling 2 x 1), `_BumpMap`, `_OutlineMask`, `_EmissionMap`; `_Color`, `_BumpScale`, `_Cull` 0 (double-sided), `_Cutoff` 0.3, outlines and emission on (`_EMISSION` keyword) |
| `.../Materials/Hat.mat`, `Glasses.mat` | Poiyomi defaults (Opaque), and Fade (`_Mode` 2) with a transparent `_Color` |
| `.../AvipackReference.prefab` | the base prefab: a prefab variant of the FBX (generation 2 ids). Avatar Descriptor (visemes, eyelid blendshapes, eye look, view position) and two VRCFury components (toggle `Clothes/Hat`: Hat on + blendshape Smile; slider `Face/Cheeks`) on the root; PhysBone on Tail (ignores Tail.002, non-default values, a pull curve, colliders); sphere collider on Hips, capsule on UpperLeg.L; materials per renderer; Hat off |
| `.../AvipackReference Variant.prefab` | variant of the base: PhysBone `pull` override, Hat on with another material, a blendshape weight, and Glasses removed (`m_RemovedGameObjects`) |
| `.../Gen1/AvipackReference.fbx.meta` | the same FBX (binary left out, same bytes as above) with `fileIdsGeneration: 1` and the name table holding Unity's generation 1 ids: the recipe for 019 |
| `.../Gen1/AvipackReferenceGen1.prefab`, `... Variant.prefab` | the same avatar on that model: the prefab references the FBX's objects by the table's ids, and the reader resolves every bone and renderer |
| `.../NameTable/<case>/AvipackReference.fbx.meta` | FBX copies (binaries left out) for the name table test: `Gen2Table` (generation 2 + a table: only Meshes use it), `Gen1Table` (generation 1 + a table with arbitrary ids: all used but the root), `Gen1` (generation 1, no table: every id follows `xxHash64("Type:<class>-><name><n>")`) |
| `Packages/<id>/package.json` | the dependency versions, as the reader finds them |
| `Packages/.../*.dll.meta`, `VRCFury.cs.meta` | the script files the components' `m_Script` references point at |
| `Packages/com.poiyomi.toon/.../Poiyomi Toon.shader` | a **stub**: only the shipped shader's name line (the real one is 85 000 lines); its `.meta` is the real one (default and non-modifiable textures) |
| `Packages/com.poiyomi.toon/_PoiyomiShaders/Textures/**.meta` | the shader's default textures the materials reference |
| `ProjectSettings/ProjectVersion.txt` | the editor version |
| `performance.json` | the VRChat SDK's Avatar Performance stats and ratings of the four prefabs, with their renderers and textures (`test/unity2022/performance_check.py`, task 020; `tests/performance_reference.rs`) |
| `reference.json` | the builder's report: every object of the FBX with its file id (both generations), GlobalObjectIds of the prefabs' objects, the name table and minimal material checks, the id rules checked by the runner (`gen1FileIdRule`, `gen1TableUsed`, `meshFileIdRule`), the hash search |

## script GUIDs and file ids
| Component | `m_Script` |
| --- | --- |
| `VRCAvatarDescriptor` | `{fileID: 542108242, guid: 67cc4cb7839cd3741b63733d5adf0442, type: 3}` (`VRCSDK3A.dll`) |
| `VRCPhysBone` | `{fileID: 1661641543, guid: 2a2c05204084d904aa4945ccff20d8e5, type: 3}` (`VRC.SDK3.Dynamics.PhysBone.dll`) |
| `VRCPhysBoneCollider` | `{fileID: -1631200402, guid: 2a2c05204084d904aa4945ccff20d8e5, type: 3}` |
| VRCFury | `{fileID: 11500000, guid: d9e94e501a2d4c95bff3d5601013d923, type: 3}` (`VRCFury.cs`) |
| Poiyomi Toon shader | `{fileID: 4800000, guid: e9f30272e2d12c945851329f504df73d, type: 3}` |

The DLL file ids are MD4-based (`unity::fileid::dll_script_file_id`); the model file ids and the prefab stand-in
rule are in doc/unity_formats.md (file ids).

Files that a real project would not have: `.meta` files without their asset (the FBX copies), the shader stub.
