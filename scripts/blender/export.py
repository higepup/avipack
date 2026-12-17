# SPDX-License-Identifier: GPL-2.0-or-later
"""Writes the output model files from a model input (doc/generation.md "blender -> model file").

args: {
  "model": <absolute path>, "kind": "blend" | "fbx" | "gltf" | "glb",
  "armature": <main armature name> | null,      # from derived.json (derive.py's pick)
  "meshes": [<mesh object name>, ...],          # derive.py's pick without the excluded meshes
  "unity": <FBX path> | null,                   # FBX for Unity
  "resonite": <GLB path> | null,                # GLB with the mesh data the Resonite package is built from
  "decimation": {"meshes": {<mesh>: <ratio>}, "clones": [{"name", "source", "ratio"}]},  # see avipack_decimate.py
  "uvDiscard": [{"mesh", "tiles": [{"key", "row", "column"}]}],  # avipack_core::model::uv_discard::plan
  "unityNames": {<object name>: <name in the FBX>},  # avipack_core::unity::model_ids::unity_names
  "additional": [<spec>, ...],                  # additional models (task 043), see avipack_additional.py
  "bakeKeys": [{"mesh", "key", "value"}],        # shape keys mixed into the mesh and removed (task 086)
}

Everything happens in memory on the loaded scene; nothing is ever saved (a .blend is opened by the runner, the
other kinds are imported on an empty scene). Steps:
  0. additional models (avipack_additional.py): imported into the scene with their merged names
  1. pick: the main armature and the listed meshes, made visible and selectable (hidden meshes are exported too)
  2. modifiers: every modifier enabled in the viewport is applied, shape keys kept (same names, order, relative
     keys); the armature modifier of the main armature stays as skinning, disabled modifiers and armature
     modifiers of other armatures are dropped. Done first, in each object's own space. Then the baked shape
     keys (task 086) are mixed into their meshes and removed
  3. normalise: rest pose; every transform (parents, empties, bone parents, scene unit scale) baked into the mesh
     and armature data, so every object sits at the origin with an identity transform, in metres; meshes are
     children of the armature; a mesh held by a bone (bone parent) is skinned to that bone instead. The
     additional models are baked the same way, then bound to the main armature (avipack_additional.bind)
  4. decimation and clones (avipack_decimate.py; clones are added to the exported meshes), then the UV discard
     layer (avipack_uv_discard.py, on the final faces, clones included), on the prepared meshes
  5. write the FBX (Unity, Y up) and the GLB (Resonite, after removing the discard layer), then re-import each on an
     empty scene and report what came back; avipack_core::model::export compares that with derived.json. While the
     FBX is written, the objects in "unityNames" carry their FBX name (Unity needs names unique per class: a mesh
     named like a bone is renamed); the re-import reports them under that name, the Rust side maps them back
Returns {"exported": Contents, "files": [{"target", "path", "size", "reimport": Contents}], "warnings": [...],
         "decimation": [{"mesh", "source", "ratio", "trianglesBefore", "trianglesAfter"}],
         "uvDiscard": [statistics per mesh]}.
"""
import math
import os
import re

import bpy
from mathutils import Matrix

from avipack_additional import bind as bind_additional, binding as additional_binding, load_all
from avipack_scene import import_file, load, ordered_bones, triangles
from avipack_uv_discard import build as build_uv_discard, strip as strip_uv_discard, tile_counts

EPS = 1e-5


def warning(severity, code, subject=None, **args):
    return {"severity": severity, "code": code, "args": {k: str(v) for k, v in args.items()}, "subject": subject}


def mesh_subject(name):
    return {"type": "mesh", "name": name}


# ---------------------------------------------------------------- 1. pick

