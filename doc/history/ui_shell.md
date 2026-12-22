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

## previews under the content on a narrow page (tasks 049, 050, 062, 081; replaced by task 137)
- the preview was a column on the right (40 %, 320-1200 points) only while the content kept 760 points; on a narrower
  page it went under the table at 240 x 260 points, and the whole page scrolled, the preview with it. Now it is always
  on the right and only the content scrolls ([ui/shell.md](../ui/shell.md), pages with a preview)

## the previews' size (task 137; replaced by task 151)
- the preview was 40 % of the page's width, up to 1200 points, and gave way to the content until that had 1010 points,
  down to 30 % of the page and 280 points; it could not be resized

## the setup list's collapse button and "Platforms" (tasks 091, 142; replaced by task 155)
- a button at the list's top left (a window with a side list and an arrow; "Show only the icons" / "Show the names")
  switched between the names, 226 points wide, and the icons. Now the list's edge is dragged
- a name too long for the list went on a second line
- Resonite's pages were indented under an entry "Resonite" (a globe) in a group "Platforms"; the entry opened the first
  page and had the sum of the pages' badges. Now the group is called Resonite and holds the pages
