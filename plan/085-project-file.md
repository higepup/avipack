# 085 The project file: keep a project in a folder of your own, open one someone sent
status: done
depends: 002, 024

## goal
The avatar's settings can be found and kept where the user wants them: in their own project folder under git, or as a
file sent to someone, who opens it in the app. Asked for by the user.

## scope
- in: one project file (`<name>.avipack.json`) with the name, the inputs (relative to the file where they are in its
  folder) and the config; written on every change once saved; read again when the project opens (a pull, a hand edit)
- in: project menu: Save project file… / Save as…, Show project file, Stop saving the project file, Show the app's
  files for this project; start screen: Open project file…; a dropped project file opens its project
- in: a gone or broken file, a file that is not a project file and inputs not on this computer are reported, never a
  crash; a broken file is not overwritten
- out: derived data, hashes, caches and the output folder in the file (machine-local, stay in the app folders)
- out: input paths outside the file's folder made relative (`..`); they stay absolute
- out: picking up changes to the file while the project is open (it is read when the project opens)

## done when
- core tests: relative / absolute paths, writing follows every change, changes read back keeping hashes, a broken
  file is not overwritten, a missing file is reported, opening a sent file makes one project once, delete keeps it
- UI tests: save from the project menu, the file follows a change, is read again on open, stop saving; open a sent
  file from the start screen with a missing input reported; drop it again opens the same project; a non-project
  file is refused
- doc/storage.md, doc/ui.md, doc/architecture.md, doc/specification.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/storage.md: project file, rules
- doc/ui.md: built (task 085)