def pick(args, warnings):
    scene = bpy.context.scene
    objects = bpy.data.objects
    arm = objects.get(args["armature"]) if args.get("armature") else None
    if args.get("armature") and (arm is None or arm.type != "ARMATURE"):
        raise RuntimeError(f"armature {args['armature']!r} is not in the model; read the inputs again")
    meshes = []
    for name in args["meshes"]:
        o = objects.get(name)
        if o is None or o.type != "MESH":
            warnings.append(warning("error", "warn-export-mesh-not-found", mesh_subject(name), mesh=name))
            continue
        meshes.append(o)

    # Our own collection in the scene: the objects are in the view layer even when their own collections are
    # excluded or hidden.
    coll = bpy.data.collections.new("avipack_export")
    scene.collection.children.link(coll)
    for o in ([arm] if arm else []) + meshes:
        if o.name not in coll.objects:
            coll.objects.link(o)
    bpy.context.view_layer.update()
    for o in ([arm] if arm else []) + meshes:
        o.hide_viewport = False
        o.hide_render = False
        o.hide_select = False
        o.hide_set(False)
    # Linked duplicates share data: give every object its own, so baking a transform happens once per object.
    # The copies are named after their objects (the glTF mesh names, and what Resonite shows).
    sources = {o.data for o in meshes}
    for me in sources:
        me.name = "avipack_source"
    for o in meshes:
        o.data = o.data.copy()
        other = bpy.data.meshes.get(o.name)
        if other is not None and other is not o.data:
            other.name = o.name + ".avipack-renamed"
        o.data.name = o.name
    if arm is not None:
        arm.data = arm.data.copy()
    return arm, meshes


# ---------------------------------------------------------------- 3. normalise

def bone_holder(o, arm):
    """The bone of `arm` that holds o (bone parent of o or of one of its ancestors), or None."""
    p = o
    while p.parent is not None:
        if p.parent == arm and p.parent_type == "BONE" and p.parent_bone:
            return p.parent_bone
        p = p.parent
    return None


def deformed_by(o, arm):
    return any(m.type == "ARMATURE" and m.object == arm for m in o.modifiers) or (
        o.parent == arm and o.parent_type == "ARMATURE")


def flip_normals(me):
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(me)
    for f in bm.faces:
        f.normal_flip()
    bm.to_mesh(me)
    bm.free()


SIDE_WORD = re.compile(r"(?:^|[^a-z])(l|left|r|right)(?:[^a-z]|$)")
SIDE_GLUED = re.compile(r"^(left|right)[a-z]|[a-z](left|right)$")


def bone_side(name):
    """+1 for a bone of the character's left (`Hand.L`, `LeftArm`, `arm_left`), -1 for the right, 0 for none."""
    low = name.lower()
    m = SIDE_WORD.search(low)
    word = m.group(1) if m else None
    if word is None:
        g = SIDE_GLUED.search(low)
        word = (g.group(1) or g.group(2)) if g else None
    if word is None and len(name) > 1 and name[-2].islower() and name[-1] in "LR":
        word = name[-1].lower()
    if word in ("l", "left"):
        return 1
    if word in ("r", "right"):
        return -1
    return 0


def faces_backwards(arm, arm_world):
    """The character faces +Y: its left-side bones are at -X on average (facing -Y, the left is at +X). Only when
    both sides have bones and they are clearly apart."""
    left, right = [], []
    for b in arm.data.bones:
        s = bone_side(b.name)
        x = (arm_world @ b.head_local).x
        if s > 0:
            left.append(x)
        elif s < 0:
            right.append(x)
    if not left or not right:
        return False
    gap = sum(left) / len(left) - sum(right) / len(right)
    return gap < -1e-3


