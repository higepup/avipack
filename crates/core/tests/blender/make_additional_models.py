# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: additional models for the test humanoid (test/unity/make_humanoid.py), for
crates/core/tests/blender_additional.rs (task 043).

args: {"dir": <output folder>}
Writes:
  outfit.fbx  clothing on the humanoid's bones: Armature "Armature" with Hips > Spine > J_Bip_C_Chest > Neck > Head
              at the humanoid's places (Spine 5 mm off: below the 1 cm offset warning; the chest named VRM style, so
              it matches the humanoid's Chest through the humanoid mapping, task 044) plus
              Skirt > Skirt.001 below Hips (the humanoid has none). Meshes "Shirt" (weighted to Spine and J_Bip_C_Chest,
              material "Cloth", shape key "Shirt_off"), "Skirt" (weighted to Skirt.001, material "Cloth") and "Hat"
              (weighted to Head, material "Hat": both names clash with the humanoid's)
  hair.blend  a separately rigged piece: Armature "HairRig" whose object sits at (0, 0, 1.5) rotated 90 deg about Z,
              bones HairRoot > Hair_Back; mesh "Strands" deformed by Hair_Back (material "HairMat"), mesh "Clip"
              held by the HairRoot bone (bone parent, material "Clip"), mesh "Stand" unrelated (not exported)
  pants.fbx   jeans made for the humanoid (task 055, like the bee's "KB Clothing.fbx"): Armature "Armature" with
              every leg bone where the humanoid's is, but named carelessly: Right_leg > Left_knee > Left_Foot >
              Toe_End.L is the right leg (x < 0) and the other way round, a leaf Hip_R (a jiggle bone the names would
              take for the upper leg) and a Pocket below Right_leg. Mesh "Pants" (material "Denim"): each leg's
              lower half weighted to its knee bone, the upper half to its leg bone
  tail.fbx    a tail rigged from its own root "Hips" (where the humanoid's is) > Wolftail.01 > Wolftail.02; mesh
              "Brush" (material "Fur") weighted to Wolftail.01 and Wolftail.02, its base to Hips
Returns the paths and the world-space bounds (rest pose) of every mesh, which the export must keep.
"""
import math
import os

import bpy
from mathutils import Matrix


def box(name, lo, hi, material):
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    verts = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    uv = me.uv_layers.new(name="UVMap")
    for loop in me.loops:
        co = me.vertices[loop.vertex_index].co
        uv.data[loop.index].uv = (co.x, co.z)
    me.materials.append(bpy.data.materials.get(material) or bpy.data.materials.new(material))
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def weigh(o, arm, groups):
    """groups: [(bone, [vertex indices] | None for all)]."""
    for bone, idx in groups:
        o.vertex_groups.new(name=bone).add(idx if idx is not None else list(range(len(o.data.vertices))), 1.0,
                                           "REPLACE")
    o.modifiers.new("Armature", "ARMATURE").object = arm
    o.parent = arm


def armature(name, bones, matrix=None):
    data = bpy.data.armatures.new(name)
    arm = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(arm)
    if matrix is not None:
        arm.matrix_world = matrix
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    for bname, head, tail, parent in bones:
        b = data.edit_bones.new(bname)
        b.head, b.tail = head, tail
        if parent:
            b.parent = data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    return arm


def bounds(names):
    out = {}
    for n in names:
        o = bpy.data.objects[n]
        pts = [o.matrix_world @ v.co for v in o.data.vertices]
        out[n] = [[round(min(p[i] for p in pts), 6) for i in range(3)],
                  [round(max(p[i] for p in pts), 6) for i in range(3)]]
    return out


def outfit(path):
    bpy.ops.wm.read_homefile(use_empty=True)
    arm = armature("Armature", [
        ("Hips", (0, 0, 0.95), (0, 0, 1.05), None),
        ("Spine", (0, 0.005, 1.05), (0, 0, 1.2), "Hips"),
        ("J_Bip_C_Chest", (0, 0, 1.2), (0, 0, 1.38), "Spine"),
        ("Neck", (0, 0, 1.45), (0, 0, 1.55), "J_Bip_C_Chest"),
        ("Head", (0, 0, 1.55), (0, 0, 1.78), "Neck"),
        ("Skirt", (0, -0.12, 0.9), (0, -0.14, 0.75), "Hips"),
        ("Skirt.001", (0, -0.14, 0.75), (0, -0.16, 0.6), "Skirt"),
    ])
    shirt = box("Shirt", (-0.18, -0.12, 1.05), (0.18, 0.12, 1.4), "Cloth")
    low = [i for i, v in enumerate(shirt.data.vertices) if v.co.z < 1.2]
    high = [i for i, v in enumerate(shirt.data.vertices) if v.co.z >= 1.2]
    weigh(shirt, arm, [("Spine", low), ("J_Bip_C_Chest", high)])
    shirt.shape_key_add(name="Basis")
    off = shirt.shape_key_add(name="Shirt_off", from_mix=False)
    for d in off.data:
        d.co *= 0.5
    skirt = box("Skirt", (-0.2, -0.2, 0.6), (0.2, 0.2, 0.92), "Cloth")
    weigh(skirt, arm, [("Skirt.001", None)])
    hat = box("Hat", (-0.11, -0.11, 1.78), (0.11, 0.11, 1.84), "Hat")
    weigh(hat, arm, [("Head", None)])
    made = bounds(["Shirt", "Skirt", "Hat"])
    for o in bpy.context.view_layer.objects:
        o.select_set(True)
    bpy.ops.export_scene.fbx(filepath=path, use_selection=False, add_leaf_bones=False, bake_anim=False,
                             object_types={"ARMATURE", "MESH"})
    return made


def hair(path):
    bpy.ops.wm.read_homefile(use_empty=True)
    rig = armature("HairRig", [
        ("HairRoot", (0, 0, 0.1), (0, 0, 0.2), None),
        ("Hair_Back", (0.1, 0, 0.15), (0.2, 0, 0.0), "HairRoot"),
    ], Matrix.Translation((0, 0, 1.5)) @ Matrix.Rotation(math.radians(90), 4, "Z"))
    strands = box("Strands", (0.05, -0.1, 1.45), (0.15, 0.1, 1.75), "HairMat")
    inv = rig.matrix_world.inverted()
    for v in strands.data.vertices:
        v.co = inv @ v.co
    weigh(strands, rig, [("Hair_Back", None)])
    strands.matrix_world = rig.matrix_world
    clip = box("Clip", (-0.02, -0.02, 1.7), (0.02, 0.02, 1.74), "Clip")
    world = clip.matrix_world.copy()
    clip.parent = rig
    clip.parent_type = "BONE"
    clip.parent_bone = "HairRoot"
    bpy.context.view_layer.update()
    clip.matrix_world = world
    box("Stand", (2, 2, 0), (2.2, 2.2, 0.2), "Clip")
    bpy.context.view_layer.update()
    made = bounds(["Strands", "Clip"])
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return made


def export_fbx(path):
    for o in bpy.context.view_layer.objects:
        o.select_set(True)
    bpy.ops.export_scene.fbx(filepath=path, use_selection=False, add_leaf_bones=False, bake_anim=False,
                             object_types={"ARMATURE", "MESH"})


def pants(path):
    bpy.ops.wm.read_homefile(use_empty=True)
    bones = [("Hips", (0, 0, 0.95), (0, 0, 1.05), None)]
    for named, wrong, x in (("Right", "Left", -0.1), ("Left", "Right", 0.1)):
        w = wrong[0]
        bones += [
            (f"{named}_leg", (x, 0, 0.95), (x, 0, 0.5), "Hips"),
            (f"{wrong}_knee", (x, 0, 0.5), (x, 0, 0.1), f"{named}_leg"),
            (f"{wrong}_Foot", (x, 0, 0.1), (x, -0.12, 0.02), f"{wrong}_knee"),
            (f"Toe_End.{w}", (x, -0.12, 0.02), (x, -0.2, 0.02), f"{wrong}_Foot"),
        ]
    bones += [
        ("Hip_R", (-0.08, 0.02, 1.0), (-0.1, 0.02, 0.9), "Hips"),
        ("Pocket", (-0.16, 0.0, 0.8), (-0.16, 0.0, 0.7), "Right_leg"),
    ]
    arm = armature("Armature", bones)
    legs = box("Pants", (-0.16, -0.06, 0.2), (0.16, 0.06, 0.95), "Denim")
    groups = {}
    for i, v in enumerate(legs.data.vertices):
        named = "Right" if v.co.x < 0 else "Left"
        wrong = "Left" if named == "Right" else "Right"
        bone = f"{wrong}_knee" if v.co.z < 0.5 else f"{named}_leg"
        groups.setdefault(bone, []).append(i)
    weigh(legs, arm, sorted(groups.items()))
    made = bounds(["Pants"])
    export_fbx(path)
    return made


def tail(path):
    bpy.ops.wm.read_homefile(use_empty=True)
    arm = armature("Armature", [
        ("Hips", (0, 0, 0.95), (0, 0, 1.05), None),
        ("Wolftail.01", (0, 0.1, 0.95), (0, 0.25, 0.9), "Hips"),
        ("Wolftail.02", (0, 0.25, 0.9), (0, 0.4, 0.85), "Wolftail.01"),
    ])
    brush = box("Brush", (-0.03, 0.06, 0.82), (0.03, 0.4, 0.98), "Fur")
    groups = {"Hips": [], "Wolftail.01": [], "Wolftail.02": []}
    for i, v in enumerate(brush.data.vertices):
        groups["Hips" if v.co.y < 0.1 else "Wolftail.02" if v.co.y > 0.3 else "Wolftail.01"].append(i)
    # the box has corners only: its base (y 0.06) on Hips, its tip (y 0.4) on Wolftail.02, one middle vertex
    # moved onto Wolftail.01
    mid = groups["Wolftail.02"].pop()
    groups["Wolftail.01"].append(mid)
    weigh(brush, arm, list(groups.items()))
    made = bounds(["Brush"])
    export_fbx(path)
    return made


def main(args):
    out = args["dir"]
    os.makedirs(out, exist_ok=True)
    paths = {"outfit": os.path.join(out, "outfit.fbx"), "hair": os.path.join(out, "hair.blend"),
             "pants": os.path.join(out, "pants.fbx"), "tail": os.path.join(out, "tail.fbx")}
    made = outfit(paths["outfit"])
    made.update(hair(paths["hair"]))
    made.update(pants(paths["pants"]))
    made.update(tail(paths["tail"]))
    return {"paths": paths, "bounds": made}
