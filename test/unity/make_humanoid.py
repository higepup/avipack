# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds a small humanoid avatar for the Unity import checks (test/unity, doc/testing/unity.md).

args: {"dir": <output folder>, "reference": false, "fingers": false}
Scene: Armature "Armature" in a T-pose (Hips > Spine > Chest > Neck > Head > Eye.L/R, Shoulder/UpperArm/LowerArm/
Hand per side, UpperLeg/LowerLeg/Foot/Toes per side, a tail chain Tail > Tail.001 > Tail.002 below Hips), facing -Y; mesh "Body" (one box per bone, each fully
weighted to its bone, material "Body") with shape keys "vrc.v_aa" and "Blink"; mesh "Hat" on the Head bone
(material "Hat"). Returns {"blend": <path>}.
Without "reference" (the import check's avatar, tasks 028 / 019) also: a UV map "UVMap" on every mesh (front
projection, so the UV discard layer is UV1 and the textures don't sample it), the key "Smile" on Body, and a mesh "Tail" (material "Tail") on the Tail bone, named like the bone (the FBX renames it, task 019).
With "reference" (task 036, the Unity reference avatar) instead: the 15 VRChat viseme keys "vrc.v_<code>" in descriptor order (instead of the lone "vrc.v_aa"), "LookUp",
"LookDown", "Smile" and "Cheeks" on Body, and a mesh "Glasses" on the Head bone (material "Glasses").
With "fingers" (task 038, the Resonite Avatar Creator reference): three bones per finger below each hand
(Thumb1.L ... Little3.R), each with its box on Body.
"""
import os

import bpy
from mathutils import Vector


def add_uv(me):
    """A front projection (Blender X / Z over the avatar's size) as "UVMap"."""
    uv = me.uv_layers.new(name="UVMap")
    for loop in me.loops:
        co = me.vertices[loop.vertex_index].co
        uv.data[loop.index].uv = ((co.x + 1.0) / 2.0, co.z / 2.0)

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


REFERENCE_BONES = [
    ("Tail", (0, 0.08, 0.95), (0, 0.2, 0.9), "Hips"),
    ("Tail.001", (0, 0.2, 0.9), (0, 0.32, 0.85), "Tail"),
    ("Tail.002", (0, 0.32, 0.85), (0, 0.44, 0.8), "Tail.001"),
]
def finger_bones():
    """Three phalanges per finger, the hand pointing along +-X, fingers spread along Y, the thumb forward (-Y)."""
    out = []
    for s, x in (("L", 1), ("R", -1)):
        for i, finger in enumerate(("Index", "Middle", "Ring", "Little")):
            y = -0.03 + 0.02 * i
            start = 0.75
            for n, length in enumerate((0.035, 0.025, 0.02), start=1):
                parent = f"Hand.{s}" if n == 1 else f"{finger}{n - 1}.{s}"
                out.append((f"{finger}{n}.{s}", (start * x, y, 1.42), ((start + length) * x, y, 1.42), parent))
                start += length
        head = (0.67 * x, -0.04, 1.41)
        for n, length in enumerate((0.03, 0.025, 0.02), start=1):
            parent = f"Hand.{s}" if n == 1 else f"Thumb{n - 1}.{s}"
            tail = (head[0] + 0.5 * length * x, head[1] - 0.85 * length, head[2])
            out.append((f"Thumb{n}.{s}", head, tail, parent))
            head = tail
    return out


VISEMES = ["sil", "pp", "ff", "th", "dd", "kk", "ch", "ss", "nn", "rr", "aa", "e", "ih", "oh", "ou"]


def box(lo, hi):
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    verts = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return verts, faces


def main(args):
    out = args["dir"]
    reference = bool(args.get("reference"))
    bones = BONES + REFERENCE_BONES + (finger_bones() if args.get("fingers") else [])
    os.makedirs(out, exist_ok=True)
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene

    arm_data = bpy.data.armatures.new("Armature")
    arm = bpy.data.objects.new("Armature", arm_data)
    scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    for name, head, tail, parent in bones:
        b = arm_data.edit_bones.new(name)
        b.head, b.tail = head, tail
        if parent:
            b.parent = arm_data.edit_bones[parent]
            b.use_connect = tuple(arm_data.edit_bones[parent].tail) == tuple(head)
    bpy.ops.object.mode_set(mode="OBJECT")

    verts, faces, groups = [], [], []
    for name, head, tail, _ in bones:
        if name.startswith("Eye"):
            continue
        pad = 0.008 if name.startswith(("Thumb", "Index", "Middle", "Ring", "Little")) else 0.03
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
    lower = [i for i in head_verts if me.vertices[i].co.z < 1.6]
    upper = [i for i in head_verts if me.vertices[i].co.z >= 1.6]
    if reference:
        for n, code in enumerate(VISEMES):
            key = body.shape_key_add(name=f"vrc.v_{code}", from_mix=False)
            for i in lower:
                key.data[i].co.z -= 0.002 * (n + 1)
    else:
        aa = body.shape_key_add(name="vrc.v_aa", from_mix=False)
        for i in lower:
            aa.data[i].co.z -= 0.03
    blink = body.shape_key_add(name="Blink", from_mix=False)
    for i in upper:
        blink.data[i].co.y -= 0.01
    if reference:
        for name, d in (("LookUp", (0, 0, 0.005)), ("LookDown", (0, 0, -0.005)), ("Smile", (0.004, 0, 0)),
                        ("Cheeks", (0, -0.006, 0))):
            key = body.shape_key_add(name=name, from_mix=False)
            for i in (upper if name.startswith("Look") else lower):
                key.data[i].co += Vector(d)
    else:
        smile = body.shape_key_add(name="Smile", from_mix=False)
        for i in lower:
            smile.data[i].co.x += 0.004

    hv, hf = box((-0.1, -0.1, 1.8), (0.1, 0.1, 1.9))
    hat_me = bpy.data.meshes.new("Hat")
    hat_me.from_pydata(hv, [], hf)
    hat_me.materials.append(bpy.data.materials.new("Hat"))
    hat = bpy.data.objects.new("Hat", hat_me)
    scene.collection.objects.link(hat)
    hat.vertex_groups.new(name="Head").add(list(range(len(hv))), 1.0, "REPLACE")
    hat.modifiers.new("Armature", "ARMATURE").object = arm
    hat.parent = arm

    if reference:
        gv, gf = box((-0.07, -0.12, 1.64), (0.07, -0.09, 1.68))
        glasses_me = bpy.data.meshes.new("Glasses")
        glasses_me.from_pydata(gv, [], gf)
        glasses_me.materials.append(bpy.data.materials.new("Glasses"))
        glasses = bpy.data.objects.new("Glasses", glasses_me)
        scene.collection.objects.link(glasses)
        glasses.vertex_groups.new(name="Head").add(list(range(len(gv))), 1.0, "REPLACE")
        glasses.modifiers.new("Armature", "ARMATURE").object = arm
        glasses.parent = arm

    if not reference:
        tv, tf = box((-0.03, 0.3, 0.8), (0.03, 0.46, 0.86))
        tail_me = bpy.data.meshes.new("Tail")
        tail_me.from_pydata(tv, [], tf)
        tail_me.materials.append(bpy.data.materials.new("Tail"))
        tail = bpy.data.objects.new("Tail", tail_me)
        scene.collection.objects.link(tail)
        tail.vertex_groups.new(name="Tail.002").add(list(range(len(tv))), 1.0, "REPLACE")
        tail.modifiers.new("Armature", "ARMATURE").object = arm
        tail.parent = arm

    if not reference:
        for o in scene.collection.objects:
            if o.type == "MESH":
                add_uv(o.data)

    path = os.path.join(out, "humanoid.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"blend": path}
