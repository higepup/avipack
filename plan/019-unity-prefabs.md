# 019 prefabs: descriptor, physbones, VRCFury, variants
status: done
depends: 014, 017, 018

## goal
Write the Base prefab and the variant prefabs as finished Unity YAML.

## scope
- in: Avatar Descriptor (visemes, eyelids, eye look, view position), PhysBones and colliders, VRCFury toggles and sliders (menu groups from sections), variant prefabs overriding the base (e.g. decimated mesh on, original off), shipped script GUIDs/fileIDs for the SDK and VRCFury
- out: own animators (only if VRCFury can't do something; that becomes a new task)

## done when
- imports without errors in both Unity versions; a missing SDK/VRCFury shows "missing script", not compile errors
- an avatar builds and passes the SDK's upload checks (manual check)

## spec
- doc/app_control.md: Unity row
- doc/generation/build.md: avatar setup
- doc/mapping.md: toggles, sliders

## notes
- formats, ids and the decisions to follow: doc/unity_formats.md (from the Unity-made reference avatar of task 036, fixtures in `crates/core/tests/fixtures/unity2022-reference`, rebuilt with `test/unity2022/reference_build.py`)
- the model `.meta` must switch to `fileIdsGeneration: 1` with an `internalIDToNameTable` entry per GameObject, Transform, SkinnedMeshRenderer and Mesh (not the root) holding `unity::fileid::model_file_id`; Unity's generation 2 ids can't be computed. Checked in 2022.3: Unity uses the table, keeps the `.meta` as written, the humanoid avatar stays valid. Names must be unique per class (check / rename in the export)
- base prefab = prefab variant of the FBX (`m_SourcePrefab {fileID: 100100000}`), components via `m_AddedComponents` on stand-ins (`prefab_instance_object_id`), materials and hidden objects as `m_Modifications`; variants are variants of the base, removals in `m_RemovedGameObjects` (checked: removes in the variant, base unchanged)
- component formats: SDK 3.10.6 descriptor (eyelid indices as packed hex `int32`), PhysBone `version: 1`, colliders, VRCFury 1.1526.0 `Toggle` with `[SerializeReference]` `references`; script GUIDs / fileIDs in the doc
- still to check: a `PipelineManager` on the root (the reference has none; the SDK may add it at upload), the upload checks, Unity 6

## progress (2026-11-30)
- built: `unity::model_ids` (generation 1 ids, name table, unique names), `unity::prefab` (Base, variants), Poiyomi
  `Animated` tags for animated discard tiles; doc/unity_formats.md (prefabs, the writer)
- checked: the import check with `--build` passes in 2022.3.22 and 6000.0.85f2 (213 checks: prefabs, components,
  references, removals, VRCFury's build of menu / parameters / FX)
- manual upload check (the user, Unity 2022.3.22, SDK 3.10.6, VRCFury 1.1526.0, Poiyomi 10.0.31): passed, Base
  and variant. Found on the way: the SDK refuses meshes without Read/Write (now on in the model `.meta`), and a mesh
  without UVs made its textures sample the discard layer (`warn-uv-discard-no-uv`, the test model got UVs)
