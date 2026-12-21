# 098 tables: sort by a click on a column's header
status: done
depends: 025, 080

## goal
A left click on a column's header sorts the table by it; further clicks cycle ascending, descending and the
table's own order.

## scope
- in: one shared header and sort (`views/config/sort.rs`); the meshes tables of Meshes & variants (Mesh,
  Triangles), Shape keys (the key's name within each group), the texture sizes table (Texture, Used by, Source
  size, Memory)
- in: only columns the table doesn't edit; the sort per table while the app runs, not saved
- out: the toggles tree and PhysBones list (they have an order of their own); results and validation tables;
  saving the sort

## done when
- unit tests for the click cycle and the comparison (case, numbers by value, equal values keep their order)
- a UI test cycles the meshes table through ascending, descending and the model's order, and sorts by triangles
- doc/ui.md describes it
- fmt, clippy, workspace tests pass

## spec
- doc/ui/shell.md: tables (drag to paint, task 059), texture sizes (task 080)
- doc/architecture.md: UI structure
