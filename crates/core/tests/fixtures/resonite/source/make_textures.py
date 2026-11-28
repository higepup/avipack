"""Write the 64 px test textures used by avipack-references.ts (needs Pillow).

  python make_textures.py <out folder>
"""
import math
import sys

from PIL import Image

out = sys.argv[1]
N = 64


def img(name, mode, f):
    im = Image.new(mode, (N, N))
    im.putdata([f(x, y) for y in range(N) for x in range(N)])
    im.save(f"{out}/{name}.png")


cols = {"xiexe": (230, 120, 160), "metallic": (120, 180, 230), "specular": (140, 220, 140),
        "dsmetallic": (230, 200, 90), "dsspecular": (180, 140, 230)}
for k, (r, g, b) in cols.items():
    # checker albedo; alpha: left 12 columns transparent (for cutout / blend tests)
    img(f"{k}_albedo", "RGBA", lambda x, y, r=r, g=g, b=b:
        ((r, g, b) if ((x // 8 + y // 8) % 2) else (r // 2, g // 2, b // 2)) + ((0 if x < 12 else 255),))


def nrm(x, y):
    a = math.sin(x / N * 6.28 * 2) * 0.4
    return (int((a * 0.5 + 0.5) * 255), 128, int(math.sqrt(1 - a * a) * 0.5 * 255 + 127))


img("normal", "RGB", nrm)
img("metallicgloss", "RGBA", lambda x, y: (int(x / N * 255), 0, 0, int(y / N * 255)))
img("metallic", "RGBA", lambda x, y: (int(x / N * 255), 0, 0, int(y / N * 255)))
img("specular", "RGBA", lambda x, y: (200, 200, 200, int(y / N * 255)))
img("emission", "RGB", lambda x, y: ((255, 80, 0) if (x - 32) ** 2 + (y - 32) ** 2 < 100 else (0, 0, 0)))
img("occlusion", "L", lambda x, y: int(255 - 100 * (abs(x - 32) / 32)))
img("height", "L", lambda x, y: int(((x // 16) % 2) * 255))
img("outlinemask", "L", lambda x, y: 255 if y > 32 else 0)
img("shadowrampmask", "L", lambda x, y: int(x / N * 255))
