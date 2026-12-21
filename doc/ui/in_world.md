# In-world avatar (the live link's page)
Part of the UI docs ([index](../ui.md)): the In-world avatar page: connecting, the avatar list, the picked avatar's read, the comparison, syncing dynamic bones (the link itself: doc/resonite_link.md).

## the live link's page (task 121)
- the last entry under Resonite in the setup list, **In-world avatar** (icon `Avatar`, no badge), only while Resonite
  is a target; drawn by `views/link/` (doc/resonite_link.md), not by the config editors, and it needs no read
  project. A project without Resonite has no entry; an open page falls back to Meshes & variants
- box **Connect to Resonite** (ⓘ: what it is for, that it only reads): a grid
  - **Port**: a text field (placeholder `e.g. 41234`; warning line and "A port is a number from 1 to 65535." while
    the text is not one), then `[ Connect ]` (primary, greyed while there is no port; Enter in the field also
    connects) or, while connected, connecting or retrying, `[ Disconnect ]` (Enter with another port connects to
    that one). The port is remembered in `settings.json` on Connect and filled in the next time
  - **State**: Not connected (muted) / Connecting to port n… / Connected to port n, waiting for Resonite's answer…
    / Connected to port n (success colour) / Connected, but Resonite did not say which version it is (warning, the
    reason on hover) / The connection was lost. Trying again in n s… / Resonite was not reached on port n. Trying
    again in n s… / Trying port n again… (warning; the socket's reason on hover). It retries every 3 s until it is
    back or the user disconnects
  - **Resonite** and **ResoniteLink**: the versions `requestSessionData` answered, `–` until known (always listed,
    so the page does not jump)
  - under the grid, in the warning colour, when ResoniteLink is not the version the app was checked with (0.13.1.0):
    "<app> was checked with ResoniteLink 0.13.1.0. With this version something may not work." Only the ResoniteLink
    version is compared: the Resonite version changes with every release, a note for it would always show
- box **Before you connect**: the conditions as a list: host the session as Builder or Admin; the world must allow
  ResoniteLink; switch it on in each session (Dash > Session > Settings > Enable ResoniteLink), type the port it
  shows; the app on the same computer as Resonite; nothing in the world is changed, the app only reads

## the avatar list (task 122)
- box **Avatars in your world** (ⓘ: what it lists, that nothing is written), under Connect to Resonite while the
  session is known: `[ Refresh list ]` (greyed while anything is read) and "Looking through the world…" while the
  list is read; then a grid, one row per avatar: name (bold when picked) | where, muted: "Worn by <user>", "In the
  world", "In the world, under <parent> / <parent>" | "n meshes" | a "not set up" tag on a model with only a
  humanoid rig (hover: what still works) | `[ Pick ]`, or "Picked" (success colour) on the picked one. "No avatars
  were found in the world." when there are none; "n parts of the world could not be read" when children of `Root`
  went away during the read; "The world could not be read: <why>" when a refresh fails
- the list is read after every connection; when the picked avatar is gone (not in a refreshed list, or a new
  session), the box says "The avatar you picked (<name>) is no longer in the world. Pick it again from the list."
  in the warning colour until another is picked

## the picked avatar's read (task 123)
- picking an avatar reads it at once; a box **Picked: <name>** (ⓘ: what it is, that Refresh reads again) sits
  between Connect to Resonite and the list while an avatar is picked: `[ Refresh ]` (greyed while anything is read)
  and "Reading the avatar…"; a grid **Meshes**, **Materials**, **Toggles**, **Sliders and cyclers**, **Dynamic bone
  chains** ("2 (14 bones)"), **Read in** ("0.6 s, 621.1 KB, 121 requests"), **Last read** (local time to the
  second); under it, muted, "n assets outside the avatar were read with it", in the warning colour "n assets
  outside the avatar could not be read", and "The wearer was away: …" when the away swap was undone. A model that
  is not set up says that its face and first person parts show as missing. A failed read: "The avatar could not
  be read: <why>"; a gone avatar: the box goes, the list says so (task 122)

## the comparison with the project (task 124)
- a box **Compare with the project** (ⓘ: what it compares, that Refresh compares again, that driven values are
  listed as driven, that nothing is written) under the picked avatar's box: `Variant [ Base avatar ▾ ]` (the base
  avatar and every variant built for Resonite; greyed while the project's side is built) and `[ Compare ]`
  (primary; greyed until a read is in and while anything is read or built). Before the first Compare a muted line
  says to pick the variant the avatar was made from and that the first time exports the model in Blender
- while the project's side is built: "Exporting the model in Blender for the comparison…" (the first time and
  after the project changed) or "Building the project's side…" (another variant). Errors in the warning colour:
  Blender not found, "The project's side could not be built: <why>"; "This variant is not built for Resonite."
