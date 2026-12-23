# The live link to Resonite (doc/resonite_link.md): the "In-world avatar" page under Avatar setup > Resonite.

setup-link = In-world avatar

link-title = Connect to Resonite
link-title-hint =
    Connects to your running Resonite through ResoniteLink, to look at an avatar that is in your world and write changes to it. The package stays the way to bring the avatar into Resonite.

    Before you connect:
    - Host the session yourself, as Builder or Admin (your home works, a friend's session does not).
    - The world must allow ResoniteLink.
    - Switch ResoniteLink on in each session, at Dash > Session > Settings > Enable ResoniteLink. Resonite then shows the port; type it here (it changes every time).
    - Run { $app } on the same computer as Resonite.

    Nothing in your world is changed until you press Send and confirm. { $app } never saves: save the avatar in Resonite to keep a change.
link-port = Port
link-port-placeholder = e.g. 41234
link-port-invalid = A port is a number from 1 to 65535.
link-connect = Connect
link-disconnect = Disconnect
link-state = State
link-state-disconnected = Not connected
link-state-connecting = Connecting to port { $port }…
link-state-retrying = Trying port { $port } again…
link-state-waiting = Connected to port { $port }, waiting for Resonite's answer…
link-state-connected = Connected to port { $port }
link-state-no-session = Connected to port { $port }, but Resonite did not say which version it is
link-state-dropped = The connection was lost. Trying again in { $seconds } s…
link-state-not-reached = Resonite was not reached on port { $port }. Trying again in { $seconds } s…
link-state-check = Check that ResoniteLink is switched on in your session and that this is the port it shows (it changes every time).
link-resonite-version = Resonite
link-link-version = ResoniteLink
link-version-unchecked = { $app } was checked with ResoniteLink { $checked }. With this version something may not work.

link-avatars = Avatars in your world
link-avatars-hint =
    The avatars standing in your world and those worn by someone. Pick the one to look at.

    Nothing is written to it until you press Send and confirm.
link-avatars-refresh = Refresh list
link-avatars-reading = Looking through the world…
link-avatars-none = No avatars were found in the world.
link-avatars-error = The world could not be read: { $error }
link-avatars-skipped = { $count ->
    [one] One part of the world could not be read (it was removed while reading).
   *[other] { $count } parts of the world could not be read (they were removed while reading).
}
link-avatar-in-world = In the world
link-avatar-in-world-under = In the world, under { $path }
link-avatar-worn = Worn by { $user }
link-avatar-meshes = { $count ->
    [one] 1 mesh
   *[other] { $count } meshes
}
link-avatar-not-set-up = not set up
link-avatar-not-set-up-hint =
    A model with a humanoid rig that is not set up as an avatar.

    Its bones, colliders, materials and toggles can still be looked at; the parts that need the avatar setup (face, first person) show as missing.
link-avatar-pick = Pick
link-avatar-picked = Picked
link-avatar-gone = The avatar you picked ({ $name }) is no longer in the world. Pick it again from the list.

link-read-title = Picked: { $name }
link-read-hint = What { $app } read of the picked avatar in your world. Refresh reads it again after you changed something in Resonite.
link-read-refresh = Refresh
link-read-reading = Reading the avatar…
link-read-error = The avatar could not be read: { $error }
link-read-not-set-up = This model is not set up as an avatar: the parts that need the avatar setup (face, first person) show as missing.
link-read-meshes = Meshes
link-read-materials = Materials
link-read-toggles = Toggles
link-read-sliders = Sliders and cyclers
link-read-chains = Dynamic bone chains
link-read-chains-value = { $chains } ({ $bones } bones)
link-read-size = Read in
link-read-size-value = { $seconds } s, { $size }, { $requests ->
    [one] 1 request
   *[other] { $requests } requests
}
link-read-last = Last read
link-read-outside = { $count ->
    [one] 1 asset outside the avatar was read with it (meshes, materials and textures it uses).
   *[other] { $count } assets outside the avatar were read with it (meshes, materials and textures it uses).
}
link-read-not-read = { $count ->
    [one] 1 asset outside the avatar could not be read.
   *[other] { $count } assets outside the avatar could not be read.
}
link-read-away = The wearer was away: the materials read are the real ones, not the away look.

link-compare-title = Compare with the project
link-compare-hint =
    Compares the picked avatar, as last read, with what this project's package for the chosen variant would bring into Resonite. Refresh above reads the avatar again and compares again.

    A value something in the world drives (a toggle, the avatar standard) is listed as driven, not as a difference.

    The values show on each module's page (the links below), next to the app's:
    - Take: brings them into the project.
    - Send: writes the project's to the avatar after you confirm.
link-compare-variant = Variant
link-compare-base = Base avatar
link-compare-run = Compare
link-compare-first = Pick the variant the avatar was made from and press Compare. The comparison is made from what was read, nothing is exported.
link-compare-building = Building the project's side…
link-compare-not-read = Read the inputs first (Inputs tab): the comparison is made from what was read.
link-compare-stale = Read files again (Inputs tab): the files were read by an older version, without what the comparison needs.
link-compare-error = The project's side could not be built: { $error }
link-compare-not-built = This variant is not built for Resonite.
link-compare-nothing = nothing to compare
link-module-meshes = Meshes and materials
link-count-same = { $count } same
link-count-differs = { $count } differ
link-count-only-in-project = { $count } only in the project
link-count-only-in-world = { $count } only in the game
link-count-not-comparable = { $count } not comparable
link-row-differs = { $field }: { $project } in the project, { $world } in the world
link-field-active = active
link-field-enabled = renderer enabled
link-field-renderer = renderer
link-field-material-slots = material slots
link-field-material = material { $n }
link-field-shader = shader of material { $n }
link-value-yes = on
link-value-no = off
link-value-empty = none
link-value-missing = –
link-value-unknown = not readable
link-meshes-material-unreadable = A material it uses could not be read, so its materials are not compared.

link-module-dynamic_bones = Dynamic bones
link-field-member = { $name }
link-field-db-bones = bones
link-field-db-colliders = colliders
link-field-db-bone-radius = radius of { $name }
link-field-db-bone-collide = collision of { $name }
link-field-db-bone-moves = { $name } moved by the chain
link-db-replace = Its bones changed: a Send replaces the chain (removes it and adds it again).
link-db-rest-pose = The rest pose of { $name } differs from the model's. A new package import changes it; a Send does not.
link-db-collider-missing = Names the collider on { $name }, which the world does not have: left out. Send that collider first, then this chain.
link-db-bone-missing = The bone { $name } is not in the world: it needs a new package import.
link-db-replaces = Takes the place of the world's chain on { $name }: Send all replaces that chain.
link-db-replaced-by-project = The project's chains on its child bones take its place: Send all replaces it.
link-db-shared = The world's chain on { $name } moves these bones: Send all replaces it, or remove that chain first.
link-db-driven-elsewhere = Something else in the world moves { $name }.
link-db-not-in-world = { $name } was not found in the last read: refresh and try again.

link-module-colliders = Colliders (each sphere counted)
link-field-collider-radius = radius
link-field-collider-offset = offset
link-field-collider-bone = bone
link-field-collider-enabled = switched on
link-collider-scale = Its slot is stretched more one way than another in the game, so it has no single radius to compare. Give it the same scale on all three axes in Resonite.
link-collider-replace = It can't be moved where it is now: a Send removes it and adds it again.
link-collider-chain-send = The chain on { $name } has to be told about it: after this collider, press Send on that chain too. Until then it does not touch this collider.
link-collider-chain-loses = The chain on { $name } in the game uses it and will no longer touch it.
link-collider-driven = Something in the world drives its size or place, so it is left alone.
link-collider-no-bone = It is not on or under a bone of the model.
link-collider-off = It is switched off in the game; a collider in the project is always on.
link-collider-slot-off = Its slot is switched off in the game. A Send does not switch it on.

link-sync-confirm-title = Write to the avatar in Resonite
link-sync-confirm-intro = These changes will be written to { $avatar } in your world:
link-sync-add = Add the chain on { $subject }
link-sync-remove = Remove the chain on { $subject }
link-sync-replace = Replace the chain on { $subject } (remove it and add it again)
link-sync-set = Change the chain on { $subject }
link-sync-collider-add = Add the collider { $subject }
link-sync-collider-remove = Remove the collider { $subject }
link-sync-collider-replace = Replace the collider { $subject } (remove it and add it again)
link-sync-collider-set = Change the collider { $subject }
link-sync-set-field = { $field }: { $world } → { $project }
link-sync-rest-pose = Put { $subject } back at its rest pose (no chain moves it any more)
link-sync-skipped = Left out: { $subject }. { $why }
link-sync-nothing = Nothing to write.
link-sync-write = Write
link-sync-cancel = Cancel
link-sync-close = Close
link-sync-writing = Writing to the avatar…
link-sync-checking = Reading the avatar again to check what was written…
link-sync-done = { $count ->
    [one] The change was written and read back as planned.
   *[other] All { $count } changes were written and read back as planned.
}
link-sync-partly = { $written } of { $count } changes were written and read back as planned.
link-sync-written = Written: { $change }
link-sync-failed = Not written as planned: { $change }
link-sync-failed-error = Resonite said: { $error }
link-sync-failed-value = { $what } reads { $found }; { $expected } was written
link-sync-unknown = Not known whether it was written: { $change }
link-sync-not-sent = Not sent: { $change }
link-sync-refused = Nothing was sent: the write would have changed something outside the picked avatar, or something the world drives.
link-sync-batch-error = The write failed as a whole: { $error }
link-sync-save = The change is in your world only: save the avatar in Resonite to keep it ({ $app } never saves).
link-sync-stale = The avatar was read again since you pressed Send: press Send again to see what would change now.

# the in-game values on the module pages (task 132)
link-module-line = { $module }: { $counts }
link-page-meshes = → Meshes
link-page-bones = → Bones
link-page-colliders = → Colliders
link-in-game-label = In the game: { $value }
link-in-game-hint = In the game: { $value }. Click to take it into the project.
link-in-game-same = Same in the game
link-in-game-driven = driven
link-in-game-driven-hint = Something in the world drives this value (a toggle, your own ProtoFlux): it is not compared and not taken.
link-take = Take
link-take-hint =
    Takes every value this chain has in the game into the project, as one change (Ctrl+Z undoes it).

    The bones themselves come from the model and are not taken.
link-take-same = Nothing differs from the game.
link-take-not-in-game = The avatar in your world has no such chain.
link-take-new-hint = Adds this chain to the project, with the values it has in the game.
link-take-bone-missing = { $bone } is not in the model.
link-send = Send
link-send-hint = Writes this chain to the avatar in Resonite. You see exactly what changes before anything is written.
link-send-add-hint = Adds this chain to the avatar in Resonite. You see exactly what changes before anything is written.
link-send-remove-hint =
    Removes this chain from the avatar in Resonite (it was built in the world, the project has none).

    You see exactly what changes before anything is written.
link-take-all = Take all
link-take-all-hint = Takes the in-game values of every chain that differs into the project, as one change (Ctrl+Z undoes it).
link-send-all = Send all
link-send-all-hint =
    Writes every chain that differs to the avatar in Resonite and adds what only the project has. What was built in the world alone stays.

    You see exactly what changes before anything is written.
link-refresh = Refresh
link-refresh-hint = Reads the avatar in your world again and compares again.
link-bones-in-game = In the game: { $counts }
link-chain-same = Same in the game
link-chain-differs = Differs in the game
link-chain-project-only = Not in the game: Send adds it.
link-chain-not-matched = Not in the game.
link-reread-reading = reading…
link-reread-reading-hint = Reading these values from the avatar in Resonite again.
link-reread-failed = not read again
link-reread-failed-hint = These values could not be read from Resonite again, so they may be old: { $error }. Refresh reads the whole avatar again.
link-only-in-game = Only in the game
link-only-in-game-hint =
    Chains the avatar in your world has and this project not.

    - Take: adds one to the project.
    - Send: removes it from the avatar.

# colliders on the Bones page (task 167)
link-take-all-colliders = Take all colliders
link-take-all-colliders-hint = Takes the size and place every collider has in the game into the project, as one change (Ctrl+Z undoes it).
link-send-all-colliders = Send all colliders
link-send-all-colliders-hint =
    Writes every collider that differs to the avatar in Resonite and adds what only the project has. What was built in the world alone stays.

    You see exactly what changes before anything is written, and which chains need a Send after it.
link-colliders-in-game = Colliders in the game: { $counts }
link-colliders-in-game-hint = Resonite's dynamic bones only know spheres. Each sphere is counted, so a capsule counts as several.
link-take-collider-hint =
    Takes the size and place this collider has in the game into the project, as one change (Ctrl+Z undoes it).

    With VRChat too they go into the Dynamic Bone collider override; VRChat's own collider stays as it is.
link-take-no-collider = The avatar in your world has no such collider.
link-take-new-collider-hint = Adds this collider to the project, and to the project's chains that use it in the game.
link-take-collider-exists = The project already has it: { $name }. Tick it on a chain to build it.
link-send-collider-hint = Writes this collider to the avatar in Resonite. You see exactly what changes before anything is written.
link-send-collider-add-hint = Adds this collider to the avatar in Resonite. You see exactly what changes before anything is written.
link-send-collider-remove-hint =
    Removes this collider from the avatar in Resonite (it was built in the world, the project has none).

    You see exactly what changes before anything is written.
link-collider-project-only = Not in the game: Send adds it.
link-collider-part-missing = { $missing } of { $count } spheres are not in the game: Send adds them.
link-collider-not-comparable = Not comparable
link-collider-unused = No chain uses it, so it is not on the avatar.
link-collider-no-spheres = It has no spheres in Resonite, so there is nothing to compare.
link-collider-line = { $field }: { $project } here, { $world } in the game
link-collider-line-n = Sphere { $n }, { $field }: { $project } here, { $world } in the game
link-colliders-only-in-game = Colliders only in the game
link-colliders-only-in-game-hint =
    Dynamic bone colliders the avatar in your world has and this project not.

    - Take: adds one to the project.
    - Send: removes it from the avatar.
link-mesh-differs = Its materials differ in the game
link-mesh-on-hint = In the game: { $value }. Meshes are not synced: turning a mesh on or off needs a new package import.
link-mesh-shown = shown
link-mesh-hidden = hidden
link-mesh-visible-hint = In the game: { $value }. Read only: meshes are not synced.
link-meshes-only-in-game = Only in the game: { $names }

# matching after renames, scores, manual links (task 135)
link-matched = { $percent } % matched
link-matched-hint =
    How well the project's things were found on the avatar in your world.

    - Exact paths: count 100 %.
    - Guesses: things found by their names, place, components and contents after a rename count by how sure that guess is.
    - Not found: counts 0.
link-match-score = { $percent } % match
link-match-score-hint =
    Found by a guess ({ $percent } % sure): the path differs in the game (a renamed or moved slot), so it was matched by its name, place, components and contents.

    Check it before you send; "Match with…" picks another one.
link-match-by-hand = linked by hand
link-match-by-hand-hint = You matched this by hand. The link is kept until you pick another avatar or connect again.
link-match-with = Match with…
link-match-with-hint = Matches this with another thing in the game, by hand, for this session. The best guesses come first, with how sure each is.
link-match-candidate = { $name } · { $percent } %
link-meshes-in-game = In the game: { $counts }
link-sync-guessed = Found by a guess, check before you write:
link-sync-guessed-change = · { $change } ({ $percent } % match)
