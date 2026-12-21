# 080 Textures: a size and format per used texture, or for all
status: done
depends: 013, 017, 020, 023, 037

## goal
The Textures page gets a "Texture size / format" section: a table of the textures the avatar uses (the files the
repacking writes, not the unused input files), each with its size and its output size / format, editable per row
and for several or all rows at once. The edited size and format are what the output, the performance estimate, the
Validation numbers and the previews use.

## scope
- in: config `textures.output`: the max size for all and per file (until now "Unity max size", read under the old
  names), a format for all and per file (Compressed / High quality / Uncompressed)
- in: core: the size and format of a file (`textures::size`), the repacked file scaled down to its max size (so
  Resonite gets it too), Unity's `.meta` compression from the format, Resonite's `Uncompressed` from the format, the
  texture memory of the performance estimate from the output size and format, the used textures with their sizes
  and memory for the UI
- in: UI: the section with the table (select rows, select all, set the size / format of the selected rows, reset a
  row to the value for all), the value for all above it, totals; the previews load the base colour no larger than
  its output size
- out: Android / Quest format choice (stays ASTC 6x6 at `questMaxSize`), Resonite formats beyond compressed /
  uncompressed (BC7 etc. are not written: `PreferredFormat` stays null), upscaling

## done when
- core tests: a file's max size reaches the repacked PNG and the `.meta`; the format reaches the `.meta` and the
  Resonite texture; the performance estimate follows a per-file size and format; old configs with
  `unityMaxSize` / `unityMaxSizePerTexture` still load
- UI tests: editing one row's size, mass-editing several rows (and all), the totals and the Validation texture
  memory following the edit
- doc/config.md, doc/generation.md, doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/config.md: textures; doc/generation/textures.md: texture repacking, performance rank; doc/ui/textures.md: textures;
  doc/app_control.md: `.meta` import settings
