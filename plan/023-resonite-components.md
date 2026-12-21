# 023 resonite components: materials, toggles, bones
status: done
depends: 013, 014, 022

## goal
Fill the package with materials, toggles, sliders and dynamic bones; one package per variant.

## scope
- in: the three shader choices with the culling/blend mapping, context menu toggles and sliders, DynamicBlendShapeDriver by name, dynamic bones and sphere colliders per mapping.md, one package per variant
- out: the avatar setup itself (was: the user does it in Resonite; now tasks 038-040)

## done when
- each toggle, slider and bone chain works in Resonite (test workflow 029)
- a package made against an older Resonite version still loads (compatibility check)

## spec
- doc/mapping.md
- doc/generation/build.md: avatar setup
