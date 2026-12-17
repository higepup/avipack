# SPDX-License-Identifier: GPL-2.0-or-later
"""Test-only: builds an avatar with transforms everywhere and modifiers, for the export tests
(crates/core/tests/blender_export.rs). Writes rigged.blend, rigged.fbx, rigged.gltf (+ .bin), rigged.glb and
units.blend (rigged.blend with a scene unit scale of 0.01).

args: {"dir": <output folder>, "topology": true -> only weld.blend, see topology(); "backwards": true -> only
backwards.blend, see backwards()}
Scene (nothing at the origin, nothing at scale 1):
  Armature "Armature" at (1, 2, 0), rotated 90 deg about Z, scale 2: Hips > Spine > Head
  "Body"     deformed by Armature, rotated and scaled; a Mirror modifier (X) before the armature modifier, a
             disabled Subdivision; shape keys "---- Face ----", "smile", "flat" (moves nothing), "Shirt_off";
             2 UV layers; materials Skin, Cloth (the first face uses Cloth)
  "Hat"      parented to the Head bone, not deformed; a float colour attribute "Col" (point domain, linear
             (0.8, 0.02, 0.02, 1)), active and render, that its material does not use
  "Hidden"   deformed, hidden
  "Belt"     child of the empty "Group" (scaled), which is a child of Armature; "Twin" shares Belt's mesh data
  "Excluded" deformed (the test excludes it in the config)
  "Prop"     unrelated
The FBX / glTF files are written without the Mirror modifier (those formats have no modifiers).
Returns the paths and, per kind, the world-space bounds (rest pose, as Blender reads the file) every exported mesh
must keep.
"""
import math
import os

import bpy
from mathutils import Matrix, Vector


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


def keep_parent(o, parent):
    o.parent = parent
    o.matrix_parent_inverse = parent.matrix_world.inverted()


def deform(o, arm, bone):
    g = o.vertex_groups.new(name=bone)
    g.add(list(range(len(o.data.vertices))), 1.0, "REPLACE")
    o.modifiers.new("Armature", "ARMATURE").object = arm
    keep_parent(o, arm)


def bounds(names):
    """World-space bounds of the evaluated meshes (basis shape) in the rest pose."""
    bpy.data.objects["Armature"].data.pose_position = "REST"
    for n in names:
        o = bpy.data.objects[n]
        if o.data.shape_keys is not None:
            # the basis shape (the importers may set key values)
            o.show_only_shape_key = True
            o.active_shape_key_index = 0
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    out = {}
    for n in names:
        o = bpy.data.objects[n]
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        pts = [o.matrix_world @ v.co for v in me.vertices]
        out[n] = [[min(p[i] for p in pts) for i in range(3)], [max(p[i] for p in pts) for i in range(3)]]
        ev.to_mesh_clear()
    for n in names:
        bpy.data.objects[n].show_only_shape_key = False
    bpy.data.objects["Armature"].data.pose_position = "POSE"
    return out


