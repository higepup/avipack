# storage
Where the app keeps its files. The user's input files and folders are only read, never written to (see specification.md).

## folders
Resolved with the `directories` crate (`ProjectDirs`), so each OS gets its own convention.

| Kind | Windows | Linux | macOS |
| --- | --- | --- | --- |
| config | `%APPDATA%\Avipack\config` | `$XDG_CONFIG_HOME/avipack` (`~/.config/avipack`) | `~/Library/Application Support/<bundle id>` |
| data | `%APPDATA%\Avipack\data` | `$XDG_DATA_HOME/avipack` (`~/.local/share/avipack`) | `~/Library/Application Support/<bundle id>` |
| cache / temp | `%LOCALAPPDATA%\Avipack\cache` | `$XDG_CACHE_HOME/avipack` (`~/.cache/avipack`) | `~/Library/Caches/<bundle id>` |
| outputs | folder the user picks; default `Documents/Avipack/<avatar>` | same | same |

All names come from the app identity constants (see Naming in distribution.md), never hard-coded. The bundle id is `<org>.avipack`; the org part is still to decide.

## what goes where
- **config**: app settings (Blender / Painter install paths, last used folders, UI state).
- **data**: one folder per avatar project, keyed by a project id:
    - `avatar.json` the user's generation config (see config.md)
    - `derived.json` what was derived from the inputs (Blender, Painter, textures, Unity project)
    - `inputs.json` the input paths and their hashes, so unchanged inputs are not derived again
- **cache / temp**: anything that can be rebuilt:
    - the `.spp` copy that Painter opens, and its texture export
    - intermediate FBX files and Blender script arguments/results (JSON)
    - deleted when the app finishes a generation, or can be cleared from the UI
- **outputs**: `.unitypackage`, one `.resonitepackage` per variant, and optionally the loose FBX and PNG textures.

## rules
- never write into an input file's folder, including the Unity project folder (the user imports the `.unitypackage` themselves)
- an output folder is only written to after the user picks it; existing files there are replaced only after asking
- the cache can be deleted at any time without losing the user's config
