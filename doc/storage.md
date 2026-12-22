# storage
Where the app keeps its files. The user's input files and folders are only read, never written to (see specification.md).

## folders
Resolved with the `directories` crate (`ProjectDirs`), so each OS gets its own convention.

| Kind | Windows | Linux | macOS |
| --- | --- | --- | --- |
| config | `%APPDATA%\Avipack\config` | `$XDG_CONFIG_HOME/avipack` (`~/.config/avipack`) | `~/Library/Application Support/<bundle id>` |
| data | `%APPDATA%\Avipack\data` | `$XDG_DATA_HOME/avipack` (`~/.local/share/avipack`) | `~/Library/Application Support/<bundle id>` |
| cache / temp | `%LOCALAPPDATA%\Avipack\cache` | `$XDG_CACHE_HOME/avipack` (`~/.cache/avipack`) | `~/Library/Caches/<bundle id>` |
| outputs | folder the user picks; default the model's folder (else `Documents/Avipack/<avatar>`) | same | same |

All names come from the app identity constants (see Naming in distribution.md), never hard-coded. The bundle id is `<org>.avipack`; the org part is still to decide.

## what goes where
- **config**: app settings in `settings.json` (Blender / Painter install paths, last used folders, UI state such as the side lists' widths per project and page `sideListWidths`, the setup list's width `setupNavWidth` once it was dragged (a bad value is ignored) and whether it is collapsed to its icons `setupNavCollapsed`, the previews the user resized `previewShares` (page name: share of the page's width; bad values are ignored) and the 3D previews' lens `previewLens` while it is not perspective, language).
- **data**: the project list `projects.json` (project id -> where its project folder is on this computer, and the
  name last seen, for a folder that is not found; see project folder below), and `projects/<project id>/` for the
  projects that live in the app folders: those from before task 125, and a new one until its main model is picked
  (the id is a random UUID; on macOS config and data are the same folder, hence the `projects` subfolder). A project
  folder and a folder here hold the same files:
    - `project.json` the project's id, display name and creation time (what the project list shows)
    - `avatar.json` the user's generation config (see config.md)
    - `derived.json` what was derived from the inputs (Blender, Painter, textures, Unity project)
    - `inputs.json` the input paths (absolute, and in a project folder also `relative` to it where the input can be
      reached from it, see project folder) and their BLAKE3 hashes, so unchanged inputs are not derived again; a folder input hashes every file's relative path and content. The Unity project folder is the exception: its hash covers only what the reader reads (the avatar name searched for, `ProjectVersion.txt`, and the text files under `Assets/`, `Packages/` and `Library/PackageCache/`: `.meta`, prefabs, scenes, materials, shaders, package manifests), not the rest of `Library/`, `Temp/`, `Logs/` or binary assets, so it stays cheap on a large project and doesn't change while the editor has it open
    - an additional model (task 043, generation/additional_models.md) is a record with `additionalModel: {mode, bone, offset}` (`mode`
      `armatureLinked` / `parented`, `bone` only when the user chose one, `offset` `[x, y, z]` in metres only when
      it is not zero, task 050); every other record leaves it out, so older files read unchanged. It is hashed and skipped like the model. Its records follow the model's. Changing its file (task 045) keeps
      the settings and the place in the list; the record has the new path and no hash until it is read
    - a `.blend` model's record (main or additional) has `collections: {"<name>": true | false}` when the user picked
      or left out collections (task 071, generation/model_file.md, derive), only the ones that differ from the default; left out
      when there are none, so older records read unchanged. A changed pick marks the model to be read again
    - what is skipped when unchanged: the model (no Blender run, if its material preview is still in the cache), each `.spp` (no Painter run, if its export is still in the cache), the texture files and folders as a whole (no ingest), the Unity project (no read); texture assignment always runs. Earlier results are only reused from a `derived.json` written by the same app version (`appVersion`), since a newer app may read inputs differently
    - reading one input again (task 060): the others keep their earlier record as it was, hash included, also when their file changed since; their hash is only renewed when they are read
- **project folder** (task 125): a project lives in a folder of its own, by default next to its main model. See
  project folder below. (The single project file of task 085 is only read now, see project file.)
- **cache / temp**: anything that can be rebuilt, one `<project id>/` folder per project:
    - the `.spp` copy that Painter opens (`painter/session/project/<n>/`, one folder per `.spp` in the session, with Painter's log and script runs), removed after the derive step
    - Painter's texture export, `painter/export/<stem>-<path hash>/<set>/<map>.png`, kept until the cache is cleared (an export that is gone is made again)
    - intermediate FBX files and Blender script arguments/results (JSON)
    - the material preview's wireframes (task 049, generation/material_preview.md, material preview): `preview/<hash>.wire`, one per
      model input (main and additional), named by its `inputs.json` hash, written by the derive script; kept while that
      input is unchanged, deleted after a derive once the input changed or is gone. One that is gone makes the next
      derive read the model again (the UI says so meanwhile)
    - what a generation makes there (`generate/` work folder, `export/` FBX / GLB, `textures/` repacked PNGs) is
      deleted when it finishes, also when it fails or is cancelled (`generate::clean_cache`). The Painter export
      stays: derive reuses it while the `.spp` is unchanged, and the stored texture paths point into it. The whole
      cache can be cleared from the UI
    - the live link's comparison writes nothing there since task 134 (it builds from the read data); the `link/`
      folder older versions made for its own export is deleted when the link next compares
- **cache / temp**, not per project: `update/`, where a downloaded update is unpacked before it replaces the app
  (doc/distribution.md, updates); the system temp folder when the app folders can't be found
- **outputs**: `.unitypackage`, one `.resonitepackage` per variant, and optionally the loose model files (FBX for
  Unity, GLB for Resonite) and the repacked PNG textures in `Textures/` (`avipack_core::generate::outputs` lists
  them). The folder picked per project is kept in `settings.json` (`outputDirs`, by project id); without one the
  default is used: the folder of the model input (decided 2026-12-01, at the user's request), or
  `Documents/Avipack/<avatar>` while there is no model or when the model's folder is (in) a texture folder input or
  one of Unity's own folders of the Unity project input (`Assets`, ...; see refused places), which a build must not
  change (`AppState::output_dir`). Once the user picked a folder, theirs is kept

## project folder (built, task 125; replaces the project file below)
Asked for by the user (2026-12-20): a project should start next to the model it is made from, so the whole project
can be sent or kept under git with the model; a user who wants it elsewhere picks a folder. Compared first with how
other tools do it: Godot and Unity keep a project folder with shareable settings and a separate, throwaway cache
(`.godot/`, `Library/`); Blender, Kdenlive and Photoshop decide relative or absolute per path (Photoshop keeps both);
Resolve and Premiere use absolute paths with a relink dialog and an archive export; VS Code and JetBrains keep
shareable settings beside the code and machine state elsewhere; the VRChat Creator Companion and Godot's project
manager keep the list of projects in app data and show moved ones as missing.

Decided (task 125):
- a project is a folder `<project name>.avipack` (the ending from the identity) holding `project.json`, `avatar.json`,
  `inputs.json` and `derived.json`. By default it is made next to the main model when the model is picked; the user
  can put it elsewhere (a folder they pick) and switch between the two (the folder is moved after asking)
- paths are decided per path, not by a project-wide switch: an input in the folder that holds the project folder (or
  below) is stored relative to the project folder, with `/`; others absolute; both forms are kept and the relative
  one is tried first; an input found by neither is offered to be located again, matched by its content hash
- the folder holds only what can be shared: `derived.json` stores cache keys, not this computer's cache paths. The
  caches, previews, output folder, list widths and other UI state stay in the app folders by project id
- the app folders keep the project list (id to folder); a folder that is gone shows as "not found" with Locate and
  Remove. A copied folder whose id is already known at another existing path gets a new id
- never made inside a read-only folder, a texture folder input or Unity's own folders of a Unity project (Unity would
  import it and add `.meta` files, or clear it): the app asks for another folder and suggests the Unity project's
  root, next to `Assets` (task 161; before, the whole Unity project was refused)
- old projects (in the app folders, or kept in a `.avipack.json` project file) keep working; when one opens the app
  offers to move it into a project folder next to its model or where the user picks. An old project file opens and
  becomes a folder. The single project file (below) is no longer written
- files are only written when they change, with a stable key order, atomically; the folder needs no `.gitignore`
- later: "Export project archive…", a zip with the folder and copies of inputs that are outside it

Built (task 125, `storage::project_folder`, `Storage::create_project_in` / `move_project` / `open_project_folder`):
- a new project starts in the app folders ("New avatar" has no model yet) and moves into `<name>.avipack` next to the
  main model as soon as the model is picked (dropped or added); a name that is taken gets `<name> 2.avipack`, ...
  Where it can't go there, the app asks for another folder (below) and the project keeps working in the app folders
  meanwhile. A project that already has a model is never moved without asking
- the place is not a stored switch: the project menu has "Move next to the model…" (greyed while there is no model or
  it is there already) and "Move project folder…" (a picked folder; the project folder goes inside it); both ask
  before moving. The main model changing later does not move the folder
- a rename renames the folder to `<new name>.avipack` in the same place; a name whose folder is already there is
  refused with a message (nothing renamed)
- `inputs.json` record: `relative` (only where the input is in the folder holding the project folder or below, so it
  always starts with `../`), then the record as before with its absolute `path`. Reading tries `relative` first, then
  `path`; an input found by neither keeps its absolute path and shows as missing, and writing it again keeps both
  forms it had. The absolute form is the one of the computer that last wrote the file (it is not rewritten on open,
  so opening a shared folder changes nothing)
- `derived.json`: paths under this project's cache are written as `$cache/<path>` (resolved against this computer's
  `<cache>/<project id>/`), paths in the folder holding the project folder as `$project/../<path>`, others as they
  are. When the folder was moved without its inputs, `$project/` paths that are not found are tried from the old
  place (worked out from an input found only at its absolute path). A `$cache/` key that finds nothing (cache
  cleared, a folder from another computer) marks the inputs to be read again
- inputs found by neither path: after opening, a dialog lists them with "Locate…" (pick a folder) and "Not now".
  The folder is searched (8 levels, 50 000 entries at most) for the same kind with the same content hash, files of
  the same name first, then any with the same extension; an input never read (no hash) is matched by name. Found
  ones get their new path and keep their hash; the inputs are marked to be read again (their paths in the derived
  data change)
- the project list (`projects.json`): opening a folder (Open project…, a drop) adds or updates it; a folder that is
  gone shows on the start screen as "Not found" with "Locate…" (its `project.json`, which must have the same id) and
  "Remove" (off the list, nothing deleted). A folder whose id is listed at another place that still has that
  project, or that is a project in the app folders, gets a new id (`project.json` rewritten), so a copy keeps its own
  cache and settings
- refused places (`check_placement`): in Unity's own folders of a Unity project (any folder up the tree with
  `Assets/` and `ProjectSettings/`, given as an input or not), in a texture folder given as an input, a read-only
  folder (the read-only flag, or creating the folder fails with permission denied).
  - Unity's own folders (`unity_own_folder`, task 161), directly in the root and in any case: `Assets` and `Packages`
    (imported), `Library`, `Temp`, `Logs`, `obj`, `ProjectSettings`, `UserSettings` (managed or cleared by Unity). The
    root and any other folder in it are allowed; nothing there is in the Unity project's hash
  - the dialog offers "Use <the Unity project's root>"; where that is refused itself (a texture folder input, a Unity
    project in another one's `Assets`), the nearest allowed folder above it
  - paths are compared by their text: a link or junction elsewhere that points into `Assets` is not followed
  - a Unity project input that holds the project folder is stored by its absolute path only (`..` would name whatever
    folder the project folder is moved to), so after moving both it has to be picked again
- a project folder inside an input folder (e.g. a texture folder added later around it) is left out of that folder's
  hash, so editing the project does not mark the textures changed
- an old project in the app folders that has a model offers, when it opens, "Next to the model", "Pick a folder…" or
  "Not now" ("Not now" is not asked again until the app starts again)
- an old project file (`.avipack.json`) opened or dropped becomes the project folder next to it (opened again when
  `<name>.avipack` is already there); an old app-folders project kept in that file is read from it and moved there.
  Where that folder is refused, the project stays in the app folders (and the move is offered). The file is not
  changed or deleted
- deleting a project folder deletes its four files and then the folder only when nothing else is in it; it leaves the
  project list

## project file (task 085; replaced by the project folder in task 125)
Since task 125 the project file is never written, and the menu items below ("Save project file…", "Show project
file", "Stop saving the project file", "Show <app>'s files for this project") are gone. What is left: an old
project in the app folders linked to a file (`project.json` `file`) still reads it when it opens (`sync_from_file`,
a gone or broken file is reported), and opening a `.avipack.json` makes it a project folder (project folder above).
As built in task 085:
Asked for by the user (2026-12-16): the avatar's settings should be findable and keepable where the user wants them
(their project folder under git, a file sent to someone). Decided (task 085):
- one JSON file, `<name>.avipack.json` (the ending comes from the identity: `.<identifier>.json`,
  `storage::project_file_suffix`), saved where the user picks with "Save project file…" in the project menu. It holds
  what is the user's to share: `projectFileVersion` (1; marks the file as a project file), `name`, `inputs` (each
  input's path, kind, additional model settings and collection picks, as in `inputs.json`) and `avatar` (the content
  of `avatar.json`, left out before there is one)
- what only this computer needs stays in the app folders: the input hashes, `derived.json`, the caches, the output
  folder (`settings.json`). So the file only changes when the project does (an unchanged file is not written again),
  which keeps git diffs to real changes
- input paths inside the file's folder (or below it) are written relative to it, with `/` between the parts (the same
  on every OS); other paths stay absolute. Relative paths are read from the file's folder (`.` and `..` in a hand
  edited path work)
