# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds collections.blend for the collection tests (crates/core/tests/blender_collections.rs, task 071).

args: {"dir": <output folder>}
Scene collections (each object's material is named after it):
  scene collection: "Root"      parented to Armature, not deformed (always read)
  Avatar:           "Armature"  Hips > Spine > Head; "Body" deformed by it; "Cape" deformed by Armature2
    Outfit:         "Shirt"     deformed by Armature
      Old outfit:   "OldShirt"  deformed by Armature
  Refs (excluded in the view layer): "RefBody" deformed by Armature
  Spare rig:        "Armature2" one bone
Returns {"blend": <path>}.
"""
import os

import bpy


def mesh_object(name, size, location, coll):
    me = bpy.data.meshes.new(name)
    import bmesh
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=size)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    o.location = location
    coll.objects.link(o)
    me.materials.append(bpy.data.materials.new(name))
    return o


def armature(name, bones, coll):
    data = bpy.data.armatures.new(name)
    o = bpy.data.objects.new(name, data)
    coll.objects.link(o)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.mode_set(mode="EDIT")
    parent = None
    for i, b in enumerate(bones):
        eb = data.edit_bones.new(b)
        eb.head = (0, 0, i * 0.5)
        eb.tail = (0, 0, i * 0.5 + 0.4)
        eb.parent = parent
        parent = eb
    bpy.ops.object.mode_set(mode="OBJECT")
    return o


def deform(o, arm, bone):
    g = o.vertex_groups.new(name=bone)
    g.add(list(range(len(o.data.vertices))), 1.0, "REPLACE")
    o.modifiers.new("Armature", "ARMATURE").object = arm
    o.parent = arm


def collection(name, parent):
    c = bpy.data.collections.new(name)
    parent.children.link(c)
    return c


def main(args):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    master = scene.collection
    avatar = collection("Avatar", master)
    outfit = collection("Outfit", avatar)
    old = collection("Old outfit", outfit)
    refs = collection("Refs", master)
    spare = collection("Spare rig", master)

    arm = armature("Armature", ["Hips", "Spine", "Head"], avatar)
    arm2 = armature("Armature2", ["Bone"], spare)
    deform(mesh_object("Body", 0.6, (0, 0, 0.5), avatar), arm, "Spine")
    deform(mesh_object("Cape", 0.2, (0, 0.5, 1), avatar), arm2, "Bone")
    deform(mesh_object("Shirt", 0.7, (0, 0, 0.6), outfit), arm, "Spine")
    deform(mesh_object("OldShirt", 0.75, (0, 0, 0.6), old), arm, "Spine")
    deform(mesh_object("RefBody", 0.6, (2, 0, 0.5), refs), arm, "Spine")
    root = mesh_object("Root", 0.1, (0, 0, 0), master)
    root.parent = arm

    bpy.context.view_layer.layer_collection.children["Refs"].exclude = True
    path = os.path.join(args["dir"], "collections.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"blend": path}
