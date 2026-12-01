# SPDX-License-Identifier: GPL-2.0-or-later
"""The material preview's wireframes for derive.py (task 049, doc/generation.md, material preview).

write(path, objects, scale) writes, per material, the edges of the faces it is on, in the format that
avipack_core::model::wireframe reads: b"AVWF", version (u32), material count (u32), then per material its name
(u32 byte length, UTF-8), vertex and edge counts (u32 each), positions (3 x f32 each), edges (2 x u32 each); little
endian. Positions are world space in metres (scene unit scale applied), Blender axes.

The geometry is each object's evaluated mesh with its modifiers except armatures (a mirrored half shows whole), with
every armature in its rest position (so bone-parented objects are in place too), in the reference (basis) shape
(no shape key mixed in). A material with more than MAX_EDGES edges keeps that many, evenly spread. Nothing in the scene is
changed for good: the armature modifiers, pose positions and shape key display are put back afterwards.
"""
import os
import struct

import bpy

MAGIC = b"AVWF"
VERSION = 1
MAX_EDGES = 30000


def _material_edges(o, depsgraph, scale_matrix, np):
    """{slot index: (positions float32 n x 3, edges uint32 m x 2)} of one object."""
    ev = o.evaluated_get(depsgraph)
    matrix = scale_matrix @ ev.matrix_world
    me = ev.to_mesh()
    try:
        nv, npoly, nloop = len(me.vertices), len(me.polygons), len(me.loops)
        if nv == 0 or npoly == 0 or not o.material_slots:
            return {}
        co = np.empty(nv * 3, dtype=np.float32)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3).astype(np.float64)
        m = np.array(matrix, dtype=np.float64)
        co = (co @ m[:3, :3].T + m[:3, 3]).astype(np.float32)
        mi = np.empty(npoly, dtype=np.int32)
        me.polygons.foreach_get("material_index", mi)
        start = np.empty(npoly, dtype=np.int32)
        me.polygons.foreach_get("loop_start", start)
        total = np.empty(npoly, dtype=np.int32)
        me.polygons.foreach_get("loop_total", total)
        lv = np.empty(nloop, dtype=np.int32)
        me.loops.foreach_get("vertex_index", lv)
    finally:
        ev.to_mesh_clear()
    # Each face's loops are its corners in order; an edge joins a corner and the next (the last wraps around).
    if np.all(np.diff(start) >= 0):  # Blender keeps a face's loops together, in face order
        poly_of_loop = np.repeat(np.arange(npoly, dtype=np.int64), total)
    else:
        poly_of_loop = np.zeros(nloop, dtype=np.int64)
        for p in range(npoly):
            poly_of_loop[start[p]:start[p] + total[p]] = p
    nxt = np.arange(nloop, dtype=np.int64) + 1
    last = start + total - 1
    nxt[last] = start
    a, b = lv, lv[nxt]
    slot_of_loop = np.minimum(mi, len(o.material_slots) - 1)[poly_of_loop]
    out = {}
    for slot in np.unique(slot_of_loop):
        sel = slot_of_loop == slot
        e = np.stack([np.minimum(a[sel], b[sel]), np.maximum(a[sel], b[sel])], axis=1)
        e = np.unique(e, axis=0)
        used, inverse = np.unique(e.ravel(), return_inverse=True)
        out[int(slot)] = (co[used], inverse.reshape(-1, 2).astype(np.uint32))
    return out


def collect(objects, scale_matrix):
    """{material name: (positions, edges)} over `objects`, in material order of first use."""
    import numpy as np

    # Rest pose: the armatures in their rest position (bone-parented objects too), armature modifiers off.
    armatures = {o.data for o in bpy.context.scene.objects if o.type == "ARMATURE"}
    poses = [(a, a.pose_position) for a in armatures]
    for a in armatures:
        a.pose_position = "REST"
    armature_mods = [m for o in objects for m in o.modifiers if m.type == "ARMATURE" and m.show_viewport]
    for m in armature_mods:
        m.show_viewport = False
    # The reference (basis) shape: only the active key shown, with the reference key active.
    keyed = [o for o in objects if o.data.shape_keys is not None]
    key_state = [(o, o.show_only_shape_key, o.active_shape_key_index) for o in keyed]
    for o in keyed:
        o.show_only_shape_key = True
        o.active_shape_key_index = 0
    try:
        depsgraph = bpy.context.evaluated_depsgraph_get()
        depsgraph.update()
        parts = {}
        for o in objects:
            per_slot = _material_edges(o, depsgraph, scale_matrix, np)
            for slot, (pos, edges) in per_slot.items():
                mat = o.material_slots[slot].material
                if mat is None:
                    continue
                parts.setdefault(mat.name, []).append((pos, edges))
    finally:
        for m in armature_mods:
            m.show_viewport = True
        for a, position in poses:
            a.pose_position = position
        for o, only, index in key_state:
            o.show_only_shape_key = only
            o.active_shape_key_index = index
    out = {}
    for name, items in parts.items():
        positions, edges, offset = [], [], 0
        for pos, e in items:
            positions.append(pos)
            edges.append(e + offset)
            offset += len(pos)
        pos = np.concatenate(positions)
        e = np.concatenate(edges)
        if len(e) > MAX_EDGES:
            e = e[(np.arange(MAX_EDGES, dtype=np.int64) * len(e)) // MAX_EDGES]
            used, inverse = np.unique(e.ravel(), return_inverse=True)
            pos, e = pos[used], inverse.reshape(-1, 2).astype(np.uint32)
        out[name] = (pos, e)
    return out


def encode(materials):
    import numpy as np

    chunks = [MAGIC, struct.pack("<II", VERSION, len(materials))]
    for name, (pos, edges) in materials.items():
        raw = name.encode("utf-8")
        chunks.append(struct.pack("<I", len(raw)))
        chunks.append(raw)
        chunks.append(struct.pack("<II", len(pos), len(edges)))
        chunks.append(np.ascontiguousarray(pos, dtype="<f4").tobytes())
        chunks.append(np.ascontiguousarray(edges, dtype="<u4").tobytes())
    return b"".join(chunks)


def write(path, objects, scale_matrix):
    """Writes the wireframes of `objects` to `path` (through a temp file). Returns the number of materials."""
    try:
        materials = collect(objects, scale_matrix)
    except ImportError:  # no numpy: an empty preview, the derive goes on
        materials = {}
    data = encode(materials) if materials else MAGIC + struct.pack("<II", VERSION, 0)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(data)
    os.replace(tmp, path)
    return len(materials)
