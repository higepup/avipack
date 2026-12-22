# unity import checks
Dev testing only (testing.md): import a generated `.unitypackage` into a Unity test project and get a JSON report of
what Unity made of it. Unity 2022.3 (task 028) and Unity 6 (task 027) through the same batchmode workflow; both
produce the same report, written by the same editor script.

## files
| File | What |
| --- | --- |
| `test/unity/Editor/AvipackCheck.cs` | editor script that writes the report (shared by 027 and 028); copied into the test project's `Assets/AvipackCheck/Editor/` |
| `test/unity/make_humanoid.py` | Blender script (GPL, like `scripts/blender`): a small humanoid test avatar |
| `crates/core/examples/unity_test_package.rs` | builds the test package with the app's own code: Blender derive + export (005/006), texture ingest / assignment / repacking (011-013), Poiyomi materials (018), `.meta` writers (017), package writer (016) |
| `crates/core/examples/unity_project_read.rs` | runs the Unity project reader (015) on a folder and prints the result |
| `test/unity2022/import_check.py` | the workflow for both editors: copy the project, import in batchmode, report, checks |
| `crates/core/tests/unity2022_import.rs` | the workflow as opt-in tests: `AVIPACK_UNITY2022_PROJECT` (2022.3), `AVIPACK_UNITY6_PROJECT` (Unity 6) |
| `test/unity2022/performance_check.py`, `test/unity2022/Editor/AvipackPerformance.cs` | the VRChat SDK's Avatar Performance stats of the reference avatar (task 020), the fixture `performance.json` the rank estimate is tested against |
| `test/unity2022/reference_build.py`, `test/unity2022/Editor/AvipackReference.cs` | the reference avatar (task 036): Unity builds the prefabs, materials and components 018 / 019 copy their formats from, written as fixtures to `crates/core/tests/fixtures/unity2022-reference` |

## unity 2022.3 (batchmode)
```
cargo run -p avipack-core --example unity_test_package -- <out> [--variant 1|2]
python test/unity2022/import_check.py --project <test project> --package <out>/avipack-test-v1.unitypackage --expected <out>/avipack-test-v1.expected.json --report v1.json
```
- the test project is **only read**: it is copied to `<temp>/avipack-unity2022/<project name>` (without `Temp/`,
  `Logs/`, `UserSettings/` and the editor's lock files `EditorInstance.json`, `*DB-lock`, `ilpp.pid`; `Library/` is
  copied, so the first import doesn't rebuild everything), and Unity runs on the copy. The project may stay open in
  the editor. Never point batchmode at the project itself (the script refuses a copy inside or around it)
- `Library/` is copied only when no file in it changed for `--quiet` seconds (default 120): the editor may still be
  importing or compiling, and a copy taken mid-write can be inconsistent. `--no-library` copies without it and the
  batchmode run rebuilds it in the copy (slower, safe at any time). Robocopy with `/MIR` (`--sync`) only reads the
  project; nothing there is locked or written
- a copy made earlier is reused; `--sync` mirrors the project into it again (earlier imports are gone), `--clean`
  only deletes the report root (`Assets/Avipack`) from the copy first
- Unity: `-batchmode -nographics -projectPath <copy> -executeMethod AvipackCheck.Report.Run -avipackPackage <pkg>
  -avipackReport <json> -avipackRoot <root> -logFile <log>`, no `-quit`. The check script imports the package
  itself (`AssetDatabase.ImportPackage(path, false)`), waits on the editor loop for `importPackageCompleted`, writes
  the report and exits the editor. Found in 2022.3.22: Unity's own `-importPackage` together with `-executeMethod`
  and `-quit` imports nothing (no error, the method ran on the project without the package), and
  `ImportPackage` only queues the import even when not interactive, so `-quit` would end Unity before it runs. The editor is the project's version from Unity
  Hub's folder, `--unity` or `AVIPACK_UNITY_2022`. Run files land in `<temp>/avipack-unity2022/runs/`
- `--expected` (written next to the package by the example) checks the import (also each material: shader found and supported, render queue, `RenderType`, the app's keywords, textures by GUID, and every float it wrote against the material's value in Unity); `--previous <earlier report>` checks
  a reimport into the same copy (same paths and GUIDs, contents replaced). Exit code 1 when a check failed, 2 when
  the run failed
- texture compression (task 129): the example's textures use Auto, and a few High quality / Small (its
  `compressionPerTexture`); `expected.json` gives each texture's Standalone format (`standalone.format`, Unity's
  `TextureImporterFormat` name: DXT1, DXT5, BC4, BC5, BC7, DXT1Crunched, DXT5Crunched), and the check compares the
  override and, on a Standalone build target, the format the texture was imported with (`texture.format`)
