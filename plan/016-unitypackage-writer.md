# 016 unitypackage writer and GUIDs
status: done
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
- **2022.3 checked** (task 028, test/unity2022): FBX, textures and a text file import with the package's GUIDs and paths; reimporting a package with other contents overwrites in place (same GUIDs, no duplicates). Found and fixed: with the fixed tar mtime (0) Unity didn't reimport changed files (it keeps the tar's times and compares them), so each file's mtime now comes from its bytes. Unity 6 (027) still open, so `in progress`
- **Unity 6 checked** (task 027, Unity 6000.0.85f2, the same workflow on an upgraded copy of the VCC test project): the same package imports with its GUIDs and paths (62/62 checks) and the reimport overwrites in place (65/65: same GUIDs, no duplicates, new contents, every `.meta` unchanged). Both editors pass, so `done`
