# 136 ResoniteLink: refresh the synced fields a page shows when it shows them
status: done
depends: 132, 135

## goal
Asked for by the user (2026-12-21): when the UI shows synced fields, they must be fresh from Resonite. Example: on
the Bones page with the left breast chain open, opening the right breast chain re-reads the right breast's values
from Resonite. ResoniteLink has no change subscription (only request / response; upstream ResoniteLink #63 and
#133 are open), so this is a targeted re-read when an item is shown, not observing.

## behaviour
- whenever a page starts showing an item with in-game values (a chain opened / selected on the Bones page, the
  Meshes page opened, the In-world counts shown), the app re-reads just the world components behind that item (the
  matched chain's `DynamicBoneChain` and the bone slots it lists; a mesh's slot, renderer and its materials) in one
  batched read, and updates the in-game values and the comparison for those keys only
- re-read once per showing (not every frame); a second showing of the same item within a short time (2 s, counted
  from the last read of it, a full read counting for every item) reuses the last values. A small "reading…" marker
  on the item while it runs; on failure the old values stay, with a warning marker
- a full Refresh still re-reads everything (matching may change); the targeted re-read keeps the current matching
  (the ids) and falls back to a full read when a component or slot id is gone ("not found") or what came back no
  longer fits the read (a renamed slot, a reference to something the read does not hold, the wearer away)
- seclusion: modules say which world ids an item needs (a new `Module` method, `ids_for(cx, row)`); `live` gets a
  partial update that replaces those keys in the read; matching and compare run again on the patched read

## scope
- in: `Module::ids_for` (dynamic bones, meshes); `live`: the batched targeted read (sans-I/O) and the patch of a
  read by id; the fake answers reads inside a batch; the app: what counts as showing, the reuse window, the
  markers, the fallback to a full read
- out: background polling (the user chose no polling); subscriptions

## done when
- tests against the fake: opening a chain re-reads only its ids (the requests the fake saw counted); values changed
  in the fake show after opening; reopening within the window does not re-read; a gone id falls back to a full
  read; a failed read keeps the old values with the marker; a UI test on the Bones page switching chains
- docs: doc/resonite_link/read.md, doc/ui/bones.md, doc/ui/meshes.md, doc/resonite_link.md (layers)
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

## spec
- [resonite_link.md](../doc/resonite_link.md) "rules", "layers in `avipack-link`", "matching for the comparison"
- [read.md](../doc/resonite_link/read.md) "reading the picked avatar"
- [compare_sync.md](../doc/resonite_link/compare_sync.md) "the comparison", "the module API the pages use, and Take"
- [ui/bones.md](../doc/ui/bones.md) "in-game values, Take and Send"; [ui/meshes.md](../doc/ui/meshes.md) "the
  in-game state"

## result (2026-12-21)
- **link crate**: `Module::ids_for(cx, row)` (dynamic bones: the chain component and its bone slots; meshes: the
  slot, renderer and used materials); `live/patch.rs`: `PatchReader` (one `dataModelOperationBatch` of
  `getComponent` / `getSlot` depth 0), `LiveAvatar::patched` (by id, member ids anew, driven marked again from the
  read's `drive_paths`), `PatchError::{Gone, Changed, Failed}`; the fake answers reads inside a batch
- **app**: `views/link/refresh.rs` (`Item`, `Refresher`: what counts as showing, the window, the markers);
  `World::reread` (one item after another, after any full read, sync write or list read; a full read covers the
  queued ones); `LiveRead::full_at` (the project's side is looked at again and a sync's write is checked only on a
  full read); a Send waits while a re-read is under way
- **decisions taken here**: the reuse window is 2 s from the item's last re-read or the last full read (a full read
  counts for every item); "showing" is drawn this frame and not the last one; items are the open chain (by its
  Resonite root bones), the compared variant's meshes table, the In-world count lines (every module's items); the
  "reading…" marker waits 300 ms so a quick re-read does not flash; "not read again" without a ⚠ (the UI font has
  no such glyph); nothing is re-read while a full read, a sync, a waiting Send or the project's side build is under
  way; a renamed slot, a changed component type, a reference to something not read and the wearer away fall back to
  a full read, like "not found"
- not checked live: whether Resonite's batch takes reads (doc/testing/resonite.md, steps 46-48)