def normalise(arm, meshes, warnings, loaded=(), owner=None):
    owner = owner or {}
    xarms = [e["armature"] for e in loaded if e["armature"] is not None]
    scene = bpy.context.scene
    if arm is not None:
        arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    unit = scene.unit_settings.scale_length or 1.0
    to_metres = Matrix.Scale(unit, 4)

    worlds = {o.name: to_metres @ o.matrix_world for o in meshes}
    xworlds = [to_metres @ x.matrix_world for x in xarms]
    arm_world = to_metres @ arm.matrix_world if arm is not None else None
    if arm is not None and faces_backwards(arm, arm_world):
        # Like Resonite's importer, which detects a model facing +Y: turned around the up axis, so it faces -Y
        # (forward in Unity and Resonite)
        turn = Matrix.Rotation(math.pi, 4, "Z")
        worlds = {k: turn @ m for k, m in worlds.items()}
        xworlds = [turn @ m for m in xworlds]
        arm_world = turn @ arm_world
        warnings.append(warning("info", "warn-export-turned-around"))
    bound = {}
    bindings = {o.name: additional_binding(o, owner[o.name]) for o in meshes if o.name in owner}
    for o in meshes:
        if o.name in owner:
            continue
        if arm is not None and not deformed_by(o, arm):
            bone = bone_holder(o, arm)
            if bone is not None:
                bound[o.name] = bone
        if arm is not None and o.parent == arm and o.parent_type == "ARMATURE" and not any(
                m.type == "ARMATURE" and m.object == arm for m in o.modifiers):
            # legacy armature parent: the same deformation as an armature modifier
            o.modifiers.new("Armature", "ARMATURE").object = arm

    for o in ([arm] if arm else []) + xarms + meshes:
        o.animation_data_clear()
        o.constraints.clear()
        o.parent = None
    if arm is not None:
        arm.matrix_world = Matrix.Identity(4)
        arm.data.transform(arm_world)
    for x, m in zip(xarms, xworlds):
        x.matrix_world = Matrix.Identity(4)
        x.data.transform(m)
    for o in meshes:
        m = worlds[o.name]
        o.matrix_world = Matrix.Identity(4)
        o.data.transform(m, shape_keys=True)
        if m.determinant() < 0:
            flip_normals(o.data)
    scene.unit_settings.scale_length = 1.0
    if loaded:
        bind_additional(arm, loaded, bindings)

    for o in meshes:
        bone = bound.get(o.name)
        if bone is not None:
            # Skinned to the bone with full weight, so it follows the bone in Unity and Resonite.
            bones = {b.name for b in arm.data.bones}
            for g in list(o.vertex_groups):
                if g.name in bones:
                    o.vertex_groups.remove(g)
            g = o.vertex_groups.new(name=bone)
            g.add(list(range(len(o.data.vertices))), 1.0, "REPLACE")
            o.modifiers.new("Armature", "ARMATURE").object = arm
            warnings.append(warning("info", "warn-export-bone-parent", mesh_subject(o.name), mesh=o.name, bone=bone))
        if arm is not None:
            o.parent = arm
            o.parent_type = "OBJECT"
            o.matrix_parent_inverse = Matrix.Identity(4)
    bpy.context.view_layer.update()


# ---------------------------------------------------------------- 2. modifiers

def key_coords(o, depsgraph, index, count):
    o.active_shape_key_index = index
    bpy.context.view_layer.update()
    ev = o.evaluated_get(depsgraph)
    me = ev.to_mesh()
    try:
        if len(me.vertices) != count:
            return None
        co = [0.0] * (count * 3)
        me.vertices.foreach_get("co", co)
        return co
    finally:
        ev.to_mesh_clear()


