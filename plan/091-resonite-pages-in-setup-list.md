# 091 Resonite's pages as setup list entries, no tab row
status: done
depends: 087

## goal
Platforms > Resonite loses its row of tabs: Avatar, First person, Materials, Menu and Avatar Standards become entries
of the Avatar setup list, indented under Resonite.

## scope
- in: the setup list entries under Resonite (`SetupTab`, `views/setup_nav.rs`), selecting them, their icons (existing
  ones only, as doc/ui.md lists) and badges (`fix_tab` per page, the sum on Resonite); remove the tab row from `views/config/resonite.rs`
- in: translations; the UI tests that open the Resonite tabs open the entries instead
- out: what the pages show (088 and 089 change Avatar Standards)

## done when
- the setup list shows the five Resonite entries and each opens its page; no tab row (UI test)
- a Resonite warning's badge is on the page that fixes it and summed on Resonite (UI test)
- a project without Resonite shows none of them
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/ui/resonite_pages.md: Resonite's pages in the setup list; setup list
