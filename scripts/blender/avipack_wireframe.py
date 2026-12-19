# SPDX-License-Identifier: GPL-2.0-or-later
"""The material preview's wireframes for derive.py (task 049, doc/generation.md, material preview).

write(path, objects, scale) writes, per material, the edges of the faces it is on, in the format that
avipack_core::model::wireframe reads: b"AVWF", version (u32), material count (u32), then per material its name
(u32 byte length, UTF-8), vertex and edge counts (u32 each), positions (3 x f32 each), edges (2 x u32 each), then
its surface (version 2, task 051): vertex and triangle counts (u32 each), per vertex its position and render UV
(5 x f32), triangles (3 x u32 each); little endian. Positions are world space in metres (scene unit scale applied),
Blender axes. Version 3 (task 062) then gives each material its meshes: part count (u32), per part the object's
name (u32 byte length, UTF-8), where its edges and its surface triangles end (u32 each, after the thinning), so the
meshes page can show one mesh alone. The surface has one vertex per face corner used (so UV seams stay apart); a material with more than
MAX_TRIANGLES triangles is simplified to about that many with a temporary Decimate modifier (collapse) on its objects,
so it has no holes; only what is still over then keeps an even spread. Version 4 is version 3 with these simplified
surfaces (older files had holes and are read again). A mesh without a UV map gets UV 0, 0.

Version 5 (task 103, the toggles' preview) then has the shape keys: key mesh count (u32), per mesh with shape keys its
object name (u32 byte length, UTF-8), vertex and edge counts (u32 each), positions (3 x f32 each), edges (2 x u32
each), key count (u32), per key its name (u32 byte length, UTF-8), moved vertex count (u32), their indices (u32
each), how far each moves at value 1 (3 x f32 each). These are the mesh's own vertices (no modifiers), its edges
thinned to MAX_KEY_EDGES with only the vertices they use; a key's offset is against its relative key.

The geometry is each object's evaluated mesh with its modifiers except armatures (a mirrored half shows whole), with
every armature in its rest position (so bone-parented objects are in place too), in the reference (basis) shape
(no shape key mixed in). A material with more than MAX_EDGES edges keeps that many, evenly spread. Nothing in the scene is
changed for good: the armature modifiers, pose positions and shape key display are put back afterwards.
"""
import os
import struct

import bpy

MAGIC = b"AVWF"
VERSION = 5
MAX_EDGES = 30000
MAX_TRIANGLES = 60000
MAX_KEY_EDGES = 20000


def _render_uvs(me, np):
    """The render UV map per face corner (n x 2), or None."""
    layers = list(me.uv_layers)
    if not layers:
        return None
    layer = next((l for l in layers if l.active_render), layers[0])
    uv = np.empty(len(me.loops) * 2, dtype=np.float32)
    attr = me.attributes.get(layer.name)
    if attr is not None and attr.domain == "CORNER" and attr.data_type == "FLOAT2":
        attr.data.foreach_get("vector", uv)
    else:
        layer.data.foreach_get("uv", uv)
    return uv.reshape(-1, 2)


def _material_edges(o, depsgraph, scale_matrix, np):
    """{slot index: (positions float32 n x 3, edges uint32 m x 2, surface)} of one object; the surface is
    (positions n x 3, uvs n x 2, triangles uint32 m x 3)."""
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
        # the faces as triangles of face corners, for the textured preview
        me.calc_loop_triangles()
        ntri = len(me.loop_triangles)
        tri_loops = np.empty(ntri * 3, dtype=np.int32)
        me.loop_triangles.foreach_get("loops", tri_loops)
        tri_loops = tri_loops.reshape(-1, 3)
        tri_mi = np.empty(ntri, dtype=np.int32)
        me.loop_triangles.foreach_get("material_index", tri_mi)
        uv = _render_uvs(me, np)
        if uv is None:
            uv = np.zeros((nloop, 2), dtype=np.float32)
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
    tri_slot = np.minimum(tri_mi, len(o.material_slots) - 1)
    out = {}
    for slot in np.unique(slot_of_loop):
        sel = slot_of_loop == slot
        e = np.stack([np.minimum(a[sel], b[sel]), np.maximum(a[sel], b[sel])], axis=1)
        e = np.unique(e, axis=0)
        used, inverse = np.unique(e.ravel(), return_inverse=True)
        tl = tri_loops[tri_slot == slot]
        corners, tinv = np.unique(tl.ravel(), return_inverse=True)
        surface = (co[lv[corners]], uv[corners], tinv.reshape(-1, 3).astype(np.uint32))
        out[int(slot)] = (co[used], inverse.reshape(-1, 2).astype(np.uint32), surface)
    return out


def _thin(n, limit, ends, np):
    """The indices an even spread of `limit` out of `n` keeps (None: all), and where each part ending at `ends`
    (cumulative, before thinning) ends after it."""
    if n <= limit:
        return None, list(ends)
    pick = (np.arange(limit, dtype=np.int64) * n) // limit
    return pick, [int(np.searchsorted(pick, e, side="left")) for e in ends]


