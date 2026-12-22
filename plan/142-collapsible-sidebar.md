# 142 the setup list collapses to icons, title bar and tab bar the same size
status: done
depends: 137, 138

## goal
Asked for by the user (2026-12-22): "make the topbar and second bars padding consistent, the top bar seems thinner right
now" and "Make the side bar collapseable, so only icons show".

## scope
- in:
    1. the title bar and the tab bar under it have the same height and padding, from `theme::Metrics`; their controls are
       the same height and centred; the window buttons fill the bar
    2. a button collapses the Avatar setup's list to a strip of icons and expands it: names on hover and as accessible
       names, badges as dots, group headings as lines, an own icon for each entry
    3. the state is kept in `settings.json` on this computer, expanded by default
- out: which entries Resonite has (task 141), the lists inside the pages

## done when
- UI tests: both bars measured the same with the same space around their controls; collapse and expand (by keyboard too),
  the rows stay in place, an icon opens its page, the warnings' count is on the icon's entry, the state survives a restart
- the snapshots looked at expanded and collapsed, with badges
- `cargo test -p avipack`, `cargo fmt --check`, `cargo clippy -p avipack --all-targets -- -D warnings`

## spec
- [ui/shell.md](../doc/ui/shell.md) "title bar", "the setup list collapsed to its icons", "margins"
- [architecture.md](../doc/architecture.md) "UI"
- [storage.md](../doc/storage.md) "what goes where"