- the result, per module (meshes and materials; dynamic bones from task 126): its name bold, then its counts ("2 same · 1 only in
  the project", only the kinds that occur; success colour when nothing differs, else warning); a grid row per
  thing: name (the slot path on hover), kind (Same green; Differs, Only in the project, Only in the world warning;
  Not comparable muted), then muted details one per line: "active: on in the project, off in the world", "shader
  of material 1: XiexeToonMaterial in the project, PBS_Metallic in the world", "Driven in the world: material 1",
  why a row is not comparable
- after Compare, each new read (Refresh) is compared again at once; the project's side is built again only when the
  model, the derived data or the config changed, or for another variant

## syncing dynamic bones (task 126)
- the comparison shows a second part, **Dynamic bones**: a row per chain (its root bone; the host slot path on
  hover), kind, then muted details: each value "Elasticity: 150.0000 in the project, 40.0000 in the world" (named as
  Resonite names them), "bones: …", "radius of <bone>", "collision of <bone>", "<bone> moved by the chain",
  "colliders: …", "Driven in the world: Elasticity", and notes: the chain is replaced (its bones changed), a rest
  pose differs (import only), a collider the world lacks is left out, a bone is not in the world (new import), the
  project's chains on the child bones take the world chain's place
- a part whose module syncs has `[ Sync all ]` after its counts (only while something differs or is only in the
  project; hover: what it writes, that what was built in the world alone stays) and `[ Sync ]` on every row that
  differs or is on one side only, in a column between the kind and the details (hover on a world-only row: it
  removes the chain). Greyed while anything is read, built, planned or written
- Sync plans at once and opens a framed **Write to the avatar in Resonite** box under the part: "These changes will
  be written to <avatar> in your world:", one line per change ("· Change the chain on Tail" with each value
  "Elasticity: 40.0000 → 150.0000" indented, "· Add the chain on Hand.R", "· Remove the chain on …", "· Replace
  the chain on …", "· Put <bone> back at its rest pose"), the notes under them, then the rows left out in the
  warning colour ("Left out: <chain>. <why>"); `[ Write ]` (primary, absent when there is nothing to write: "Nothing
  to write.") and `[ Cancel ]`. Nothing is sent before Write
- after Write: "Writing to the avatar…", then "Reading the avatar again to check what was written…"; the box then
  says "All n changes were written and read back as planned." (success colour) or "w of n changes …" (warning),
  one line per change ("Written: …", "Not written as planned: …" with "Resonite said: <words>" and "<value> reads
  <x>; <y> was written" indented, "Not known whether it was written: …", "Not sent: …"), a batch that failed as a
  whole, and "The change is in your world only: save the avatar in Resonite to keep it (<app> never saves)."
  `[ Close ]` closes it. A refused batch: "Nothing was sent: …" with the guard's reasons
- the comparison runs again on the read after the write by itself, so the synced rows show Same
- the texts that said the page only reads now say nothing is written until the user syncs and confirms (the title
  box's ⓘ, the avatar list's ⓘ, the comparison's ⓘ, the last condition)
