# 015 unity project reader
status: in progress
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
