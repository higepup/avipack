# SPDX-License-Identifier: GPL-2.0-or-later
"""Reads a model input and returns the "model" part of derived.json (doc/generation.md, doc/app_control.md).

args: {"model": <absolute path>, "kind": "blend" | "fbx" | "gltf" | "glb", "preview": <absolute path> (optional),
       "collections": {<collection name>: <picked>} (optional, a .blend's overrides of the default pick, task 071)}

A .blend is opened by the runner (on the command line); FBX / glTF / GLB are imported here on an empty scene.
Nothing is ever saved. Returns {"model": ModelData, "warnings": [Warning, ...], "scene": <scene read>} in the shape of the Rust types
(avipack_core::derived), camelCase.

The model's "glb" (task 134) says what the export's Resonite GLB makes of it, so the live comparison can build the
package tree without exporting: whether the export turns the model around, each bone's rest rotation once the
armature's transform is baked in, and per mesh whether it is skinned, the material slots with faces after the
modifiers (one glTF primitive each), the morph target names (Blender's glTF exporter leaves out muted keys and keys
relative to themselves) and whether a vertex of its faces has no bone weight (the exporter then adds a
neutral_bone).

Picked for export: the main armature (the one deforming the most vertices, then the one with the most humanoid
bone names) and every mesh deformed by it or parented to it (directly or through other objects), hidden ones
included. Everything else is listed in skippedObjects with a reason.

A .blend reads only the objects directly in the scene's own collection or in at least one picked collection (task 071,
the same rule as avipack_core::model::collections): a collection is picked by the user's override, else unless it is
excluded in the view layer, and only read when its parents are. The tree is reported as "collections".
"""
import re

import bpy
from mathutils import Matrix

import avipack_wireframe
from avipack_scene import faces_backwards, load, ordered_bones, triangles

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


def held_by_bone(o, arm):
    """Whether a bone of `arm` holds o (bone parent of o or of one of its ancestors), as the export sees it."""
    p = o
    while p.parent is not None:
        if p.parent == arm and p.parent_type == "BONE" and p.parent_bone:
            return True
        p = p.parent
    return False


def glb_mesh(o, arm, depsgraph):
    """What the Resonite GLB makes of mesh object o (see the module doc)."""
    deformed = arm is not None and arm in deforming_armatures(o)
    skinned = deformed or (arm is not None and held_by_bone(o, arm))
    out = {"skinned": skinned, "slots": [], "targets": [], "unweighted": False}
    keys = o.data.shape_keys
    if keys is not None:
        out["targets"] = [k.name for k in keys.key_blocks if k != k.relative_key and not k.mute]
    ev = o.evaluated_get(depsgraph)
    me = ev.to_mesh()
    try:
        count = len(o.material_slots)
        indices = [0] * len(me.polygons)
        me.polygons.foreach_get("material_index", indices)
        out["slots"] = sorted({min(i, count - 1) if count else 0 for i in indices})
        if deformed:
            corners = [0] * len(me.loops)
            me.loops.foreach_get("vertex_index", corners)
            bones = {b.name for b in arm.data.bones}
            weighted = [g.name in bones for g in o.vertex_groups]
            verts = me.vertices
            for i in set(corners):
                if not any(g.weight > 0.0 and g.group < len(weighted) and weighted[g.group]
                           for g in verts[i].groups):
                    out["unweighted"] = True
                    break
    finally:
        ev.to_mesh_clear()
    return out


def bone_rests(arm, matrix):
    """Each bone's rest rotation once `matrix` is baked into the armature as the export does it (quaternion x, y, z,
    w): a copy of the armature data is transformed and read, the scene is not changed."""
    data = arm.data.copy()
    try:
        data.transform(matrix)
        out = {}
        for b in data.bones:
            q = b.matrix_local.to_quaternion()
            out[b.name] = [round(float(c), 7) for c in (q.x, q.y, q.z, q.w)]
        return out
    finally:
        bpy.data.armatures.remove(data)


def render_method(m):
    method = getattr(m, "surface_render_method", None)
    if method is None:
        method = getattr(m, "blend_method", "")
    return {"DITHERED": "dithered", "BLENDED": "blended", "OPAQUE": "opaque", "CLIP": "clip",
            "HASHED": "hashed", "BLEND": "blend"}.get(str(method), "unknown")