def _join_surfaces(items, np):
    """One surface from several (positions, uvs, triangles), capped at MAX_TRIANGLES, and where each item's
    triangles end in it."""
    pos, uvs, tris, offset, ends = [], [], [], 0, []
    for p, u, t in items:
        pos.append(p)
        uvs.append(u)
        tris.append(t + offset)
        offset += len(p)
        ends.append((ends[-1] if ends else 0) + len(t))
    if not pos:
        return (np.zeros((0, 3), np.float32), np.zeros((0, 2), np.float32), np.zeros((0, 3), np.uint32)), ends
    p, u, t = np.concatenate(pos), np.concatenate(uvs), np.concatenate(tris)
    pick, ends = _thin(len(t), MAX_TRIANGLES, ends, np)
    if pick is not None:
        t = t[pick]
        used, inverse = np.unique(t.ravel(), return_inverse=True)
        p, u, t = p[used], u[used], inverse.reshape(-1, 3).astype(np.uint32)
    return (p, u, t), ends


def _simplify_surfaces(objects, parts, depsgraph, scale_matrix, np):
    """Replaces the surface of each material over MAX_TRIANGLES with a simplified one: its objects get a
    temporary Decimate modifier (collapse, at the ratio the material needs; an object with several such materials
    takes the smallest) and are evaluated again; only those materials' surfaces are taken from it, the edges and
    the other materials stay as they were. Returns the modifiers added, for the caller to remove."""
    over = {name for name, items in parts.items() if sum(len(sf[2]) for _, _, _, sf in items) > MAX_TRIANGLES}
    if not over:
        return []
    ratio = {}
    for name in over:
        total = sum(len(sf[2]) for _, _, _, sf in parts[name])
        # a little under the cap: the collapse doesn't hit its ratio exactly
        r = MAX_TRIANGLES * 0.95 / total
        for obj, _, _, _ in parts[name]:
            ratio[obj] = min(ratio.get(obj, 1.0), r)
    added = []
    for o in objects:
        if o.name not in ratio:
            continue
        try:
            m = o.modifiers.new("avipack_preview_decimate", "DECIMATE")
        except (RuntimeError, AttributeError):  # e.g. linked from a library: keeps the even spread
            continue
        m.decimate_type = "COLLAPSE"
        m.ratio = ratio[o.name]
        added.append((o, m))
    depsgraph.update()
    for o, _ in added:
        per_slot = _material_edges(o, depsgraph, scale_matrix, np)
        for slot, (_, _, surface) in per_slot.items():
            mat = o.material_slots[slot].material
            if mat is None or mat.name not in over:
                continue
            items = parts[mat.name]
            for i, (obj, pos, edges, _) in enumerate(items):
                if obj == o.name:
                    items[i] = (obj, pos, edges, surface)
    return added


