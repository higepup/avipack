# 099 toggles tree: what a toggle changes as grey details
status: done
depends: 097

## goal
A toggle's row reads `toggle icon · name · details`: instead of "n actions", the names of the meshes, shape keys
and materials it changes, in grey, each with its type's icon.

## scope
- in: toggles, cyclers (their options' actions), sliders (their key); `+n` for what doesn't fit, all on hover and
  in the row's description
- out: the details elsewhere (the mesh icon's menu, task 096)

## done when
- a UI test reads a toggle row's details (names and types, in order, once each)
- doc/ui.md describes it; the "n actions" / "n options" strings are gone
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: the toggles tree (tasks 057, 068, 097)
