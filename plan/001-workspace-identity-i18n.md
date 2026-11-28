# 001 workspace, identity, i18n scaffold
status: todo
depends: -

## goal
A Rust workspace that builds an empty egui window on Windows, Linux and macOS, with the app identity in one place and every UI string coming from Fluent files.

## scope
- in: cargo workspace layout (app crate + library crates as needed), `identity` module (display name, identifier, bundle id, GitHub repo), eframe window titled from identity, Fluent loading from `locales/en/`, runtime language switch (with only English present), `.gitattributes` for consistent line endings, GPL folder for Blender scripts with its own license file
- out: any real feature

## done when
- `cargo build` and `cargo test` pass; the window opens and shows a translated string
- changing the display name in the identity module changes the window title without other edits
- a test fails if a UI string key is missing from `en`

## spec
- doc/distribution.md: naming, license
- doc/ui.md: language
- doc/specification.md: table (Rust, egui)
