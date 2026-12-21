# development plan
The work is split into small, isolated tasks, one file each. A task can be finished and verified on its own; what it needs from other tasks is listed under `depends`.

## how tasks work
- one file per task: `NNN-short-name.md`. Numbers are never reused; new tasks get the next free number.
- header fields: `status` (todo / in progress / done / dropped) and `depends` (task numbers).
- sections: **goal**, **scope** (in / out), **done when** (concrete checks), **spec** (links to the doc files and sections it needs, e.g. `doc/ui/toggles.md` "takeovers", not whole docs; the task does not repeat the spec).
- one task per branch / session. The commit that finishes a task also sets its status to `done` (or `dropped`) in the task file and moves its row from the overview below to [done.md](done.md) (same columns). The status lives only in the task files; `grep -H "^status:" plan/[0-9]*.md` lists them all.
- a new task gets a row in the overview below.
- if a task turns out too big, split it into new tasks and mark the old one `dropped` with a link to the new ones.
- decisions made while working on a task go into `doc/`, not only into the task file.

## overview
Open tasks only (todo / in progress); done and dropped ones are in [done.md](done.md) (not loaded by default).
Tasks in the same group with their dependencies done can run in parallel.

| # | task | group | depends |
| --- | --- | --- | --- |
| 030 | [updater](030-updater.md) | distribution | 001 |
| 031 | [release builds](031-release-builds.md) | distribution | 001 |
| 032 | [quest variants (low priority)](032-quest-variants.md) | later | 019 |
| 039 | [resonite avatar face: voice, visemes, eyes, face tracking](039-resonite-avatar-face.md) | resonite | 038 |
| 092 | [avatar standard and custom spaces: check the variables in Resonite](092-standard-live-check.md) | testing | 088, 089, 029, 094 |
| 129 | [textures: smart compression, the format shown and changeable](129-smart-compression.md) | textures | 080, 104, 020 |
| 131 | [docs: config.md split by area](131-config-split.md) | docs | 130, 129 |

## first steps
001 first, then 002 / 003 / 004 / 016 / 021 / 030 / 031 can all start in parallel.
