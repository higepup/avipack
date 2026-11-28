# architecture
How the code is laid out. Decisions about behaviour stay in the other docs; this file only says where code goes.

## workspace
One cargo workspace (`Cargo.toml` at the root, every crate under `crates/`, shared version/edition/lints).

| Crate | Folder | Kind | Holds |
| --- | --- | --- | --- |
| `avipack` | `crates/app` | binary | the eframe/egui window and UI code only; no logic that tests need |
| `avipack-core` | `crates/core` | library | everything that is not UI: `identity` now; later storage, config/derived model, tool runner, Blender/Painter control, Unity and Resonite writers, each as a module |
| `avipack-i18n` | `crates/i18n` | library | Fluent loading, language switching, the key test |

Keep `core` as one crate until a part of it gets heavy to compile or needs its own dependencies that the rest
doesn't (e.g. a Unity writer or Resonite writer); then move that part into its own `crates/<name>` crate.
UI crates depend on libraries, never the other way round.

Other folders:
- `locales/<lang>/*.ftl`: translations, embedded at build time by `crates/i18n/build.rs` (a new language is a new folder, no code change)
- `scripts/blender/`: Python scripts run in Blender, GPL-2.0-or-later (own `LICENSE`); the rest of the repo is MIT
- `scripts/painter/`: Python scripts run in Substance Painter, MIT
- scripts are embedded with `include_str!` and written to the run's work folder; both folders hold an `avipack_bootstrap.py` wrapper (doc/app_control.md, running scripts)
- `references/`: example code only, not shipped
- `doc/`, `plan/`: specification and tasks

## identity
`avipack_core::identity` is the only place with the app's name, identifier, bundle id (organisation still a
placeholder) and GitHub repo. Everything name-related derives from it (doc/distribution.md, naming).
The cargo package / binary name `avipack` is written in `crates/app/Cargo.toml` and is renamed by hand.

## translations
- every UI string goes through `Localizer::tr("key")` / `tr_args("key", &args)` with the key as a string literal
- `crates/i18n/tests/keys.rs` scans `crates/*/src` for those calls and fails if a key is missing from `en`; it
  also checks that every `.ftl` parses, other languages only have keys `en` has, and that no string types the
  app's name (use `{ $app }`, filled from the identity)
- a key missing from the current language falls back to English, then to the key itself
- the chosen language is kept in the app settings once storage exists (task 002)

## checks
`cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all --check`.