def layer_excluded(scene):
    """Names of the collections excluded in the active view layer (the outliner's checkbox)."""
    out = set()

    def walk(lc):
        for child in lc.children:
            if child.exclude:
                out.add(child.collection.name)
            walk(child)

    walk(bpy.context.view_layer.layer_collection)
    return out


def collection_tree(scene, objects, picks):
    """The scene's collections, parents first (each listed once, under the first parent found), with what each holds
    directly and whether it is read."""
    excluded = layer_excluded(scene)
    names = {o.name for o in objects}
    tree, read, seen = [], {}, set()

    def walk(coll, parent):
        for child in coll.children:
            if child.name in seen:
                continue
            seen.add(child.name)
            own = picks.get(child.name, child.name not in excluded)
            read[child.name] = own and (parent is None or read[parent])
            held = [o for o in child.objects if o.name in names]
            tree.append({"name": child.name, "parent": parent,
                         "meshes": sum(1 for o in held if o.type == "MESH"),
                         "armatures": sum(1 for o in held if o.type == "ARMATURE"),
                         "excluded": child.name in excluded, "picked": read[child.name]})
            walk(child, child.name)

    walk(scene.collection, None)
    return tree, read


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
    collections, left_out = [], []
    if kind == "blend":
        collections, read = collection_tree(scene, objects, args.get("collections") or {})
        master = scene.collection

        def is_read(o):
            return any(c == master or read.get(c.name, False) for c in o.users_collection)

        left_out = [o for o in objects if not is_read(o)]
        objects = [o for o in objects if is_read(o)]
        read_armatures = {o.name for o in objects if o.type == "ARMATURE"}
        # A mesh deformed by an armature left out is treated like a mesh without it (only read armatures count).
        for o in objects:
            gone = [a for a in deforming_armatures(o) if a.name not in read_armatures] if o.type == "MESH" else []
            if gone:
                warnings.append(warning("warning", "warn-blender-armature-not-read", {"type": "mesh", "name": o.name},
                                        mesh=o.name, armature=gone[0].name))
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

    skipped.extend({"name": o.name, "reason": "collectionNotPicked"} for o in left_out)

    if not out_meshes:
        warnings.append(warning("error", "warn-blender-no-meshes"))
    if kind == "fbx" and materials:
        warnings.append(warning("info", "warn-blender-fbx-material-settings"))
    if kind in ("gltf", "glb") and any(len(m["uvLayers"]) > 1 for m in out_meshes):
        warnings.append(warning("info", "warn-blender-gltf-uv-names"))

    armature = None
    if main_arm is not None:
        mw = Matrix.Scale(scene.unit_settings.scale_length or 1.0, 4) @ main_arm.matrix_world  # metres

        def axes(b):
            """The bone's rest X and Y axes (Y along the bone) in the same space as its head, unit length
            (task 081: where a PhysBone collider's offset and a capsule's axis point)."""
            m = mw.to_3x3() @ b.matrix_local.to_3x3()
            return [[round(float(c), 6) for c in m.col[i].normalized()] for i in (0, 1)]

        armature = {"name": main_arm.name, "bones": [
            {"name": b.name, "parent": b.parent.name if b.parent else None,
             "head": [round(float(c), 6) for c in (mw @ b.head_local)], "axes": axes(b)}
            for b in ordered_bones(main_arm)]}

    depsgraph = bpy.context.evaluated_depsgraph_get()
    glb = {"turned": False, "rest": {},
           "meshes": {o.name: glb_mesh(o, main_arm, depsgraph) for o in picked_objects}}
    if main_arm is not None:
        glb["turned"] = faces_backwards(main_arm, mw)
        glb["rest"] = bone_rests(main_arm, mw)

    # The material preview (task 049): last, since it evaluates the scene.
    if args.get("preview"):
        scale = Matrix.Scale(scene.unit_settings.scale_length or 1.0, 4)
        avipack_wireframe.write(args["preview"], picked_objects, scale)

    return {
        "model": {"kind": kind, "armature": armature, "meshes": out_meshes,
                  "materials": list(materials.values()), "skippedObjects": skipped, "collections": collections,
                  "glb": glb},
        "warnings": warnings,
        "scene": scene.name,
    }