def _key_meshes(objects, depsgraph, scale_matrix, np):
    """[(object name, positions n x 3, edges m x 2, [(key name, indices, offsets k x 3)])] of the objects with shape
    keys (task 103): the mesh's own vertices in world space (rest pose), its edges thinned to MAX_KEY_EDGES with the
    vertices they use, and per key the vertices it moves and how far at value 1, against its relative key."""
    out = []
    for o in objects:
        me = o.data
        sk = me.shape_keys
        if sk is None or len(sk.key_blocks) < 2 or len(me.vertices) == 0 or len(me.edges) == 0:
            continue
        nv = len(me.vertices)
        cache = {}

        def co(kb):
            if kb.name not in cache:
                a = np.empty(nv * 3, dtype=np.float32)
                kb.data.foreach_get("co", a)
                cache[kb.name] = a.reshape(-1, 3).astype(np.float64)
            return cache[kb.name]

        edges = np.empty(len(me.edges) * 2, dtype=np.int64)
        me.edges.foreach_get("vertices", edges)
        edges = edges.reshape(-1, 2)
        if len(edges) > MAX_KEY_EDGES:
            edges = edges[(np.arange(MAX_KEY_EDGES, dtype=np.int64) * len(edges)) // MAX_KEY_EDGES]
        used, inverse = np.unique(edges.ravel(), return_inverse=True)
        edges = inverse.reshape(-1, 2).astype(np.uint32)
        m = np.array(scale_matrix @ o.evaluated_get(depsgraph).matrix_world, dtype=np.float64)
        pos = (co(sk.reference_key)[used] @ m[:3, :3].T + m[:3, 3]).astype(np.float32)
        keys = []
        for kb in sk.key_blocks:
            if kb == sk.reference_key:
                continue
            rel = kb.relative_key if kb.relative_key is not None else sk.reference_key
            d = (co(kb)[used] - co(rel)[used]) @ m[:3, :3].T
            moved = np.nonzero(np.abs(d).max(axis=1) > 1e-6)[0]
            keys.append((kb.name, moved.astype(np.uint32), d[moved].astype(np.float32)))
        out.append((o.name, pos, edges, keys))
    return out


def collect(objects, scale_matrix):
    """({material name: (positions, edges, surface, meshes)} over `objects`, in material order of first use, the key
    meshes ([`_key_meshes`]))."""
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
    decimates = []
    keys = []
    try:
        depsgraph = bpy.context.evaluated_depsgraph_get()
        depsgraph.update()
        keys = _key_meshes(objects, depsgraph, scale_matrix, np)
        parts = {}
        for o in objects:
            per_slot = _material_edges(o, depsgraph, scale_matrix, np)
            for slot, (pos, edges, surface) in per_slot.items():
                mat = o.material_slots[slot].material
                if mat is None:
                    continue
                parts.setdefault(mat.name, []).append((o.name, pos, edges, surface))
        decimates = _simplify_surfaces(objects, parts, depsgraph, scale_matrix, np)
    finally:
        for o, m in decimates:
            o.modifiers.remove(m)
        for m in armature_mods:
            m.show_viewport = True
        for a, position in poses:
            a.pose_position = position
        for o, only, index in key_state:
            o.show_only_shape_key = only
            o.active_shape_key_index = index
    out = {}
    for name, items in parts.items():
        positions, edges, offset, edge_ends = [], [], 0, []
        surface, tri_ends = _join_surfaces([sf for _, _, _, sf in items], np)
        for _, pos, e, _ in items:
            positions.append(pos)
            edges.append(e + offset)
            offset += len(pos)
            edge_ends.append((edge_ends[-1] if edge_ends else 0) + len(e))
        pos = np.concatenate(positions)
        e = np.concatenate(edges)
        pick, edge_ends = _thin(len(e), MAX_EDGES, edge_ends, np)
        if pick is not None:
            e = e[pick]
            used, inverse = np.unique(e.ravel(), return_inverse=True)
            pos, e = pos[used], inverse.reshape(-1, 2).astype(np.uint32)
        meshes = [(obj, ee, te) for (obj, _, _, _), ee, te in zip(items, edge_ends, tri_ends)]
        out[name] = (pos, e, surface, meshes)
    return out, keys


def _name(chunks, name):
    raw = name.encode("utf-8")
    chunks.append(struct.pack("<I", len(raw)))
    chunks.append(raw)


def encode(materials, keys=()):
    import numpy as np

    chunks = [MAGIC, struct.pack("<II", VERSION, len(materials))]
    for name, (pos, edges, (spos, suv, stri), meshes) in materials.items():
        raw = name.encode("utf-8")
        chunks.append(struct.pack("<I", len(raw)))
        chunks.append(raw)
        chunks.append(struct.pack("<II", len(pos), len(edges)))
        chunks.append(np.ascontiguousarray(pos, dtype="<f4").tobytes())
        chunks.append(np.ascontiguousarray(edges, dtype="<u4").tobytes())
        chunks.append(struct.pack("<II", len(spos), len(stri)))
        verts = np.concatenate([np.asarray(spos, "<f4").reshape(-1, 3), np.asarray(suv, "<f4").reshape(-1, 2)], axis=1)
        chunks.append(np.ascontiguousarray(verts, dtype="<f4").tobytes())
        chunks.append(np.ascontiguousarray(stri, dtype="<u4").tobytes())
        chunks.append(struct.pack("<I", len(meshes)))
        for obj, edge_end, tri_end in meshes:
            raw = obj.encode("utf-8")
            chunks.append(struct.pack("<I", len(raw)))
            chunks.append(raw)
            chunks.append(struct.pack("<II", edge_end, tri_end))
    chunks.append(struct.pack("<I", len(keys)))
    for obj, pos, edges, shapes in keys:
        _name(chunks, obj)
        chunks.append(struct.pack("<II", len(pos), len(edges)))
        chunks.append(np.ascontiguousarray(pos, dtype="<f4").tobytes())
        chunks.append(np.ascontiguousarray(edges, dtype="<u4").tobytes())
        chunks.append(struct.pack("<I", len(shapes)))
        for key, indices, offsets in shapes:
            _name(chunks, key)
            chunks.append(struct.pack("<I", len(indices)))
            chunks.append(np.ascontiguousarray(indices, dtype="<u4").tobytes())
            chunks.append(np.ascontiguousarray(offsets, dtype="<f4").tobytes())
    return b"".join(chunks)


def write(path, objects, scale_matrix):
    """Writes the wireframes of `objects` to `path` (through a temp file). Returns the number of materials."""
    try:
        materials, keys = collect(objects, scale_matrix)
    except ImportError:  # no numpy: an empty preview, the derive goes on
        materials, keys = {}, []
    data = encode(materials, keys) if materials or keys else MAGIC + struct.pack("<III", VERSION, 0, 0)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(data)
    os.replace(tmp, path)
    return len(materials)
