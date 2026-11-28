# 035 live toggle setup through ResoniteLink (later)
status: todo
depends: 023

## goal
An optional, separate mode that sets up toggles, sliders and dynamic bones on an avatar that is already in the user's Resonite world, through ResoniteLink, instead of a package.

## scope
- in: first decide whether this is allowed: it is the app's first live connection, which the spec rules out today (doc/specification.md, "Not used"); check whether ResoniteLink is on in every Resonite install or needs a setting (a conflict with "no user setup"); then: picking the avatar, building only on it and changing nothing else, the same rules as the package (doc/mapping.md)
- out: anything before the package path (022, 023) works

## done when
- decided and documented; if built: toggles set up live on a test avatar match what the package would contain, and nothing outside the avatar changed

## spec
- doc/specification.md
- doc/mapping.md
