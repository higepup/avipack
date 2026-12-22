# 139 lists moved with the arrow keys, tidier texture tables
status: done
depends: 069, 080, 101

## goal
Asked for by the user (2026-12-22): the lists lose their Move up / Move down buttons and are ordered with the Up and
Down keys instead, the picked row has no marker any more, and the tables of the Textures page line up.

## scope
- in, lists:
    - the `[ ▴ ] [ ▾ ]` buttons under the lists go. Up / Down move the picked entry in the user's order (toggles,
      variants, PhysBone chains, colliders); several toggles picked together move together and keep their order.
      Alt+Up / Alt+Down stay. Not while a text field, dropdown, slider or preview has the keyboard; the moved row
      stays picked and in view; the Base stays first; egui's focus does not move with the same key press
    - no `▸` on the picked row and no indent left for it: inverse video alone shows it
- in, Textures page:
    - size table: "Result size" centred; headers "Material", "Source size", "Result size"
    - no "Select textures to give them…" text
    - the row checkboxes at the very left, lined up with "Select all"
    - match text with how it matched first: "same name · Body in Example.spp"
    - thumbnails of the same size and spacing in both tables, from one place
- out: page margins, previews on the right and scroll areas (137), the title bar (138); the order buttons inside a
  cycler's options and a takeover's settings (no row is picked there for the keys to move)

## done when
- UI tests: Up / Down with one and with several picked, at the edges, and not while typing
- the Toggles and Textures snapshots show the changes; `cargo test -p avipack` passes

## spec
`doc/ui/shell.md` "the app as built from the mockups" (lists) and "tables sorted by a click", `doc/ui/toggles.md`
"several toggles picked and moved together", `doc/ui/textures.md`
