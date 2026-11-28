# 016 unitypackage writer and GUIDs
status: in progress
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

## progress
- done: `avipack_core::unity` writes the package (format, GUIDs, folders, project GUID reuse) and reads it back; unit tests cover the tar layout, read-back, stable GUIDs (pinned values) and path checks. Decisions in doc/app_control.md (unitypackage format and GUIDs)
- open: the Unity import check (2022.3 and 6, import + reimport overwrites in place) needs the test projects (tasks 027 / 028); set `done` after it passes
