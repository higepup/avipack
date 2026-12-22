# 161 a project folder or output next to a Unity project's Assets
status: done
depends: 125

## goal
Asked for by the user (2026-12-23): a project folder next to `Assets` was refused because Unity "would import" it, but
Unity only imports what is in `Assets` and `Packages`.

## scope
- in: inside a Unity project only Unity's own folders are refused (`Assets`, `Packages`, `Library`, `Temp`, `Logs`,
  `obj`, `ProjectSettings`, `UserSettings`), for the project folder and the output folder, by one shared check
- in: the dialog names the folder and offers the Unity project's root
- out: another default output folder for a model in `Assets`; following links and junctions

## done when
- tests: allowed next to `Assets` and in other folders of the root, refused in Unity's own folders in any case; a Unity
  project input doesn't block its root, a texture folder input still does; the suggestion, also for a Unity project in
  another one; the output folder likewise; the Unity project's hash doesn't change
- a snapshot of the dialog looked at

## spec
`doc/storage.md` "project folder" (refused places) and "rules", `doc/ui/shell.md` "the project folder"
