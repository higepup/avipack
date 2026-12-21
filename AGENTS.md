# app specification
@doc/specification.md
# development plan
@plan/README.md
work on one task from plan/ at a time; the commit that finishes it sets its status to done in the task file and moves
its row from plan/README.md to plan/done.md (status is kept only in the task files).

# docs: read only what the task names
Only the two files above are loaded every session. Read the index of an area (the table below), then only the files
and sections the task's `spec` names, not whole docs; a task's `spec` names files and sections. Big docs re-read cost
tokens on every later step. Decisions made while working go into these docs; replaced behaviour into doc/history/.

| Doc | Read when the work touches |
| --- | --- |
| [doc/architecture.md](doc/architecture.md) | any code change: crate layout, where code goes, UI structure (theme, widgets, layout, views, state, jobs), translations, checks |
| [doc/app_control.md](doc/app_control.md) | driving Blender or Painter (tool discovery, script contract, Painter session and export), the Unity project reader, `.unitypackage` / GUIDs, `.meta` import settings, prefab variants |
| [doc/storage.md](doc/storage.md) | app folders, project files (`project.json`, `avatar.json`, `derived.json`, `inputs.json`), cache, output folder, writing files |
| [doc/generation.md](doc/generation.md) (index of doc/generation/) | derive and export in Blender, decimation, UV discard, additional models, the preview file, texture ingest / assignment / repacking, performance rank, avatar setup, the generation step |
| [doc/config.md](doc/config.md) (index of doc/config/) | the data model (`config`, `derived`, schemas): one file per area (basics and list order, toggles / cyclers / takeovers / menu, targets and toggle exclusion / meshes / variants / Quest, PhysBones, textures, Resonite settings), default rules (shape keys, PhysBones) |
| [doc/mapping.md](doc/mapping.md) | converting VRChat features for Resonite: dynamic bones, toggles, sliders, menus, materials, meshes, avatar setup |
| [doc/unity_formats.md](doc/unity_formats.md) | writing Unity YAML: file ids, prefabs and variants, VRChat / VRCFury components, Poiyomi materials |
| [doc/resonite_package.md](doc/resonite_package.md) | the `.resonitepackage` container, BRSON, MeshX, the Resonite writer |
| [doc/resonite_link.md](doc/resonite_link.md) (+ doc/resonite_link/) | the live link to Resonite (ResoniteLink): rules, layers, reading, matching, modules; what is built (connection, read, compare and sync) in its three part files; `crates/link` |
| [doc/resonite_avatar.md](doc/resonite_avatar.md) | the Resonite avatar setup (rig, IK, proxies, face) |
| [doc/ui.md](doc/ui.md) (index of doc/ui/) | any UI work: one file per screen or area (shell and look, inputs, meshes, shape keys, toggles, bones, previews, textures, Resonite pages, in-world avatar, statistics / build, messages, settings); mockups in [doc/mockups/](doc/mockups/README.md) |
| [doc/distribution.md](doc/distribution.md) | app naming / identity, the updater, signing, license, Quest |
| [doc/release.md](doc/release.md) | release builds, CI workflows, the updater key |
| [doc/testing/testing.md](doc/testing/testing.md) | dev test environment; Unity checks in [doc/testing/unity.md](doc/testing/unity.md), Resonite checks in [doc/testing/resonite.md](doc/testing/resonite.md) |
| [references/references.md](references/references.md) | solving Blender / Painter access problems (example scripts only, not a source of truth) |

# quiet command output
Pipe cargo build / test / clippy through a filter that keeps failures and the summary, e.g.
`cargo test -p x 2>&1 | grep -E "^test result|FAILED|panicked|^error|^warning" | head -60`; open the full output only
when something fails.

# tests
- plan test runs: while working run only the tests of what you touched (`cargo test -p <crate> <name>`; core's
  integration tests are one binary: `cargo test -p avipack-core --test integration <file>::<name>`)
- the full `cargo test --workspace` once before the final commit of a big task (or after several changes), or when
  told; a fast-forward merge runs no tests, only the release build
- tests only for behaviour that can break: no constants checked against themselves, nothing serde derives or the
  type system already guarantee, no second test of the same assertions; tests that build the same expensive
  fixture (a Blender run, the sample project) share it instead of building it again
