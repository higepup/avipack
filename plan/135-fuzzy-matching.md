# 135 ResoniteLink: find things after renames, a match score per module
status: done
depends: 124, 126, 132, 134

## goal
Reported by the user (2026-12-21): users rename parts of the path in Resonite (e.g. the slot above the armature,
"ContentRoot"), and then nothing matched: none of the dynamic bone chains were found, because both sides are
matched by the full slot path below the avatar root. Also: pressing Take on a chain shown only in the game left the
chain saying "Not in the game: Send adds it" (the new project chain still could not be matched through the renamed
path), and Take on such a chain added a new project chain even when the project already had one with the same
bones (a duplicate).

Matching becomes heuristic: exact path first, then, per item, stable evidence that survives a rename. Every match
gets a score, the pages show how well each module matched, guesses below a threshold are flagged before a Send
writes them, and the user can link an item by hand.

## decided with the user (2026-12-21)
- **heuristics instead of exact paths only**: exact path first; then a fallback per item on stable evidence: bone
  names (a chain's root bone and bone list), mesh names, the slot name plus its parent chain tolerant to renamed /
  inserted / removed intermediate slots (e.g. ContentRoot renamed), component types, material names (shape key
  names are not readable in the world: doc/resonite_link.md, reading)
- **a score 0-100 % per match**; per module the overall match score next to the module ("Dynamic bones · 92 %
  matched"): the Bones page's top line, the Meshes page, the In-world page's count lines; per item when below
  100 %
- **guessed matches below a threshold (default 90 %) are sent, but flagged**: the confirm lists them separately
  with their score before Write. Exact matches as before. The write guard is unchanged (targets must still be
  inside the picked avatar)
- **manual link**: an unmatched (or wrongly matched) project item can be linked by hand to a game item with a
  "Match with…" dropdown (game items of the same kind, best guesses first with their score); kept for the session
  only (cleared when another avatar is picked or on reconnect; there is no avatar id). A manual link scores 100 %
  and shows as "linked by hand"
- **module seclusion kept**: one shared matcher in `compare` (generic: candidate scoring over keyed trees), the
  modules supply their evidence; no module calls another
- **Take on a chain only in the game whose bones equal an existing project chain's takes into that chain**, never
  adds a second one, and links the two for the session, so the chain shows matched right after

## scope
- in: `link::compare` matcher: slot correspondence between the project's tree and the read (by hand, exact path,
  name with its place, renamed parents from their children, component types and module evidence), each match with
  a score and how it was made (exact, guessed, by hand); the read re-keyed into the project's paths ("aligned"), so
  every module compares and plans as before on matching paths, while ids and the guard stay the read's
- in: `Module::evidence` (dynamic bones: a chain host's bone names; meshes: material names and renderer type) and
  `Module::pins` (what a manual link of two rows pins: a mesh slot; a chain's host and bones)
- in: per row and per module score; the confirm's "matched by a guess" list (score below 90 %)
- in: the app: manual links in the comparison's state (cleared on pick / reconnect), "Match with…" on the Bones
  page (a chain not matched or guessed) and on Meshes & variants (a mesh not matched or guessed); the score in the
  count lines; Take's duplicate fix
- out: persisting manual links; geometry-based matching (ResoniteLink can't read mesh data)

## done when
- tests (fake world): a renamed ContentRoot still matches every chain and mesh at a high score; an inserted extra
  slot and a removed one; two candidates: the better one wins and the score shows; below-threshold matches flagged
  in the confirm; a manual link overrides and clears on a new pick; Take on a world-only chain equal to a project
  chain takes into it (no duplicate) and then shows matched; the module score shows in the UI (UI test)
- docs: doc/resonite_link.md matching (rewritten as the current behaviour), doc/resonite_link/compare_sync.md,
  doc/ui/bones.md, doc/ui/meshes.md, doc/ui/in_world.md
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

## spec
- [resonite_link.md](../doc/resonite_link.md) "rules", "matching for the comparison", "modules"
- [compare_sync.md](../doc/resonite_link/compare_sync.md) "the comparison", "dynamic bones, the first sync",
  "the module API the pages use, and Take"
- [ui/bones.md](../doc/ui/bones.md) "in-game values, Take and Send"; [ui/meshes.md](../doc/ui/meshes.md) "the
  in-game state"; [ui/in_world.md](../doc/ui/in_world.md) "the comparison with the project"

## result (2026-12-21)
- **matcher**: `crates/link/src/compare/matching.rs` (`align`, `Matching`, `Score`, `Link`); passes by hand,
  exact, name (level by level), renamed parents (from their children), evidence (component slots); the scoring is
  in doc/resonite_link.md, matching for the comparison. The read is re-keyed into the project's paths, so the
  modules' compare and plan are unchanged apart from setting scores; ids and the guard stay the read's
- **seen on the fake**: the humanoid with its `Model` slot renamed: every chain and mesh same, guesses at 99 %, the
  module scores 99 %; an inserted and a removed slot under 100 % but above 90 %; the tail's own slot renamed
  (`Tail_old`) is found from its chain, place and children below 90 %, flagged, and the Send still writes it
- **the Take duplicate**: confirmed. `views/config/physbones.rs` pushed a new chain on every Take of a chain only
  in the game; when the matching had missed the project's chain (the renamed root) that was a second chain with the
  same root and bones, and it stayed "Not in the game". Now it takes into the existing chain and links the two
- **decisions taken here**: a `.001` suffix is part of a name (Blender numbers a chain's bones so; stripping it
  matched `Tail` to `Tail.001`); the module score counts the fewer of the two one-side kinds as misses, so a chain
  simply new in the project does not lower it, but a project chain and a game chain both left over do; the
  threshold is a constant (90 %), no setting; manual links live in the app's `Comparison` (session only), cleared
  by `World::generation` (pick, connect, Disconnect)
