# 112 the Validation tab is Statistics
status: done
depends: 020, 026

## goal
The tab that shows the performance rank, meshes, textures and what the build comes out as reads **Statistics**,
with a bar-chart icon instead of the tick.

## scope
- in: the tab's name and icon (`Icon::Chart`), the code's names for it (`ProjectTab::Statistics`,
  `ViewId::Statistics`), the strings and docs that name it
- out: the `validation-*` string keys and the `views/validation.rs` file name (internal)

## done when
- the tab reads Statistics with the chart icon; UI tests open it by that name
- docs updated; fmt, clippy, workspace tests pass

## spec
- doc/ui/shell.md: design, tabs
