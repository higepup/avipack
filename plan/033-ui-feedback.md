# 033 UI feedback from the first try
status: done
depends: 024, 025, 010

## goal
Act on the feedback from trying the app (`cargo run`): a calmer, faster UI, texture thumbnails, variants that
remove things instead of showing / hiding them, and a Painter run the user knows about and can avoid.

## scope
- in:
    - the warnings list in its own scrollable region of the layout (it never grows the page)
    - collapsing groups and dropdowns in the config editors start closed; long lists and per-frame work kept cheap
    - 2D thumbnails of texture maps and files wherever textures are listed (decoded off the UI thread, cached,
      placeholder while loading, error icon when unreadable)
    - dependencies optimised in debug builds (`[profile.dev.package."*"]`)
    - variants list what they remove (meshes, clones); config, schema, editor and docs follow
    - a notice before Painter opens in a derive run (continue or skip the `.spp` files), a "never launch Painter"
      setting, and what to do when Painter can't start or export
- out: the prefab writer (019) and the Resonite package (023) that act on removed meshes; the results view (026)

## done when
- UI tests (`egui_kittest`): the warnings sit in their own scroll area, shape key groups start closed, the variant
  editor removes a mesh, the Painter notice can continue or skip
- core tests: a variant's `removed` list round-trips, the schema is regenerated
- `.spp` inputs with "never launch Painter" on get an info warning and no Painter run
- the Painter error warnings say how to export the textures by hand
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all --check` pass

## spec
- doc/ui/messages.md: warnings, config, texture thumbnails, Painter notice
- doc/config.md: variants
- doc/app_control.md: Painter session, Unity prefab variants
- doc/mapping.md: variants in Resonite
- doc/architecture.md: UI, build profile
