"""Export the avatar FBX files with the blend's own collection exporters, then re-import them to check.

  blender -b <file.blend> --python blender/export.py -- <avatar.json> [unity] [spp]

Uses the FBX collection exporters set up on the collections (config.blender.unityCollection / sppCollection), so
the export settings stay in the blend. Before overwriting the Unity FBX a dated copy is kept in
<source>/backups/ (outside Assets, so Unity doesn't import it).
"""
import bpy, datetime, json, os, shutil, sys

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
cfg_path = os.path.abspath(args[0])
cfg = json.load(open(cfg_path, encoding="utf-8-sig"))
base = os.path.dirname(cfg_path)
bl = cfg.get("blender", {})
which = [a for a in args[1:] if a in ("unity", "spp")] or ["unity", "spp"]
names = {"unity": bl.get("unityCollection", "unity"), "spp": bl.get("sppCollection", "spp")}

report = {}
for kind in which:
    coll = bpy.data.collections[names[kind]]
    if not coll.exporters:
        raise SystemExit(f"collection '{coll.name}' has no FBX exporter")
    path = bpy.path.abspath(coll.exporters[0].export_properties.filepath)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if kind == "unity" and os.path.exists(path):
        bdir = os.path.join(base, "backups"); os.makedirs(bdir, exist_ok=True)
        stamp = datetime.datetime.now().strftime("%Y-%m-%d_%H%M")
        shutil.copy2(path, os.path.join(bdir, f"{os.path.splitext(os.path.basename(path))[0]}_{stamp}.fbx"))
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    for o in coll.objects:
        o.hide_set(False); o.select_set(True)
    arm = next((o for o in coll.objects if o.type == "ARMATURE"), None)
    if arm:
        bpy.context.view_layer.objects.active = arm
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection.children[coll.name]
    with bpy.context.temp_override(collection=coll):
        bpy.ops.collection.exporter_export(index=0)
    report[kind] = {"path": path, "size": os.path.getsize(path)}

for kind, r in report.items():
    bpy.ops.wm.read_homefile(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=r["path"])
    r["contents"] = {o.name: ({"verts": len(o.data.vertices), "keys": len(o.data.shape_keys.key_blocks) if o.data.shape_keys else 0,
                               "materials": [s.material.name if s.material else None for s in o.material_slots],
                               "uvLayers": [l.name for l in o.data.uv_layers]}
                              if o.type == "MESH" else {"bones": len(o.data.bones)})
                     for o in bpy.data.objects if o.type in ("MESH", "ARMATURE")}
print("JSONRESULT" + json.dumps(report))