- the project still lives in the app folders (`projects/<id>/`, as before); `project.json` gets `file` (absolute path)
  while it is kept in a file. Every write of `avatar.json` or `inputs.json`, and a rename, writes the file too
  (atomic, like the app's own files). "Stop saving the project file" removes the link; the file is left as it is
- the file is the source when a project opens: its name, inputs and config are read into the app folders' copy
  (`Project::sync_from_file`), so a `git pull` or a hand edit shows when the project is opened again. Hashes of
  inputs whose path and kind are unchanged are kept, so nothing is read again that need not be
- a file that is gone (moved, not checked out) is reported and the app folders' copy is used; the app does not make
  the file's folder again. A file that can't be read (e.g. a merge conflict in it) is reported and is not written
  until it is fixed; the change stays in the app folders
- "Open project file…" on the start screen, or dropping the file on the window: the project already kept in that file
  opens, else a new project is made from it (a new id: GUIDs come from the avatar's name, not the id, so a package
  built from it on another computer still replaces the same Unity assets). Inputs it names that are not on this
  computer are listed in a warning; they stay in the list (marked missing on the Inputs tab) until the user removes
  or replaces them. A file that is not a project file is refused and no project is made
- deleting a project never deletes its project file (it is the user's)
- "Show project file" (the file's folder) and "Show <app>'s files for this project" (`projects/<id>/` in the app
  folders) open them in the file manager

## rules
- "nothing but the project folder and the outputs is written next to the inputs" (specification.md): config,
  caches, temp files and what only this computer needs (project list, output folder, UI state) never go next to the
  inputs. The project folder is the user's project: it holds only what can be shared (task 125), and is written
  only when something in it changed. The final outputs are the other exception: they default to the
  model's folder (2026-12-01, the user's choice). Only the output files go there (each written through
  `<file>.tmp` and a rename, so nothing else stays); the generation's work files stay in the cache
- never write into an input folder (a texture folder, Unity's own folders of the Unity project, see refused places: the
  user imports the `.unitypackage` themselves; next to `Assets` is allowed, `unity_own_folder`) and never
  over an input file (e.g. the loose `<avatar>.fbx` next to a model of that name): the Build tab refuses such a folder with the reason (`AppState::output_conflict`)
- an output folder is only written to after the user picks it (or builds into the default one shown in the Build
  tab); existing files there are replaced only after asking: the Build tab asks before it starts, and
  `generate::run` refuses (`GenerateError::WouldReplace`, before writing anything) unless the request says the
  user agreed
- the cache can be deleted at any time without losing the user's config
- app files are written through a temp file and a rename, so a crash never leaves half a file
- after a rename of the app, the folders of each previous identifier are moved once on start, only when the current folder does not exist yet (never merged). Only the old identifier is kept, so on Windows the old folder is found by the identifier; this works because Windows paths ignore case, as long as the old display name only differed from its identifier in case
