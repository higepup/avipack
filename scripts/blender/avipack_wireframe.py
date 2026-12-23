# SPDX-License-Identifier: GPL-2.0-or-later
"""The material preview's wireframes for derive.py (task 049, doc/generation.md, material preview).

write(path, objects, scale) writes, per material, the edges of the faces it is on, in the format that
avipack_core::model::wireframe reads: b"AVWF", version (u32), material count (u32), then per material its name
(u32 byte length, UTF-8), vertex and edge counts (u32 each), positions (3 x f32 each), edges (2 x u32 each), then
its surface (version 2, task 051): vertex and triangle counts (u32 each), per vertex its position and render UV
(5 x f32), triangles (3 x u32 each); little endian. Positions are world space in metres (scene unit scale applied),
Blender axes. Version 3 (task 062) then gives each material its meshes: part count (u32), per part the object's
name (u32 byte length, UTF-8), where its edges and its surface triangles end (u32 each, after the thinning), so the
meshes page can show one mesh alone. The surface's vertices are the face corners used (so UV seams stay apart); a material with more than
MAX_TRIANGLES triangles is simplified to about that many with a temporary Decimate modifier (collapse) on its objects,
so it has no holes; only what is still over then keeps an even spread. Version 4 is version 3 with these simplified
surfaces (older files had holes and are read again). A mesh without a UV map gets UV 0, 0.

Version 5 (task 103, the toggles' preview) then has the shape keys: key mesh count (u32), per mesh with shape keys its
object name (u32 byte length, UTF-8), vertex and edge counts (u32 each), positions (3 x f32 each), edges (2 x u32
each), key count (u32), per key its name (u32 byte length, UTF-8), moved vertex count (u32), their indices (u32
each), how far each moves at value 1 (3 x f32 each). These are the mesh's own vertices (no modifiers) and every one
of its edges (the toggle preview shows the mesh it focuses on whole); a key's offset is against its relative key.
Version 6 is version 5 with the key meshes' edges no longer thinned (version 5 kept 20 000), so older files are
read again.

Version 7 (task 114, the Bones preview's weight paint) gives each material, after its meshes, its points' bone
weights: bone count (u32), the bone names (u32 byte length, UTF-8 each), then, when there are bones, per position four
bone indices (u16 each, 65535 unused) and four weights (u8 each). Per vertex the four largest weights of vertex groups
named after a bone of an armature in the scene, scaled to add up to 255 (as the targets keep four, normalised).

Version 8 is version 7 with up to 250 000 edges a material (7 kept 30 000), so the Bones preview shows the model whole;
older files are read again.

Version 9 (task 165) gives each surface, after its triangles, its vertices' normals: count (u32, as many as the
vertices), per vertex its corner normal as 3 x i16 (a unit vector times 32767, in world space, on the side the
triangle's winding gives). They are Blender's evaluated corner normals, so smooth and flat faces, sharp edges and
custom normals come out as Blender shows them. Face corners of one vertex with the same UV and normal are one vertex.

The geometry is each object's evaluated mesh with its modifiers except armatures (a mirrored half shows whole), with
every armature in its rest position (so bone-parented objects are in place too), in the reference (basis) shape
(no shape key mixed in). A material with more than MAX_EDGES edges keeps that many, evenly spread. Nothing in the scene is
changed for good: the armature modifiers, pose positions and shape key display are put back afterwards.
"""
import os
import struct

import bpy

MAGIC = b"AVWF"
VERSION = 9
NO_BONE = 65535
MAX_EDGES = 250000
MAX_TRIANGLES = 60000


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


