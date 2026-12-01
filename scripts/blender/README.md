# Blender scripts

Python scripts the app runs inside headless Blender (see doc/app_control.md). They use Blender's `bpy` API,
which the Blender Foundation considers GPL, so this folder is licensed **GPL-2.0-or-later** (see `LICENSE` here).
The rest of the repository is MIT (see `LICENSE` at the root). The scripts are separate programs run by Blender,
so the Rust app is not affected (see doc/distribution.md, license).

Every script file starts with:

```python
# SPDX-License-Identifier: GPL-2.0-or-later
```

Each script defines `main(args)` and returns a JSON value; `avipack_bootstrap.py` runs it and writes the result
(see doc/app_control.md, running scripts). Scripts are added by the Blender tasks (plan/005 onwards);
`references/blender/` only holds example code.

| Script | Rust side | Does |
| --- | --- | --- |
| `derive.py` | `avipack_core::model::derive` | reads a `.blend` (opened by the runner) or imports FBX / glTF / GLB on an empty scene, returns the `model` part of `derived.json` and `warn-blender-*` warnings |
| `export.py` | `avipack_core::model::export` | applies modifiers with shape keys kept, normalises (transforms, metres, armature at the origin), writes the Unity FBX and Resonite GLB, re-imports both and reports their contents |
| `avipack_decimate.py` | `avipack_core::model::decimate::DECIMATE_MODULE` | decimation and clones for `export.py` (`import avipack_decimate`): copies of the prepared meshes, collapse decimation in edit mode with the shape keys kept |
| `avipack_uv_discard.py` | `avipack_core::model::uv_discard::MODULE` | the `UVDiscard` layer at export (`import avipack_uv_discard`): faces per discard key, tile UVs, statistics; removed again before the GLB |
| `avipack_additional.py` | `avipack_core::model::additional::MODULE` | additional models at export (`import avipack_additional`): imports each file into the main scene with its merged names, adds its bones to the main armature and skins its meshes to it |
| `avipack_wireframe.py` | `avipack_core::model::wireframe::MODULE` | the material preview for `derive.py` (`import avipack_wireframe`, task 049): per material the edges of its faces, in rest pose with the other modifiers, written as a binary `.wire` file |
| `avipack_scene.py` | `avipack_core::model::SCENE_MODULE` | shared helpers (`import avipack_scene`): loading / importing an input, the FBX light-import patch, bone order |

Test-only: `crates/core/tests/blender/make_model.py`, `make_export_model.py`, `make_decimate_model.py`,
`make_discard_model.py` and `make_additional_models.py` build the test models in Blender, `key_regions.py` reports where each shape key of an exported
file moves; they use `bpy` too and carry the same GPL-2.0-or-later header. They are not shipped.
