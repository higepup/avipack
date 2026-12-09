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
- **config**: app settings in `settings.json` (Blender / Painter install paths, last used folders, UI state, language).
- **data**: one folder per avatar project under `projects/<project id>/` (the id is a random UUID; on macOS config and data are the same folder, hence the `projects` subfolder):
    - `project.json` the project's id, display name and creation time (what the project list shows)
    - `avatar.json` the user's generation config (see config.md)
    - `derived.json` what was derived from the inputs (Blender, Painter, textures, Unity project)
    - `inputs.json` the input paths (absolute) and their BLAKE3 hashes, so unchanged inputs are not derived again; a folder input hashes every file's relative path and content. The Unity project folder is the exception: its hash covers only what the reader reads (the avatar name searched for, `ProjectVersion.txt`, and the text files under `Assets/`, `Packages/` and `Library/PackageCache/`: `.meta`, prefabs, scenes, materials, shaders, package manifests), not the rest of `Library/`, `Temp/`, `Logs/` or binary assets, so it stays cheap on a large project and doesn't change while the editor has it open
    - an additional model (task 043, generation.md) is a record with `additionalModel: {mode, bone, offset}` (`mode`
      `armatureLinked` / `parented`, `bone` only when the user chose one, `offset` `[x, y, z]` in metres only when
      it is not zero, task 050); every other record leaves it out, so older files read unchanged. It is hashed and skipped like the model. Its records follow the model's. Changing its file (task 045) keeps
      the settings and the place in the list; the record has the new path and no hash until it is read
    - a `.blend` model's record (main or additional) has `collections: {"<name>": true | false}` when the user picked
      or left out collections (task 071, generation.md, derive), only the ones that differ from the default; left out
      when there are none, so older records read unchanged. A changed pick marks the model to be read again
    - what is skipped when unchanged: the model (no Blender run, if its material preview is still in the cache), each `.spp` (no Painter run, if its export is still in the cache), the texture files and folders as a whole (no ingest), the Unity project (no read); texture assignment always runs. Earlier results are only reused from a `derived.json` written by the same app version (`appVersion`), since a newer app may read inputs differently
    - reading one input again (task 060): the others keep their earlier record as it was, hash included, also when their file changed since; their hash is only renewed when they are read
- **cache / temp**: anything that can be rebuilt, one `<project id>/` folder per project:
    - the `.spp` copy that Painter opens (`painter/session/project/<n>/`, one folder per `.spp` in the session, with Painter's log and script runs), removed after the derive step
    - Painter's texture export, `painter/export/<stem>-<path hash>/<set>/<map>.png`, kept until the cache is cleared (an export that is gone is made again)
    - intermediate FBX files and Blender script arguments/results (JSON)
    - the material preview's wireframes (task 049, generation.md, material preview): `preview/<hash>.wire`, one per
      model input (main and additional), named by its `inputs.json` hash, written by the derive script; kept while that
      input is unchanged, deleted after a derive once the input changed or is gone. One that is gone makes the next
      derive read the model again (the UI says so meanwhile)
    - what a generation makes there (`generate/` work folder, `export/` FBX / GLB, `textures/` repacked PNGs) is
      deleted when it finishes, also when it fails or is cancelled (`generate::clean_cache`). The Painter export
      stays: derive reuses it while the `.spp` is unchanged, and the stored texture paths point into it. The whole
      cache can be cleared from the UI
- **cache / temp**, not per project: `update/`, where a downloaded update is unpacked before it replaces the app
  (doc/distribution.md, updates); the system temp folder when the app folders can't be found
- **outputs**: `.unitypackage`, one `.resonitepackage` per variant, and optionally the loose model files (FBX for
  Unity, GLB for Resonite) and the repacked PNG textures in `Textures/` (`avipack_core::generate::outputs` lists
  them). The folder picked per project is kept in `settings.json` (`outputDirs`, by project id); without one the
  default is used: the folder of the model input (decided 2026-12-01, at the user's request), or
  `Documents/Avipack/<avatar>` while there is no model or when the model's folder is (in) a texture folder input or
  the Unity project, which a build must not change (`AppState::output_dir`). Once the user picked a folder, theirs
  is kept

## rules
- "no writing next to the user's files" (specification.md) covers what the app keeps for itself: config, derived
  data, caches and temp files never go next to the inputs. The final outputs are the exception: they default to the
  model's folder (2026-12-01, the user's choice). Only the output files go there (each written through
  `<file>.tmp` and a rename, so nothing else stays); the generation's work files stay in the cache
- never write into an input folder (a texture folder, the Unity project folder: the user imports the `.unitypackage`
  themselves) and never over an input file (e.g. the loose `<avatar>.fbx` next to a model of that name): the Build tab
  refuses such a folder with the reason (`AppState::output_conflict`)
- an output folder is only written to after the user picks it (or builds into the default one shown in the Build
  tab); existing files there are replaced only after asking: the Build tab asks before it starts, and
  `generate::run` refuses (`GenerateError::WouldReplace`, before writing anything) unless the request says the
  user agreed
- the cache can be deleted at any time without losing the user's config
- app files are written through a temp file and a rename, so a crash never leaves half a file
- after a rename of the app, the folders of each previous identifier are moved once on start, only when the current folder does not exist yet (never merged). Only the old identifier is kept, so on Windows the old folder is found by the identifier; this works because Windows paths ignore case, as long as the old display name only differed from its identifier in case
