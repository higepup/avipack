# 011 texture file ingest
status: done
depends: 003

## goal
Read loose texture files and folders and work out what each one is.

## scope
- in: PNG, JPG, TGA, TIFF, EXR, PSD (flattened), role from file-name suffix, colour space, alpha used, single-colour (empty) detection, texture-set name guess
- out: assignment to materials (012)

## done when
- tests with sample files for every format and common suffix styles (`_BaseColor`, `_Albedo`, `_N`, `_Normal`, `_MetallicSmoothness`, ...)
- unknown files are listed as warnings, not dropped silently

## spec
- doc/generation/textures.md: image gathering
- doc/config.md: textures
