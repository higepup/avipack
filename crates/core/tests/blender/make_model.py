# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds a small avatar scene and writes it as .blend, FBX, glTF and GLB (crates/core/tests/model.rs).

args: {"dir": <output folder>}
Scene:
  Armature "Armature" (Hips > Spine > Head), the main one; "Other" armature with no meshes
  "Body"   deformed by Armature, 2 UV layers, shape keys: "---- Face ----", "smile" (moves), "flat" (moves nothing),
           "Shirt_off"; materials Skin (culled, opaque) and Cloth (double-sided, blended)
  "Hat"    parented to the Head bone, not deformed; material Skin; mirrored (scale -1) and shaded smooth
  "Hidden" deformed by Armature, hidden; shaded smooth with the edges of its top face sharp
  "Prop"   unrelated mesh; "WGT_head" bone custom shape; a camera and a light
With "static": true only static.blend: one mesh "Prop" without material, a camera, no armature.
"""
import os

import bpy


def mesh_object(name, size, location):
    bpy.ops.mesh.primitive_cube_add(size=size, location=location)
    o = bpy.context.active_object
    o.name = name
    o.data.name = name
    return o


def material(name, culled, blended):
    m = bpy.data.materials.new(name)
    m.use_backface_culling = culled
    m.surface_render_method = "BLENDED" if blended else "DITHERED"
    return m


def deform(o, arm, bone):
    g = o.vertex_groups.new(name=bone)
    g.add(list(range(len(o.data.vertices))), 1.0, "REPLACE")
    mod = o.modifiers.new("Armature", "ARMATURE")
    mod.object = arm
    o.parent = arm


def main(args):
    out = args["dir"]
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene
    if args.get("static"):
        # No armature: a prop with one unnamed-material-less mesh and a camera.
        mesh_object("Prop", 1.0, (0, 0, 0))
        bpy.ops.object.camera_add(location=(0, -5, 1))
        path = os.path.join(out, "static.blend")
        bpy.ops.wm.save_as_mainfile(filepath=path)
        return {"blend": path}

    arm_data = bpy.data.armatures.new("Armature")
    arm = bpy.data.objects.new("Armature", arm_data)
    scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    hips = arm_data.edit_bones.new("Hips"); hips.head = (0, 0, 1.0); hips.tail = (0, 0, 1.1)
    spine = arm_data.edit_bones.new("Spine"); spine.head = (0, 0, 1.1); spine.tail = (0, 0, 1.4); spine.parent = hips
    head = arm_data.edit_bones.new("Head"); head.head = (0, 0, 1.5); head.tail = (0, 0, 1.7); head.parent = spine
    bpy.ops.object.mode_set(mode="OBJECT")

    other = bpy.data.objects.new("Other", bpy.data.armatures.new("Other"))
    scene.collection.objects.link(other)
    bpy.context.view_layer.objects.active = other
    bpy.ops.object.mode_set(mode="EDIT")
    b = other.data.edit_bones.new("Root"); b.head = (2, 0, 0); b.tail = (2, 0, 0.5)
    bpy.ops.object.mode_set(mode="OBJECT")

    skin = material("Skin", True, False)
    cloth = material("Cloth", False, True)

    body = mesh_object("Body", 0.5, (0, 0, 1.2))
    body.data.materials.append(skin)
    body.data.materials.append(cloth)
    for i, p in enumerate(body.data.polygons):
        p.material_index = i % 2
    body.data.uv_layers.new(name="UVSecond")
    body.shape_key_add(name="Basis", from_mix=False)
    body.shape_key_add(name="---- Face ----", from_mix=False)
    smile = body.shape_key_add(name="smile", from_mix=False)
    smile.data[0].co.z += 0.1
    body.shape_key_add(name="flat", from_mix=False)
    shirt = body.shape_key_add(name="Shirt_off", from_mix=False)
    shirt.data[1].co.x -= 0.05
    deform(body, arm, "Spine")

    hat = mesh_object("Hat", 0.2, (0, 0, 1.8))
    hat.data.materials.append(skin)
    hat.parent = arm
    hat.parent_type = "BONE"
    hat.parent_bone = "Head"
    hat.scale.x = -1.0
    hat.data.shade_smooth()

    hidden = mesh_object("Hidden", 0.3, (0, 0, 1.0))
    hidden.data.materials.append(cloth)
    hidden.data.shade_smooth()
    for e in hidden.data.edges:
        e.use_edge_sharp = all(hidden.data.vertices[v].co.z > 0 for v in e.vertices)
    deform(hidden, arm, "Hips")
    hidden.hide_set(True)
    hidden.hide_render = True

    mesh_object("Prop", 0.3, (3, 0, 0))
    wgt = mesh_object("WGT_head", 0.1, (0, 0, 0))
    arm.pose.bones["Head"].custom_shape = wgt

    bpy.ops.object.camera_add(location=(0, -5, 1))
    bpy.ops.object.light_add(type="POINT", location=(0, 0, 3))

    paths = {k: os.path.join(out, "avatar." + k) for k in ("blend", "fbx", "gltf", "glb")}
    bpy.ops.wm.save_as_mainfile(filepath=paths["blend"])
    # FBX/glTF: the export is a different file of the same scene.
    hidden.hide_set(False)
    bpy.ops.export_scene.fbx(filepath=paths["fbx"], use_selection=False, add_leaf_bones=False)
    bpy.ops.export_scene.gltf(filepath=paths["gltf"], export_format="GLTF_SEPARATE")
    bpy.ops.export_scene.gltf(filepath=paths["glb"], export_format="GLB")
    return paths
