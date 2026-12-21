# 133 tests: fewer, merged, only what can break; planned test runs
status: todo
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
