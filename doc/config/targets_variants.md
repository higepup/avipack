# data model: targets, toggle exclusion, meshes, variants, Quest
Part of the config docs; index: [config.md](../config.md).

## targets
- **targets** (`targets`): the project is built for Unity (VRChat), Resonite, or both (default); at least one stays on. A target that is off generates nothing, its editors and result views are hidden, its warnings are not shown, and inputs or steps only it needs are skipped (Resonite only: no Unity project input, no Poiyomi materials, no `.unitypackage`; Unity only: no Resonite shader choice, no `.resonitepackage`). A variant can only be built for targets that are on

## excluding toggles
- **excluding toggles**: every toggle and slider has the platforms it is built for (Unity, Resonite, both, neither; default both). An excluded toggle keeps its start state, baked in: a part that starts hidden stays hidden (removed in that platform's output, like a variant removal), a shape key stays at its start value; the object or shape key itself stays, so the user can wire it up. Unity: no VRCFury component for it; Resonite: no menu item, state or drivers. Variant start states only apply to toggles built for that platform
- targets and toggle exclusion (task 034; code `avipack_core::targets`, the one place the writers 019 / 023, the UI and the warnings list ask):
    - JSON: `targets: {unity, resonite}` (a field left out is on; both off is refused when read, `config::NO_TARGET`) and `unity` / `resonite` (default on) on every toggle and slider
    - a toggle is built for a platform when that platform is a target and the toggle's own switch is on (`AvatarConfig::builds`, `built_toggles`); a variant when the platform is a target and the variant wants it (`builds_variant`, `variants_for`); `starts_on` gives a toggle's start state per platform and variant
    - baked start state of a toggle left out of a platform (`AvatarConfig::baked`, with the base avatar's start state): a mesh it hides at start is removed from that platform's output, unless another left-out toggle shows it at start or a built toggle turns it on / off (`removed_for` adds the variant's own removals); shape keys keep their start value (a slider its start value), a key a built toggle drives is not baked, and for a key set by several left-out toggles the first in config order (`toggles`, then `shapeKeys`) wins, and a key no toggle sets keeps its own `defaultValue` when above 0 (task 075); a material swap that is on at start stays; on Unity a UV-discard key whose baked value is above 0 stays discarded (its tile stays in the layer, so the user can still animate it). In a variant an action on a removed mesh does nothing and one on a mesh replaced by a clone acts on the clone
    - an older `avatar.json` may have `ownToggles` ("I set up the toggles myself", removed by task 137): it is dropped before parsing (`AvatarConfig::from_json`), without a message and whatever its value, and its toggles are built; the next save writes the file without it
    - "Reset avatar setup…" keeps `targets`: they are a choice, not a guess
- warnings of a platform that is off are not shown (`targets::warning_platform`, by code: no subject is platform-specific). Unity: `warn-unity-*`, `warn-no-unity-project`, `warn-humanoid-*`, `warn-model-no-armature`, `warn-uv-discard-*`, `warn-export-uv-discard`, and the rules' view position notes. The rules' notes on visemes, duplicate viseme / eyelid keys and eye bones are about both (Resonite: lip sync, blinking, eye look; task 040). Resonite: `warn-resonite-*` (the package writer's, task 023). The PhysBone notes stay: the chains are used by both

## mesh start states
- a mesh's start state comes only from the toggles that act on it (`defaultOn`, a variant's `toggleDefaults`):
  the Meshes & variants page's Hidden (task 082, ui/meshes.md) writes those, there is no separate hidden flag

## meshes that are Off
- a mesh that is Off (`excludedMeshes`) keeps its `decimation` and its toggles' start states (task 083): nothing of
  it is processed (no export, no decimation, no warning about its decimation), and turning it On brings them back
- **meshes that are Off** (`excludedMeshes`, the Base's Off in Meshes & variants; task 072, code
  `config/excluded.rs`): turning a mesh off hides what only belongs to it and **keeps every setting made for it**:
  nothing in `avatar.json` is deleted or rewritten, and turning the mesh on again shows it all as configured. What
  belongs only to meshes that are Off (`AvatarConfig::mesh_excluded`: the mesh, or a copy whose source is Off):
    - its shape keys (`toggle_excluded` for a slider on it; a toggle on one of its keys like the next point)
    - a toggle whose actions all act on such meshes or their copies (`toggle_excluded`; a toggle without actions
      belongs to no mesh and stays shown). A toggle that also acts on a mesh that is on stays, with its actions on
      the Off mesh kept (they do nothing in the output, as an action on a removed mesh in a variant)
    - a material only such meshes use, in a slot or swapped in by an action on one (`material_excluded`);
      `materials_in_use` is the rest. A material no mesh uses is not hidden
    - a PhysBone chain whose root bone only such meshes move (`chain_excluded`). Derive reads no vertex weights, so
      this is only told where it is certain: the root bone was added to the armature by additional models
      (`armature.addedBones`) and every additional model that brings or binds to that bone has all its meshes Off.
      A chain on a bone of the main model always stays (any mesh may be weighted to it). Colliders always stay
  The outputs leave them out the same way: such a toggle is not built and bakes nothing (`builds`, `baked`: its
  meshes are not in the output, so the Unity writer no longer warns that it acts on nothing), the chains go through
  `built_chains` (Unity prefab, Resonite package, performance rank, Statistics), Poiyomi materials are made for
  `materials_in_use` only. Meshes that are Off were already left out of the export, the rank and the Resonite
  package. Warnings whose subject is such a mesh, one of its shape keys or such a material are not shown
  (`warning_excluded`, the messages drawer). Nothing removes the hidden entries: the editors hide them but still
  check "no longer in the model" against the whole model (an Off mesh is still in it), the default rules run only on
  the first read and on "Reset avatar setup…" (which starts everything over, `excludedMeshes` included), and a read
  again only moves settings after a rename (task 061)

## decimation and clones
- decimation is a share of triangles kept (`ratio`, 0-1, 0 excluded); clones are extra meshes with their own optional decimation, off in the base avatar; `derived.json` keeps the triangle counts before / after of the last export (`decimation`)

## variants
- the base avatar is not a variant; a variant lists what it **removes** (`removed`: meshes and clones), its toggle start states, and whether it is built for Unity and/or Resonite. Decided 2026-11-28 (task 033) instead of shown/hidden overrides: a removed mesh is gone from the variant completely (not in its Resonite package, removed from its Unity prefab variant, see app_control.md, prefab variants), so it costs nothing in the variant's performance rank. A kept clone whose source the variant removes is shown in its place and takes over the source's toggle actions (same shape keys and material slots); any other kept clone keeps its base state (`enabled`). `AvatarConfig::clone_shown` gives the rule. Toggle actions on a removed mesh do nothing in that variant (019 / 023 leave them out). No format migration: nothing had shipped, `formatVersion` stays 1 and the old `meshes` map is an unknown field

## Quest variants
- **Quest variants** (task 032, code `avipack_core::quest`): `quest: true` on a variant (default false, so older
  files read unchanged) makes it a Quest (Android) variant: built for Unity only (`Variant::wants(Resonite)` is
  false whatever `resonite` says), a prefab variant of the same Base in the same `.unitypackage`, with VRChat's mobile
  materials on every renderer slot (unity_formats.md, Quest materials) and ranked against VRChat's mobile limits
  (generation/build.md, performance rank). `AvatarConfig::builds_quest` (a Quest variant built for Unity) switches on the
  Quest materials and the textures' Android override (`textures.output.questMaxSize`, default 1024; app_control.md,
  import settings). The heavier decimation default is `quest::apply_preset`, applied when the UI turns a variant
  into a Quest variant: every mesh the variant keeps (after the Base's decimation) is replaced by a copy
  `<mesh>_<variant>` (off in the Base, removed by every other variant, as the variants editor makes them) so the
  variant has about 10 000 triangles (`TRIANGLE_TARGET`, VRChat's mobile Good limit and its "under 10 000" advice);
  copies the variant already shows count towards it and are left alone; nothing is decimated under the target. Not
  done: merging meshes or materials (mobile Excellent / Good allow one skinned mesh and one material slot; the rank
  shows it), trimming PhysBones to the mobile limits (above Poor VRChat removes every PhysBone on mobile; the rank
  shows it)