def topology(out):
    """weld.blend: no armature, one mesh "Blob" with a Weld modifier and a shape key "pinch" that moves a vertex
    onto another, so the Weld merges vertices for that key only."""
    blob = mesh_object("Blob", 1.0, (0, 0, 0))
    blob.shape_key_add(name="Basis", from_mix=False)
    pinch = blob.shape_key_add(name="pinch", from_mix=False)
    pinch.data[1].co = pinch.data[0].co.copy()
    weld = blob.modifiers.new("Weld", "WELD")
    weld.merge_threshold = 0.01
    path = os.path.join(out, "weld.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"paths": {"blend": path}}


def backwards(out):
    """backwards.blend: a character facing +Y (its left hand at -X), Hips > Hand.L / Hand.R, and a mesh "Body"
    deformed by Hips, off-centre towards the left hand (-X)."""
    arm = bpy.data.objects.new("Armature", bpy.data.armatures.new("Armature"))
    bpy.context.scene.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones
    hips = eb.new("Hips"); hips.head = (0, 0, 1); hips.tail = (0, 0, 1.1)
    for name, x in (("Hand.L", -0.6), ("Hand.R", 0.6)):
        b = eb.new(name); b.head = (x, 0, 1.4); b.tail = (x * 1.2, 0, 1.4); b.parent = hips
    bpy.ops.object.mode_set(mode="OBJECT")
    body = mesh_object("Body", 0.2, (-0.5, 0.1, 1.0))
    deform(body, arm, "Hips")
    path = os.path.join(out, "backwards.blend")
    bpy.ops.wm.save_as_mainfile(filepath=path)
    return {"paths": {"blend": path}}


def main(args):
    out = args["dir"]
    bpy.ops.wm.read_homefile(use_empty=True)
    scene = bpy.context.scene
    if args.get("topology"):
        return topology(out)
    if args.get("backwards"):
        return backwards(out)

    arm = bpy.data.objects.new("Armature", bpy.data.armatures.new("Armature"))
    scene.collection.objects.link(arm)
    arm.location = (1, 2, 0)
    arm.rotation_euler = (0, 0, math.radians(90))
    arm.scale = (2, 2, 2)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones
    hips = eb.new("Hips"); hips.head = (0, 0, 0.5); hips.tail = (0, 0, 0.55)
    spine = eb.new("Spine"); spine.head = (0, 0, 0.55); spine.tail = (0, 0, 0.7); spine.parent = hips
    head = eb.new("Head"); head.head = (0, 0, 0.75); head.tail = (0, 0, 0.85); head.parent = spine
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()

    skin = material("Skin", True, False)
    cloth = material("Cloth", False, True)

    body = mesh_object("Body", 0.4, (1.2, 2.1, 1.2))
    body.data.transform(Matrix.Translation((0.3, 0, 0)))  # one half; the Mirror modifier makes the other
    body.rotation_euler = (0, 0, math.radians(30))
    body.scale = (1.5, 1.5, 1.5)
    body.data.materials.append(skin)
    body.data.materials.append(cloth)
    for i, p in enumerate(body.data.polygons):
        p.material_index = (i + 1) % 2  # Cloth is used first
    body.data.uv_layers.new(name="UVSecond")
    body.shape_key_add(name="Basis", from_mix=False)
    body.shape_key_add(name="---- Face ----", from_mix=False)
    smile = body.shape_key_add(name="smile", from_mix=False)
    smile.data[0].co.z += 0.1
    body.shape_key_add(name="flat", from_mix=False)
    shirt = body.shape_key_add(name="Shirt_off", from_mix=False)
    shirt.data[1].co.x -= 0.05
    mirror = body.modifiers.new("Mirror", "MIRROR")
    mirror.use_axis[0] = True
    mirror.use_clip = False
    mirror.use_mirror_merge = False
    sub = body.modifiers.new("Subdivision", "SUBSURF")
    sub.show_viewport = False
    bpy.context.view_layer.update()
    deform(body, arm, "Spine")

    hat = mesh_object("Hat", 0.2, (1, 2, 1.8))
    hat.data.materials.append(skin)
    col = hat.data.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for d in col.data:
        d.color = (0.8, 0.02, 0.02, 1.0)
    hat.data.color_attributes.active_color = col
    hat.data.color_attributes.render_color_index = hat.data.color_attributes.find("Col")
    bpy.context.view_layer.update()
    world = hat.matrix_world.copy()
    hat.parent = arm
    hat.parent_type = "BONE"
    hat.parent_bone = "Head"
    bpy.context.view_layer.update()
    hat.matrix_world = world

    hidden = mesh_object("Hidden", 0.3, (1, 2, 1.0))
    hidden.data.materials.append(cloth)
    deform(hidden, arm, "Hips")
    hidden.hide_set(True)
    hidden.hide_render = True

    group = bpy.data.objects.new("Group", None)
    scene.collection.objects.link(group)
    group.location = (0.5, 2, 1)
    group.scale = (0.5, 0.5, 0.5)
    bpy.context.view_layer.update()
    keep_parent(group, arm)
    belt = mesh_object("Belt", 0.4, (0.5, 2, 1))
    belt.data.materials.append(cloth)
    bpy.context.view_layer.update()
    keep_parent(belt, group)
    twin = bpy.data.objects.new("Twin", belt.data)
    scene.collection.objects.link(twin)
    twin.location = (1.5, 2, 1)
    bpy.context.view_layer.update()
    keep_parent(twin, arm)

    excluded = mesh_object("Excluded", 0.3, (1, 2, 0.5))
    excluded.data.materials.append(skin)
    deform(excluded, arm, "Hips")

    mesh_object("Prop", 0.3, (4, 0, 0))
    bpy.context.view_layer.update()

    names = ["Body", "Hat", "Hidden", "Belt", "Twin"]
    paths = {k: os.path.join(out, "rigged." + k) for k in ("blend", "fbx", "gltf", "glb")}
    expected = {"blend": bounds(names)}
    bpy.ops.wm.save_as_mainfile(filepath=paths["blend"])
    # The same scene with 1 unit = 1 cm: the export must come out 100 times smaller (in metres).
    paths["units"] = os.path.join(out, "units.blend")
    scene.unit_settings.scale_length = 0.01
    bpy.ops.wm.save_as_mainfile(filepath=paths["units"], copy=True)
    scene.unit_settings.scale_length = 1.0
    expected["units"] = {n: [[c * 0.01 for c in v] for v in b] for n, b in expected["blend"].items()}

    body.modifiers.remove(body.modifiers["Mirror"])
    body.modifiers.remove(body.modifiers["Subdivision"])
    hidden.hide_set(False)
    bpy.ops.export_scene.fbx(filepath=paths["fbx"], use_selection=False, add_leaf_bones=False)
    bpy.ops.export_scene.gltf(filepath=paths["gltf"], export_format="GLTF_SEPARATE")
    bpy.ops.export_scene.gltf(filepath=paths["glb"], export_format="GLB")
    # What Blender reads from those files (the glTF round trip moves the bone-parented Hat by the bone's length).
    for k in ("fbx", "gltf", "glb"):
        bpy.ops.wm.read_homefile(use_empty=True)
        if k == "fbx":
            bpy.ops.import_scene.fbx(filepath=paths[k])
        else:
            bpy.ops.import_scene.gltf(filepath=paths[k])
        expected[k] = bounds(names)
    return {"paths": paths, "bounds": expected}
