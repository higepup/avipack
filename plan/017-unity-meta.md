# 017 unity import settings (.meta)
status: todo
depends: 016

## goal
Write the `.meta` import settings so assets import correctly without the user touching anything.

## scope
- in: FBX (humanoid rig with bone mapping, blendshape import, scale, material import off), textures (sRGB/linear, normal map, max size from config with 2048 default, compression)
- out: prefabs (019)

## done when
- the FBX imports as a humanoid with a valid avatar; textures have the expected settings (checked through the test workflows)

## spec
- doc/app_control.md: Unity row
- doc/config.md: textures
