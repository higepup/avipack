# history: shell (UI)
What the UI once had and replaced; not read by default. The current state is in [ui/shell.md](../ui/shell.md).

## the project file (task 085; replaced by the project folder in task 125: these items are gone)
Asked for by the user: the avatar's settings should be findable, and keepable in their own project folder (git) or
sendable (doc/storage.md, project file).
- **project menu**: "Save project file…" (a save dialog starting in the model's folder, named
  `<project>.avipack.json`; once saved, "Save project file as…" starting at the file), then while the project is kept
  in a file "Show project file" (the file's name as the note; opens its folder) and "Stop saving the project file",
  and always "Show <app>'s files for this project" (opens `projects/<id>/` in the app folders). The menu's hover
  says so
- **start screen**: "Open project file…" under the cards; dropping a project file anywhere on the window does the
  same (it never becomes an input)
- **messages**: a project file that is gone, can't be read (not written until fixed), can't be opened, or names
  inputs that are not on this computer shows in the status line (the missing inputs are also marked on the Inputs
  tab as before)
- the Delete dialog says the project file stays, when there is one