- reimport check: build `--variant 2` (same paths, other text and pixels) and import it after variant 1 with
  `--previous v1.json`
- prefabs (task 019): the example's avatar has visemes, a UV-discard toggle, a slider, two mesh toggles, a PhysBone
  with a collider, a decimated copy of Body and a variant `Light`; `expected.json` lists per prefab what Unity must
  show (`prefab_expectation` in the example: objects and their active state, removed objects, blendshape weights,
  materials, components with serialized values), written from the config's meaning, not from the writer
- `--build` also runs the upload's preprocessing on a copy of every avatar prefab (`-avipackBuild`: the SDK's
  `VRCBuildPipelineCallbacks.OnPreprocessAvatar`, which runs VRCFury's build, Thry and the SDK's own callbacks, as
  VRCFury's "Build an Editor Test Copy" does) and checks it: no errors (batchmode's "No graphic device" and a cancelled
  Thry dialog aside), every toggle in VRCFury's menu, an FX controller, no VRCFury component left (but its
  `VRCFuryTest` mark). It changes the copy only (VRCFury's generated assets)

## takeovers (task 128)
```
cargo run -p avipack-core --example unity_test_package -- <out> --takeover
python test/unity2022/import_check.py --project <test project> --package <out>/avipack-test-v1.unitypackage --expected <out>/avipack-test-v1.expected.json --report takeover.json --clean --build
```
- `--takeover` adds a takeover `Bikini` (Hat forced on, Smile at 1, the Tail mesh hidden): `expected.json` wants its
  VRCFury component on `Toggles/Takeovers/Bikini` with `hasExitTime` on, one more VRCFury component per prefab
- after the run, VRCFury's build of the copy is in `<copy>/Packages/com.vrcfury.temp/Builds/<avatar>/`: `VRCFury
  FX.controller` (the layers: the takeover's last but the optimizer's) and `_ work_log.txt` ("Write Defaults
  Report", "LayerToTree Optimizer": the takeover not optimized, the toggles sharing its properties not either). The
  report's `builds[].animationLayers` lists the FX layers too
- found 2026-12-21 (2022.3.22, VRCFury 1.1526.0): FX `[Defaults, Clothes/Hat, No tail, Face/Smile, Bikini,
  LayerToTreeService]` in the Base, `Bikini` after the toggles in the Light variant too; Write Defaults off; Hat,
  No tail and Smile "Shares animations with other layers: Bikini" (so the clip's `/Hat`, `/Tail_mesh`,
  `/Body` paths resolved to the toggles' properties), Bikini "Contains a transition using exit time", Blink
  optimized. 203/210 checks passed: the 7 failures were the test copy's own (the VRChat SDK's scripts did not
  compile there, `UnityEngine.UI` missing, and with them Poiyomi's shader), not the package's; a `--sync` of the
  copy should clear them
- by hand, in Unity's play mode with the avatar (Gesture Manager or Av3Emulator) or in VRChat: Hat off, Bikini on:
  the Hat shows, Smile at 100, the tail hidden; Bikini off: all back; Hat on and Bikini on, then Hat off: the Hat
  still shows until Bikini is off. Not done yet

## several exclusive groups (task 148): checked by hand
Not done yet. In Unity's play mode with the avatar (Gesture Manager or Av3Emulator) or in VRChat:
1. a project with four toggles that each show a mesh: Shirt (group `Tops`), Pants (`Bottoms`), Dress (`Tops`, `Bottoms`),
   Shoes (`Shoes`). Import the package: Dress's VRCFury toggle shows Exclusive Tags `Tops, Bottoms`
2. Shirt and Pants on: both show. Dress on: both go off, in the menu too. Shirt on: Dress goes off, Pants stays off
3. Dress on again: on with one press, Shirt off; Dress off: nothing comes back
4. Dress on, Pants on, Dress on: on with one press, Pants off
5. Shoes changes none of the others, and none of them changes Shoes
6. two of a group set to start on in an older project: the avatar loads with the one the app's list ticks

## Quest variant (2022.3, Android, batchmode)
Task 032:
```
cargo run -p avipack-core --example unity_test_package -- <out> --quest
python test/unity2022/import_check.py --project <test project> --copy <temp>/avipack-unity2022/maker_test_android --android --build --package <out>/avipack-test-v1.unitypackage --expected <out>/avipack-test-v1.expected.json --report android.json
```
- `--quest` adds a variant `Quest` (the same removals as `Light`, `quest` on) to the example's avatar: the Quest
  materials (`Materials/Quest/*.mat`) are in `expected.json` with their shader, keywords, every `Int` / `Float` they
  set and their textures; the textures carry an `android` expectation (override on, max size, `ASTC_6x6`); the
  Quest prefab expects the Quest materials on `Body_Light` and `Hat`, the Blink toggle without the tile discard
  property, and `mobile: true`
- `--android` adds `-buildTarget Android` to Unity's arguments: the copy is opened (and on the first run fully
  reimported) for Android. Use its own `--copy`, so the PC copy keeps its Standalone target. The report has the
  active `buildTarget` and each texture's `android` platform settings; on Android the check also wants every
  package texture imported as ASTC 6x6 within the Android max size, and with `--build` every renderer of the Quest
  prefab's built copy to use only `VRChat/Mobile/` shaders
- needs Unity's Android Build Support module for the editor (Unity Hub)
- with `--build` on Android the SDK's build shows "Invalid Mobile Materials" for prefabs with PC shaders (the Base,
  `Light`): batchmode cancels the dialog, so it is not a failure there; for a Quest prefab (`mobile`) it is a
  failed check
- found in 2022.3.22 (2026-12-01): the first run on a fresh copy took ~4.5 min (copy 141 s, Unity 113 s), later
  runs ~15 s; 285/285 checks pass. Every package texture imports as `ASTC_RGB_6x6` with the override (the loose
  `Body_Mask.png`, which no material uses and so has no override, too: the project's Android default is ASTC). The
  Toon Standard `Int` properties (`_Culling`, the map channels) are read from `m_Floats` only: the first run wrote
  them in `m_Ints` and Unity kept the defaults

## reference avatar (2022.3, batchmode)
```
cargo run -p avipack-core --example unity_test_package -- <out> --reference
python test/unity2022/reference_build.py --project <test project> --package <out>/avipack-reference.unitypackage
```
- the same copy and copy rules as the import check (`--copy`, `--sync`, `--no-library`, `--quiet`); in the copy
  `Assets/Avipack` is replaced by the package's files (extracted, so Unity imports them on start), plus a
  generation 1 copy of the FBX with the app's name table and a hand-written minimal material
- Unity runs `AvipackReference.Builder.Run` with `-quit` (no package import, so `-quit` is fine): materials, the base
  prefab (variant of the FBX with descriptor, PhysBone, colliders, VRCFury toggle and slider) and its variant (overrides,
  a removed GameObject), the same on the generation 1 FBX, and the file id checks. ~15-50 s on a copy with `Library/`
- the fixtures folder is rewritten: `Assets/Avipack/**` (FBX copies and the minimal material left out), the `.meta`
  of every script / DLL / shader / texture the prefabs and materials reference, a stub of the Poiyomi shader (name
  line only), the dependencies' `package.json`, `ProjectVersion.txt`, and `reference.json` (Unity's report plus the
  runner's hash search and id-rule checks). Unity picks new random object ids and material GUIDs on every run, so
  a rebuild changes most lines of the fixtures; the tests don't depend on them
- what was found: doc/unity_formats.md

## performance stats (2022.3, batchmode)
```
python test/unity2022/performance_check.py [--copy <project copy>]
```
- runs on the copy `reference_build.py` left (default `<temp>/avipack-unity2022/maker_test`, needs the reference
  avatar in it), installs `AvipackPerformance.cs` there and runs `AvipackPerformance.Stats.Run` with `-quit` (~20 s)
- per prefab (base and variant, generation 2 and 1): the SDK's `AvatarPerformance.CalculatePerformanceStats` (PC)
  with every field of `AvatarPerformanceStats` and the rating of every category, found by reflection like the
  reference builder; plus the renderers (type, active, triangles, material slots, bones) and the textures
  (size, format, mipmaps, `Profiler.GetRuntimeMemorySizeLong`) the estimate is built from
- writes `crates/core/tests/fixtures/unity2022-reference/performance.json`; rerun it after rebuilding the
  reference avatar, or when the SDK or Poiyomi version changes (then also update
  `performance::POIYOMI_DEFAULT_TEXTURE_BYTES`, doc/generation/build.md, performance rank)

## unity 6 (batchmode)
Task 027: the same script and report, with `--unity-version`:
```
python test/unity2022/import_check.py --project <test project> --unity-version 6 --report open.json
python test/unity2022/import_check.py --project <test project> --unity-version 6 --package <out>/avipack-test-v1.unitypackage --expected <out>/avipack-test-v1.expected.json --report v1.json --clean
```
- `--unity-version` is a version or its start (`6000.0.85f2`, `6000`, `6` for any Unity 6, `2022.3`); the newest
  matching editor in Unity Hub's folder is used, or `AVIPACK_UNITY_6` / `--unity`. Without it the editor is the
  project's version, as before
- the copy is `<temp>/avipack-unity6/<project name>`, apart from the 2022.3 one, and is kept: it is upgraded once
  and later runs reuse it. The test project may be a 2022.3 project (the Creator Companion creates every VRChat
  project as 2022.3, and the user's `maker_test_6` was never opened): its `Library/` is never copied for another
  editor line (Unity 6 rebuilds it, and leaving it out of the robocopy also keeps the copy's own on `--sync`)
- the upgrade needs no prompt in batchmode: opening a 2022.3 project in Unity 6 with `-batchmode` upgrades it
  (`ProjectVersion.txt` becomes `6000.0.85f2`, the Package Manager moves the Unity packages to Unity 6's versions:
  `com.unity.ugui` 2.0.0 with TextMeshPro inside it, `com.unity.textmeshpro` removed, test-framework, timeline, the
  IDE packages). `-accept-apiupdate` is added whenever the copy's `ProjectVersion.txt` is not the editor's
  version (`unity_args`): without it the API updater does not run in batchmode. In the run it checked the 18
  precompiled SDK DLLs and updated none. A `--sync` puts the 2022.3 `ProjectVersion.txt` / `manifest.json` back,
  and the next run upgrades again (with its `Library/` kept)
- without `--package` the run only opens the copy (upgrade, compile) and writes the report with the
  `dependencies` block: the compile check
- the runner fields name the editor (`editorVersion`), the copy's `ProjectVersion.txt` before and after the run
  (`projectVersion`) and the compiler errors in the log (`compileErrors`); two checks always run: the copy is a
  project of the editor's version, and no script failed to compile
- found in 6000.0.85f2: on the copy's first runs the VRChat SDK's `EnvConfig` does its one-time setup (quality
  settings, scripting define symbols) on the editor loop, which recompiles the scripts and reloads the domain in
  the middle of the package import. A reload drops every callback and static field, so with no `-quit` Unity sat
  idle forever. The check script keeps `Run`'s import in `SessionState` and picks it up after a reload
  (`[InitializeOnLoad]`): it waits for `importPackageCompleted` again, or, since that may have fired before the
  reload, for the package's files to be in the project with its GUIDs and bytes while the editor is idle
- the reference avatar and its performance stats (task 015) run on the same Unity 6 copy:
  ```
  python test/unity2022/reference_build.py --project <test project> --unity-version 6 --package <out>/avipack-reference.unitypackage
  python test/unity2022/performance_check.py --unity-version 6
  ```
  `reference_build.py` takes the same `--unity-version` (editor and copy picked as above, `-accept-apiupdate` when
  the copy is older) and writes a small fixture to `crates/core/tests/fixtures/unity6-reference` (any line but 2022:
  the generation 1 avatar, materials and `.meta` files, no binaries; its README is kept); `performance_check.py
  --unity-version 6` uses `<temp>/avipack-unity6/maker_test_6` and writes that folder's `performance.json`. ~10-20 s
  each on the upgraded copy
- VRCFury adds `Packages/com.vrcfury.temp` to the copy at runtime (its own temp package); it is outside the root,
  so the report doesn't list it

## report
JSON, `formatVersion` 1. Paths are project paths (`Assets/...`), GUIDs 32 hex digits, fileIDs numbers.

| Field | Content |
| --- | --- |
| `formatVersion`, `unityVersion`, `buildTarget`, `root` | report version, `Application.unityVersion`, the active build target (`StandaloneWindows64`, `Android`), the folder the report covers |
| `assets[]` | every asset and folder under `root`: `path`, `guid`, `folder`, `type` (main asset type), `importer`, `md5` of the file |
| `duplicates[]` | paths Unity renamed because the name was taken (`Body 1.png` next to `Body.png`): a reimport that didn't overwrite in place |
| `models[]` | per ModelImporter asset: `path`, `guid`; `importer` (animationType, avatarSetup, humanBones, skeletonBones, importBlendShapes, importBlendShapeNormals, materialImportMode, globalScale, useFileScale, fileScale, useFileUnits, bakeAxisConversion, isReadable, importAnimation, importCameras, importLights); `human[]` (`human`, `bone`) as the importer holds it; `avatar` (`name`, `fileId`, `isValid`, `isHuman`, `human[]`, `skeletonBones`) or null; `rootFileId` (the root GameObject); `prefabFileId` (what a prefab variant of the model writes in `m_SourcePrefab`, from a temporary variant that is deleted again); `subAssets[]` (`name`, `type`, `fileId`); `meshes[]` (`name`, `vertices`, `triangles`, `subMeshes`, `blendShapes[]`, `bounds`); `hierarchy` |
| `textures[]` | per TextureImporter asset: `path`, `guid`; `importer` (textureType, sRGB, maxTextureSize, mipmapEnabled, streamingMipmaps, alphaSource, alphaIsTransparency, isReadable, textureCompression, crunchedCompression, compressionQuality, wrapMode, filterMode, npotScale, `defaultPlatform`, `android` (the Android platform settings: maxTextureSize, format, overridden), `standalone` (the Standalone platform settings: maxTextureSize, format, crunchedCompression, overridden; task 129)); `texture` (width, height, format, graphicsFormat, mipmapCount) as imported |
| `materials[]` | `path`, `guid`, `shader` name, `shaderSupported`, `shaderMissing`, `keywords[]`, `textures` (property -> `path`, `guid`) |
| `prefabs[]` | `path`, `guid`, `missingScripts`, `assetType` (`Variant` for a prefab variant), `source` (the asset it is a variant of), `hierarchy` |
| `hierarchy` | flat list in depth-first order: `path` (names joined by `/`), `active`, local `position` / `rotation` (Euler) / `scale`, `components[]` (`type` full name or null when the script is missing, `missing`; renderers: `materials[]`, `enabled`, skinned: `mesh`, `bones`, `rootBone`, `blendShapeWeights` (name -> weight); script components: `properties` (every serialized property path -> value, managed references included; a reference to an object of the prefab is `<path below the root>|<type>`, to an asset its path); Animator: `avatar`, `isHuman`; other behaviours: `enabled`) |
| `textAssets[]` | `path`, `guid`, `text` |
| `builds[]` | with `--build`: per avatar prefab `path`, `ok` (what the preprocessing returned), `errors[]` (errors logged meanwhile), `menu` (VRCFury's expressions menu: `name`, `type`, `parameter`, `subMenu`), `parameters[]` (`name`, `valueType`, `saved`, `defaultValue`), `animationLayers[]` (`type`, `isDefault`, the controller's `layers`), `renderers[]` (`path`, `active`, `shaders`), `remaining` (the script components left on the built copy) |
| `missingScripts` | missing scripts in all prefabs under `root` |
| `checkLog[]` | warnings and errors Unity logged while the report was made (`type`, `message`) |
| `dependencies` | what Unity loaded of the VRChat SDK, VRCFury and Poiyomi: `assemblies[]` (`name`, `version`), `types` (key type -> its assembly, null when missing), `shaders` (Poiyomi Toon: `supported`, `hasErrors`, `path`) |
| `runner` | written by the workflow: `workflow` (`unity2022-batchmode` / `unity6-batchmode`), `unity`, `editorVersion`, `projectCopy`, `projectVersion` (`before` / `after` the run), `package` (null for an open only), `exitCode`, `logFile`, `compileErrors[]` |
| `importLog[]` | lines of Unity's log about the import (errors, warnings, the root, the package name) |
| `metaChanges[]` | per package asset whose `.meta` in the project differs from the package's: `path`, `guid`, `diff` (unified diff lines, package -> project) or `missing` |
| `checks[]` | always: the copy is a project of the editor's version, scripts compile; with `--expected` / `--previous` also the import checks: `check`, `ok`, `detail` |

## results
See the task files (015, 016, 017, 028) and doc/app_control.md for what the checks found.
