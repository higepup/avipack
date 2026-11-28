# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds a small humanoid avatar for the Unity import checks (test/unity, doc/testing/unity.md).

args: {"dir": <output folder>}
Scene: Armature "Armature" in a T-pose (Hips > Spine > Chest > Neck > Head > Eye.L/R, Shoulder/UpperArm/LowerArm/
Hand per side, UpperLeg/LowerLeg/Foot/Toes per side), facing -Y; mesh "Body" (one box per bone, each fully
weighted to its bone, material "Body") with shape keys "vrc.v_aa" and "Blink"; mesh "Hat" on the Head bone
(material "Hat"). Returns {"blend": <path>}.
"""
import os

import bpy

BONES = [
    # name, head, tail, parent
    ("Hips", (0, 0, 0.95), (0, 0, 1.05), None),
    ("Spine", (0, 0, 1.05), (0, 0, 1.2), "Hips"),
    ("Chest", (0, 0, 1.2), (0, 0, 1.38), "Spine"),
    ("Neck", (0, 0, 1.45), (0, 0, 1.55), "Chest"),
    ("Head", (0, 0, 1.55), (0, 0, 1.78), "Neck"),
]
for s, x in (("L", 1), ("R", -1)):
    BONES += [
        (f"Eye.{s}", (0.03 * x, -0.08, 1.66), (0.03 * x, -0.1, 1.66), "Head"),
        (f"Shoulder.{s}", (0.02 * x, 0, 1.4), (0.12 * x, 0, 1.42), "Chest"),
        (f"UpperArm.{s}", (0.12 * x, 0, 1.42), (0.4 * x, 0, 1.42), f"Shoulder.{s}"),
        (f"LowerArm.{s}", (0.4 * x, 0, 1.42), (0.65 * x, 0, 1.42), f"UpperArm.{s}"),
        (f"Hand.{s}", (0.65 * x, 0, 1.42), (0.75 * x, 0, 1.42), f"LowerArm.{s}"),
        (f"UpperLeg.{s}", (0.1 * x, 0, 0.95), (0.1 * x, 0, 0.5), "Hips"),
        (f"LowerLeg.{s}", (0.1 * x, 0, 0.5), (0.1 * x, 0, 0.1), f"UpperLeg.{s}"),
        (f"Foot.{s}", (0.1 * x, 0, 0.1), (0.1 * x, -0.12, 0.02), f"LowerLeg.{s}"),
        (f"Toes.{s}", (0.1 * x, -0.12, 0.02), (0.1 * x, -0.2, 0.02), f"Foot.{s}"),
    ]


def box(lo, hi):
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    verts = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return verts, faces


def main(args):
    out = args["dir"]
    os.makedirs(out, exist_ok=True)
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene

    arm_data = bpy.data.armatures.new("Armature")
    arm = bpy.data.objects.new("Armature", arm_data)
    scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    for name, head, tail, parent in BONES:
        b = arm_data.edit_bones.new(name)
        b.head, b.tail = head, tail
        if parent:
            b.parent = arm_data.edit_bones[parent]
            b.use_connect = tuple(arm_data.edit_bones[parent].tail) == tuple(head)
    bpy.ops.object.mode_set(mode="OBJECT")

    verts, faces, groups = [], [], []
    pad = 0.03
    for name, head, tail, _ in BONES:
        if name.startswith("Eye"):
            continue
        lo = [min(a, b) - pad for a, b in zip(head, tail)]
        hi = [max(a, b) + pad for a, b in zip(head, tail)]
        v, f = box(lo, hi)
        base = len(verts)
        verts += v
        faces += [tuple(i + base for i in face) for face in f]
        groups.append((name, list(range(base, base + len(v)))))
    me = bpy.data.meshes.new("Body")
    me.from_pydata(verts, [], faces)
    me.materials.append(bpy.data.materials.new("Body"))
    body = bpy.data.objects.new("Body", me)
    scene.collection.objects.link(body)
    for name, idx in groups:
        body.vertex_groups.new(name=name).add(idx, 1.0, "REPLACE")
    body.modifiers.new("Armature", "ARMATURE").object = arm
    body.parent = arm
    body.shape_key_add(name="Basis")
    head_verts = dict(groups)["Head"]
    aa = body.shape_key_add(name="vrc.v_aa", from_mix=False)
    blink = body.shape_key_add(name="Blink", from_mix=False)
    for i in head_verts:
        if me.vertices[i].co.z < 1.6:
            aa.data[i].co.z -= 0.03
        else:
            blink.data[i].co.y -= 0.01

    hv, hf = box((-0.1, -0.1, 1.8), (0.1, 0.1, 1.9))
    hat_me = bpy.data.meshes.new("Hat")
    hat_me.from_pydata(hv, [], hf)
    hat_me.materials.append(bpy.data.materials.new("Hat"))
    hat = bpy.data.objects.new("Hat", hat_me)
    scene.collection.objects.link(hat)
    hat.vertex_groups.new(name="Head").add(list(range(len(hv))), 1.0, "REPLACE")
    hat.modifiers.new("Armature", "ARMATURE").object = arm
    hat.parent = arm

    path = os.path.join(out, "humanoid.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"blend": path}
