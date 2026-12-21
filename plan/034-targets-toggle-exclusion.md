# 034 platform targets and toggle exclusion
status: done
depends: 025, 033

## goal
Let a project be built for Unity only, Resonite only or both, and let the user leave out toggles per toggle or per platform.

## scope
- in: `targets` in the config (at least one on) and what a target that is off skips (generation, inputs, editors, result views, warnings); per toggle / slider platforms and a per-platform "set up toggles myself" switch; an excluded toggle's start state baked in; schema, UI, tests
- out: the writers themselves (019, 023 follow these rules when they are built), the live ResoniteLink tool (035)

## done when
- a Resonite-only project shows no Unity editors, results or warnings and skips the Unity project input; the same the other way round
- an excluded toggle leaves no VRCFury component / Resonite menu item in the planned output, and its start state is kept (tests on the config and the result data)

## spec
- doc/config.md: targets, excluding toggles
- doc/ui/shell.md: config
- doc/mapping.md: toggles