def _vertex_weights(me, group_names, bone_index, np):
    """(bone indices uint16 n x 4, weights uint8 n x 4) of the mesh's vertices: the four largest weights of groups
    named after a bone, scaled to add up to 255; or None without any."""
    if not bone_index or not group_names:
        return None
    to_bone = [bone_index.get(name, -1) for name in group_names]
    if all(b < 0 for b in to_bone):
        return None
    n = len(me.vertices)
    bones = np.full((n, 4), NO_BONE, dtype=np.uint16)
    weights = np.zeros((n, 4), dtype=np.uint8)
    count = len(to_bone)
    for v in me.vertices:
        items = []
        for g in v.groups:
            if g.group < count and to_bone[g.group] >= 0 and g.weight > 0.0:
                items.append((g.weight, to_bone[g.group]))
        if not items:
            continue
        items.sort(reverse=True)
        items = items[:4]
        total = sum(w for w, _ in items)
        if total <= 0.0:
            continue
        for k, (w, b) in enumerate(items):
            bones[v.index, k] = b
            weights[v.index, k] = int(round(w / total * 255.0))
    return bones, weights


def _corner_normals(normals, face_normals, matrix, start, poly_of_loop, np):
    """The face corners' normals (n x 3) in world space as int16, on the side their face's winding gives there: a
    mirrored object's faces wind the other way round, and a face whose corners all point to its back (some exporters
    leave such) is turned over, so neither is shaded as seen from behind."""
    cos = np.einsum("ij,ij->i", normals, face_normals[poly_of_loop])
    order = np.argsort(start, kind="stable")
    most = np.empty(len(start), dtype=np.float32)
    most[order] = np.maximum.reduceat(cos, start[order])
    sign = np.where(most < -0.5, -1.0, 1.0)[poly_of_loop]
    # normals turn with the inverse transpose, times the determinant: its sign is the mirroring, and a flat
    # (zero scale) object has no inverse
    x, y, z = matrix[:3, 0], matrix[:3, 1], matrix[:3, 2]
    cofactors = np.stack([np.cross(y, z), np.cross(z, x), np.cross(x, y)], axis=1)
    n = (normals.astype(np.float64) @ cofactors.T) * sign[:, None]
    length = np.linalg.norm(n, axis=1, keepdims=True)
    n = np.divide(n, length, out=np.zeros_like(n), where=length > 0.0)
    return np.rint(np.nan_to_num(n) * 32767.0).astype(np.int16)


def _weld_corners(loops, lv, uv, normals, np):
    """The distinct corners among `loops` (same vertex, UV and normal) as loop indices, in vertex order, and for each
    of `loops` which one it is."""
    n = normals[loops].view(np.uint16).astype(np.uint64)
    bits = uv[loops].view(np.uint32).astype(np.uint64)
    keys = [
        (lv[loops].astype(np.uint64) << np.uint64(32)) | (n[:, 0] << np.uint64(16)) | n[:, 1],
        (n[:, 2] << np.uint64(32)) | bits[:, 0],
        bits[:, 1],
    ]
    order = np.lexsort(keys[::-1])
    new = np.zeros(len(loops), dtype=bool)
    new[:1] = True
    for k in keys:
        k = k[order]
        new[1:] |= k[1:] != k[:-1]
    inverse = np.empty(len(loops), dtype=np.int64)
    inverse[order] = np.cumsum(new) - 1
    return loops[order[new]], inverse


def _material_edges(o, depsgraph, scale_matrix, np, bone_index=None):
    """{slot index: (positions float32 n x 3, edges uint32 m x 2, surface, weights)} of one object; the surface is
    (positions n x 3, uvs n x 2, triangles uint32 m x 3, normals int16 n x 3), the weights (bone indices n x 4, weights n x 4) of the
    positions or None."""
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
        normals = np.empty(nloop * 3, dtype=np.float32)
        me.corner_normals.foreach_get("vector", normals)
        face_normals = np.empty(npoly * 3, dtype=np.float32)
        me.polygon_normals.foreach_get("vector", face_normals)
        vw = _vertex_weights(me, [g.name for g in o.vertex_groups], bone_index, np)
    finally:
        ev.to_mesh_clear()
    # Each face's loops are its corners in order; an edge joins a corner and the next (the last wraps around).
    if np.all(np.diff(start) >= 0):  # Blender keeps a face's loops together, in face order
        poly_of_loop = np.repeat(np.arange(npoly, dtype=np.int64), total)
    else:
        poly_of_loop = np.zeros(nloop, dtype=np.int64)
        for p in range(npoly):
            poly_of_loop[start[p]:start[p] + total[p]] = p
    normals = _corner_normals(normals.reshape(-1, 3), face_normals.reshape(-1, 3), m, start, poly_of_loop, np)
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
        corners, tinv = _weld_corners(tl.ravel(), lv, uv, normals, np)
        surface = (co[lv[corners]], uv[corners], tinv.reshape(-1, 3).astype(np.uint32), normals[corners])
        weights = None if vw is None else (vw[0][used], vw[1][used])
        out[int(slot)] = (co[used], inverse.reshape(-1, 2).astype(np.uint32), surface, weights)
    return out


