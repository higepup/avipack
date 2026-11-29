# unity import checks
Dev testing only (testing.md): import a generated `.unitypackage` into a Unity test project and get a JSON report of
what Unity made of it. Unity 2022.3 through batchmode (task 028), Unity 6 through MCP (task 027); both produce the
same report, written by the same editor script.

## files
| File | What |
| --- | --- |
| `test/unity/Editor/AvipackCheck.cs` | editor script that writes the report (shared by 027 and 028); copied into the test project's `Assets/AvipackCheck/Editor/` |
| `test/unity/make_humanoid.py` | Blender script (GPL, like `scripts/blender`): a small humanoid test avatar |
| `crates/core/examples/unity_test_package.rs` | builds the test package with the app's own code: Blender derive + export (005/006), `.meta` writers (017), package writer (016) |
| `crates/core/examples/unity_project_read.rs` | runs the Unity project reader (015) on a folder and prints the result |
| `test/unity2022/import_check.py` | the 2022.3 workflow: copy the project, import in batchmode, report, checks |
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
- `--expected` (written next to the package by the example) checks the import; `--previous <earlier report>` checks
  a reimport into the same copy (same paths and GUIDs, contents replaced). Exit code 1 when a check failed, 2 when
  the run failed
- reimport check: build `--variant 2` (same paths, other text and pixels) and import it after variant 1 with
  `--previous v1.json`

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

## unity 6 (MCP)
Task 027. The same editor script: copy `test/unity/Editor/AvipackCheck.cs` into the project, import the package
through MCP, then call `AvipackCheck.Report.Write("Assets/Avipack", "<report.json>")`. The runner-only fields below
(`runner`, `importLog`, `metaChanges`, `checks`) are filled by the MCP flow as far as it can.

## report
JSON, `formatVersion` 1. Paths are project paths (`Assets/...`), GUIDs 32 hex digits, fileIDs numbers.

| Field | Content |
| --- | --- |
| `formatVersion`, `unityVersion`, `root` | report version, `Application.unityVersion`, the folder the report covers |
| `assets[]` | every asset and folder under `root`: `path`, `guid`, `folder`, `type` (main asset type), `importer`, `md5` of the file |
| `duplicates[]` | paths Unity renamed because the name was taken (`Body 1.png` next to `Body.png`): a reimport that didn't overwrite in place |
| `models[]` | per ModelImporter asset: `path`, `guid`; `importer` (animationType, avatarSetup, humanBones, skeletonBones, importBlendShapes, importBlendShapeNormals, materialImportMode, globalScale, useFileScale, fileScale, useFileUnits, bakeAxisConversion, isReadable, importAnimation, importCameras, importLights); `human[]` (`human`, `bone`) as the importer holds it; `avatar` (`name`, `fileId`, `isValid`, `isHuman`, `human[]`, `skeletonBones`) or null; `rootFileId` (the root GameObject); `prefabFileId` (what a prefab variant of the model writes in `m_SourcePrefab`, from a temporary variant that is deleted again); `subAssets[]` (`name`, `type`, `fileId`); `meshes[]` (`name`, `vertices`, `triangles`, `subMeshes`, `blendShapes[]`, `bounds`); `hierarchy` |
| `textures[]` | per TextureImporter asset: `path`, `guid`; `importer` (textureType, sRGB, maxTextureSize, mipmapEnabled, streamingMipmaps, alphaSource, alphaIsTransparency, isReadable, textureCompression, crunchedCompression, compressionQuality, wrapMode, filterMode, npotScale, `defaultPlatform`); `texture` (width, height, format, graphicsFormat, mipmapCount) as imported |
| `materials[]` | `path`, `guid`, `shader` name, `shaderSupported`, `shaderMissing`, `keywords[]`, `textures` (property -> `path`, `guid`) |
| `prefabs[]` | `path`, `guid`, `missingScripts`, `hierarchy` |
| `hierarchy` | flat list in depth-first order: `path` (names joined by `/`), `active`, local `position` / `rotation` (Euler) / `scale`, `components[]` (`type` full name or null when the script is missing, `missing`; renderers: `materials[]`, `enabled`, skinned: `mesh`, `bones`, `rootBone`; Animator: `avatar`, `isHuman`; other behaviours: `enabled`) |
| `textAssets[]` | `path`, `guid`, `text` |
| `missingScripts` | missing scripts in all prefabs under `root` |
| `checkLog[]` | warnings and errors Unity logged while the report was made (`type`, `message`) |
| `runner` | written by the workflow: `workflow` (`unity2022-batchmode` / `unity6-mcp`), `unity`, `projectCopy`, `package`, `exitCode`, `logFile` |
| `importLog[]` | lines of Unity's log about the import (errors, warnings, the root, the package name) |
| `metaChanges[]` | per package asset whose `.meta` in the project differs from the package's: `path`, `guid`, `diff` (unified diff lines, package -> project) or `missing` |
| `checks[]` | with `--expected` / `--previous`: `check`, `ok`, `detail` |

## results
See the task files (015, 016, 017, 028) and doc/app_control.md for what the checks found.
