# 070 menu colour: HEX, RGB and HSV input
status: done
depends: 057

## goal
The menu colour field (top menu, submenus) takes the colour as HEX (the default), RGB or HSV, switched next to the
field; the placeholder shows how to write the chosen format, and HEX works with or without `#`.

## scope
- in: a `[ HEX | RGB | HSV ]` switch next to the colour field; the field shows the stored colour in that format and
  reads what is typed in it; `avatar.json` keeps `#rrggbb`
- in: HEX with or without `#`, also the short `#rgb`
- out: other colour fields (there are none yet); saving the chosen format

## done when
- unit tests for parsing and formatting the three formats
- a UI test: hex typed with and without `#` is stored as `#rrggbb`; RGB and HSV typed are stored; the placeholder
  follows the format
- fmt, clippy, workspace tests pass

## spec
- doc/ui/toggle_editor.md: task 070
