# 104 textures: single-colour maps are used as their colour
status: done
depends: 011, 012, 013, 080

## goal
A map that is one colour all over (a plain base colour, a full-on or full-off mask, a constant metallic or
smoothness) is no longer dropped: it is assigned, can be picked, and reaches the avatar as that colour.

## scope
- in: the colour of a single-colour image recorded at ingest; assignment uses it unless it changes nothing for its
  role (flat normal, black emission, white occlusion); a file made only of single-colour maps written at 4 x 4;
  the sizes table and memory estimate follow; warning texts
- out: setting the colour as a material property instead of a texture; misspelled export names

## done when
- unit tests: a single-colour base colour and a bent normal are assigned, a flat normal is not; a single-colour
  file is written 4 x 4 in its colour, its source size kept in the sizes table
- doc/generation.md and doc/app_control.md describe it
- fmt, clippy, workspace tests pass

## spec
- doc/generation.md: texture ingest, assignment, repacking
