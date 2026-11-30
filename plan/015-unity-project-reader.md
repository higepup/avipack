# 015 unity project reader
status: done
depends: 003

## goal
Read an optional Unity project folder without changing it.

## scope
- in: `.meta` GUIDs of the avatar's existing assets, installed versions of the VRChat SDK, VRCFury and Poiyomi (compared with the built-against versions), existing PhysBones and materials of this avatar (prefab/scene YAML)
- out: writing anything into the project (never)

## done when
- tested against real test projects (Unity 2022.3 and 6)
- the project folder is unchanged afterwards

## spec
- doc/app_control.md: Unity row
- doc/config.md: physbones

## notes
- implemented in `avipack_core::unity::project` and tested against the synthetic fixture `crates/core/tests/fixtures/unity-project` (read-only check included); details in doc/app_control.md, Unity project reader
- still open: the check against real Unity 2022.3 and 6 test projects (not installed yet), and with it:
    - resolving names of FBX objects with Unity's hashed file ids (`fileIdsGeneration: 2`); today only the old `.meta` name tables work
    - confirming package ids (`com.poiyomi.toon`, Poiyomi's `Assets/_PoiyomiShaders` layout), the VRChat component field names and the recorded script GUIDs
- **2022.3 checked** (task 028, `cargo run -p avipack-core --example unity_project_read -- <project>` on the real test project, Unity 2022.3.22 via VCC): SDK 3.10.6, VRCFury 1.1526.0 and Poiyomi Toon 10.0.31 found from `vpm-manifest.json` (package id `com.poiyomi.toon` confirmed), no warnings, read while the project was open. After importing the test package into a copy, `guids` lists exactly the package's GUIDs. Details in doc/app_control.md, Unity project reader
- still open: Unity 6; the test project has no avatar, so PhysBones / materials / VRChat component fields / script GUIDs are unchecked on real data; hashed FBX file ids: Unity 2022.3 keeps no name table and the ids are not a plain hash of names or paths that was tried (doc/app_control.md). Stays `in progress`
- **reference avatar checked** (task 036, Unity 2022.3.22 made the files, fixture `tests/fixtures/unity2022-reference`, test `unity2022_reference.rs`): the descriptor, PhysBone and collider are recognised by their fields and their script GUIDs / fileIDs recorded (DLL fileIDs follow the MD4 rule), the PhysBone values, ignored bones, sphere / capsule colliders with offsets, and the material of every renderer slot (Poiyomi textures, floats, colours) are read right, on a model with the app's name table (`fileIdsGeneration: 1`). Added: the root of a generation 1 model by Unity's id rule, and one `warn-unity-model-hashed-ids` per model whose generation 2 ids can't be resolved
- hashed FBX file ids: not derivable for GameObjects / Transforms / components (doc/unity_formats.md, file ids, lists what was tried), so on a user's own generation 2 model PhysBones on its bones are still left out (warning) and renderer slots have no renderer name. A possible later fallback: read the editor's imported model from `Library/` (binary, needs the artifact database), not attempted
- **Unity 6 checked** (task 027, the VCC test project upgraded to 6000.0.85f2 in a copy): editor version, SDK 3.10.6, VRCFury 1.1526.0 and Poiyomi Toon 10.0.31 found (vpm), no warnings, `guids` exactly the test package's 8 GUIDs, the copy unchanged (file listing hash before/after). Unity 6's `Library/PackageCache/<name>@<hash>` folders work. Still open: the reference avatar built and read in Unity 6 (task 036's build there, a follow-up of 027), so `in progress`
- **Unity 6 reference avatar checked** (6000.0.85f2, `reference_build.py --unity-version 6`, small fixture `tests/fixtures/unity6-reference`, test `unity6_reference.rs`): the reader reads it as the 2022.3 one; the model ids of both generations, components, script GUIDs / fileIDs, the variant removal and the SDK's performance stats are the same. Differences (quoted property paths, VRCFury's `unityVersion`, materials' `m_AllowLocking`) are in doc/unity_formats.md, Unity 6; none needs a reader change. Done
