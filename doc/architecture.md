# architecture
How the code is laid out. Decisions about behaviour stay in the other docs; this file only says where code goes.

## workspace
One cargo workspace (`Cargo.toml` at the root, every crate under `crates/`, shared version/edition/lints).

| Crate | Folder | Kind | Holds |
| --- | --- | --- | --- |
| `avipack` | `crates/app` | binary | the eframe/egui window and UI code only (theme, layout, views; see UI below); no logic that tests need |
| `avipack-core` | `crates/core` | library | everything that is not UI: `identity` now; later storage, config/derived model, tool runner, Blender/Painter control, Unity and Resonite writers, each as a module |
| `avipack-i18n` | `crates/i18n` | library | Fluent loading, language switching, the key test |
| `avipack-link` | `crates/link` | library | the live link to Resonite (ResoniteLink), kept apart from core: core never depends on it. `protocol`, `queue` (sans-I/O), `socket` (`tungstenite` on its own thread, the only I/O), `connection` (state machine), `step` (sans-I/O readers), `avatars`, `drives`, `live` (the read avatar in core's `resonite::expected` keyed form, the one use of `avipack-core`), `compare` (rows per module, the module trait) and `modules::<area>` (task 124 on), `write` (the write path of every sync: plan, guard, one batch, check; task 126), `fake` (in-memory Resonite for tests, applies batches too); its UI is `crates/app/src/views/link/` (doc/resonite_link.md) |

Keep `core` as one crate until a part of it gets heavy to compile or needs its own dependencies that the rest
doesn't (e.g. a Unity writer or Resonite writer); then move that part into its own `crates/<name>` crate.
UI crates depend on libraries, never the other way round.

Other folders:
- `locales/<lang>/*.ftl`: translations, embedded at build time by `crates/i18n/build.rs` (a new language is a new folder, no code change)
- `scripts/blender/`: Python scripts run in Blender, GPL-2.0-or-later (own `LICENSE`); the rest of the repo is MIT
- `schema/`: JSON schemas of `avatar.json` / `derived.json`, generated from the `avipack-core` types (doc/config/basics.md, data model)
- `scripts/painter/`: Python scripts run in Substance Painter, MIT
- scripts are embedded with `include_str!` and written to the run's work folder; both folders hold an `avipack_bootstrap.py` wrapper (doc/app_control.md, running scripts)
- `test/`: dev test workflows, not shipped (doc/testing/unity.md): `test/unity/` (Unity editor check script, the
  test avatar's Blender script, GPL-2.0-or-later like `scripts/blender`), `test/unity2022/` (batchmode workflows:
  import check for Unity 2022.3 and Unity 6, reference avatar), `test/resonite/` (the in-Resonite check through
  ResoniteLink, doc/testing/resonite.md)
- `crates/core/examples/`: dev tools for those workflows (`unity_test_package`, `unity_project_read`, `resonite_test_package`, `resonite_package_dump`), and `dance_clips` (BVH files to `assets/animations/`)
- `crates/app/examples/app_icon.rs`: dev tool, makes the app icon's `.ico` and `.icns` from the drawings in `assets/icon/` (distribution.md, app icon)
- `assets/animations/`: the Bones preview's dance clips (`.avclip`, embedded with `include_bytes!` by
  `model::wireframe::clip`; format in doc/generation/material_preview.md, dance clips); their own terms in `NOTICE.md`, not MIT
- `references/`: example code only, not shipped
- `.github/workflows/`: CI (`ci.yml`) and release builds (`release.yml`); `.github/release/`: the packaging script, cargo-about config and helper scripts they run (doc/release.md)
- `doc/`, `plan/`: specification and tasks

## identity
`avipack_core::identity` is the only place with the app's name, identifier, bundle id (organisation still a
placeholder) and GitHub repo. Everything name-related derives from it (doc/distribution.md, naming).
The cargo package / binary name `avipack` is written in `crates/app/Cargo.toml` and is renamed by hand.
On Windows a release build is a GUI program (`windows_subsystem = "windows"` in `crates/app/src/main.rs`), so no
console window opens with it; a debug build keeps the console for logs. Every console tool the app runs (Blender,
`tasklist`) is started with `CREATE_NO_WINDOW`, so none opens a window either.

