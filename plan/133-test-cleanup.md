# 133 tests: fewer, merged, only what can break; planned test runs
status: done
depends: 132

## goal
Asked for by the user (2026-12-21): plan test runs ahead so the same things are not tested over and over; full runs
only after a few or big changes. Clean up the tests: remove the ones no longer relevant or that test nothing that
could break, and merge tests where possible (one expensive fixture built once).

## scope
- in: a survey of every test (count per file, wall time per test binary) with a verdict per area: keep / merge /
  remove (why)
- in: remove tests that only check a constant against itself, re-test what the type system or a serde derive
  guarantees, duplicate another test's assertions, assert behaviour that was replaced, or only check that a label
  exists when a broader UI test already exercises it. Never the only test of a behaviour; golden / package / format
  tests (Unity `.meta`, BRSON, MeshX, schema), the link write guard and storage safety tests are not weakened
- in: merge tests that build the same expensive fixture (Blender derive runs, the sample project, kittest harness
  setup), preferably through a shared cached fixture rather than giant tests; Blender / Painter tests still skip when
  the tool is missing
- in: AGENTS.md gets a short "tests" section: while working run only the tests of what was touched; the full
  workspace suite once before the final commit of a big task, or when told; a fast-forward merge runs no tests, only
  the release build; tests only for behaviour that can break
- out: new tests, behaviour changes, CI workflow changes

## done when
- the task file lists the survey and the verdicts, and the numbers: tests before / after, full-suite wall time
  before / after, lines removed
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`
  pass
- AGENTS.md has the tests section

## spec
- [AGENTS.md](../AGENTS.md); [architecture.md](../doc/architecture.md) "checks";
  [testing.md](../doc/testing/testing.md)

## survey (2026-12-21, before)
899 tests (898 run, 1 ignored: the live full run). Wall time per test binary from one full run, already built:

| area | files (tests) | time | verdict |
| --- | --- | --- | --- |
| app: whole-window UI (kittest) | `ui_tests.rs` (71), `ui_tests/*` (32) | 5.3 s for all 187 app tests | keep: each flow drives a different screen; the stub derive / generate take ms. The flaky one fixed (below) |
| app: unit (views, state, jobs, fuzzy, sort, colour, menu tree, variants) | 84 | (in the 5.3 s) | keep; remove `theme::in_game_values_are_00c7ff` (a constant checked against itself) |
| core: unit (storage, unity meta / prefab / package / poiyomi, textures, wireframe, rules, targets, performance, painter, resonite, update, tools) | 452 | 4.7 s | keep (format / golden / storage safety tests untouched); remove the five listed below |
| core: Blender (derive, export, decimate, uv discard, collections, additional, runner, derive reuse, generate, resonite_blender) | 11 files (62) | 2.4 – 8.3 s each, one binary after another | merge: the blend / FBX derive and its material preview in one Blender run; one derive per generated model shared by the export, decimate and UV discard tests |
| core: Painter (session, export; a fake Painter unless a live one is asked for) | 2 files (16) | 4.6 s, 5.9 s | keep |
| core: Resonite writer / avatar / reference / check, Unity reference / project / import, model and schema, performance reference | 10 files (79) | 0.0 – 0.7 s each | keep (golden and format tests); `model.rs`: remove two duplicates |
| i18n (lib, key scan) | 7 | 0.0 s | keep |
| link (protocol, queue, connection, compare, modules, write guard / plan / batch, fake) | 96 | 4.5 s | keep (the write guard untouched) |

The per-module "keys are translated" tests stay: the i18n key scan only finds literal `.tr("…")` keys, they cover
codes built at run time.

## done
- **one test binary for avipack-core's integration tests**: the 22 files under `crates/core/tests/` are modules of
  `tests/integration.rs` (`autotests = false`); the shared `resonite` / `unity_reference` helpers are declared once.
  One link instead of 22 after a change to core, and the Blender / Painter tests of all files run in parallel
  instead of one binary after another. Docs and comments naming `--test model` / `--test resonite_reference` now
  say `--test integration model::` / `resonite_reference::`; doc/architecture.md "checks" says how it is set up
- **merged** (same assertions, one Blender run less each): `blender_derive::material_preview_of_a_blend` into the
  blend derive test, `material_preview_of_an_fbx` into the FBX one (now
  `blend_and_its_material_preview_are_read_and_it_is_never_saved`,
  `fbx_and_its_material_preview_are_read_on_an_empty_scene`; the preview goes to a cache folder of its own, so the
  "nothing next to the input" check still covers the whole folder)
- **shared fixtures**: `blender_export` derives each generated model once (`derived(made, kind)`, a `OnceLock` per
  model, checking the model file is unchanged) for the four tests that read the blend and the four kind checks;
  `blender_decimate` and `blender_uv_discard` likewise (each read the same blend twice)
- **removed**: `theme::in_game_values_are_00c7ff` (constant vs constant); `identity::derived_values_follow_the_constants`
  (re-formats the constants); `storage::current_names_come_from_identity` (struct fields equal the constants);
  `prefab::ids` (`stable_id("x") == stable_id("x")`; the golden prefab / package tests cover stable ids);
  `wireframe::a_cube_has_twelve_edges` (tested the test helper); `model.rs::shape_key_action_reads_camel_case`
  (serde's `rename_all`; camelCase is also checked by `json_uses_camel_case_and_type_tags` and the schema test);
  `model.rs::a_config_for_no_platform_is_refused` (the same as `targets::config_without_targets_is_refused`, which
  took over its one extra assertion, the error kind)
- **flaky** `inputs_derive_and_settings_through_the_window`: the stub derive took 20 × 5 ms, so in a busy full run
  it could end between the frames that look at its progress and cancel it (the progress `unwrap`, or a cancel that
  came after the end). The test now uses 100 ms steps (about 2 s per read); passed in 2 full runs and 3 app runs
- **unsure, kept**: `painter::scripts_define_main` (string check of the embedded scripts, but nothing else checks the
  real Painter scripts without Painter); the 1-line Blender kind tests (`gltf_quirks`, `fbx_export`, …) stay
  separate so they run in parallel
- AGENTS.md "tests": which tests to run when; what a test is for

## numbers
| | before | after |
| --- | --- | --- |
| tests | 899 (898 run + 1 ignored) | 890 (889 + 1) |
| test binaries | 27 (22 of them core integration) | 6 |
| full `cargo test --workspace`, already built | 83.2 s | 29.8 s |
| rebuild of every test after touching `crates/core/src/lib.rs` (`--no-run`) | 74.7 s | 49.3 s |

Measured once each on this machine, nothing else building (other sessions' Blender MCP idle). Lines under
`crates/`: 136 removed, 176 added (the module list of `integration.rs`, the shared-fixture helpers, the flaky test's
slower stub); the tests themselves are 9 fewer.
