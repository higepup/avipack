# 010 painter export
status: todo
depends: 003, 009

## goal
Export every texture set: standard channels with our per-target presets, every other channel raw.

## scope
- in: channel listing with user labels and formats, our presets for the standard channels, raw grayscale export of `userN` channels (by `userN`, never by label), reading the project's export preset and its rules (if still installed), empty-map check, results into derived data
- out: deciding which material gets what (012)

## done when
- on a test project the standard maps and every user channel are exported, none empty by mistake
- labels and the project preset's file names are recorded for each raw channel

## spec
- doc/app_control.md: Painter row
- references/substance_painter/export.py, textures.py
