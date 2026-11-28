# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds an avatar for the decimation tests (crates/core/tests/blender_decimate.rs). Writes
decimate.blend and decimate.glb.

args: {"dir": <output folder>}
Scene:
  Armature "Armature" at the origin: Hips > Head
  "Body"  UV sphere (32 x 16) at (0, 0, 1), rotated 90 deg about Z, scale 0.5, deformed by Armature (lower half
          Hips, upper half Head); materials Skin (upper half), Cloth (lower half); UV layers UVMap, UVSecond;
          shape keys "top_up" (the top cap moves up), "side_out" (one side moves outwards), "flat" (moves nothing)
  "Hat"   cube (12 triangles) deformed by Head
  "Cape"  double-sided by duplication: a 10 x 10 grid and a flipped copy of it at the same place, deformed by Hips
  "Prop"  unrelated cube (a clone in the test takes its name)
Returns the paths and, per shape key of Body, the world-space region it moves (bounds of the moved vertices'
basis positions) and the direction it moves them in.
"""
import math
import os

import bpy
from mathutils import Vector


def main(args):
    out = args["dir"]
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene

    arm = bpy.data.objects.new("Armature", bpy.data.armatures.new("Armature"))
    scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones
    hips = eb.new("Hips"); hips.head = (0, 0, 0.5); hips.tail = (0, 0, 0.9)
    head = eb.new("Head"); head.head = (0, 0, 1.0); head.tail = (0, 0, 1.4); head.parent = hips
    bpy.ops.object.mode_set(mode="OBJECT")

    skin = bpy.data.materials.new("Skin")
    cloth = bpy.data.materials.new("Cloth")

    bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=1.0, location=(0, 0, 1))
    body = bpy.context.active_object
    body.name = body.data.name = "Body"
    body.rotation_euler = (0, 0, math.radians(90))
    body.scale = (0.5, 0.5, 0.5)
    me = body.data
    me.materials.append(skin)
    me.materials.append(cloth)
    for p in me.polygons:
        p.material_index = 0 if p.center.z >= 0 else 1
    me.uv_layers.new(name="UVSecond")
    upper = [v.index for v in me.vertices if v.co.z >= 0]
    lower = [v.index for v in me.vertices if v.co.z < 0]
    body.vertex_groups.new(name="Head").add(upper, 1.0, "REPLACE")
    body.vertex_groups.new(name="Hips").add(lower, 1.0, "REPLACE")
    body.modifiers.new("Armature", "ARMATURE").object = arm
    body.parent = arm
    body.shape_key_add(name="Basis", from_mix=False)
    top = body.shape_key_add(name="top_up", from_mix=False)
    for v in top.data:
        if v.co.z > 0.5:
            v.co.z += 0.3
    side = body.shape_key_add(name="side_out", from_mix=False)
    for v in side.data:
        if v.co.x < -0.5:
            v.co.x -= 0.2
    body.shape_key_add(name="flat", from_mix=False)

    bpy.ops.mesh.primitive_cube_add(size=0.2, location=(0, 0, 1.6))
    hat = bpy.context.active_object
    hat.name = hat.data.name = "Hat"
    hat.data.materials.append(skin)
    hat.vertex_groups.new(name="Head").add(list(range(len(hat.data.vertices))), 1.0, "REPLACE")
    hat.modifiers.new("Armature", "ARMATURE").object = arm
    hat.parent = arm

    bpy.ops.mesh.primitive_grid_add(x_subdivisions=10, y_subdivisions=10, size=0.8, location=(0, -0.6, 1))
    cape = bpy.context.active_object
    cape.name = cape.data.name = "Cape"
    cape.data.materials.append(cloth)
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(cape.data)
    copy = bmesh.ops.duplicate(bm, geom=list(bm.faces))["geom"]
    bmesh.ops.reverse_faces(bm, faces=[f for f in copy if isinstance(f, bmesh.types.BMFace)])
    bm.to_mesh(cape.data)
    bm.free()
    cape.vertex_groups.new(name="Hips").add(list(range(len(cape.data.vertices))), 1.0, "REPLACE")
    cape.modifiers.new("Armature", "ARMATURE").object = arm
    cape.parent = arm

    bpy.ops.mesh.primitive_cube_add(size=0.3, location=(3, 0, 0))
    prop = bpy.context.active_object
    prop.name = prop.data.name = "Prop"
    bpy.context.view_layer.update()

    regions = {}
    mw = body.matrix_world
    basis = me.shape_keys.key_blocks["Basis"]
    for k in me.shape_keys.key_blocks[1:]:
        moved = [(mw @ b.co, mw @ a.co) for a, b in zip(k.data, basis.data) if (a.co - b.co).length > 1e-6]
        if not moved:
            regions[k.name] = None
            continue
        delta = sum((a - b for b, a in moved), Vector()) / len(moved)
        regions[k.name] = {"min": [min(b[i] for b, _ in moved) for i in range(3)],
                           "max": [max(b[i] for b, _ in moved) for i in range(3)],
                           "direction": list(delta.normalized()), "moved": len(moved)}

    paths = {"blend": os.path.join(out, "decimate.blend"), "glb": os.path.join(out, "decimate.glb")}
    bpy.ops.wm.save_as_mainfile(filepath=paths["blend"])
    bpy.ops.export_scene.gltf(filepath=paths["glb"], export_format="GLB")
    return {"paths": paths, "regions": regions}