def _thin(n, limit, ends, np):
    """The indices an even spread of `limit` out of `n` keeps (None: all), and where each part ending at `ends`
    (cumulative, before thinning) ends after it."""
    if n <= limit:
        return None, list(ends)
    pick = (np.arange(limit, dtype=np.int64) * n) // limit
    return pick, [int(np.searchsorted(pick, e, side="left")) for e in ends]


def _join_surfaces(items, np):
    """One surface from several (positions, uvs, triangles, normals), capped at MAX_TRIANGLES, and where each item's
    triangles end in it."""
    pos, uvs, tris, normals, offset, ends = [], [], [], [], 0, []
    for p, u, t, n in items:
        pos.append(p)
        normals.append(n)
        uvs.append(u)
        tris.append(t + offset)
        offset += len(p)
        ends.append((ends[-1] if ends else 0) + len(t))
    if not pos:
        return (np.zeros((0, 3), np.float32), np.zeros((0, 2), np.float32), np.zeros((0, 3), np.uint32),
                np.zeros((0, 3), np.int16)), ends
    p, u, t, n = np.concatenate(pos), np.concatenate(uvs), np.concatenate(tris), np.concatenate(normals)
    pick, ends = _thin(len(t), MAX_TRIANGLES, ends, np)
    if pick is not None:
        t = t[pick]
        used, inverse = np.unique(t.ravel(), return_inverse=True)
        p, u, t, n = p[used], u[used], inverse.reshape(-1, 3).astype(np.uint32), n[used]
    return (p, u, t, n), ends


def _simplify_surfaces(objects, parts, depsgraph, scale_matrix, np):
    """Replaces the surface of each material over MAX_TRIANGLES with a simplified one: its objects get a
    temporary Decimate modifier (collapse, at the ratio the material needs; an object with several such materials
    takes the smallest) and are evaluated again; only those materials' surfaces are taken from it, the edges and
    the other materials stay as they were. Returns the modifiers added, for the caller to remove."""
    over = {name for name, items in parts.items() if sum(len(it[3][2]) for it in items) > MAX_TRIANGLES}
    if not over:
        return []
    ratio = {}
    for name in over:
        total = sum(len(it[3][2]) for it in parts[name])
        # a little under the cap: the collapse doesn't hit its ratio exactly
        r = MAX_TRIANGLES * 0.95 / total
        for it in parts[name]:
            ratio[it[0]] = min(ratio.get(it[0], 1.0), r)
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
        for slot, (_, _, surface, _) in per_slot.items():
            mat = o.material_slots[slot].material
            if mat is None or mat.name not in over:
                continue
            items = parts[mat.name]
            for i, (obj, pos, edges, _, weights) in enumerate(items):
                if obj == o.name:
                    items[i] = (obj, pos, edges, surface, weights)
    return added


