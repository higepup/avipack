"""Export every texture set of a Painter project with the avipack_poiyomi_xiexe preset (runs INSIDE Painter).

  python substance_painter/remote.py substance_painter/export.py spp=<project.spp> out=<textures dir> result=<result.json>

The project is opened if it isn't already, and is NOT saved. Map layout (PNG 8-bit, infinite padding):
 Unity / Poiyomi Pro
   <set>_BaseMap        RGB basecolor, A opacity                Main Texture (sRGB)
   <set>_Normal         Normal_OpenGL, dithered                 Normal Map (Unity/Poiyomi = OpenGL)
   <set>_PoiyomiRnS     R metallic, G smoothness, B 1, A 1      Reflections & Specular > Packed Maps
   <set>_Emission       RGB emissive                            Emission Map
   <set>_PoiyomiMasks   R user0 (outline) G user1 (speckle/glitter) B user2 (color shift) A user3 (rim)
 Resonite / XiexeToon  (Resonite/ subfolder; MainTexture/NormalMap/EmissionMap reuse the Unity files)
   <set>_XiexeMetallicGloss  R metallic, A smoothness     MetallicGlossMap (Linear)
   <set>_Occlusion           AO (baked x painted)         OcclusionMap (Linear)
   <set>_ShadowRampMask      user4                        ShadowRampMask (Linear)
   <set>_OutlineMask         user0                        OutlineMask (Linear)
Channels a texture set doesn't have export as their default values; textures.py marks those maps as empty.
"""
def _main():
    import json, os, traceback
    import substance_painter.export as spexport
    import substance_painter.project as project
    import substance_painter.textureset as textureset
    spp, out, result = ARGS["spp"], ARGS["out"], ARGS.get("result")

    def d(n, s="L", t="L"): return {"destChannel": t, "srcChannel": s, "srcMapType": "documentMap", "srcMapName": n}
    def v(n, s="L", t="L"): return {"destChannel": t, "srcChannel": s, "srcMapType": "virtualMap", "srcMapName": n}
    def k(n, t): return {"destChannel": t, "srcChannel": "R", "srcMapType": "defaultMap", "srcMapName": n}
    P = {"fileFormat": "png", "bitDepth": "8", "dithering": False, "paddingAlgorithm": "infinite"}
    PN = dict(P, dithering=True)
    maps = [
        {"fileName": "$textureSet_BaseMap", "channels": [d("basecolor", c, c) for c in "RGB"] + [d("opacity", "L", "A")], "parameters": P},
        {"fileName": "$textureSet_Normal", "channels": [v("Normal_OpenGL", c, c) for c in "RGB"], "parameters": PN},
        {"fileName": "$textureSet_PoiyomiRnS", "channels": [d("metallic", "L", "R"), v("Glossiness", "L", "G"), k("white", "B"), k("white", "A")], "parameters": P},
        {"fileName": "$textureSet_Emission", "channels": [d("emissive", c, c) for c in "RGB"], "parameters": P},
        {"fileName": "$textureSet_PoiyomiMasks", "channels": [d("user0", "L", "R"), d("user1", "L", "G"), d("user2", "L", "B"), d("user3", "L", "A")], "parameters": P},
        {"fileName": "Resonite/$textureSet_XiexeMetallicGloss", "channels": [d("metallic", "L", "R"), k("black", "G"), k("black", "B"), v("Glossiness", "L", "A")], "parameters": P},
        {"fileName": "Resonite/$textureSet_Occlusion", "channels": [v("AO_Mixed")], "parameters": P},
        {"fileName": "Resonite/$textureSet_ShadowRampMask", "channels": [d("user4")], "parameters": P},
        {"fileName": "Resonite/$textureSet_OutlineMask", "channels": [d("user0")], "parameters": P},
    ]
    res = {}
    try:
        if not project.is_open() or os.path.normcase(project.file_path()) != os.path.normcase(spp.replace("\\", "/")):
            if project.is_open():
                project.close()
            project.open(spp)
        sets = textureset.all_texture_sets()
        cfg = {"exportShaderParams": False, "exportPath": out.replace("\\", "/"),
               "exportPresets": [{"name": "avipack_poiyomi_xiexe", "maps": maps}],
               "defaultExportPreset": "avipack_poiyomi_xiexe",
               "exportList": [{"rootPath": t.name()} for t in sets],
               "exportParameters": [{"parameters": {"paddingAlgorithm": "infinite"}}]}
        r = spexport.export_project_textures(cfg)
        res = {"status": str(r.status), "message": r.message,
               "textureSets": [{"name": t.name(), "resolution": t.get_resolution().width,
                                "channels": sorted(str(c).split(".")[-1] for c in t.get_stack().all_channels())} for t in sets],
               "files": sorted(os.path.relpath(f, out) for vv in r.textures.values() for f in vv)}
    except Exception:
        res = {"error": traceback.format_exc()}
    if result:
        json.dump(res, open(result, "w"), indent=1)

_main()
