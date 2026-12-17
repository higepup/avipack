# 087 resonite avatar standard: dynamic variables, material drivers, a tab of its own
status: done
depends: 023, 038, 040

## goal
The Resonite package follows the community avatar standard (https://wiki.resonite.com/Avatar_standard): the avatar
exposes its root, name, materials, renderers, bones, body nodes and menu as dynamic variables in the `Avatar` space,
so other systems (and the wearer's own tools) find them by name. The materials are exposed one per slot and the
renderers' material slots follow those variables, so changing a `Avatar/Material.<name>` variable changes every slot
that uses it. The Resonite part of Avatar setup is split into tabs; the new "Avatar Standards" tab lists what the
package gets, by context and type, and lets the user switch groups or single entries off and rename them.

## scope
- in: config `resonite.standard` (master switch, one switch per group, per-entry off and rename), schema
- in: writer: `DynamicVariableSpace` `Avatar` on the root; `Avatar/Root`, `Avatar/Name`, `Avatar/Systems`;
  `Avatar/Material.<name>` on each material's slot under `Assets/Materials` and a
  `DynamicReferenceVariableDriver` per material slot of every renderer (on the mesh slot); `Avatar/Renderer.<mesh>`;
  `Avatar/Bone.<bone>` and `Avatar/BodyNode.<node>`; `Avatar/Menu`
- in: the Resonite part in tabs (Avatar, First person, Materials, Menu, Avatar Standards); the overview table
- out: the standard's user-assigned variables (`User`, `Voice`, ...: they need assigners Resonite fills on equip),
  `IsAway` / `Material.<name>.Away`, `Visible` and a `Renderers` slot (the meshes would have to move), blendshape
  variables, colours, fonts, the booper (proposals, or need user input)

## done when
- the Resonite part has tabs, one of them Avatar Standards with the overview and its switches (UI test)
- a written package has the space, the variables and the drivers; switched off it is as before (unit tests)
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/resonite_avatar.md: avatar standard
- doc/config.md: Resonite avatar standard
- doc/ui.md: Resonite tabs
