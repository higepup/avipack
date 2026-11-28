"""Scan the exported textures and record them in <name>.derived.json ("textureSets").

  python substance_painter/textures.py <avatar.json> [painter_result.json]

For each texture set: every exported map with its absolute path and whether it carries content (a single-colour
map carries none and is not assigned anywhere), and whether the BaseMap alpha is used (-> cutout material).
Channel lists / resolution come from the Painter export result when given.
"""
import json, os, sys
from PIL import Image

cfg_path = os.path.abspath(sys.argv[1])
cfg = json.load(open(cfg_path, encoding="utf-8-sig"))
base = os.path.dirname(cfg_path)
tex_dir = os.path.normpath(os.path.join(base, cfg["painter"]["texturesOut"]))
derived_path = os.path.join(base, cfg["name"] + ".derived.json")
derived = json.load(open(derived_path, encoding="utf-8")) if os.path.exists(derived_path) else {}
painter = json.load(open(sys.argv[2], encoding="utf-8")) if len(sys.argv) > 2 and os.path.exists(sys.argv[2]) else {}
info = {t["name"]: t for t in painter.get("textureSets", [])}

MAPS = {"BaseMap": "{s}_BaseMap.png", "Normal": "{s}_Normal.png", "PoiyomiRnS": "{s}_PoiyomiRnS.png",
        "Emission": "{s}_Emission.png", "PoiyomiMasks": "{s}_PoiyomiMasks.png",
        "XiexeMetallicGloss": "Resonite/{s}_XiexeMetallicGloss.png", "Occlusion": "Resonite/{s}_Occlusion.png",
        "ShadowRampMask": "Resonite/{s}_ShadowRampMask.png", "OutlineMask": "Resonite/{s}_OutlineMask.png"}

def analyse(p):
    im = Image.open(p)
    ex = im.getextrema()
    ex = ex if isinstance(ex[0], tuple) else [ex]
    content = not all(a == b for a, b in ex)
    alpha = im.mode == "RGBA" and ex[3][0] < 255
    return content, alpha

sets = sorted({f[: -len("_BaseMap.png")] for f in os.listdir(tex_dir) if f.endswith("_BaseMap.png")})
out = []
for s in sets:
    maps = []
    alpha_used = False
    for kind, pattern in MAPS.items():
        p = os.path.join(tex_dir, pattern.format(s=s))
        if not os.path.exists(p):
            continue
        content, alpha = analyse(p)
        if kind == "BaseMap":
            alpha_used = alpha
        maps.append({"kind": kind, "path": os.path.abspath(p), "hasContent": content})
    t = info.get(s, {})
    out.append({"name": s, "maps": maps, "alphaUsed": alpha_used,
                "channels": t.get("channels", []), "resolution": t.get("resolution", 0)})
derived["texturesDir"] = tex_dir
derived["textureSets"] = out
json.dump(derived, open(derived_path, "w", encoding="utf-8"), indent=1)
print(f"{len(out)} texture sets recorded: " + ", ".join(f"{t['name']}({sum(m['hasContent'] for m in t['maps'])} maps)" for t in out))
