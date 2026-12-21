# 130 docs: smaller pieces so agents read only what a task needs
status: done
depends: 126, 128

## goal
Cut what subagents load per task. Measured (2026-12-21): a subagent spends about 200k+ tokens per task, mostly
because whole large docs read early are sent again with every later tool call (cost is about what was read times the
number of steps), plus long cargo output. Sizes today: doc/ui.md 138 KB (63 "built (task N)" sections),
generation.md 62 KB, resonite_avatar.md 47 KB, config.md 41 KB, unity_formats.md 36 KB, app_control.md 36 KB,
plan/README.md 13.5 KB (loaded every session, 130 rows). Asked for by the user. Runs after 126 and 128 are merged, so
it does not clash with their doc edits.

## scope
- in: **doc/ui.md split** into one file per screen or area under `doc/ui/`, for example: shell and layout (design,
  theme, side list, sortable tables, drag paint), inputs (project folder, additional models, read again, collections,
  what a read changed), meshes, shape keys, toggles (tree, cyclers, preview, takeovers), bones / PhysBones and the
  previews (curves, weight paint, swing, dances, camera, colliders), textures (size / format, right-click, previews),
  Resonite pages (avatar settings, avatar standard, custom spaces, slot picker), in-world avatar / the live link,
  build / statistics, messages, settings / updater. `doc/ui.md` becomes a short index: one line per file, what it
  covers and when to read it. Each file holds the current state only.
- in: **history out of the docs**: the "built (task N)" sections, and similar dated decision logs that only explain
  how something came to be, are rewritten into the area file as current behaviour; what only records history or was
  replaced (e.g. task 085's project file, replaced in task 125) moves to `doc/history/<area>.md`, linked from the
  area file in one line. Nothing is lost; the archive is not read by default. Same for the 4 "built" sections in
  doc/resonite_link.md.
- in: **generation.md and config.md** get the same treatment when they have clear area splits (generation: blender
  model file, additional models, material preview, generation step, images, repacking, performance rank, avatar
  setup; config: data model, shape keys, physbones, textures); if a split is not clean, write a follow-up task instead.
  resonite_avatar.md, unity_formats.md and app_control.md stay as they are unless splitting is cheap.
- in: **AGENTS.md**: the doc table points at the new files (one row per file, or per folder with an index); a rule:
  read the index, then only the files or sections the task names; a task file's `spec` names files and sections, not
  whole docs.
- in: **plan/README.md** keeps "how tasks work" and lists only open tasks (todo / in progress) in the overview; done
  and dropped tasks move to `plan/done.md` (same columns), not loaded by default. "Status lives only in the task
  files" stays; moving a finished task's row to plan/done.md is part of the commit that finishes it (say so in "how
  tasks work").
- in: **quiet command output**, a rule in AGENTS.md: pipe cargo build / test / clippy through a filter that keeps
  failures and the summary, e.g. `2>&1 | grep -E "^(test result|error|warning: unused)|FAILED|panicked" | head -50`,
  and open the full output only when something fails.
- in: **links**: fix every link into moved sections (grep for `ui.md`, `generation.md`, `config.md` and the moved
  section names across doc/, plan/, crates/ comments and locales comments).
- out: any change to behaviour or code (comments with links excepted); rewording docs beyond what the split needs.

## done when
- doc/ui.md is an index under about 5 KB; no area file over about 25 KB
- no broken relative links in doc/, plan/, AGENTS.md (a quick script check, run once and its result noted in the
  commit)
- nothing lost: the union of headings before and after is diffed, every missing heading accounted for (merged into
  an area file or in doc/history/)
- AGENTS.md updated (table, read-the-index rule, quiet output rule)
- plan/README.md lists only open tasks; done and dropped ones are in plan/done.md
- a sample task's subagent token use measured before and after if practical, otherwise noted to measure on the next
  task

## spec
- [AGENTS.md](../AGENTS.md); [plan/README.md](README.md) how tasks work, overview; [ui.md](../doc/ui.md) all;
  [architecture.md](../doc/architecture.md) the parts on docs and structure; [generation.md](../doc/generation.md)
  and [config.md](../doc/config.md) headings only, for the split

## result (2026-12-21)
Sizes before -> after (bytes):

| file | before | after |
| --- | --- | --- |
| doc/ui.md | 143 365 | 3 634 (index) |
| doc/ui/ (15 area files) | - | largest shell.md 21 172; then previews.md 14 872, toggles.md 14 861, resonite_pages.md 14 638 |
| doc/history/ (3 files) | - | 3 499 |
| doc/generation.md | 62 519 | 1 336 (index); largest part generation/model_file.md 17 757 |
| doc/resonite_link.md | 33 675 | 12 958; parts in doc/resonite_link/ (largest compare_sync.md 10 112) |
| plan/README.md (loaded every session) | 13 736 | 2 198 (open tasks); done / dropped in plan/done.md 12 204 |
| AGENTS.md (loaded every session) | 2 887 | 3 601 |

- moved to doc/history/: task 085's project file (replaced by task 125's project folder), task 097's kind icons
  at a row's end (replaced by the grey details of 099 / 102), task 087's first Avatar Standards table with editable
  names (replaced by 088 / 093). A verbatim duplicate of the task 096 section and a pointer line ("build: see task
  026 below") were dropped. Every other line of the old ui.md, generation.md and resonite_link.md is in the new
  files word for word, apart from 14 cross-references pointed at their new place; every old ui.md heading has a
  home (an anchor map was used to fix links).
- "built (task N)" headings became "<what> (task N)"; the area files describe the current state.
- config.md was not split: its data model (32 KB) is one list without headings, no clean split: task 131.
- token use: not measured here; measure on the next task's subagent (compare with the ~200k per task noted above).
