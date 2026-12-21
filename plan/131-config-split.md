# 131 docs: config.md split by area
status: todo
depends: 130, 129 (it edits config.md textures)

## goal
Follow-up of task 130: doc/config.md (42 KB) was left whole because its "data model" part (32 KB) is one long list
of bullets without headings, so it had no clean split. Split it like doc/ui.md and doc/generation.md were split, so a
task reads only the part it needs.

## scope
- in: give the data model bullets headings by area (toggles, menu, cyclers and takeovers; targets and toggle
  exclusion; variants and Quest; meshes, decimation, Off meshes; PhysBones; textures; Resonite settings; names and
  additional models; list order), then split doc/config.md into an index plus files under `doc/config/` (data model
  areas, default rules), each under about 15 KB; move what only records history to `doc/history/config.md`
- in: fix every reference to doc/config.md sections in doc/, plan/ (open tasks), crates/ comments, locales/ comments
- out: any change to behaviour, the schema or the data model itself

## done when
- doc/config.md is an index under about 3 KB; no file under doc/config/ over about 15 KB
- the union of bullets before and after is compared (nothing lost); a link check over doc/, plan/, AGENTS.md is clean
- AGENTS.md's row for config.md points at the index

## spec
- [AGENTS.md](../AGENTS.md); [plan/README.md](README.md) how tasks work; [config.md](../doc/config.md) all;
  task [130](130-lean-docs.md) for how the other splits were done
