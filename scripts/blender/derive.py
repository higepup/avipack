# SPDX-License-Identifier: GPL-2.0-or-later
"""Reads a model input and returns the "model" part of derived.json (doc/generation.md, doc/app_control.md).

args: {"model": <absolute path>, "kind": "blend" | "fbx" | "gltf" | "glb", "preview": <absolute path> (optional)}

A .blend is opened by the runner (on the command line); FBX / glTF / GLB are imported here on an empty scene.
Nothing is ever saved. Returns {"model": ModelData, "warnings": [Warning, ...], "scene": <scene read>} in the shape of the Rust types
(avipack_core::derived), camelCase.

Picked for export: the main armature (the one deforming the most vertices, then the one with the most humanoid
bone names) and every mesh deformed by it or parented to it (directly or through other objects), hidden ones
included. Everything else is listed in skippedObjects with a reason.
"""
import re

import bpy
from mathutils import Matrix

import avipack_wireframe
from avipack_scene import load, ordered_bones, triangles

EPS = 1e-6
HELPER_COLLECTIONS = {"glTF_not_exported"}
SEPARATOR = re.compile(r"^\s*[-=]{3,}")
HUMANOID_WORDS = ("hips", "pelvis", "spine", "chest", "neck", "head", "shoulder", "upperarm", "upper_arm",
                  "lowerarm", "forearm", "hand", "upperleg", "thigh", "lowerleg", "calf", "shin", "knee",
                  "foot", "toe")


def warning(severity, code, subject=None, **args):
    return {"severity": severity, "code": code, "args": {k: str(v) for k, v in args.items()}, "subject": subject}


def is_hidden(o):
    try:
        visible = o.visible_get()
    except Exception:
        visible = False
    return o.hide_viewport or o.hide_render or not visible


def deforming_armatures(o):
    """Armatures that deform mesh o: armature modifiers, and the legacy armature parent type."""
    out = []
    for m in o.modifiers:
        if m.type == "ARMATURE" and m.object is not None and m.object.type == "ARMATURE":
            out.append(m.object)
    if o.parent is not None and o.parent.type == "ARMATURE" and o.parent_type == "ARMATURE":
        out.append(o.parent)
    return out


def ancestors(o):
    p = o.parent
    while p is not None:
        yield p
        p = p.parent


def humanoid_score(arm):
    score = 0
    for b in arm.data.bones:
        n = re.sub(r"[^a-z_]", "", b.name.lower())
        if any(w in n for w in HUMANOID_WORDS):
            score += 1
    return score


def moves_vertices(key, ref):
    n = len(ref.data)
    if n == 0:
        return False
    try:
        import numpy as np
        a = np.empty(n * 3, dtype=np.float32)
        b = np.empty(n * 3, dtype=np.float32)
        key.data.foreach_get("co", a)
        ref.data.foreach_get("co", b)
        return bool(np.any(np.abs(a - b) > EPS))
    except ImportError:
        return any((x.co - y.co).length > EPS for x, y in zip(key.data, ref.data))


def shape_keys(me):
    if me.shape_keys is None:
        return []
    blocks = me.shape_keys.key_blocks
    if len(blocks) == 0:
        return []
    ref = me.shape_keys.reference_key
    section = None
    out = []
    for k in blocks:
        if k == ref:
            continue
        separator = bool(SEPARATOR.match(k.name))
        if separator:
            section = k.name.strip(" -=") or None
        out.append({"name": k.name, "separator": separator, "section": section,
                    "movesVertices": moves_vertices(k, ref)})
    return out


def render_method(m):
    method = getattr(m, "surface_render_method", None)
    if method is None:
        method = getattr(m, "blend_method", "")
    return {"DITHERED": "dithered", "BLENDED": "blended", "OPAQUE": "opaque", "CLIP": "clip",
            "HASHED": "hashed", "BLEND": "blend"}.get(str(method), "unknown")


