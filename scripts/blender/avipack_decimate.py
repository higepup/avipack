# SPDX-License-Identifier: GPL-2.0-or-later
"""Decimation and decimated clones for export.py (doc/generation.md "blender -> model file", task 007).

Runs on the prepared meshes (modifiers applied, normalised). The plan comes from avipack_core::model::decimate,
already checked there (ratios in (0, 1], sources exported, clone names free):
  {"meshes": {<mesh>: <ratio>}, "clones": [{"name", "source", "ratio": <ratio> | null}]}

Clones are made first, as copies of the undecimated source (own mesh data, same modifiers, vertex groups,
material slots and parent), then every clone and mesh with a ratio below 1 is decimated.

Decimation is Blender's collapse decimation in edit mode (`mesh.decimate`), not the Decimate modifier: in edit
mode the shape keys are vertex layers of the BMesh, so every collapse interpolates them like the vertex groups and
UVs. The keys keep their names, order and settings and still move the same region (a vertex merged from moved and
unmoved ones moves partly). The collapse is computed on the reference key's shape. The ratio is the share of
triangles kept.
"""
import bpy

from avipack_scene import triangles


def make_clone(source, name, coll):
    """A copy of `source` named `name`. An object or mesh of the input that already has the name (one that is not
    exported; the plan checked the exported ones) is renamed first, in memory only."""
    for data in (bpy.data.objects, bpy.data.meshes):
        other = data.get(name)
        if other is not None:
            other.name = name + ".avipack-renamed"
    o = source.copy()
    o.data = source.data.copy()
    o.name = name
    o.data.name = name
    o.animation_data_clear()
    for c in source.users_collection:
        c.objects.link(o)
    if not o.users_collection:
        coll.objects.link(o)
    o.parent = source.parent
    o.matrix_parent_inverse = source.matrix_parent_inverse.copy()
    o.matrix_world = source.matrix_world.copy()
    return o


def weld_split(o):
    """Merges boundary vertices that sit at the same place in the reference shape and in every shape key (in edit
    mode). glTF and some FBX files split vertices at UV seams and sharp edges; the collapse would treat each split
    as a hole and tear the mesh open there. Vertices that only touch in the reference shape (lips) stay apart, and
    so do vertices inside a surface (a duplicated closed shell keeps its faces). Nothing is merged when it would
    remove a face. The faces keep their UVs, normals and smooth flags."""
    import bmesh
    me = o.data
    bm = bmesh.from_edit_mesh(me)
    layers = list(bm.verts.layers.shape.values())
    first = {}
    targets = {}
    for v in bm.verts:
        if not v.is_boundary:
            continue
        key = tuple(round(c, 6) for c in v.co) + tuple(round(c, 6) for layer in layers for c in v[layer])
        if key in first:
            targets[v] = first[key]
        else:
            first[key] = v
    if not targets:
        return
    # Two vertices of one face, or two faces that would become the same face: leave those apart.
    for f in bm.faces:
        merged = [targets.get(v, v) for v in f.verts]
        if len(set(merged)) < len(merged):
            for v in f.verts:
                targets.pop(v, None)
    faces = {}
    for f in bm.faces:
        key = frozenset(targets.get(v, v) for v in f.verts)
        if key in faces:
            for v in list(f.verts) + list(faces[key].verts):
                targets.pop(v, None)
        faces[key] = f
    if targets:
        bmesh.ops.weld_verts(bm, targetmap=targets)
        bmesh.update_edit_mesh(me)


def collapse(o, ratio):
    """Collapse-decimates `o` in edit mode to `ratio` of its triangles, shape keys kept."""
    view = bpy.context.view_layer
    for other in view.objects:
        other.select_set(False)
    o.select_set(True)
    view.objects.active = o
    # The collapse works on the active key's shape (edit mode loads it into the vertices).
    o.active_shape_key_index = 0
    o.show_only_shape_key = False
    bpy.ops.object.mode_set(mode="EDIT")
    try:
        bpy.ops.mesh.reveal(select=False)
        weld_split(o)
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.decimate(ratio=ratio, use_vertex_group=False, use_symmetry=False)
        # Vertices left without a face: FBX would keep them, glTF drops them.
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.delete_loose(use_verts=True, use_edges=True, use_faces=False)
    finally:
        bpy.ops.object.mode_set(mode="OBJECT")
    o.data.update()


def decimate(meshes, plan):
    """Makes the clones (appended to `meshes`, so they are exported) and decimates. Returns the report:
    [{"mesh", "source", "ratio", "trianglesBefore", "trianglesAfter"}] for every decimated mesh and every clone."""
    plan = plan or {}
    ratios = plan.get("meshes") or {}
    clone_plans = plan.get("clones") or []
    by_name = {o.name: o for o in meshes}
    coll = bpy.data.collections.get("avipack_export") or bpy.context.scene.collection
    work = []
    for c in clone_plans:
        source = by_name.get(c["source"])
        if source is None:
            continue
        o = make_clone(source, c["name"], coll)
        meshes.append(o)
        work.append((o, c["source"], c.get("ratio")))
    for o in list(meshes):
        if o.name in ratios:
            work.append((o, None, ratios[o.name]))

    report = []
    for o, source, ratio in work:
        before = triangles(o.data)
        if ratio is not None and ratio < 1.0:
            collapse(o, ratio)
        report.append({"mesh": o.name, "source": source, "ratio": 1.0 if ratio is None else ratio,
                       "trianglesBefore": before, "trianglesAfter": triangles(o.data)})
    bpy.context.view_layer.update()
    return report
