# 078 cyclers: one menu item that steps through sets of actions
status: done
depends: 023, 057, 075

## goal
A cycler is a menu entry with a list of named options; each option is a set of actions (shape key values, mesh
on/off, material swaps, the same kinds a toggle has). Pressing it in Resonite steps to the next option, wrapping
after the last. Example: cycler `glove` with options `glove`, `glove_claw_off`, `glove_over_claw`, each setting the
glove and claw shape keys to its own mix of values. It replaces stacking several toggles on the same key, which
Resonite can't do (one driver per field, `warn-resonite-driven-twice`).

## scope
- in: config (schema): a toggle with `options` (name + actions) and `startOption` is a cycler, keeping the
  toggle's label, menu path, saved and per-platform flags; left out of the JSON when empty so older files load
  unchanged (decided while building, instead of a separate `cyclers` list: doc/config.md, cyclers)
- in: what an option doesn't set: a shape key that another option of the same cycler sets takes the key's default
  value (task 075); a mesh takes its start state; a material slot keeps its own material
- in: Resonite writer: a `ValueField<int>` (the option index, start option) with `ButtonValueShift<int>` (Delta 1,
  Min 0, Max options - 1, wrap around) on the item; per driven field one multiplexer from that index (shape key value
  `ValueMultiplexer<float>` on the `DynamicBlendShapeDriver` entry, mesh `ValueMultiplexer<bool>` on `Active`,
  material `AssetMultiplexer<Material>` as the material swap does); the item label shows the current option
  (`<label>: <option>`). A cycler claims its fields like a toggle: the driven-twice rule and warning apply between
  cyclers, toggles and sliders alike
- in: Unity: a submenu named after the cycler with one VRCFury toggle per option, sharing one exclusive tag; the
  start option is on by default and is the group's off state (`exclusiveOffState`), so turning every option off
  comes back to it. Option values that come from defaults (see above) are written out on every option's toggle
- in: variants: actions on removed meshes are left out, on replaced meshes act on the clone (as toggles); an option
  with nothing left keeps its place so the indices stay the same; a cycler with nothing left at all is not built
- in: excluded for a platform: only the start option's values are baked in (as a left-out toggle)
- in: UI: the toggles tree shows cyclers with their own icon (created with "Add cycler"; rename, delete, drag,
  copy like toggles); the editor lists the options (add, rename, reorder, delete, pick the start option) and each
  option's actions in an action row like the toggles'; the Resonite / Unity results list them
- in: check the members of the types not in the reference package (`ButtonValueShift<int>`,
  `ValueMultiplexer<float>`, `ValueMultiplexer<bool>`, `ValueMultiplexer<string>`) over ResoniteLink before writing
  them (done 2026-12-10, doc/resonite_package.md, types outside the reference); adding them to the reference
  package itself needs a new hand export and is left for later
- out: converting existing toggles into a cycler (by hand for now); a cycler stepping backwards; icons per option;
  a start option per variant

## done when
- core unit tests: a three-option cycler writes the index field, the button and one multiplexer per field with the
  values in option order, unset keys at their default value; a toggle on a key a cycler drives gets
  `warn-resonite-driven-twice`; a variant that removes a mesh keeps the option count
- core unit tests: Unity writes one VRCFury toggle per option with the shared exclusive tag, the start option on
  and the off state
- a UI test: adding a cycler with options and actions changes the config; deleting it removes it
- checked in Resonite (doc/testing/resonite.md): the item cycles the options, the label follows, the keys change
- doc/config.md, doc/mapping.md, doc/unity_formats.md, doc/resonite_package.md, doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/mapping.md: cyclers, toggles, sliders; doc/config.md: cyclers, shape keys; doc/unity_formats.md (VRCFury
  toggles, exclusive tags); doc/resonite_package.md (reference package); doc/ui/toggles.md: toggles tree
