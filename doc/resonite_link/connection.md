# The connection and the avatars in the world
Part of the live link docs ([resonite_link.md](../resonite_link.md), which holds the rules, conditions, layers, reading, matching, the project's side and the modules): what tasks 121 and 122 built: the connection, the avatar list.

## the connection (task 121)
- `protocol`: `Request::RequestSessionData` (more requests come with the tasks that use them); `Response` keeps
  `$type`, `sourceMessageId`, `success`, `errorInfo` and the other fields as JSON (`null` reads as left out);
  `SessionData` (`resoniteVersion`, `resoniteLinkVersion`, `uniqueSessionId`). `CHECKED_LINK_VERSION` (0.13.1.0) is
  the ResoniteLink the code was written against; another one connects, the page shows a note. Typed values
  (`$type` on members) come with reading (task 123)
- `queue`: message ids `avipack-<n>`, counting on across reconnects so an old answer never matches a new request;
  one request in flight; answers matched by `sourceMessageId` (an answer with the id that can't be read fails the
  request, one without a matching id is ignored and counted); a timeout per request (30 s by default, 10 s for the
  session data); on a dropped socket the request in flight and every waiting one fail as dropped. Time is passed in
- `socket`: the `Connector` / `Socket` traits (the real one and the fake); the real one opens `ws://localhost:<port>`
  (each local address in turn, 3 s each, handshake 5 s) on its own thread, 1 GiB message and frame limit, reads
  with a 10 ms timeout so queued messages go out between reads, closes in order when dropped, and calls a wake
  callback (egui's repaint) after each event
- `connection`: `Disconnected` → `Connecting` → `Connected` (session data `Waiting` / `Known` / `Unknown` when the
  question failed; the connection stays) → `Lost` (`Dropped` when it was open, `NotReached` when it never opened:
  ResoniteLink off, another port), retried every 3 s until it is back or the user disconnects. Each connection asks
  `requestSessionData` first; `Event::Session { same_session }` compares its `uniqueSessionId` with the previous
  connection's (task 122 keeps the picked avatar only in the same session); `Event::Dropped` when an open
  connection drops
- `fake`: one port, ResoniteLink on / off, answering or not, failing every request, dropping its connections, a new
  session; it records the requests it got. Answers `requestSessionData`; anything else fails as unsupported until a
  task teaches it

## the avatars in the world (task 122)
- `protocol`: `Request::GetSlot` / `GetComponent` (and the definition requests of task 123), `Request::from_value`
  for the fake; `Response::take_slot` / `take_component` read `data` into `Slot` / `Component` (members stay JSON;
  `null` reads as left out); `Response::bytes` is the size of the answer's text; `is_type` matches a full type
  name by its short name (generic arguments ignored); `LinkError::is_not_found` for Resonite's
  `... not found.` answers
- `step`: the readers are sans-I/O (`Step::Send` / `Waiting` / `Done`, `Reader::complete`); `step::Driver` runs one
  over the connection, one request at a time, each frame (the app) or until done (`step::run`, tests)
- `avatars`: `AvatarFinder` reads `getSlot("Root", 0, false)`, then each child of `Root` with depth -1 and no
  component data (components still come with id and type), one at a time. A child that answers "not found" is
  skipped and counted (`not_read`); any other failure fails the refresh (no partial list). `classify`: an avatar is
  the outermost slot with `AvatarRoot` or `BipedRig`, depth first in child order, nothing below it searched; below
  a child of `Root` with `UserRoot` it is worn by that user (`user_name`: `User <noparse=N><name> (<tag>)` → the N
  characters after the tag, else the slot name without `User ` and ` (...)`), elsewhere standing (`path`: the slot
  names from below `Root`). Worn avatars first, then standing ones in walk order. Mesh count:
  `SkinnedMeshRenderer` + `MeshRenderer` in the subtree. `into_parts` also hands back the world tree it read
  (task 123 places outside assets with it). `Picked` (slot id, name, `uniqueSessionId`) and `check_picked`: gone
  when the id is not in the list or the session differs
- the app (`views/link/world.rs`): every connection whose session is known reads the list; a new session forgets
  the list and the picked avatar (saying so), a reconnect to the same session keeps the pick and reads the list
  again; Disconnect forgets all. While anything is read, Refresh list and Pick are greyed (one read at a time)
- the test world: `crates/link/tests/fixtures/world.json` (1 MB, the `data` of `getSlot("Root", -1, true)`), with
  `tests/fixtures/responses/` the literal answer shapes it was checked against. `Root`'s children: `Light`,
  `Ground` (not avatars); a user `User <noparse=8>TestHost (ID2B00)` wearing an Avatar Creator avatar (from the
  `humanoid-creator` reference package) beside its controllers; a user wearing nothing; `Assets` with the worn
  avatar's and the imported model's `<name> - Assets` slots (the same name twice); `Avipack Humanoid`, a standing
  avatar exactly as avipack's writer builds it (avatar setup, voice, the avatar standard); `Test Avatar`, the
  writer's full sample (materials, menu with toggles, an exclusive group and a slider, toggle logic, two dynamic
  bone chains, colliders; both in the layout before task 147, `Toggle logic` and the proxies on the root) without avatar setup, so not offered; `Props/Shelf/Avipack Humanoid.glb`, an imported
  model with only a `BipedRig`. On `Root` itself a `StaticTexture2D` the worn avatar's first material uses. Built
  from avipack's own package output and the reference packages by `crates/link/tests/fixtures/build_fixtures.py`
  (its docstring says how); value `$type`s and reference target types are guessed where a package does not say
  them, slot names, the tree, component types and order and which member points at which are exact
- `fake`: answers `getSlot` (depth and component data cut as Resonite does, children below the depth as
  references with `null` fields), `getComponent` anywhere in the world, the two "not found" shapes, and the
  definitions (made up from the world's components, the drive members from a table); `set_world`, `edit_world`,
  `remove_slot`, `set_gone` (an id answers "not found"), `request_log`