## translations
- every UI string goes through `Localizer::tr("key")` / `tr_args("key", &args)` with the key as a string literal
- `crates/i18n/tests/keys.rs` scans `crates/*/src` for those calls and fails if a key is missing from `en`; it
  also checks that every `.ftl` parses, other languages only have keys `en` has, and that no string types the
  app's name (use `{ $app }`, filled from the identity)
- a key missing from the current language falls back to English, then to the key itself
- the chosen language is kept in the app settings once storage exists (task 002)

## UI
The UI is split so the layout and the look can be redone later without touching the views
(`crates/app/src`):
- `theme.rs`: the only place with colours, spacing and sizes. `Theme` holds the light/dark mode, a
  `Palette` of colours with a meaning (accent, success, warning, error, muted; `in_game`, #00c7ff in both modes,
  for values as they are in the game, task 132) per mode, and `Metrics`
  (spacing, side panel width, zoom). `Theme::apply` writes them into egui's style. Views never use colour
  or size literals: egui's style, or `theme.palette(ui).warning` etc. The style is egui's default for now.
- `widgets.rs`: the controls of the TUI look (doc/ui/shell.md, design), drawn by hand on egui: buttons, checkbox,
  joined choices (drag to paint a column, `painting` while it runs), dropdown, slider, section box, tip, tag,
  badge, chip, list item (its layout is a function the UI tests call: `list_row_layout`), icon button
  (`[ ▴ ]` with a spoken label), text field; `widgets/tree.rs`: tree rows, right-click menu rows with icons, the
  hand-drawn icons (`Icon::Take` / `Icon::Send`, an arrow into / out of a tray, task 132) and the drop marks of a dragged row (task 068 / 069). `widgets/slot_picker.rs`: the slot picker `[colour][slot] / [name]` every place that picks a new slot or a target uses (task 127, doc/ui/resonite_pages.md); `widgets/color_well.rs`: the colour square and its popup, the only colour picker (task 144); `widgets/hint.rs`: the text on hover (task 146, doc/ui/shell.md, hints). Each reports its role, label and value to AccessKit with the plain
  text (no brackets), which the UI tests use. Colours and sizes come from the theme, which `Theme::apply` stores in the egui context (`theme::palette`, `theme::metrics`)
- `layout.rs`: which view goes in which region (top bar, tab bar, bottom bar, left, right, centre, the messages
  drawer under the centre, a floating window shown while the view is in `AppState::open_windows`, or the overlay
  drawn last for modal dialogs), when (always, without a project, with one, on a project tab, while a step runs) and
  in what order. Rearranging the screen means editing `Layout::default` only. Side panels scroll on their
  own; so does the centre, unless its view scrolls itself (`View::scrolls_itself`: the pages with a preview, laid out by
  `views/page.rs`, doc/ui/shell.md); the drawer is one line when closed and gives its views a fixed, resizable height when open
  (the messages use `ScrollArea::show_rows`).
- `window_frame.rs`: the window without the system's title bar (task 138, doc/ui/shell.md, title bar): its own
  minimize / maximize / close, moving it by the top bar (`TopBar` notes where its controls are, `set_held`), the edges
  that resize it. Tests: `ui_tests/window_frame.rs`, on the viewport commands sent.
- `views/`: one module per piece of UI, implementing `View::ui(ui, state)`. A view does not know where it is
  placed. New view: module, `ViewId` variant (and `ViewId::ALL`), field in `Views`, entry in the layout.
