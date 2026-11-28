# 016 unitypackage writer and GUIDs
status: todo
depends: 001

## goal
Write valid `.unitypackage` files with stable GUIDs.

## scope
- in: package format (gzip tar, `<guid>/asset`, `asset.meta`, `pathname`), GUID derivation (fixed namespace + avatar + path, or reused from the Unity project), folder `Assets/<display name>/<avatar>`
- out: the assets' content

## done when
- a package with a texture and a text asset imports in Unity 2022.3 and 6; reimporting overwrites in place

## spec
- doc/app_control.md: Unity row
- doc/distribution.md: naming (GUIDs never derived from the name)
