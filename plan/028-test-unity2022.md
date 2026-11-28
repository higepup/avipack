# 028 unity 2022.3 batchmode test workflow
status: todo
depends: 016

## goal
The same checks as 027 for Unity 2022.3, through the command line instead of MCP.

## scope
- in: batchmode import (`-importPackage`), an editor check script in the test project that writes the JSON report
- out: Unity 6 (027)

## done when
- one command imports a package and returns the same report shape as 027

## spec
- doc/testing/testing.md
