# 024 UI shell and inputs
status: done
depends: 002, 003

## goal
The main window with the input section and project handling.

## scope
- in: model file input (required), textures (.spp, files, folders), optional Unity project folder, project create/open, settings (language, tool paths, update check), progress and cancel for long steps
- out: config editors (025), results (026)

## done when
- inputs can be added by picker and drag-and-drop; the derive step runs and its warnings show

## spec
- doc/ui.md

## result
Done apart from the real derive step, which doesn't exist yet (Blender derive is task 005): the "Read inputs"
button runs `StubDeriver` (crates/app/src/derive.rs), which hashes the inputs and returns sample warnings. The
real deriver replaces it in `derive::default_deriver`; see doc/architecture.md, UI.
- inputs by picker (native dialogs, `rfd`) and by drag-and-drop anywhere on the window; the model is required
  before deriving; the selection is saved in the project's `inputs.json` (empty hash = not derived yet)
- projects: create (name, or a default name), open from the list, close; the last project reopens on start
- settings window: language, Blender / Painter path overrides (empty = auto-detect, task 004), update check on
  start; saved to `settings.json` on every change
- progress and cancel: `jobs.rs`, shown in the status bar
- checked: `ui_tests.rs` drives the window (create, drop, derive, cancel, remove, settings, reopen, close) and
  the native window was started on Windows. The native file dialogs and a drop from the OS file manager were
  not clicked through by hand in this session
