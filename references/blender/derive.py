"""Read an avatar blend and write the "blender" part of <name>.derived.json.

  blender -b <file.blend> --python blender/derive.py -- <avatar.json>

Collected per mesh of the export collection (config.blender.unityCollection, default "unity"):
  material slots (order), shape keys (order), the shape keys Resonite keeps (keys that move no vertex are dropped
  on import, so their indices shift), the section each key sits in (Blender "-----" separator keys), UV layers,
  UV-discard tiles written by uv_discard.py, armature bones.
Per material: backface culling (-> single/double sided) and render method (-> blend).
Nothing in the blend is changed.
"""
import bpy, json, os, sys

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
cfg_path = os.path.abspath(args[0])
cfg = json.load(open(cfg_path, encoding="utf-8-sig"))
base = os.path.dirname(cfg_path)
bl = cfg.get("blender", {})
coll = bpy.data.collections[bl.get("unityCollection", "unity")]
EPS = 1e-6

meshes, materials, bones, parents = [], {}, [], []
for o in coll.objects:
    if o.type == "ARMATURE" and not bones:
        bones = [b.name for b in o.data.bones]
        parents = [{"name": b.name, "parent": b.parent.name if b.parent else ""} for b in o.data.bones]
    if o.type != "MESH":
        continue
    me = o.data
    keys, reso_keys, sections = [], [], []
    if me.shape_keys:
        kb = me.shape_keys.key_blocks
        basis = kb[0]
        section = ""
        for k in kb[1:]:
            keys.append(k.name)
            if k.name.startswith("---"):
                section = k.name.strip("- ").strip()
            sections.append(section)
            if any((a.co - b.co).length > EPS for a, b in zip(k.data, basis.data)):
                reso_keys.append(k.name)
    tiles = json.loads(me.get("uv_discard", "{}")) if "uv_discard" in me else {}
    layers = [l.name for l in me.uv_layers]
    meshes.append({
        "name": o.name,
        "materials": [s.material.name if s.material else "" for s in o.material_slots],
        "shapeKeys": keys,
        "shapeKeySections": sections,
        "resoniteShapeKeys": reso_keys,
        "uvLayers": layers,
        "discardUV": layers.index("UVDiscard") if "UVDiscard" in layers else -1,
        "discardTiles": [{"shapeKey": k, "row": v[0], "column": v[1]} for k, v in tiles.items()],
        "vertices": len(me.vertices),
    })
    for s in o.material_slots:
        m = s.material
        if not m or m.name in materials:
            continue
        method = getattr(m, "surface_render_method", None) or getattr(m, "blend_method", "")
        materials[m.name] = {
            "name": m.name,
            "doubleSided": not m.use_backface_culling,
            "renderMethod": str(method),
        }

out_path = os.path.join(base, cfg["name"] + ".derived.json")
derived = json.load(open(out_path, encoding="utf-8")) if os.path.exists(out_path) else {}
derived["name"] = cfg["name"]
derived["blend"] = bpy.data.filepath
derived["meshes"] = meshes
derived["materials"] = list(materials.values())
derived["bones"] = bones
derived["boneParents"] = parents
json.dump(derived, open(out_path, "w", encoding="utf-8"), indent=1)
print("JSONRESULT" + json.dumps({"derived": out_path, "meshes": len(meshes), "materials": len(materials), "bones": len(bones)}))
