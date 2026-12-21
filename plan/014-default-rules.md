# 014 default rules: shape keys, physbones
status: done
depends: 005

## goal
Fill a first config from the derived data, before the user edits anything.

## scope
- in: viseme detection (check against the VRChat docs and the SDK's auto-detect), eye keys, toggles only from `_off` / `_on` / `_toggle`, sections as menu groups, physbone chains guessed from bone names with presets (or taken from the Unity project, 015), eye bones, view position
- out: UI (025)

## done when
- tests with typical naming styles (common VRChat bases, MMD-style, Blender defaults)
- anything not matched is listed as unassigned

## spec
- doc/config.md: default rules
- doc/generation/build.md: avatar setup
