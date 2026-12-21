# 042 textures assignable by right-click
status: done
depends: 025, 037

## goal
Assign textures where they are shown: right-click (or Shift+F10 / the menu key on) a texture file, texture set,
material row or map slot and pick the material and map role, or the texture, from a context menu. Also: every loaded
texture can be picked from a material's source dropdown (a user saw loose files only in the single map's file
dropdown).

## scope
- in: menus on the Textures editor's material names, map thumbnails (table and single maps), the set named by an
  automatic match, the unused files; on the Inputs tab's texture inputs (image, `.spp`, folder)
- in: keyboard access (menu key, Shift+F10, arrows, Enter, Escape, focus back to the target) and screen-reader labels
- in: the menu writes through the controls' own functions (no second assignment path); the controls show the result
- in (fix): the source dropdown and the material menu list every loose texture file ("Single files"), added as a
  single map when picked
- out: drag and drop, changing the ingest's grouping, menus in Validation (results only)

## done when
- UI tests drive the menus by mouse and by keyboard and compare the saved config with what the dropdowns save; a UI
  test with loose files like the user's checks that every set and file is in the source dropdown
- the snapshot renders of the menus were looked at
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace -j 2` pass

## spec
- [ui.md, task 042](../doc/ui/textures.md#textures-by-right-click-task-042)
- [config.md, data model](../doc/config.md) (texture overrides)
- [generation.md, image gathering](../doc/generation/textures.md#image-gathering)
- [architecture.md, UI](../doc/architecture.md#ui)
