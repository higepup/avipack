# 029 resonite MCP test workflow
status: todo
depends: 022

## goal
Load generated packages in Resonite and inspect them through the Resonite MCP (ResoniteLink, port 51823).

## scope
- in: import a package into a test world, report slots, components, materials, blendshapes; exercise toggles and sliders; clean up afterwards
- out: Unity tests (027, 028)

## done when
- one flow imports a package and returns a JSON report; the world is left as it was

## spec
- doc/testing/testing.md
