# 072 meshes that are Off hide their setup, keep it
status: done
depends: 025, 034, 043, 057

## goal
A mesh set to Off in Meshes & variants (`excludedMeshes`) is not part of the avatar. The other parts of Avatar setup
stop showing what only belongs to it: its shape keys, toggles that only act on it, PhysBones that only move it and
materials only it uses. Its settings are kept: turning the mesh on again shows everything as it was configured.

## scope
- in: core rules of what belongs only to meshes that are Off (`AvatarConfig::mesh_excluded`, `toggle_excluded`,
  `material_excluded` / `materials_in_use`, `chain_excluded` / `built_chains`, `warning_excluded`); a copy of an Off
  mesh is Off too
- in: the editors hide those entries with a note of how many: Shape keys, Toggles (tree, action dropdowns, moves),
  PhysBones (list, moves), Textures, the Resonite part's shaders, a variant's toggle start states
- in: the outputs leave them out the same way (toggles not built and not baked, chains not built, Poiyomi materials
  only for materials in use) and say nothing about them (no "toggle acts on nothing" warning, warnings about them
  hidden in the messages drawer, Validation counts only what is built)
- in: nothing deletes or rewrites the hidden entries: the "no longer in the model" lists check the whole model, the
  default rules still only run on the first read and on Reset, a read again keeps them
- out: telling which main-model bones only move an Off mesh (derive reads no vertex weights; doc/config.md says why);
  colliders; variant removals (a variant's Removed is not Off)

## done when
- core unit tests: copies of an Off mesh, toggles only on Off meshes, materials only Off meshes use (slots and
  swaps), chains on bones an Off additional model added, warnings about them; the Unity prefab leaves a toggle on an
  Off mesh out without a warning
- a UI test: Body Off hides its shape keys, its toggles and its materials (with the notes), the config is unchanged
  but for `excludedMeshes`, also after reading the files again; Body on again shows everything with the config as
  before
- fmt, clippy, workspace tests pass

## spec
- doc/config.md: data model, meshes that are Off
- doc/ui.md: built (task 072)