def apply_modifiers(o, arm, warnings):
    kept = None
    for m in list(o.modifiers):
        if m.type == "ARMATURE":
            if arm is not None and m.object == arm and kept is None and m.show_viewport:
                kept = m
                continue
            o.modifiers.remove(m)
        elif not m.show_viewport:
            warnings.append(warning("info", "warn-export-modifier-disabled", mesh_subject(o.name), mesh=o.name,
                                    modifier=m.name))
            o.modifiers.remove(m)
    applied = [m.name for m in o.modifiers if m.type != "ARMATURE"]
    if not applied:
        return
    if kept is not None:
        kept.show_viewport = False
    depsgraph = bpy.context.evaluated_depsgraph_get()
    slots = [s.material for s in o.material_slots]
    key = o.data.shape_keys
    blocks = []
    if key is not None:
        blocks = [{"name": k.name, "relative": k.relative_key.name, "min": k.slider_min, "max": k.slider_max,
                   "value": k.value, "mute": k.mute, "group": k.vertex_group, "interpolation": k.interpolation}
                  for k in key.key_blocks]
        use_relative = key.use_relative

    o.show_only_shape_key = True
    o.active_shape_key_index = 0
    bpy.context.view_layer.update()
    new = bpy.data.meshes.new_from_object(o.evaluated_get(depsgraph), preserve_all_data_layers=True,
                                          depsgraph=depsgraph)
    count = len(new.vertices)
    coords = []
    for i in range(1, len(blocks)):
        co = key_coords(o, depsgraph, i, count)
        if co is None:
            # The modifier makes a different mesh for this key (e.g. Weld, Decimate): the keys can't be kept.
            warnings.append(warning("error", "warn-export-modifier-topology", mesh_subject(o.name), mesh=o.name,
                                    modifiers=", ".join(applied), key=blocks[i]["name"]))
            o.show_only_shape_key = False
            bpy.data.meshes.remove(new)
            for name in applied:
                o.modifiers.remove(o.modifiers[name])
            if kept is not None:
                kept.show_viewport = True
            return
        coords.append(co)
    o.show_only_shape_key = False

    old = o.data
    name = old.name
    for n in applied:
        o.modifiers.remove(o.modifiers[n])
    o.data = new
    bpy.data.meshes.remove(old)
    new.name = name
    # Set slot by slot: clearing the list would also reset the faces' material indices.
    for i, m in enumerate(slots):
        if i < len(new.materials):
            new.materials[i] = m
        else:
            new.materials.append(m)
    for s in o.material_slots:
        s.link = "DATA"
    if blocks:
        for b in blocks:
            o.shape_key_add(name=b["name"], from_mix=False)
        kb = new.shape_keys.key_blocks
        new.shape_keys.use_relative = use_relative
        for b, co in zip(blocks[1:], coords):
            kb[b["name"]].data.foreach_set("co", co)
        for b in blocks:
            k = kb[b["name"]]
            k.relative_key = kb[b["relative"]] if b["relative"] in kb else kb[0]
            k.slider_min, k.slider_max = b["min"], b["max"]
            k.value, k.mute, k.vertex_group, k.interpolation = b["value"], b["mute"], b["group"], b["interpolation"]
        o.active_shape_key_index = 0
    if kept is not None:
        kept.show_viewport = True
    new.update()


def bake_keys(meshes, bakes, warnings):
    """Task 086: each listed key is mixed into the mesh at its value and removed. Everything else moves with it, so
    the other keys keep their offsets: every other key block (the basis too) gets value * (key - its relative key);
    a key relative to the baked one is made relative to that key's own relative key. Keys of a mesh without
    relative keys (absolute shape keys) are not baked (info `warn-export-bake-absolute`)."""
    by_name = {o.name: o for o in meshes}
    for b in bakes:
        o = by_name.get(b["mesh"])
        key = o.data.shape_keys if o is not None and o.type == "MESH" else None
        if key is None or b["key"] not in key.key_blocks:
            continue
        if not key.use_relative:
            warnings.append(warning("info", "warn-export-bake-absolute", mesh_subject(o.name), mesh=o.name,
                                    key=b["key"]))
            continue
        blocks = key.key_blocks
        k = blocks[b["key"]]
        rel = k.relative_key
        if k == key.reference_key:
            continue
        n = len(k.data) * 3
        co, rco = [0.0] * n, [0.0] * n
        k.data.foreach_get("co", co)
        rel.data.foreach_get("co", rco)
        delta = [c - r for c, r in zip(co, rco)]
        value = float(b["value"])
        for other in blocks:
            if other == k:
                continue
            oco = [0.0] * n
            other.data.foreach_get("co", oco)
            # a key relative to the baked one: its shape is the same offset from the baked key's relative key
            back = 1.0 if other.relative_key == k else 0.0
            other.data.foreach_set("co", [c + (value - back) * d for c, d in zip(oco, delta)])
            if back:
                other.relative_key = rel
        o.shape_key_remove(k)
        # the mesh's own vertices follow the basis
        basis = [0.0] * n
        key.reference_key.data.foreach_get("co", basis)
        o.data.vertices.foreach_set("co", basis)
        o.data.update()


