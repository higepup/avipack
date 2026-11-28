# SPDX-License-Identifier: GPL-2.0-or-later
"""The "UVDiscard" UV layer for Poiyomi UV tile discard, built in memory by export.py (never saved).

The tiles come from avipack_core::model::uv_discard::plan (args "uvDiscard": [{"mesh", "tiles": [{"key", "row",
"column"}]}]); this module only decides which faces go to which tile, on the prepared mesh (after the modifiers,
normalising and decimation, so it sees the final faces):
  - a face belongs to a key when the key moves every vertex of the face (against the reference key)
  - a face moved by several keys goes to the key that moves the fewest faces (the first on a tie)
  - every other face sits in tile (0, 0), which is never discarded
Every corner of a face gets the centre of its tile (column + 0.5, row + 0.5). The render / active UV layer stays as
it was. Only the Unity FBX keeps the layer: strip() removes the layers build() added before the GLB is written.
"""
import bpy
import numpy as np

LAYER = "UVDiscard"
EPS = 1e-5


def moved(me, key, ref):
    n = len(me.vertices)
    a = np.empty(n * 3, dtype=np.float32)
    b = np.empty(n * 3, dtype=np.float32)
    key.data.foreach_get("co", a)
    ref.data.foreach_get("co", b)
    return np.any(np.abs(a - b).reshape(n, 3) > EPS, axis=1)


def build_mesh(o, tiles):
    me = o.data
    stats = {"mesh": o.name, "created": LAYER not in me.uv_layers, "faces": {}, "overlaps": [], "partial": {}}
    key = me.shape_keys
    blocks = key.key_blocks if key is not None else {}
    keys = [t["key"] for t in tiles if t["key"] in blocks]
    nf, nl = len(me.polygons), len(me.loops)
    starts = np.empty(nf, dtype=np.int64)
    totals = np.empty(nf, dtype=np.int64)
    me.polygons.foreach_get("loop_start", starts)
    me.polygons.foreach_get("loop_total", totals)
    loop_verts = np.empty(nl, dtype=np.int64)
    me.loops.foreach_get("vertex_index", loop_verts)

    hits = np.zeros((nf, len(keys)), dtype=bool)
    for j, name in enumerate(keys):
        m = moved(me, blocks[name], key.reference_key)[loop_verts] if nf else np.zeros(0, dtype=bool)
        if nf:
            every = np.logical_and.reduceat(m, starts)
            some = np.logical_or.reduceat(m, starts)
            hits[:, j] = every
            stats["partial"][name] = int(np.count_nonzero(some & ~every))
        else:
            stats["partial"][name] = 0
    sizes = hits.sum(axis=0)
    # The smallest part wins; the key index breaks ties.
    big = nf * (len(keys) + 1) + len(keys) + 1
    cost = np.where(hits, sizes[None, :] * (len(keys) + 1) + np.arange(len(keys))[None, :], big)
    part = np.where(hits.any(axis=1), cost.argmin(axis=1) if len(keys) else 0, -1)
    for j, name in enumerate(keys):
        stats["faces"][name] = int(np.count_nonzero(part == j))
    overlaps = {}
    for f in np.nonzero(hits.sum(axis=1) > 1)[0]:
        combo = tuple(int(j) for j in np.nonzero(hits[f])[0])
        overlaps.setdefault(combo, [0, int(part[f])])[0] += 1
    stats["overlaps"] = [{"keys": [keys[j] for j in combo], "faces": n, "part": keys[p]}
                         for combo, (n, p) in sorted(overlaps.items())]

    by_key = {t["key"]: (t["column"], t["row"]) for t in tiles}
    centre = np.array([by_key[k] for k in keys] + [(0, 0)], dtype=np.float32) + 0.5
    face_uv = centre[np.where(part >= 0, part, len(keys))]
    loop_uv = np.repeat(face_uv, totals, axis=0) if nf else np.zeros((0, 2), dtype=np.float32)

    active = me.uv_layers.active.name if me.uv_layers.active else None
    render = next((l.name for l in me.uv_layers if l.active_render), None)
    layer = me.uv_layers.get(LAYER) or me.uv_layers.new(name=LAYER, do_init=False)
    if layer is None:
        raise RuntimeError(f"{o.name}: no room for another UV layer")
    layer.data.foreach_set("uv", loop_uv.ravel())
    if active is not None and active != LAYER:
        me.uv_layers.active = me.uv_layers[active]
    if render is not None and render != LAYER:
        me.uv_layers[render].active_render = True
    me.update()
    return stats


def build(meshes, plans):
    """Builds the layer on every planned mesh among `meshes` (exported objects, clones included); returns the
    statistics per mesh."""
    by_name = {o.name: o for o in meshes}
    return [build_mesh(by_name[p["mesh"]], p["tiles"]) for p in plans if p["mesh"] in by_name]


def strip(meshes, stats):
    """Removes the layers build() added (before writing the GLB: Resonite has no tile discard)."""
    created = {s["mesh"] for s in stats if s["created"]}
    for o in meshes:
        if o.name in created and LAYER in o.data.uv_layers:
            o.data.uv_layers.remove(o.data.uv_layers[LAYER])


def tile_counts(me):
    """Faces per tile of the mesh's UVDiscard layer ([{"row", "column", "faces"}]), empty without one."""
    layer = me.uv_layers.get(LAYER)
    if layer is None or not me.polygons:
        return []
    uv = np.empty(len(me.loops) * 2, dtype=np.float32)
    layer.data.foreach_get("uv", uv)
    starts = np.empty(len(me.polygons), dtype=np.int64)
    me.polygons.foreach_get("loop_start", starts)
    first = np.floor(uv.reshape(-1, 2)[starts]).astype(np.int64)
    combos, counts = np.unique(first, axis=0, return_counts=True)
    return [{"row": int(v), "column": int(u), "faces": int(n)} for (u, v), n in zip(combos, counts)]
