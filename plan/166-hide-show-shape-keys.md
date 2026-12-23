# 166 toggles for shape keys named hide or show
status: done
depends: 014

## goal
"hide" and "show" in a shape key's name make a toggle too, like "on", "off" and "toggle" (asked by the user
2026-12-23): models have keys like `Hide Collar`.

## scope
- in: "hide" / "show" as the first or last word of the name, in the default rules and wherever a key's toggle is named
  after it (picking Toggle, "Add toggle", picking a key in a toggle's action)
- out: "on" / "off" / "toggle" as a first word; keys already listed in a saved project (the rules run only on the
  first read and on "Reset avatar setup…")

## done when
- `Hide Collar`, `HideCollar` and `Collar_hide` get a toggle `Collar` that starts on, 1 while off and 0 while on
- `Show Collar` gets a toggle `Collar` that starts off, 0 while off and 1 while on
- `Hidden Collar` and `Hide` alone get none
- saved toggles keep their label, values and start state

## spec
`doc/config/default_rules.md` "toggles", `doc/config/toggles.md` "shape key toggles"
