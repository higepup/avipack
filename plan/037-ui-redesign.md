# 037 UI redesign from the mockups
status: done
depends: 025, 033, 034

## goal
Build the designed UI (doc/ui/shell.md, design; mockups in doc/mockups/) into the egui app: the new layout, the TUI look
and the reworked editors, on the existing data model and core code.

## scope
- in: start screen with project cards and the project menu (incl. "Reset avatar setup…"); the four project tabs
  (Inputs, Avatar setup, Validation, Build) without Next / Back; the setup list on the left with its groups and
  warning badges counted where the fix is; "Make for" chips in the top bar; the messages drawer and a bottom bar
  that only shows while a step runs; the TUI look in `theme.rs` plus the custom widgets it needs (square
  checkboxes, `[ … ]` buttons / dropdowns, boxed sections with the title in the line, inverse-video tabs and
  choices, slider that keeps its size when typed into, VRChat | Resonite switch, ⓘ info circles); the editors as
  designed (Meshes & variants in one tab with Base first and Full / Decimated / Off, Unchanged / Decimated /
  Removed; shape keys with per-platform columns; PhysBones with Type, Detect, root-bone path; textures with
  plain-word match text; one-line Unity project input; Advanced section); Validation with one box per variant
  (meshes, VRChat and Resonite numbers that exist today, texture slots per shader from `textures::repack::plan`);
  checkerboard behind thumbnails; kittest tests and accessibility labels kept working; strings in Fluent
- out: data model changes beyond what the editors need (the data model stays, doc/ui.md says how the new editors
  map onto it); numbers that need unfinished tasks (performance rank 020, Resonite menu items 023) show as
  "not yet" placeholders; the Build tab's actual writing (019 / 023), a placeholder is enough

## done when
- every mockup screen (`doc/mockups/index.html?look=tui`) has its counterpart in the app, compared with snapshot
  renders (`AVIPACK_UI_SNAPSHOTS`)
- the existing UI tests pass after being moved to the new layout, plus tests for the new editors' mapping onto the
  config (Base Decimated = `decimation`, Off = `excludedMeshes`, variant Decimated = a copy shown instead of the
  original, Removed = `removed`)
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass

## spec
- doc/ui/shell.md: design (and the earlier sections it replaces)
- doc/mockups/README.md
- doc/architecture.md: UI
- doc/config.md: variants, targets
