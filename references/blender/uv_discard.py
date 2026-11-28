"""Build the "UVDiscard" UV map (Poiyomi UV Tile Discard in Unity) from the avatar's hide toggles.

  blender -b <file.blend> --python blender/uv_discard.py -- <avatar.json> [--save]

Every toggle action {"hide": "<shape key>", "discard": true} gets its own UDIM tile on the mesh that has the key.
A face belongs to a part if every vertex of the face is moved by that key; a face in several parts goes to the
smallest part. Tile (0,0) is never discarded. The mapping is stored on the mesh (custom property "uv_discard"),
derive.py reads it back. UVMap stays the active/render UV, shape keys / material slots are untouched.
Without --save it only prints the statistics (part sizes, overlaps, faces only partly moved).
"""
import bpy, json, os, sys

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
cfg = json.load(open(os.path.abspath(args[0]), encoding="utf-8-sig"))
SAVE = "--save" in args
EPS = 1e-5
coll = bpy.data.collections[cfg.get("blender", {}).get("unityCollection", "unity")]

wanted = []
for t in cfg.get("toggles", []):
    for a in t.get("actions", []):
        if a.get("hide") and a.get("discard", True):
            wanted.append(a["hide"])

report = {"save": SAVE, "meshes": {}}
for o in coll.objects:
    if o.type != "MESH" or not o.data.shape_keys:
        continue
    me = o.data
    kb = me.shape_keys.key_blocks
    keys = [k for k in dict.fromkeys(wanted) if k in kb]
    if not keys:
        if SAVE and "UVDiscard" in me.uv_layers:
            me.uv_layers.remove(me.uv_layers["UVDiscard"])
            if "uv_discard" in me:
                del me["uv_discard"]
        continue
    if len(keys) > 15:
        raise SystemExit(f"{o.name}: {len(keys)} discard parts, Poiyomi has 15 usable tiles")
    basis = kb[0]
    moved = {k: {i for i, (a, b) in enumerate(zip(kb[k].data, basis.data)) if (a.co - b.co).length > EPS} for k in keys}
    face_parts = {}
    for p in me.polygons:
        hits = [k for k in keys if all(v in moved[k] for v in p.vertices)]
        if hits:
            face_parts[p.index] = hits
    sizes = {k: sum(1 for h in face_parts.values() if k in h) for k in keys}
    assign, overlaps = {}, {}
    for f, hits in face_parts.items():
        assign[f] = min(hits, key=lambda k: sizes[k])
        if len(hits) > 1:
            n = " & ".join(sorted(hits)); overlaps[n] = overlaps.get(n, 0) + 1
    partial = {k: sum(1 for p in me.polygons if any(v in moved[k] for v in p.vertices)
                      and not all(v in moved[k] for v in p.vertices)) for k in keys}
    tiles = {k: [(i + 1) // 4, (i + 1) % 4] for i, k in enumerate(keys)}  # [row, column]
    if SAVE:
        uv = me.uv_layers.get("UVDiscard") or me.uv_layers.new(name="UVDiscard", do_init=False)
        render = next(l for l in me.uv_layers if l.active_render)
        for p in me.polygons:
            r, c = tiles[assign[p.index]] if p.index in assign else (0, 0)
            for li in p.loop_indices:
                uv.data[li].uv = (c + 0.5, r + 0.5)
        me.uv_layers.active = me.uv_layers[render.name]
        me["uv_discard"] = json.dumps(tiles)
    report["meshes"][o.name] = {"tiles": tiles, "faces": sizes, "overlaps": overlaps, "partialFaces": partial}

if SAVE:
    bpy.ops.wm.save_mainfile()
print("JSONRESULT" + json.dumps(report))