# ---------------------------------------------------------------- 4. later steps

def decimate(arm, meshes, args, warnings):
    """Per-mesh decimation and decimated clones, shape keys kept (avipack_decimate.py). Clones are appended to
    `meshes`; returns the triangle counts before / after."""
    from avipack_decimate import decimate as run
    return run(meshes, args.get("decimation"))


def uv_discard(arm, meshes, args, warnings):
    """Task 008: the UVDiscard layer for Poiyomi UV tile discard (Unity FBX only), see avipack_uv_discard.py.
    After decimation, so the faces are the final ones. Returns the statistics per mesh."""
    return build_uv_discard(meshes, args.get("uvDiscard") or [])


# ---------------------------------------------------------------- 5. write and check

def moved_vertices(key, ref, in_faces):
    """How many vertices the key moves (against its mesh's reference key): all of them, and those of faces
    (`in_faces`: per vertex, used by a face). glTF only writes the vertices of faces."""
    n = len(ref.data)
    a, b = [0.0] * (n * 3), [0.0] * (n * 3)
    key.data.foreach_get("co", a)
    ref.data.foreach_get("co", b)
    moved = [i for i in range(n) if any(abs(a[3 * i + j] - b[3 * i + j]) > EPS for j in range(3))]
    return len(moved), sum(1 for i in moved if in_faces[i])


def weighted_bones(o, bone_names):
    """The bones (vertex groups named like a bone) that weigh at least one vertex of o, sorted."""
    groups = {g.index: g.name for g in o.vertex_groups if g.name in bone_names}
    used = set()
    if groups:
        for v in o.data.vertices:
            for e in v.groups:
                if e.weight > 0 and e.group in groups:
                    used.add(groups[e.group])
    return sorted(used)


def submeshes(o):
    """The submeshes Unity makes of o's FBX, as slot indices: Unity orders them by the first face that uses each
    material, not by slot, and makes none for a material without faces. Like Blender's FBX exporter, slots with the
    same material are one (its first slot), and faces of an empty or missing slot go to the first material."""
    import numpy as np
    materials = [s.material for s in o.material_slots]
    first = {}
    for i, m in enumerate(materials):
        if m is not None:
            first.setdefault(m, i)
    if not first or not o.data.polygons:
        return []
    default = min(first.values())
    to = np.array([first.get(m, default) for m in materials], dtype=np.int64)
    index = np.empty(len(o.data.polygons), dtype=np.int64)
    o.data.polygons.foreach_get("material_index", index)
    index[(index < 0) | (index >= len(to))] = default
    used, at = np.unique(to[index], return_index=True)
    return [int(i) for i in used[np.argsort(at)]]


