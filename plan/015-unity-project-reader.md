# 015 unity project reader
status: todo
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
