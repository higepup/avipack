# 131 docs: config.md split by area
status: done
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

## result (2026-12-21)
Sizes before -> after (bytes): doc/config.md 48 136 -> 1 936 (index); doc/config/: targets_variants.md 9 204,
textures.md 8 685, default_rules.md 8 224, toggles.md 8 095, resonite.md 5 922, basics.md 4 742, physbones.md
4 239; doc/history/config.md 839.

- the data model bullets got area headings and went to basics, toggles, targets_variants, physbones, textures and
  resonite; the default rules' shape keys and PhysBones to default_rules.md, its textures part to textures.md
  (default rules). The two **menu** bullets (tasks 056 and 057) stay side by side in toggles.md
- moved to doc/history/config.md: five history-only clauses ("was Start over", Resonite once getting the full
  texture size, three task 080 notes in the compression rules). Every other non-empty line of the old config.md is
  in the new files word for word (a script compared them; only the two old headings `# data model` and
  `## textures` were replaced by the area headings)
- prose names inside the area files stay doc-relative, as in doc/ui/ and doc/generation/
- links: 95 references in doc/, crates/ comments (and the generated schema descriptions) and the open plan tasks
  point at the area file; three done tasks' `config.md#data-model` anchors fixed; the link check is clean