def contents(objects=None, material_names=None):
    """The meshes and the armature among `objects` (default: the scene's), for the report and the re-import
    check. `material_names` maps a material's name to the one reported (see glb_material_names)."""
    material_names = material_names or {}
    meshes, arm, identity = [], None, True
    objects = list(bpy.context.scene.objects if objects is None else objects)
    bone_names = {b.name for o in objects if o.type == "ARMATURE" for b in o.data.bones}
    for o in objects:
        if o.type not in ("MESH", "ARMATURE"):
            continue
        if any(c.name == "glTF_not_exported" for c in o.users_collection):
            continue
        mw = o.matrix_world
        if any(abs(mw[i][j] - (1.0 if i == j else 0.0)) > EPS for i in range(4) for j in range(4)):
            identity = False
        if o.type == "ARMATURE":
            bones = ordered_bones(o)
            arm = {"name": o.name, "bones": [
                {"name": b.name, "parent": b.parent.name if b.parent else None,
                 "head": [round(float(c), 6) for c in (mw @ b.head_local)]}
                for b in bones],
                # rest pose for Unity's humanoid skeleton (unity::meta::rest_pose): the object's world matrix and
                # each bone's armature-space rest matrix, rows of 4
                "object": [[float(c) for c in row] for row in mw],
                "rest": [{"name": b.name, "matrix": [[float(c) for c in row] for row in b.matrix_local]}
                         for b in bones]}
            continue
        me = o.data
        lo, hi = [float("inf")] * 3, [float("-inf")] * 3
        for v in me.vertices:
            p = mw @ v.co
            for i in range(3):
                lo[i] = min(lo[i], p[i])
                hi[i] = max(hi[i], p[i])
        if not me.vertices:
            lo, hi = [0.0] * 3, [0.0] * 3
        keys, moved, moved_in_faces = [], [], []
        if me.shape_keys is not None:
            ref = me.shape_keys.reference_key
            in_faces = [False] * len(me.vertices)
            for p in me.polygons:
                for v in p.vertices:
                    in_faces[v] = True
            for k in me.shape_keys.key_blocks:
                if k != ref:
                    keys.append(k.name)
                    total, of_faces = moved_vertices(k, ref, in_faces)
                    moved.append(total)
                    moved_in_faces.append(of_faces)
        meshes.append({
            "name": o.name,
            "materialSlots": [material_names.get(s.material.name, s.material.name) if s.material else None
                              for s in o.material_slots],
            "submeshes": submeshes(o),
            "shapeKeys": keys,
            "movedVertices": moved,
            "movedFaceVertices": moved_in_faces,
            "uvLayers": [l.name for l in me.uv_layers],
            "vertices": len(me.vertices),
            "triangles": triangles(me),
            "bounds": [[round(c, 6) for c in lo], [round(c, 6) for c in hi]],
            "skinned": any(m.type == "ARMATURE" for m in o.modifiers),
            "discardTiles": tile_counts(me),
            "weightedBones": weighted_bones(o, bone_names),
        })
    return {"meshes": meshes, "armature": arm, "transformsApplied": identity}


def select(arm, meshes):
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    for o in ([arm] if arm else []) + meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = arm if arm is not None else (meshes[0] if meshes else None)


def write_fbx(path):
    bpy.ops.export_scene.fbx(
        filepath=path, check_existing=False, use_selection=True, object_types={"ARMATURE", "MESH"},
        # units and axes: metres, Unity's Y up / -Z forward, scale applied so Unity imports at scale 1
        global_scale=1.0, apply_unit_scale=True, apply_scale_options="FBX_SCALE_ALL",
        axis_forward="-Z", axis_up="Y", bake_space_transform=False,
        # geometry: modifiers are already applied (armature skinning stays a deformer)
        use_mesh_modifiers=False, mesh_smooth_type="FACE", use_triangles=False, use_tspace=False,
        use_custom_props=False,
        # rig: every bone (PhysBones may use non-deform bones), no leaf bones
        add_leaf_bones=False, primary_bone_axis="Y", secondary_bone_axis="X", use_armature_deform_only=False,
        armature_nodetype="NULL",
        bake_anim=False, path_mode="STRIP", embed_textures=False)


def rename(objects, names):
    """Gives each object (and a mesh object's data) its name from `names`; returns the names to undo it with.
    An object outside the export that holds a wanted name is renamed out of the way first (in memory only)."""
    undo = {}
    for o in objects:
        new = names.get(o.name)
        if not new or new == o.name:
            continue
        other = bpy.data.objects.get(new)
        if other is not None and other is not o:
            other.name = new + ".avipack-renamed"
        undo[new] = o.name
        o.name = new
        if o.type == "MESH":
            o.data.name = new
    return undo


