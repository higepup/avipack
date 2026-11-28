# 027 unity 6 command-line test workflow
status: todo
depends: 016, 028

## goal
Run the task 028 command-line workflow (batchmode on a copy of the test project) against Unity 6, with the same JSON report, and finish the Unity 6 halves of the checks in 015, 016 and 017. No MCP package (decided, doc/testing/testing.md).

## scope
- in: making the 028 workflow work with Unity 6 (editor path, Unity 6 serialization differences in the report), the Unity 6 checks of 015 / 016 / 017 (the 2022.3 `.meta` serialization imports unchanged; TextureImporter rewritten as version 13), and the reference avatar of 036 built in Unity 6 to compare formats
- out: Unity 2022.3 (028)

## done when
- one command imports a package into a Unity 6 copy and returns the same report shape as 028

## spec
- doc/testing/testing.md
