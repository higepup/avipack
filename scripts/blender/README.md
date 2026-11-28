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

Test-only: `crates/core/tests/blender/make_model.py` builds the test models in Blender; it uses `bpy` too and
carries the same GPL-2.0-or-later header. It is not shipped.
