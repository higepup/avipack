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
