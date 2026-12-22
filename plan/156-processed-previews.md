# 156 texture previews show the processed files the engines get
status: done
depends: 013, 074, 080, 149

## goal
Asked for by the user (2026-12-22): texture previews always show the processed version used in-engine, not the source
file. A metallic + smoothness map, for one, is packed differently for Poiyomi and for Resonite.

## scope
- in: thumbnail, hover preview and lightbox of every used texture (Textures table, single maps, size table, Statistics)
  show the file the repacking writes, made in memory by the repacking's own code
- in: `[ Unity | Resonite ]` in the lightbox when both engines get different files; output file, engine, size and source
  files named
- in: the 3D previews' base colour is the written file
- out: Inputs tab, unused files, menu icons (shown as they are); GPU compression; other maps in the 3D previews

## done when
- tests: a preview equals the written file pixel for pixel, also packed ones; made again after a max size or source
  change; Unity's file first, the switch, one platform; unused files as they are; inputs unchanged
- existing repack tests unchanged
- snapshots of the table, hover and lightbox for a map with alpha 0 looked at, both engines

## spec
`doc/ui/textures.md` "texture thumbnails", `doc/generation/textures.md` "texture repacking"
