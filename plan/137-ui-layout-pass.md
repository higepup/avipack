# 137 UI layout pass: previews on the right, margins, no "set up toggles myself"
status: done
depends: 037, 100, 103, 128, 129, 136

## goal
Asked for by the user (2026-12-22) after using the app: the same margins everywhere, and every preview on the right
and never scrolled away. The rest of the request is split off: the title bar is task 138; the list keys, the marker
of the picked row and the Textures page's tables are task 139.

## scope
- in:
    1. one set of spacing constants (`theme.rs`) for panels, pages, sections, tables and previews
    2. every page with a preview is split the same way: content on the left, preview on the right (one helper)
    3. the toggle preview has a switch between Off and On at its top (a cycler: its choices; a slider: its value);
       it only changes the preview, never the config
    4. the "I set up the toggles in Unity / Resonite myself" switches are removed with everything behind them
       (`ownToggles`: the config field, the checks, the greying and notes, strings, tests, docs). Decided by the user
       (2026-12-22): it should never have been an option, whoever sets toggles up themselves can ignore the built
       ones. An old `avatar.json` that has the field loads without a message and builds its toggles; the next save
       drops it. The per-toggle "Made for" switch stays
    5. only the left part of a page with a preview scrolls
- out: a preview on the Shape keys page (it has none), the new slot's placement window, the title bar (138),
  the list keys and the Textures page's tables (139)

## done when
- UI tests: the preview stays while the left side scrolls; the state switch changes the preview and not the config
- a config test: an old file with `ownToggles` loads and builds its toggles
- the UI snapshots of every tab and setup page looked at before and after, also in a narrow window
- docs: doc/ui/ (shell, toggles, toggle_editor, previews), doc/config/targets_variants.md, doc/history/
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

## spec
- [ui/shell.md](../doc/ui/shell.md) "design decisions", "the app as built from the mockups", "the side list is
  resizable"
- [ui/previews.md](../doc/ui/previews.md) "material preview", "mesh preview"
- [ui/toggle_editor.md](../doc/ui/toggle_editor.md) "the toggle preview"; [ui/toggles.md](../doc/ui/toggles.md)
- [config/targets_variants.md](../doc/config/targets_variants.md) "excluding toggles"
- [architecture.md](../doc/architecture.md) "UI"