def main(args):
    path, kind = args["model"], args["kind"]
    load(path, kind)
    scene = bpy.context.scene
    warnings = []
    if kind == "blend" and len(bpy.data.scenes) > 1:
        warnings.append(warning("info", "warn-blender-several-scenes", scene=scene.name,
                                count=len(bpy.data.scenes)))

    objects = list(scene.objects)
    if kind == "fbx":
        # Blender's FBX importer links an armature's meshes from a Python set (io_scene_fbx, collect_armature_meshes),
        # so their order follows memory addresses and changes between runs. By name, every run reads the same order.
        objects.sort(key=lambda o: o.name)
    helpers = set()
    for o in objects:
        if any(c.name in HELPER_COLLECTIONS for c in o.users_collection):
            helpers.add(o.name)
        if o.type == "ARMATURE" and o.pose is not None:
            for pb in o.pose.bones:
                if pb.custom_shape is not None:
                    helpers.add(pb.custom_shape.name)

    meshes = [o for o in objects if o.type == "MESH" and o.name not in helpers]
    armatures = [o for o in objects if o.type == "ARMATURE" and o.name not in helpers]

    deformed = {a.name: 0 for a in armatures}
    for o in meshes:
        for a in deforming_armatures(o):
            if a.name in deformed:
                deformed[a.name] += len(o.data.vertices)
    main_arm = None
    if armatures:
        main_arm = max(armatures, key=lambda a: (deformed[a.name], humanoid_score(a), -armatures.index(a)))
        if len(armatures) > 1:
            warnings.append(warning("info", "warn-blender-several-armatures", armature=main_arm.name,
                                    count=len(armatures)))
    else:
        warnings.append(warning("warning", "warn-blender-no-armature"))

    def picked(o):
        if main_arm is None:
            return True
        if any(a == main_arm for a in deforming_armatures(o)):
            return True
        return any(p == main_arm for p in ancestors(o))

    out_meshes, materials, skipped, picked_objects = [], {}, [], []
    for o in objects:
        if o.name in helpers:
            skipped.append({"name": o.name, "reason": "helper"})
        elif o.type == "ARMATURE":
            if o != main_arm:
                skipped.append({"name": o.name, "reason": "otherArmature"})
        elif o.type != "MESH":
            skipped.append({"name": o.name, "reason": "notExportable"})
        elif not picked(o):
            skipped.append({"name": o.name, "reason": "unrelatedMesh"})
        else:
            me = o.data
            slots = [s.material.name if s.material else None for s in o.material_slots]
            picked_objects.append(o)
            out_meshes.append({
                "name": o.name,
                "parent": o.parent.name if o.parent else None,
                "hidden": is_hidden(o),
                "materialSlots": slots,
                "shapeKeys": shape_keys(me),
                "uvLayers": [l.name for l in me.uv_layers],
                "vertices": len(me.vertices),
                "triangles": triangles(me),
            })
            if not slots or all(s is None for s in slots):
                warnings.append(warning("warning", "warn-blender-mesh-no-material", {"type": "mesh", "name": o.name},
                                        mesh=o.name))
            for s in o.material_slots:
                m = s.material
                if m is None or m.name in materials:
                    continue
                if kind == "fbx":
                    # FBX stores neither culling nor blend mode; Blender's defaults would read as double-sided.
                    materials[m.name] = {"name": m.name, "doubleSided": False, "renderMethod": "unknown"}
                else:
                    materials[m.name] = {"name": m.name, "doubleSided": not m.use_backface_culling,
                                         "renderMethod": render_method(m)}

    if not out_meshes:
        warnings.append(warning("error", "warn-blender-no-meshes"))
    if kind == "fbx" and materials:
        warnings.append(warning("info", "warn-blender-fbx-material-settings"))
    if kind in ("gltf", "glb") and any(len(m["uvLayers"]) > 1 for m in out_meshes):
        warnings.append(warning("info", "warn-blender-gltf-uv-names"))

    armature = None
    if main_arm is not None:
        mw = Matrix.Scale(scene.unit_settings.scale_length or 1.0, 4) @ main_arm.matrix_world  # metres
        armature = {"name": main_arm.name, "bones": [
            {"name": b.name, "parent": b.parent.name if b.parent else None,
             "head": [round(float(c), 6) for c in (mw @ b.head_local)]}
            for b in ordered_bones(main_arm)]}

    # The material preview (task 049): last, since it evaluates the scene.
    if args.get("preview"):
        scale = Matrix.Scale(scene.unit_settings.scale_length or 1.0, 4)
        avipack_wireframe.write(args["preview"], picked_objects, scale)

    return {
        "model": {"kind": kind, "armature": armature, "meshes": out_meshes,
                  "materials": list(materials.values()), "skippedObjects": skipped},
        "warnings": warnings,
        "scene": scene.name,
    }
