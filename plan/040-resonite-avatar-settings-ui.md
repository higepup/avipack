# 040 resonite avatar settings in the UI
status: done
depends: 038, 039

## goal
Show the Resonite avatar setup the app guessed and let the user change the few choices it has.

## scope
- in: under Platforms > Resonite: avatar protection on / off (default on); the meshes hidden in first person
  (default from the head bone weights); eye look on / off and the blink keys; face tracking expressions per shape
  key (in Shape keys, Resonite column); the config fields, defaults and schema for them
- in: Validation shows per variant whether the Resonite package is a wearable avatar and why not (no humanoid
  mapping, no eye bones, no visemes)
- out: avatar height or scale (the user scales in Resonite)

## done when
- each setting changes the written package (unit tests) and is saved in `avatar.json`
- UI tests drive every new control

## spec
- doc/resonite_avatar.md: what needs a new user setting
- doc/ui.md
- doc/config.md
