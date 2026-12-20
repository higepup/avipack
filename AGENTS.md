# app specification
@doc/specification.md
# development plan
@plan/README.md
work on one task from plan/ at a time; the commit that finishes it sets its status to done in the task file (status is kept only in the task files, not in plan/README.md).

# docs: read the ones the task touches
Only the two files above are loaded every session. Read a doc below before working on its area; a task file's
`spec` section names the ones it needs. Decisions made while working go into these docs.

| Doc | Read when the work touches |
| --- | --- |
| [doc/architecture.md](doc/architecture.md) | any code change: crate layout, where code goes, UI structure (theme, widgets, layout, views, state, jobs), translations, checks |
| [doc/app_control.md](doc/app_control.md) | driving Blender or Painter (tool discovery, script contract, Painter session and export), the Unity project reader, `.unitypackage` / GUIDs, `.meta` import settings, prefab variants |
| [doc/storage.md](doc/storage.md) | app folders, project files (`project.json`, `avatar.json`, `derived.json`, `inputs.json`), cache, output folder, writing files |
| [doc/generation.md](doc/generation.md) | derive and export in Blender, decimation, UV discard, texture ingest / assignment / repacking, performance rank, avatar setup, the generation step |
| [doc/config.md](doc/config.md) | the data model (`config`, `derived`, schemas), targets and toggle exclusion, variants, default rules (shape keys, PhysBones, textures) |
| [doc/mapping.md](doc/mapping.md) | converting VRChat features for Resonite: dynamic bones, toggles, sliders, menus, materials, meshes, avatar setup |
| [doc/unity_formats.md](doc/unity_formats.md) | writing Unity YAML: file ids, prefabs and variants, VRChat / VRCFury components, Poiyomi materials |
| [doc/resonite_package.md](doc/resonite_package.md) | the `.resonitepackage` container, BRSON, MeshX, the Resonite writer |
| [doc/resonite_link.md](doc/resonite_link.md) | the live link to Resonite (ResoniteLink): connecting, picking an in-world avatar, reading, comparing, sync modules; `crates/link` |
| [doc/resonite_avatar.md](doc/resonite_avatar.md) | the Resonite avatar setup (rig, IK, proxies, face) |
| [doc/ui.md](doc/ui.md) | any UI work: design decisions, the TUI look, what each screen shows; mockups in [doc/mockups/](doc/mockups/README.md) |
| [doc/distribution.md](doc/distribution.md) | app naming / identity, the updater, signing, license, Quest |
| [doc/release.md](doc/release.md) | release builds, CI workflows, the updater key |
| [doc/testing/testing.md](doc/testing/testing.md) | dev test environment; Unity checks in [doc/testing/unity.md](doc/testing/unity.md), Resonite checks in [doc/testing/resonite.md](doc/testing/resonite.md) |
| [references/references.md](references/references.md) | solving Blender / Painter access problems (example scripts only, not a source of truth) |
