# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: a scene for the stand-in GLB test (crates/core/tests/resonite_stand_in.rs, task 134): what Blender's
glTF exporter does with names, material slots, shape keys and weights. Writes stand_in.blend.

args: {"dir": <output folder>}
Scene: armature "Rig" (bones Hips > zTail, Arm.L > Hand.L, Arm.R, created in that order, rolled; a second root
"Prop"), every mesh deformed by it with full weight on Hips unless said:
  "body2", "Body10", "Body9", "belt", "_under", "Zed", "ärmel"   Blender's name order
  "sameMat"   slots M1, M2, M1, each with faces
  "emptySlot" slots M1, (empty), M3; faces on the first two
  "noSlots"   no material slot
  "keys"      shape keys "muted" (muted), "live", "selfrel" (relative to itself)
  "partly"    two vertices without a weight (the exporter adds a neutral_bone)
"""
import os

import bpy


def cube(name, arm, mats=(), idx=None, unweighted=0):
    bpy.ops.mesh.primitive_cube_add(size=0.2, location=(0, 0, 1))
    o = bpy.context.active_object
    o.name = name
    o.data.name = name
    for m in mats:
        o.data.materials.append(m)
    if idx is not None:
        for i, p in enumerate(o.data.polygons):
            p.material_index = idx[i % len(idx)]
    g = o.vertex_groups.new(name="Hips")
    g.add(list(range(len(o.data.vertices) - unweighted)), 1.0, "REPLACE")
    o.modifiers.new("Armature", "ARMATURE").object = arm
    o.parent = arm
    return o


def main(args):
    out = args["dir"]
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene
    arm = bpy.data.objects.new("Rig", bpy.data.armatures.new("Rig"))
    scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones
    hips = eb.new("Hips"); hips.head = (0, 0, 1); hips.tail = (0, 0.1, 1.1); hips.roll = 0.3
    z = eb.new("zTail"); z.head = (0, 0.1, 1); z.tail = (0, 0.3, 0.9); z.parent = hips
    a = eb.new("Arm.L"); a.head = (0.2, 0, 1.4); a.tail = (0.5, 0, 1.3); a.parent = hips; a.roll = 1.0
    b = eb.new("Arm.R"); b.head = (-0.2, 0, 1.4); b.tail = (-0.5, 0, 1.3); b.parent = hips
    c = eb.new("Hand.L"); c.head = (0.5, 0, 1.3); c.tail = (0.6, 0.05, 1.3); c.parent = a; c.use_connect = True
    prop = eb.new("Prop"); prop.head = (1, 0, 0); prop.tail = (1, 0, 0.2)
    bpy.ops.object.mode_set(mode="OBJECT")
    m1, m2, m3 = (bpy.data.materials.new(n) for n in ("M1", "M2", "M3"))
    for n in ["body2", "Body10", "Body9", "belt", "_under", "Zed", "ärmel"]:
        cube(n, arm, [m1])
    cube("sameMat", arm, [m1, m2, m1], [0, 1, 2])
    cube("emptySlot", arm, [m1, None, m3], [0, 1])
    cube("noSlots", arm)
    o = cube("keys", arm, [m1])
    o.shape_key_add(name="Basis", from_mix=False)
    k = o.shape_key_add(name="muted", from_mix=False); k.data[0].co.z += 0.1; k.mute = True
    k = o.shape_key_add(name="live", from_mix=False); k.data[1].co.z += 0.1
    k = o.shape_key_add(name="selfrel", from_mix=False); k.data[2].co.z += 0.1; k.relative_key = k
    cube("partly", arm, [m2], unweighted=2)
    path = os.path.join(out, "stand_in.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"paths": {"blend": path}}
