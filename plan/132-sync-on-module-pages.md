# 132 ResoniteLink: sync on each module's page, in-game values next to the app's
status: todo
depends: 126, 110

## goal
Syncing is no longer a separate box on the In-world avatar page: each module's page gets it, next to the values it
syncs. On the Bones page each chain (a DynamicBone instance) has **Take** (game → project) and **Send** (project →
game), and every value the app shows has the in-game value next to it in #00c7ff; clicking that blue value takes
just that value. Decided with the user (2026-12-22).

## behaviour (decided with the user; defaults where noted)
- **in-game value next to the app's**: after the app's value field, the in-game value as text in `#00c7ff` (a theme
  colour, e.g. `Palette::in_game`), e.g. `Elasticity [ 0.6 ]  0.55`. Shown only while connected, with an avatar
  picked and compared, and the chain matched. Choice made here: shown **only when it differs** (same comparison as
  the rows: `same_value`); when equal a small `#00c7ff` dot after the field instead (hover: "Same in the game"), so
  the user sees the value was checked without a column of duplicates. A value the world drives shows "driven" in
  the same colour, not clickable. Hover on the blue value: "In the game: <value>. Click to take it into the project."
- **click a blue value** → that one value goes into the project as one undoable edit (the config's normal edit and
  undo path); the dot / value updates from the last read (no new read needed: after the edit they are equal)
- **Take** on a chain: every in-game value of that chain (values, per bone radius / collide, colliders where the
  project has them) into the project as **one** undoable edit. Writes into the system the chain uses for Resonite
  (the Dynamic Bone override when both targets; opens it, ticked, if it was closed; only-Resonite: the Dynamic Bone
  box). A different bone list is not taken (the bones come from the model): it stays a note
- **Send** on a chain: the existing write path for that row (`Pick::Rows`), with its confirm box ("Write to the
  avatar in Resonite") unchanged; shown under the chain on the Bones page
- page-wide, at the top of the Bones page while compared: **Take all** (every matched chain that differs, one
  undoable edit) and **Send all** (`Pick::All`, as "Sync all" before, confirm box stays). Both greyed while anything
  is read, built, planned or written, and when nothing differs
- **icons** (painted, `widgets/tree.rs` `Icon` style like `Icon::Play` / `Icon::Pause`; the egui fonts lack the
  glyphs): `Icon::Take` (an arrow coming down into a tray: into the app) and `Icon::Send` (an arrow going up out of a
  tray: out to the game); both buttons carry their icon and the word; the blue in-game value needs no icon
- **chains only in the game**: a small group **Only in the game** at the end of the Bones page's chain list, one row
  per world-only chain (its root bone; host slot path on hover). Choice made here: **Take** creates a project chain
  from it (root bone, bones left out from its bone list, its values into the Resonite system as above) only when all
  of its bones exist in the model, else greyed with the reason ("<bone> is not in the model"); **Send** offers its
  removal as before (the confirm lists the removal)
- **chains only in the project** (not in the world): no blue values; Send adds it (as Sync did); Take greyed
- **when in-game values update**: on Refresh (on the Bones page, a small Refresh next to Take all / Send all, and on
  the In-world avatar page) and right after a Send (the write path's read again); no background polling
- **the In-world avatar page** keeps connecting, the avatar list, picking, the read summary and the variant +
  Compare; its comparison result box and Sync buttons go. Instead one muted line per module with its counts and a
  link to its page ("Dynamic bones: 2 differ · 1 only in the game → Bones", "Meshes: all same → Meshes")
- **the meshes module's comparison** (choice made here): on the **Meshes & variants** page, in the meshes table, next
  to each mesh's On / Visible the in-game state in `#00c7ff` only when it differs ("off" / "hidden"), the dot when
  the same; material slot / shader differences as a blue marker on the row with the details on hover. Read only:
  the meshes module has no sync (turning a mesh On needs a new import), so no Take / Send there and the blue value
  is not clickable; driven `Active` shows "driven". Meshes only in the game: a muted "Only in the game" line under
  the table listing them

## scope
- in: link: a module API the pages call, no link logic in the config views (doc/resonite_link.md, rules: module
  seclusion): per module, the matched row for a project item (chain by root bone; mesh by name), per field the
  in-game value as `Shown` and whether it differs or is driven, and for dynamic bones a `take(row) -> edit` that
  turns in-game values into a config edit (the module knows Resonite's member names → core's
  `DynamicBoneSettings` fields; the view only applies the returned edit). The view asks through a thin adapter in
  `views/link/` (e.g. `views/link/inline.rs`: `in_game_value(ui, field)`, `take_send_buttons(ui, row)`) so
  removing the link crate and folder leaves the config views building (the hooks compile to nothing / are behind
  the link module's public functions with no link types in config views)
- in: `crates/app/src/views/config/physbones.rs`: the value rows (`slider_row`, `metres_row`, `check_row`,
  `xyz_row`, `per_bone_ui`, `dynamic_bone_columns`) call the adapter after the field; the chain header gets Take /
  Send; the page top Take all / Send all / Refresh; the "Only in the game" group; the confirm box (moved from
  `views/link/sync.rs`, which keeps drawing it, now called from the Bones page)
- in: the Meshes page (`views/config/variants.rs`, the meshes table): the in-game state as above
- in: `views/link/compare.rs`: the result box and `module_part` / Sync buttons go; the per-module count lines with
  links stay; `views/link/sync.rs` keeps the plan / write / report state and drawing, called from the Bones page
- in: `widgets/tree.rs`: `Icon::Take`, `Icon::Send`; theme colour for in-game values; strings in
  `locales/en/link.ftl`
- out: new sync modules (colliders, toggles, materials etc.); taking meshes' state; background polling; changing
  the write path or the guard

## done when
- UI tests: with the fake connected and a chain differing, the in-game value shows in #00c7ff next to the app's
  (and only the dot when equal); clicking it takes the value and undo restores the old one; Take on a chain takes
  all its values as one undo step; Send on a chain writes via the fake and afterwards the values match (no blue
  values left, dots); Take all / Send all; a world-only chain in "Only in the game" with Take greyed when a bone is
  missing and Take creating the chain when all exist; the Meshes page shows an in-game "off" in #00c7ff; the
  In-world avatar page no longer has the comparison box or Sync buttons, only the count lines
- link tests: the module API (row for a chain, field values, `take` edits) for dynamic bones and meshes; a test
  that the config views use only the adapter (no `avipack_link` paths in `views/config/`)
- docs: doc/ui/bones.md (new section "in-game values, Take and Send (task 132)"), doc/ui/meshes.md (in-game state),
  doc/ui/in_world.md (the comparison and sync sections replaced; old behaviour to doc/history/),
  doc/resonite_link/compare_sync.md (the module API, Take), doc/resonite_link.md module table if the column changes
- fmt, clippy, workspace tests pass

## spec
- [resonite_link.md](../doc/resonite_link.md) rules, modules
- [resonite_link/compare_sync.md](../doc/resonite_link/compare_sync.md) the comparison; dynamic bones, the first
  sync, and the write path
- [ui/in_world.md](../doc/ui/in_world.md) the comparison with the project; syncing dynamic bones
- [ui/bones.md](../doc/ui/bones.md) Bones, a default system per target and overrides; curves and Resonite's per
  bone settings
- [ui/meshes.md](../doc/ui/meshes.md) meshes & variants (task 037)
- [architecture.md](../doc/architecture.md) UI structure (widgets, theme) for the icons and colour