def _key_meshes(objects, depsgraph, scale_matrix, np):
    """[(object name, positions n x 3, edges m x 2, [(key name, indices, offsets k x 3)])] of the objects with shape
    keys (task 103): the mesh's own vertices in world space (rest pose), all its edges, and per key the vertices it
    moves and how far at value 1, against its relative key."""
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
    """({material name: (positions, edges, surface, meshes, weights)} over `objects`, in material order of first use,
    the key meshes ([`_key_meshes`]), the bone names the weights point at)."""
    import numpy as np

    bone_names = []
    for a in bpy.context.scene.objects:
        if a.type == "ARMATURE":
            for b in a.data.bones:
                if b.name not in bone_names:
                    bone_names.append(b.name)
    bone_index = {name: i for i, name in enumerate(bone_names[:NO_BONE])}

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
            per_slot = _material_edges(o, depsgraph, scale_matrix, np, bone_index)
            for slot, (pos, edges, surface, weights) in per_slot.items():
                mat = o.material_slots[slot].material
                if mat is None:
                    continue
                parts.setdefault(mat.name, []).append((o.name, pos, edges, surface, weights))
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
        surface, tri_ends = _join_surfaces([it[3] for it in items], np)
        weighted = any(it[4] is not None for it in items)
        wb, ww = [], []
        for _, pos, e, _, weights in items:
            positions.append(pos)
            edges.append(e + offset)
            offset += len(pos)
            edge_ends.append((edge_ends[-1] if edge_ends else 0) + len(e))
            if weighted:
                if weights is None:
                    weights = (np.full((len(pos), 4), NO_BONE, np.uint16), np.zeros((len(pos), 4), np.uint8))
                wb.append(weights[0])
                ww.append(weights[1])
        pos = np.concatenate(positions)
        e = np.concatenate(edges)
        weights = (np.concatenate(wb), np.concatenate(ww)) if weighted else None
        pick, edge_ends = _thin(len(e), MAX_EDGES, edge_ends, np)
        if pick is not None:
            e = e[pick]
            used, inverse = np.unique(e.ravel(), return_inverse=True)
            pos, e = pos[used], inverse.reshape(-1, 2).astype(np.uint32)
            if weights is not None:
                weights = (weights[0][used], weights[1][used])
        meshes = [(it[0], ee, te) for it, ee, te in zip(items, edge_ends, tri_ends)]
        out[name] = (pos, e, surface, meshes, weights)
    return out, keys, bone_names


def _name(chunks, name):
    raw = name.encode("utf-8")
    chunks.append(struct.pack("<I", len(raw)))
    chunks.append(raw)


def encode(materials, keys=(), bones=()):
    import numpy as np

    chunks = [MAGIC, struct.pack("<II", VERSION, len(materials))]
    for name, (pos, edges, (spos, suv, stri, snormals), meshes, weights) in materials.items():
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
        chunks.append(struct.pack("<I", len(snormals)))
        chunks.append(np.ascontiguousarray(snormals, dtype="<i2").tobytes())
        chunks.append(struct.pack("<I", len(meshes)))
        for obj, edge_end, tri_end in meshes:
            raw = obj.encode("utf-8")
            chunks.append(struct.pack("<I", len(raw)))
            chunks.append(raw)
            chunks.append(struct.pack("<II", edge_end, tri_end))
        if weights is None or not bones:
            chunks.append(struct.pack("<I", 0))
        else:
            chunks.append(struct.pack("<I", len(bones)))
            for b in bones:
                _name(chunks, b)
            wb = np.ascontiguousarray(weights[0], dtype="<u2").reshape(-1, 4)
            ww = np.ascontiguousarray(weights[1], dtype="u1").reshape(-1, 4)
            rows = np.concatenate([wb.view("u1").reshape(-1, 8), ww], axis=1)
            chunks.append(np.ascontiguousarray(rows, dtype="u1").tobytes())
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
        materials, keys, bones = collect(objects, scale_matrix)
    except ImportError:  # no numpy: an empty preview, the derive goes on
        materials, keys, bones = {}, [], []
    data = encode(materials, keys, bones) if materials or keys else MAGIC + struct.pack("<III", VERSION, 0, 0)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(data)
    os.replace(tmp, path)
    return len(materials)
