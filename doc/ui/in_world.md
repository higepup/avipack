# In-world avatar (the live link's page)
Part of the UI docs ([index](../ui.md)): the In-world avatar page: connecting, the avatar list, the picked avatar's read, the comparison's count lines (the rows, Take and Send are on the module pages since task 132: doc/ui/bones.md, doc/ui/meshes.md; the link itself: doc/resonite_link.md).

## the live link's page (task 121)
- the last entry under Resonite in the setup list, **In-world avatar** (icon `Avatar`, no badge), only while Resonite
  is a target; drawn by `views/link/` (doc/resonite_link.md), not by the config editors, and it needs no read
  project. A project without Resonite has no entry; an open page falls back to Meshes & variants
- box **Connect to Resonite** (ⓘ: what it is for, then "Before you connect:" and a line per condition, below): a grid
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
  - under the grid, in the warning colour, while the connection is lost or not reached and while it tries again:
    "Check that ResoniteLink is switched on in your session and that this is the port it shows (it changes every
    time)."
- the conditions in the ⓘ (a box of their own until task 141; one text, so a screen reader reads them with the tip):
  host the session as Builder or Admin; the world must allow ResoniteLink; switch it on in each session (Dash >
  Session > Settings > Enable ResoniteLink), type the port it shows; the app on the same computer as Resonite;
  nothing in the world is changed until Send is pressed and confirmed, and the app never saves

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

## the comparison with the project (task 124; since task 132 the rows show on the module pages)
- a box **Compare with the project** (ⓘ: what it compares, that Refresh compares again, that driven values are
  listed as driven, that the values show on each module's page where Take and Send are) under the picked avatar's
  box: `Variant [ Base avatar ▾ ]` (the base avatar and every variant built for Resonite; greyed while the
  project's side is built) and `[ Compare ]` (primary; greyed until a read is in and while anything is read or
  built). Before the first Compare a muted line says to pick the variant the avatar was made from and that the
  comparison is made from what was read, nothing exported (task 134)
- while the project's side is built (a blink: it comes from the read data, task 134): "Building the project's
  side…". In the warning colour: "Read the inputs first (Inputs tab): …" when nothing was read, "Read files again
  (Inputs tab): the files were read by an older version, without what the comparison needs." for a read from
  before task 134, "The project's side could not be built: <why>"; muted: "This variant is not built for
  Resonite."
- the result: one muted line per module with its counts (only the kinds that occur), how well it matched (task
  135; doc/resonite_link.md, matching for the comparison) and a link to the page its rows show on: "Dynamic bones:
  2 differ · 1 only in the game · 100 % matched → Bones", "Meshes and materials: 3 same · 100 % matched → Meshes",
  "Colliders (each sphere counted): 3 same · 100 % matched → Colliders" (the Bones page too, task 167).
  No rows and no Sync buttons here any more (task 132; the old box is in doc/history/ui_in_world.md)
- after Compare, each new read (Refresh, here or on the Bones page) is compared again at once; the project's side
  is built again only when the derived data or the config changed, or for another variant
- fresh when shown (task 136): showing the count lines re-reads every module's items behind them (the matched ids,
  doc/resonite_link/read.md, the targeted re-read) unless read within 2 s; under the lines "reading…" while slow,
  "not read again" (warning colour) when it failed
- the texts that said the page only reads say nothing is written until the user presses Send on a module's page
  and confirms (the title box's ⓘ, the avatar list's ⓘ, the comparison's ⓘ, the last condition)
