# config
What the user configures (`avatar.json`) and what is read from the inputs (`derived.json`), and the default rules
that guess a first config. One file per area: read this index, then only the file (and section) the task names.

The config covers:
- blendshape purposes
- decimation
- clones
- variants, overrides
- physbone/dynamicbone setup
- texture assignment overrides
- texture output settings
- excluded meshes

the JSON schema is dev work, adjusted later by hand.

| File | What it covers |
| --- | --- |
| [config/basics.md](config/basics.md) | the data model's files and conventions (types, schemas, `formatVersion`, JSON keys, defaults), additional models in `derived.json`, names and renames after a read, derived warnings, list order |
| [config/toggles.md](config/toggles.md) | shape key purposes and shape key toggles, cyclers, takeovers, toggle labels, slider steps, UV discard, the menu (paths, top menu, submenus) |
| [config/targets_variants.md](config/targets_variants.md) | targets, excluding toggles (baked start states, warnings per platform), mesh start states, meshes that are Off, decimation and clones, variants, Quest variants |
| [config/physbones.md](config/physbones.md) | PhysBone chains and colliders, the default system and Resonite overrides, per-bone Resonite settings, curves, kind and presets |
| [config/textures.md](config/textures.md) | texture overrides and output settings, derived texture assignments; default rules: bit depth, size and compression (the role table, crunch, old projects), EXR, PSD |
| [config/resonite.md](config/resonite.md) | Resonite shader and context menu, avatar setup, avatar standard, custom spaces, the slot picker |
| [config/default_rules.md](config/default_rules.md) | what the app guesses first: shape keys (visemes, eyelids, face tracking, toggles, sections, default value, bake), PhysBones |

Replaced behaviour: [history/config.md](history/config.md).
