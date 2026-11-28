# development plan
The work is split into small, isolated tasks, one file each. A task can be finished and verified on its own; what it needs from other tasks is listed under `depends`.

## how tasks work
- one file per task: `NNN-short-name.md`. Numbers are never reused; new tasks get the next free number.
- header fields: `status` (todo / in progress / done / dropped) and `depends` (task numbers).
- sections: **goal**, **scope** (in / out), **done when** (concrete checks), **spec** (links to the doc sections; the task does not repeat the spec).
- one task per branch / session. The commit that finishes a task also sets its status to `done` and updates the table below.
- if a task turns out too big, split it into new tasks and mark the old one `dropped` with a link to the new ones.
- decisions made while working on a task go into `doc/`, not only into the task file.

## overview
Tasks in the same group with their dependencies done can run in parallel.

| # | task | group | depends | status |
| --- | --- | --- | --- | --- |
| 001 | [workspace, identity, i18n scaffold](001-workspace-identity-i18n.md) | foundation | - | done |
| 002 | [storage folders and projects](002-storage.md) | foundation | 001 | todo |
| 003 | [config and derived data model](003-data-model.md) | foundation | 001 | todo |
| 004 | [tool discovery and script runner](004-tool-runner.md) | foundation | 001 | todo |
| 005 | [blender derive](005-blender-derive.md) | blender | 003, 004 | todo |
| 006 | [blender export: normalise, modifiers, FBX](006-blender-export.md) | blender | 005 | todo |
| 007 | [decimation and clones](007-decimation.md) | blender | 006 | todo |
| 008 | [UV discard layer](008-uv-discard.md) | blender | 006 | todo |
| 009 | [painter runner](009-painter-runner.md) | textures | 004 | todo |
| 010 | [painter export](010-painter-export.md) | textures | 003, 009 | todo |
| 011 | [texture file ingest](011-texture-ingest.md) | textures | 003 | todo |
| 012 | [texture assignment](012-texture-assignment.md) | textures | 005, 010, 011 | todo |
| 013 | [texture repacking per target](013-texture-repack.md) | textures | 012 | todo |
| 014 | [default rules: shape keys, physbones](014-default-rules.md) | rules | 005 | todo |
| 015 | [unity project reader](015-unity-project-reader.md) | rules | 003 | todo |
| 016 | [unitypackage writer and GUIDs](016-unitypackage-writer.md) | unity | 001 | todo |
| 017 | [unity import settings (.meta)](017-unity-meta.md) | unity | 016 | todo |
| 018 | [poiyomi materials](018-poiyomi-materials.md) | unity | 013, 016 | todo |
| 019 | [prefabs: descriptor, physbones, VRCFury, variants](019-unity-prefabs.md) | unity | 014, 017, 018 | todo |
| 020 | [performance ranking estimate](020-performance-ranking.md) | unity | 005, 013 | todo |
| 021 | [resonite reference packages](021-resonite-references.md) | resonite | - | todo |
| 022 | [resonitepackage container and MeshX](022-resonite-container.md) | resonite | 006, 021 | todo |
| 023 | [resonite components: materials, toggles, bones](023-resonite-components.md) | resonite | 013, 014, 022 | todo |
| 024 | [UI shell and inputs](024-ui-shell.md) | ui | 002, 003 | todo |
| 025 | [UI config editors](025-ui-config.md) | ui | 024, 014 | todo |
| 026 | [UI results and warnings](026-ui-results.md) | ui | 025, 019, 023 | todo |
| 027 | [unity 6 MCP test workflow](027-test-unity6.md) | testing | 016 | todo |
| 028 | [unity 2022.3 batchmode test workflow](028-test-unity2022.md) | testing | 016 | todo |
| 029 | [resonite MCP test workflow](029-test-resonite.md) | testing | 022 | todo |
| 030 | [updater](030-updater.md) | distribution | 001 | todo |
| 031 | [release builds](031-release-builds.md) | distribution | 001 | todo |
| 032 | [quest variants (low priority)](032-quest-variants.md) | later | 019 | todo |

## first steps
001 first, then 002 / 003 / 004 / 016 / 021 / 030 / 031 can all start in parallel.
