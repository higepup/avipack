# 019 prefabs: descriptor, physbones, VRCFury, variants
status: todo
depends: 014, 017, 018

## goal
Write the Base prefab and the variant prefabs as finished Unity YAML.

## scope
- in: Avatar Descriptor (visemes, eyelids, eye look, view position), PhysBones and colliders, VRCFury toggles and sliders (menu groups from sections), variant prefabs overriding the base (e.g. decimated mesh on, original off), shipped script GUIDs/fileIDs for the SDK and VRCFury
- out: own animators (only if VRCFury can't do something; that becomes a new task)

## done when
- imports without errors in both Unity versions; a missing SDK/VRCFury shows "missing script", not compile errors
- an avatar builds and passes the SDK's upload checks (manual check)

## spec
- doc/app_control.md: Unity row
- doc/generation.md: avatar setup
- doc/mapping.md: toggles, sliders