- `state.rs`: `AppState` shared by the views (translations, theme, storage, settings, project list and start
  screen cards, the open project with its inputs and derived data, the current tab and setup part, the open dialog,
  the running job, the last status message, the messages drawer's open state and kind filter). Views change it only through
  its methods, which also save (`settings.json`, `inputs.json`, `derived.json`, `avatar.json`). After changing the theme,
  `mark_theme_changed` re-applies it on the next frame.
- `jobs.rs`: progress, cancel and questions for long steps. A step can ask the user yes/no (`JobContext::asker`,
  an owned `Asker` for `'static` callbacks such as `derive::Request::confirm_painter`): the question shows as the
  `JobQuestion` modal until answered, and a cancel ends the wait. A step runs on its own thread with a `JobContext`
  (`progress(fraction, message)`, `check_cancel()?` between pieces of work); the UI polls the `Job` once per
  frame and shows it in the status bar with a Cancel button. Cancel is cooperative. Progress text and errors
  are a Fluent key plus arguments (`Message`), never display text.
- `derive.rs`: the seam where the derive step plugs in. The UI only knows the `Deriver` trait
  (`DeriveRequest` in: inputs, previous `inputs.json` and `derived.json`, avatar name, tool paths, cache
  folder; `DeriveResult` out: derived data and input hashes). `CoreDeriver` (the one `default_deriver`
  returns) runs `avipack_core::derive::run` with the job's cancel flag and maps its steps and errors to
  Fluent messages; `StubDeriver` is a test-only fake that needs no Blender.
- `generate.rs`: the same seam for the generation step (`Generator`, `GenerateRequest` / `GenerateResult`;
  `CoreGenerator` runs `avipack_core::generate::run`, `StubGenerator` is the test fake that writes stand-in files).
  `AppState::job` holds either step (`JobOutput`); `finish_build` saves the export's counts into `derived.json`.
  `GenerateResult::finished` is shown in local time through `jiff` (the system time zone, on every OS).
- `update.rs`: the same seam for the updater (`UpdateService`: check, download with progress, install; `CoreUpdates`
  runs `avipack_core::update`, `StubUpdates` is the test fake with no network). `AppState::updates` keeps the last
  check, the found release and its own `Job` (apart from `AppState::job`, so a check never blocks the project's
  step); `AppState::poll_updates` runs the check on start once and takes the job's result each frame.
- additional models (task 043): the merge is `avipack_core::model::additional`, the export's part
  `scripts/blender/avipack_additional.py`; the Inputs tab draws them (`views/input_section.rs`), `InputSet::additional`
  keeps them with their settings (`InputSet::replace_additional` changes one's file, task 045)
- `inputs.rs` (input roles from extensions / Unity project folders, `inputs.json` records) and `settings.rs`
  (`settings.json`, keeping fields it doesn't know) are not UI; they stay in the app crate until another
  crate needs them, then move to `avipack-core`.
- Keys passed to `Message::new` are checked by a test in `jobs.rs`; keys chosen at run time (warning codes,
  subjects) by tests next to their use.
- `views/link/`: the live link's page (task 121, doc/resonite_link/connection.md) with its own state (`LinkState`: the
  `avipack_link::Connection`, made on the first frame with egui's repaint as its wake callback; the port field) and
  strings (`locales/en/link.ftl`). `AvipackApp::frame` calls `views.link.update` every frame, so the connection
  reads its socket and retries whatever page is shown; the page itself is drawn only while `SetupTab::Link` is picked.
  The port is kept in `settings.json` as `resoniteLinkPort` through `Settings::other`, so `settings.rs` knows
  nothing of it. UI tests swap in the fake (`LinkState::use_connector`). `world.rs` holds the avatar list, the
  picked avatar and its last read and drives one reader at a time over the connection each frame; the read
  avatar is built on a thread of its own (`picker.rs`, `summary.rs` draw them). `compare.rs` (task 124) compares
  the last read with the project's side, which `project.rs` builds on a thread of its own from the read data
  (core's `resonite::stand_in`, task 134: no export; UI tests give a GLB instead, `Comparison::use_glb`). `sync.rs` (task 126)
  plans a module's sync on the shown comparison, shows the confirm, guards and hands the batch to `world.rs` (which
  sends it as one more op, then reads the avatar again), checks the read after it and shows the report. Since
  task 132 the comparison and a sync step every frame (`LinkState::update(ctx, state)`), the rows show on the
  module pages through `inline.rs` (the adapter: it implements `views/config/in_game.rs`'s `InGame` trait, which
  the config views know through `Ctx::in_game`; `Views::show` hands the config view the link's hook, every other
  view is drawn by `View::ui`), and the In-world avatar page keeps one count line per module
- `views/`: `top_bar` (app name, project menu with the project folder's entries, Make for chips, Settings), `project_tabs`, `start` (cards),
  `input_section`, `setup_nav` (setup list and badges), `config/` (the editors), `validation`, `build`,
  `results` (the result boxes of Statistics), `messages` (the drawer), `job_status`, `job_question`, `dialogs` (the project menu's), `update_dialog` (release notes, install), `settings`.
- `views/config/`: the config editors, one module per part of the setup list (`variants` is Meshes & variants, with
  the functions that map it onto the data model). Each frame the view edits a copy of the
  `AvatarConfig` and hands it back through `AppState::set_config` when it changed (that saves `avatar.json`);
  `AppState::fill_config_from_defaults` runs the default rules. Editors get a `Ctx` (translations, palette, metrics,
  derived data, targets) and share small helpers (`name_dropdown` over derived names, `choice_dropdown` and
  `seg_choice` over enum values with Fluent keys from `labels.rs`, `made_for`, `Ctx::tr_count` for plural strings, `split` for a list / detail part, `list_row` / `move_keys` / `keep_arrows` for its rows in the
  user's order). `texture_menu` is the right-click / Shift+F10 menu of textures, sets and materials (also used by
  the Inputs tab through `config::input_texture_menu`); it writes through `textures`' own write functions. Every field is labelled for accessibility (`labelled_by`), which the kittest
  accessibility check needs and the tests use to find fields. `menu_tree` is the toggles' menu as levels and the edits on them (task 057; the Toggles part draws it), also copy /
  paste / duplicate and moving a dropped row (task 069); the Toggles part keeps its own undo history. `list_edit` is
  what the lists edited like a file tree share (Toggles, PhysBones; task 077): the edit keys (`read_keys`), the undo
  `History` of a part and a row's right-click menu (`row_menu`, also the menu key / Shift+F10; ticked rows
  `Menu::check` and submenus `Menu::submenu`, task 116); each part keeps its own commands. `marks` says which warning belongs to which row of which page: the badges, the triangles, the jump and the drawer all use it
  (task 160, `AppState::marks`; ui/shell.md, warnings are marked where they are fixed). `in_game` is the hook the live link draws the avatar in the world through (task 132: in-game values,
  Take / Send on the Bones page, the meshes' in-game state; core types and egui only, no link type). `curve_editor` is a
  PhysBone field's ∿ switch and curve editor (tasks 113, 116; the Bones part draws it). `toggles/takeover.rs` is the picked takeover's editor (task 128: its targets and the takeovers' order; what it
  takes is `avipack_core::targets::takeovers`, shared with both writers). `quick_toggle` is "Add toggle" in a mesh's or shape key's right-click menu (task 095): the
  toggle it makes and the menu row, used by `variants` and `shape_keys`; also the toggles a mesh's toggle icon
  opens (task 096, `toggles_of_mesh`; the page change goes through `Ctx::open_toggle`). `sort` is the sortable column headers of
  the config tables (task 098): the click cycle, the sort per table in egui's memory, and sorting a table's rows. `colour` reads and
  writes the menu colour as HEX, RGB or HSV (task 070), and has the `#rrggbb` field with the colour popup
  (`hex_field`, task 094). `slot_preview` is the placement window of a new slot (task 094): the whole avatar in
  `wire_view` with the slot's move / rotate handles as a `wire_view::Overlay` (it gets the pointer before the view
  turns, and draws over the model). `material_preview` is the Textures part's 3D wireframe
  view (task 049): the data and the camera math are `avipack_core::model::wireframe`, read through
  `AppState::model_wireframe` (once per revision, only while Textures is shown) into `Ctx::wireframe`; the view
  builds one egui mesh of thin quads and keeps it while nothing changes. `views/wire_view.rs` is the view shared with
  the Inputs tab's placement preview, with the shared `[ Wireframe | Solid | Texture ]` switch (`Look`, task 054)
  and its note row.
- `views/mod.rs` has the shared file helpers: `file_dialog` (starts in the last folder), `pick_path` (a native
  dialog, or in UI tests the next path queued in `AppState::test_picks`) and `open_folder` (the file manager; does
  nothing in tests)
- `texture_outputs.rs`: the repacking's plan looked up for the views (task 156), cached by revision and config
  (`OutputCache`): `Outputs::map` gives a material's map as a `thumbnails::Texture` (the file each platform gets, or
  the source as it is), `Outputs::file` a written file by name. One per page, handed to its parts (Statistics keeps it
  with what else it made for its `views::Version`).
- `thumbnails.rs`: texture previews. An `Image` is a file as it is or a planned output file (`repack::preview` makes it
  in memory). Only a thumbnail in or near the view asks for its picture. `Thumbnails::get` never blocks: it queues the
  image for a few worker threads
  (newest request first) and answers `Loading` until the decoded image is turned into an egui texture; cached per
  image and size, checked again after `invalidate` (each derive). `thumbnails::show` is the widget; `show_target` the clickable one (a left-click opens the lightbox, a right-click is the caller's texture menu), `preview` a larger image from the same cache (the hover tooltip, the lightbox). The lightbox's open texture lives in egui's temp memory (`open_lightbox` / `lightbox`); `views/lightbox.rs` draws it as an overlay modal (task 074).
- per-frame cost: views rebuild nothing big each frame. Data derived for drawing is cached
  against `AppState::revision`, which goes up whenever the open project, its derived data or the rule warnings
  change; lookups inside lists use a map made once per frame, not a search per row. A view whose data also comes from
  the config keeps it against `views::Version` (`Ctx::version` in the setup pages): a number that changes with the
  revision, the config (compared itself, so no edit is missed) and the language.
- long lists (task 154): a list whose length comes from the avatar or the user (bones, shape keys, meshes, materials,
  textures, variables) is drawn with `widgets::Rows` (`widgets/rows.rs`), in a column or inside an `egui::Grid`. It
  builds only the rows in view and leaves the others blank at the size they had, so the scroll bar, the columns and
  the widgets' ids stay as if all were there. How to build one:
    1. know the number of rows first, filter before the loop (no `continue` in it), then `rows.row(ui, key, |ui| ...)`
       per row and `rows.end(ui)`; in a grid `row` ends the row, and the header row comes before `Rows::grid`
    2. give it the page's version, and put into the key what only the view knows about a row's height (that it is open)
    3. sums and anything else needed from every row go outside the row's closure: it does not run for rows out of view
    4. a row to scroll to, or one that takes more than one grid row, is drawn with `row_kept`
    5. nothing per row that searches or builds a list of all bones (a picker's entries): make it once per version
  When the page's width changes (the setup list or a preview is dragged), only the rows in view follow at once; the
  others are measured when it is let go, and `page::scroll` keeps what is in view in its place.
  A list whose row heights are known can draw only what the viewport shows (`show_viewport_in`, the messages). The
  Toggles tree draws every row: dropping needs every row's place, and its rows are cheap. `cargo test --release -p
  avipack frame_times -- --ignored --nocapture` prints what a frame of each page costs with a large made-up avatar.
- scroll areas are shown with `widgets::ScrollAreaExt` (`show_in`, `show_both_in`, `show_viewport_in`), never
  `ScrollArea::show` (`clippy.toml`), so the middle mouse button scrolls them too (task 164, doc/ui/shell.md)
- `ui_tests.rs`: the whole window driven through `egui_kittest` (clicks, typing, dropped files). The test
  deriver (`StubDeriver`) returns a small sample model (`derive::sample_derived`) for the config editors. With
  `AVIPACK_UI_SNAPSHOTS=<folder>` it also writes PNG renders of each step (needs a wgpu adapter).

## the gizmo (task 094)
Decided: the move / rotate handles of a new slot are drawn by the app on the preview's painter
(`views/config/slot_preview.rs`), not taken from a gizmo crate such as `transform-gizmo-egui`. The previews have
their own camera (`model::wireframe::View`) and no GPU callback; a crate would need its view and
projection matrices built from it, brings its own look (filled 3D arrows and planes) and handles the app doesn't
need (scale, planes, screen space), and its rotation works on a quaternion, while the user edits Euler angles. Drawn
by the app the handles match the TUI look (thin lines, square tips, the palette's colours), each ring changes exactly
one Euler angle (a gimbal: Y about the parent's Y, X about the Y-turned X, Z about the slot's Z), and the pick and
drag math is a few functions with unit tests. `wire_view::Overlay` is the hook: `input` gets the view's response
first and holds the drag while a handle has it, `paint` draws after the model.

## checks
`cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all --check`.
avipack-core's integration tests (`crates/core/tests/*.rs`) are modules of one test binary,
`tests/integration.rs` (`autotests = false`, task 133): one link instead of one per file, and all of them run in
parallel. Tests that need Blender or Painter pass with a "skipped" note when the tool is missing; a Blender run
for the same input is shared between tests (a `OnceLock` per model). When to run which tests: AGENTS.md "tests".

## build profile
Debug builds optimise the dependencies (`[profile.dev.package."*"] opt-level = 2` in the workspace
`Cargo.toml`), our own crates stay at opt-level 0: `cargo run` was too slow to use with unoptimised egui / wgpu /
image decoding, and our code still rebuilds fast. A clean debug build takes longer once; CI and the tests use the
same profile. Release builds are unchanged.
