# The live link to Resonite (doc/resonite_link.md): the "In-world avatar" page under Platforms > Resonite.

setup-link = In-world avatar

link-title = Connect to Resonite
link-title-hint = Connects to your running Resonite through ResoniteLink, to look at an avatar that is in your world. The package stays the way to bring the avatar into Resonite; this only reads.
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
link-resonite-version = Resonite
link-link-version = ResoniteLink
link-version-unchecked = { $app } was checked with ResoniteLink { $checked }. With this version something may not work.

link-avatars = Avatars in your world
link-avatars-hint = The avatars standing in your world and those worn by someone. Pick the one to look at; nothing is written to it.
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
link-avatar-not-set-up-hint = A model with a humanoid rig that is not set up as an avatar. Its bones, colliders, materials and toggles can still be looked at; the parts that need the avatar setup (face, first person) show as missing.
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

link-conditions = Before you connect
link-condition-host = Host the session yourself, as Builder or Admin (your home works, a friend's session does not).
link-condition-world = The world must allow ResoniteLink.
link-condition-switch = Switch ResoniteLink on in each session: Dash > Session > Settings > Enable ResoniteLink. Resonite then shows the port; type it above (it changes every time).
link-condition-same-pc = Run { $app } on the same computer as Resonite.
link-condition-read-only = Nothing in your world is changed: { $app } only reads.
