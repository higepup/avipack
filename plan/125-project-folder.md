# 125 Projects in a folder next to the model, or a folder you pick
status: todo
depends: 085

## goal
A project lives in a folder of its own, by default next to the main model (`<model folder>/<project name>.avipack/`),
so the whole project can be sent or kept under git with the model. A user who wants it elsewhere picks a folder.
Replaces the single project file of task 085. Asked for by the user (2026-12-20); other tools compared first
(Godot, Unity, Blender, Kdenlive, Photoshop, Resolve, VS Code, VRChat Creator Companion: storage.md, project folder).

## scope
- in: the project folder (`<name>.avipack`, ending from the identity) with `project.json`, `avatar.json`,
  `inputs.json`, `derived.json`; a new project is made when the main model is picked, in its folder by default
- in: location: "next to the model" (default) or "elsewhere" (a folder the user picks); switching moves the folder
  (after asking) and keeps working; a rename renames the folder
- in: input paths decided per path: relative to the project folder when the input sits in the folder that holds the
  project folder (or below), else absolute; both forms stored, the relative one tried first; an input found by
  neither is offered to be located again, matched by its content hash
- in: `derived.json` without this computer's cache paths (cache keys instead), so it can be shared; caches, previews,
  output folder, list widths and other UI state stay in the app folders by project id
- in: the project list in app data (id → folder); a folder that is gone shows as "not found" with Locate and Remove;
  "Open project…" and dropping accept a `.avipack` folder or its `project.json`; a copied folder whose id is already
  known at another existing path gets a new id
- in: folders it must not write into: a read-only model folder, a texture folder input, inside a Unity project
  (Unity would import it): ask for another folder, suggesting the Unity project's parent
- in: old projects (app folders, task 085 file): when one opens, offer to move it next to its model or to a folder
  the user picks; until then it keeps working where it is; an old `.avipack.json` opens and becomes a folder
- in: files written only when they change, stable key order, atomic writes; nothing machine-specific in the folder
- in: the spec rule and storage.md rewritten; doc/ui.md for the new menu items and messages
- out: an "Export project archive…" zip with outside inputs (later task); cloud sync; several models' folders

## done when
- core tests: a new project lands next to the model; relative and absolute paths written and read back; the folder
  moved with the model still opens (relative), moved alone still opens (absolute fallback); an unfound input is
  located again by hash; switching location moves the folder; a Unity project's `Assets/` and a read-only folder are
  refused with a suggestion; an old app-folder project and an old `.avipack.json` move into a folder; `derived.json`
  holds no absolute cache path
- UI tests: new project from a model shows its folder; "not found" in the list with Locate; the offer to move an old
  project
- fmt, clippy, workspace tests pass

## spec
- [storage.md](../doc/storage.md) "project folder"; [specification.md](../doc/specification.md) rules
