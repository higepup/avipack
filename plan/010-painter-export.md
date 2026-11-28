# 010 painter export
status: in progress
depends: 003, 009

## goal
Export every texture set: standard channels with our per-target presets, every other channel raw.

## scope
- in: channel listing with user labels and formats, our presets for the standard channels, raw grayscale export of `userN` channels (by `userN`, never by label), reading the project's export preset and its rules (if still installed), empty-map check, results into derived data
- out: deciding which material gets what (012)

## done when
- on a test project the standard maps and every user channel are exported, none empty by mistake
- labels and the project preset's file names are recorded for each raw channel

## progress
- done: inspect / export scripts, the app's presets, raw `userN` export, project preset rules, empty-map check, derived data, derive step (doc/app_control.md, Painter export); covered by unit tests and the fake Painter (`crates/core/tests/painter_export.rs`)
- pending: the live run with the real Painter (`AVIPACK_LIVE_PAINTER=1 cargo test -p avipack-core --test painter_export live_export`, port 60041 free). Not run: the user's Painter had remote scripting on. It also has to confirm the guessed API details: `Channel.label()`, the `getProjectExportPreset()` return value and preset matching, the `AO_Mixed` / `Glossiness` / `Normal_OpenGL` virtual maps, `$textureSet/<map>` file names, the keys of `TextureExportResult.textures`

## spec
- doc/app_control.md: Painter row
- references/substance_painter/export.py, textures.py
