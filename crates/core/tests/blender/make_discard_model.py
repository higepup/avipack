# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds discard.blend for the UV discard tests (crates/core/tests/blender_uv_discard.rs).

args: {"dir": <output folder>}
Scene (no armature, so every mesh is exported):
  "Grid"  a 4 x 4 grid of quads (face (i, j) = column i, row j), moved and rotated; UV layer "UVMap"; keys:
          "Sleeve_off" moves the vertices of columns 0-1 (faces of column 0 completely, column 1 partly)
          "Glove_off"  moves the 4 vertices around face (0, 0)
          "Still_off"  moves nothing
          "Belt"       moves the vertices of rows 3-4 (faces of row 3 completely, row 2 partly)
          "Hat_toggle" moves the vertices of column 4 (not discarded)
  "Shoes" two quads with its own "UVMap" and "UVDiscard" layers; "Shoes_off" moves every vertex
"""
import math
import os

import bpy


def grid(name, nx, ny):
    verts = [(i * 0.1, j * 0.1, 0.0) for j in range(ny + 1) for i in range(nx + 1)]
    v = lambda i, j: j * (nx + 1) + i
    faces = [(v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)) for j in range(ny) for i in range(nx)]
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.uv_layers.new(name="UVMap")
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    o.shape_key_add(name="Basis", from_mix=False)
    return o, v


def key(o, name, indices):
    k = o.shape_key_add(name=name, from_mix=False)
    for i in indices:
        k.data[i].co.z += 0.05


def main(args):
    bpy.ops.wm.read_homefile(use_empty=True)
    g, v = grid("Grid", 4, 4)
    g.location = (1, 2, 3)
    g.rotation_euler = (math.radians(90), 0, 0)
    key(g, "Sleeve_off", [v(i, j) for i in (0, 1) for j in range(5)])
    key(g, "Glove_off", [v(i, j) for i in (0, 1) for j in (0, 1)])
    key(g, "Still_off", [])
    key(g, "Belt", [v(i, j) for i in range(5) for j in (3, 4)])
    key(g, "Hat_toggle", [v(4, j) for j in range(5)])

    s, sv = grid("Shoes", 2, 1)
    s.location = (-1, 0, 0)
    s.data.uv_layers.new(name="UVDiscard")
    key(s, "Shoes_off", range(len(s.data.vertices)))

    path = os.path.join(args["dir"], "discard.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"blend": path}