def render_colors(meshes):
    """The glTF exporter writes a mesh's render colour attribute as COLOR_0: a mesh with colour attributes but no
    render one uses its active one (in memory only)."""
    for o in meshes:
        ca = o.data.color_attributes
        if len(ca) and ca.render_color_index == -1:
            ca.render_color_index = ca.active_color_index if ca.active_color_index != -1 else 0


def write_glb(path):
    bpy.ops.export_scene.gltf(
        filepath=path, check_existing=False, export_format="GLB", use_selection=True, export_apply=False,
        export_yup=True, export_texcoords=True, export_normals=True, export_tangents=False,
        # vertex colours: the render colour attribute as COLOR_0 (linear) whether or not a material uses it
        export_vertex_color="ACTIVE", export_all_vertex_colors=False,
        export_active_vertex_color_when_no_material=True,
        export_materials="EXPORT", export_image_format="NONE",
        export_skins=True, export_def_bones=False, export_morph=True, export_morph_normal=True,
        export_morph_tangent=False, export_animations=False, export_cameras=False, export_lights=False,
        export_extras=False)


def glb_material_names(path):
    """Blender's glTF importer makes a second Blender material ("Skin.001") for a glTF material that a primitive
    with vertex colours uses: the imported materials -> the GLB's own material names."""
    import json
    import struct
    with open(path, "rb") as f:
        f.seek(12)
        length, _ = struct.unpack("<II", f.read(8))
        doc = json.loads(f.read(length))
    names = {m.get("name") for m in doc.get("materials", [])}
    out = {}
    for m in bpy.data.materials:
        base = re.sub(r"\.\d{3}$", "", m.name)
        if m.name not in names and base in names:
            out[m.name] = base
    return out


def reimport(path, kind):
    bpy.ops.wm.read_homefile(use_empty=True)
    import_file(path, kind)
    return contents(material_names=glb_material_names(path) if kind == "glb" else None)


def main(args):
    load(args["model"], args["kind"])
    warnings = []
    if bpy.context.view_layer.objects.active is not None and bpy.context.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")

    loaded, owner = load_all(args.get("additional") or [])
    arm, meshes = pick(args, warnings)
    # Modifiers first: they work in the object's own space (a Mirror mirrors at the object's origin). A mesh of an
    # additional model keeps its own armature's modifier until it is bound.
    for o in meshes:
        apply_modifiers(o, owner[o.name]["armature"] if o.name in owner else arm, warnings)
    # Baked keys before normalising: the basis changes, and the bind pose is taken from it.
    bake_keys(meshes, args.get("bakeKeys") or [], warnings)
    normalise(arm, meshes, warnings, loaded, owner)
    decimation = decimate(arm, meshes, args, warnings)
    discard = uv_discard(arm, meshes, args, warnings)
    exported = contents(([arm] if arm else []) + meshes)

    files = []
    writers = [("unity", write_fbx, "fbx"), ("resonite", write_glb, "glb")]
    for target, write, _ in writers:
        path = args.get(target)
        if path:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            if target == "resonite":
                strip_uv_discard(meshes, discard)
                render_colors(meshes)
            select(arm, meshes)
            undo = rename(([arm] if arm else []) + meshes, args.get("unityNames") or {}) if target == "unity" else {}
            write(path)
            rename(([arm] if arm else []) + meshes, undo)
            files.append({"target": target, "path": path, "size": os.path.getsize(path)})
    for f, (_, _, kind) in zip(files, [w for w in writers if args.get(w[0])]):
        f["reimport"] = reimport(f["path"], kind)
    return {"exported": exported, "files": files, "warnings": warnings, "decimation": decimation,
            "uvDiscard": discard}
