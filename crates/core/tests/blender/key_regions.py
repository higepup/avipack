# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: imports an exported file on an empty scene and reports, per mesh and shape key, which region the key
moves (world-space bounds of the moved vertices' reference positions) and in which direction (mean offset).

args: {"path": <file>, "kind": "fbx" | "glb"}
Returns {<mesh>: {"triangles": n, "keys": {<key>: {"moved", "min", "max", "mean"} | null}}}.
"""
import bpy

from avipack_scene import import_file, triangles


def main(args):
    bpy.ops.wm.read_homefile(use_empty=True)
    import_file(args["path"], args["kind"])
    out = {}
    for o in bpy.context.scene.objects:
        if o.type != "MESH" or any(c.name == "glTF_not_exported" for c in o.users_collection):
            continue
        me = o.data
        keys = {}
        if me.shape_keys is not None:
            ref = me.shape_keys.reference_key
            mw = o.matrix_world
            for k in me.shape_keys.key_blocks:
                if k == ref:
                    continue
                moved = [(mw @ b.co, mw @ a.co) for a, b in zip(k.data, ref.data) if (a.co - b.co).length > 1e-5]
                if not moved:
                    keys[k.name] = None
                    continue
                mean = [sum(a[i] - b[i] for b, a in moved) / len(moved) for i in range(3)]
                keys[k.name] = {"moved": len(moved), "mean": mean,
                                "min": [min(b[i] for b, _ in moved) for i in range(3)],
                                "max": [max(b[i] for b, _ in moved) for i in range(3)]}
        out[o.name] = {"triangles": triangles(me), "keys": keys}
    return out
