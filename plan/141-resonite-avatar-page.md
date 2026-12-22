# 141 Resonite's Avatar page: first person, materials and menu as sections
status: done
depends: 040, 091, 121, 137

## goal
Asked for by the user (2026-12-22): one Avatar page for Resonite instead of four small ones, without what nobody
needs to see or switch there.

## scope
- in:
    1. First person, Materials and Menu are sections of Platforms > Resonite > Avatar; their entries leave the setup
       list (Avatar, Avatar Standards and In-world avatar stay). Order: Avatar, Blink keys, First person, Materials,
       Context menu; side by side where the page is wide enough
    2. the lines "Humanoid bones", "Eye bones", "Visemes" and "Face tracking keys" go; the message about a missing
       humanoid says which bones it needs
    3. the "Eyes look around" checkbox and `resonite.eyeLook` go: eye look is always set up when there are eye bones.
       An old `avatar.json` with the field loads without a message, its value is ignored, the next save drops it
    4. In-world avatar: the box "Before you connect" becomes part of the ⓘ of "Connect to Resonite"; a lost or failed
       connection says itself what to check
- out: avatar protection, the blink keys, Avatar Standards, the Toggles page (140)

## done when
- a core test: an old file with `eyeLook` false still gets eye look
- UI tests: the sections work on the Avatar page, the warnings count there; the conditions are in the hint
- the page's snapshots looked at, about 1100 and 1920 wide
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

## spec
- [ui/resonite_pages.md](../doc/ui/resonite_pages.md) "the Avatar page", "Resonite's pages in the setup list"
- [ui/in_world.md](../doc/ui/in_world.md) "the live link's page"
- [config/resonite.md](../doc/config/resonite.md) "avatar setup"
- [resonite_avatar.md](../doc/resonite_avatar.md) the user's choices, "eyes"
