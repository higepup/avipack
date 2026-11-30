"""Dev testing only (task 036): build the Unity reference avatar in a copy of the Unity 2022.3 test project and
collect what Unity wrote as fixtures (doc/unity_formats.md).

  cargo run -p avipack-core --example unity_test_package -- <out> --reference
  python test/unity2022/reference_build.py --project <test project> --package <out>/avipack-reference.unitypackage
         [--fixtures crates/core/tests/fixtures/unity2022-reference] [--copy <folder>] [--sync] [--no-library]
         [--unity <Unity.exe>] [--unity-version <version>]

--unity-version picks another editor than the project's (6 for Unity 6, as import_check.py): the copy is then
<temp>/avipack-unity6/<project name> (the one import_check.py upgrades) and the fixtures default to
crates/core/tests/fixtures/unity6-reference.

The project is only read and copied like import_check.py does (same copy, same rules). In the copy, Assets/Avipack
is replaced by the package's files (extracted, so Unity imports them on start), test/unity2022/Editor/
AvipackReference.cs is installed, and Unity runs AvipackReference.Builder.Run in batchmode. Then the fixtures folder
is rewritten as a small Unity project: everything under Assets/Avipack (prefabs, materials, .meta files, the FBX
and the textures), the .meta files of the scripts / DLLs / shader the prefabs and materials reference, a stub of
the Poiyomi shader (its name line only), the dependency package.json files, ProjectVersion.txt, and Unity's report
(`reference.json`) with the hash search results added.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import uuid
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_check as ic  # noqa: E402

REPO = os.path.normpath(os.path.join(HERE, "..", ".."))
BUILDER = os.path.join(HERE, "Editor", "AvipackReference.cs")
BUILDER_DEST = os.path.join("Assets", "AvipackReferenceBuilder", "Editor", "AvipackReference.cs")
FIXTURES = os.path.join(REPO, "crates", "core", "tests", "fixtures")
DEFAULT_FIXTURES = os.path.join(FIXTURES, "unity2022-reference")
PACKAGES = ["com.vrchat.base", "com.vrchat.avatars", "com.vrcfury.vrcfury", "com.poiyomi.toon"]
GUID_RE = re.compile(r"guid: ([0-9a-f]{32})")


def extract(package, copy):
    """Writes the package's assets at their project paths (with the package's .meta)."""
    entries = {}
    with tarfile.open(package, "r:gz") as tar:
        for m in tar.getmembers():
            parts = m.name.strip("./").split("/")
            if len(parts) == 2 and m.isfile():
                entries.setdefault(parts[0], {})[parts[1]] = tar.extractfile(m).read()
    for guid, e in entries.items():
        path = e["pathname"].decode("utf-8").splitlines()[0].strip()
        if not path.startswith("Assets/"):
            ic.fail(f"package path outside Assets: {path}")
        dst = os.path.join(copy, *path.split("/"))
        if "asset" in e:
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, "wb") as f:
                f.write(e["asset"])
        else:
            os.makedirs(dst, exist_ok=True)
        with open(dst + ".meta", "wb") as f:
            f.write(e["asset.meta"])


def fbx_objects(path):
    """(kind, name) of every Model node (kind Null / LimbNode / Mesh) and every mesh Geometry ("Geometry") of a
    binary FBX, in file order."""
    with open(path, "rb") as f:
        d = f.read()
    if d[:20] != b"Kaydara FBX Binary  ":
        ic.fail(f"{path} is not a binary FBX")
    big = struct.unpack_from("<I", d, 23)[0] >= 7500

    def prop(p):
        t = chr(d[p]); p += 1
        if t in "YCILFD":
            fmt = {"Y": "<h", "C": "<?", "I": "<i", "L": "<q", "F": "<f", "D": "<d"}[t]
            return struct.unpack_from(fmt, d, p)[0], p + struct.calcsize(fmt)
        if t in "SR":
            n = struct.unpack_from("<I", d, p)[0]
            return d[p + 4:p + 4 + n], p + 4 + n
        n, enc, cl = struct.unpack_from("<3I", d, p)
        return None, p + 12 + cl

    def node(p):
        if big:
            end, count, _ = struct.unpack_from("<3Q", d, p); p += 24
        else:
            end, count, _ = struct.unpack_from("<3I", d, p); p += 12
        name = d[p + 1:p + 1 + d[p]].decode(); p += 1 + d[p]
        if end == 0:
            return None, p
        props = []
        for _ in range(count):
            v, p = prop(p)
            props.append(v)
        kids = []
        while p < end:
            k, p = node(p)
            if k is None:
                break
            kids.append(k)
        return (name, props, kids), end

    pos, out = 27, []
    while True:
        n, pos = node(pos)
        if n is None:
            break
        if n[0] != "Objects":
            continue
        for o in n[2]:
            if o[0] in ("Model", "Geometry") and len(o[1]) >= 3:
                name = o[1][1].split(b"\x00\x01")[0].decode("utf-8")
                kind = o[1][2].decode()
                if o[0] == "Model":
                    out.append((kind, name))
                elif kind == "Mesh":
                    out.append(("Geometry", name))
    return out


def gen1_table(fbx):
    """internalIDToNameTable entries (class id, name, id) for a model imported with fileIdsGeneration 1: every
    GameObject and Transform (one per Model node), SkinnedMeshRenderer (Mesh models) and Mesh (mesh geometry),
    with Unity's own generation 1 id xxHash64("Type:<class>-><name><n>"); n counts earlier objects of the same
    class and name. The root (//RootNode) is left out: a name table entry for it is not used."""
    count, out = {}, []

    def add(cls, cname, name):
        n = count.get((cls, name), 0)
        count[(cls, name)] = n + 1
        out.append((cls, name, gen1_file_id(cname, name, n)))

    for kind, name in fbx_objects(fbx):
        if kind == "Geometry":
            add(43, "Mesh", name)
            continue
        add(1, "GameObject", name)
        add(4, "Transform", name)
        if kind == "Mesh":
            add(137, "SkinnedMeshRenderer", name)
    return out


def prepare_gen1(copy):
    """Assets/Avipack/AvipackReference/Gen1/AvipackReference.fbx: the reference FBX with fileIdsGeneration 1 and
    the name table, a fixed GUID (so the fixtures stay the same between runs)."""
    src = os.path.join(copy, "Assets", "Avipack", "AvipackReference", "AvipackReference.fbx")
    folder = os.path.join(os.path.dirname(src), "Gen1")
    os.makedirs(folder, exist_ok=True)
    dst = os.path.join(folder, "AvipackReference.fbx")
    shutil.copyfile(src, dst)
    with open(src + ".meta", encoding="utf-8") as f:
        meta = f.read()
    guid = uuid.uuid5(uuid.UUID("a8c904c2-f280-4afc-b430-ee1d52573c16"), "avipack-reference-gen1").hex
    meta = GUID_RE.sub("guid: " + guid, meta, count=1)
    meta = meta.replace("fileIdsGeneration: 2", "fileIdsGeneration: 1")
    table = "".join(f"  - first:\n      {cls}: {fid}\n    second: {name}\n" for cls, name, fid in gen1_table(dst))
    if "  internalIDToNameTable: []\n" not in meta:
        ic.fail("the model .meta has no empty internalIDToNameTable")
    meta = meta.replace("  internalIDToNameTable: []\n", "  internalIDToNameTable:\n" + table)
    with open(dst + ".meta", "w", encoding="utf-8", newline="\n") as f:
        f.write(meta)
    for d in (folder,):
        with open(d + ".meta", "w", encoding="utf-8", newline="\n") as f:
            g = uuid.uuid5(uuid.UUID("a8c904c2-f280-4afc-b430-ee1d52573c16"), "avipack-reference-gen1-folder").hex
            f.write(f"fileFormatVersion: 2\nguid: {g}\nfolderAsset: yes\nDefaultImporter:\n  externalObjects: {{}}\n"
                    "  userData: \n  assetBundleName: \n  assetBundleVariant: \n")


MINIMAL_MAT = """%YAML 1.1
%TAG !u! tag:unity3d.com,2011:
--- !u!21 &2100000
Material:
  serializedVersion: 8
  m_ObjectHideFlags: 0
  m_CorrespondingSourceObject: {{fileID: 0}}
  m_PrefabInstance: {{fileID: 0}}
  m_PrefabAsset: {{fileID: 0}}
  m_Name: Minimal
  m_Shader: {{fileID: 4800000, guid: e9f30272e2d12c945851329f504df73d, type: 3}}
  m_ValidKeywords: []
  m_InvalidKeywords: []
  m_CustomRenderQueue: 2450
  stringTagMap:
    RenderType: TransparentCutout
  m_SavedProperties:
    serializedVersion: 3
    m_TexEnvs:
    - _MainTex:
        m_Texture: {{fileID: 2800000, guid: {base}, type: 3}}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
    m_Ints: []
    m_Floats:
    - _Mode: 1
    - _Cull: 0
    - _Cutoff: 0.4
    m_Colors:
    - _Color: {{r: 1, g: 0.5, b: 0.5, a: 1}}
"""


def prepare_minimal_material(copy):
    """Materials/Minimal.mat: a hand-written Poiyomi material with only the properties set (is that enough for
    Unity?). Returns its path and bytes, to check that Unity left it as written."""
    root = os.path.join(copy, "Assets", "Avipack", "AvipackReference")
    with open(os.path.join(root, "Textures", "Body_BaseColor.png.meta"), encoding="utf-8") as f:
        base = GUID_RE.search(f.read()).group(1)
    os.makedirs(os.path.join(root, "Materials"), exist_ok=True)
    path = os.path.join(root, "Materials", "Minimal.mat")
    data = MINIMAL_MAT.format(base=base).encode("utf-8")
    with open(path, "wb") as f:
        f.write(data)
    guid = uuid.uuid5(uuid.UUID("a8c904c2-f280-4afc-b430-ee1d52573c16"), "avipack-reference-minimal-mat").hex
    with open(path + ".meta", "w", encoding="utf-8", newline="\n") as f:
        f.write(f"fileFormatVersion: 2\nguid: {guid}\nNativeFormatImporter:\n  externalObjects: {{}}\n"
                "  mainObjectFileID: 2100000\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n")
    return path, data


def install_builder(copy):
    dst = os.path.join(copy, BUILDER_DEST)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(BUILDER, dst)


# --- hashed fileID search (MD4 etc.; Hash128 candidates run in the C# builder) ---

def md4(data):
    """Pure-Python MD4 (RFC 1320); hashlib's is often missing with OpenSSL 3."""
    def f(x, y, z): return (x & y) | (~x & z)
    def g(x, y, z): return (x & y) | (x & z) | (y & z)
    def h(x, y, z): return x ^ y ^ z
    def rol(v, s): v &= 0xFFFFFFFF; return ((v << s) | (v >> (32 - s))) & 0xFFFFFFFF
    msg = bytearray(data) + b"\x80"
    while len(msg) % 64 != 56:
        msg += b"\x00"
    msg += struct.pack("<Q", (len(data) * 8) & 0xFFFFFFFFFFFFFFFF)
    a, b, c, d = 0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476
    for off in range(0, len(msg), 64):
        x = struct.unpack("<16I", msg[off:off + 64])
        aa, bb, cc, dd = a, b, c, d
        for i in (0, 4, 8, 12):
            a = rol(a + f(b, c, d) + x[i], 3); d = rol(d + f(a, b, c) + x[i + 1], 7)
            c = rol(c + f(d, a, b) + x[i + 2], 11); b = rol(b + f(c, d, a) + x[i + 3], 19)
        for i in (0, 1, 2, 3):
            a = rol(a + g(b, c, d) + x[i] + 0x5A827999, 3); d = rol(d + g(a, b, c) + x[i + 4] + 0x5A827999, 5)
            c = rol(c + g(d, a, b) + x[i + 8] + 0x5A827999, 9); b = rol(b + g(c, d, a) + x[i + 12] + 0x5A827999, 13)
        for i in (0, 2, 1, 3):
            a = rol(a + h(b, c, d) + x[i] + 0x6ED9EBA1, 3); d = rol(d + h(a, b, c) + x[i + 8] + 0x6ED9EBA1, 9)
            c = rol(c + h(d, a, b) + x[i + 4] + 0x6ED9EBA1, 11); b = rol(b + h(c, d, a) + x[i + 12] + 0x6ED9EBA1, 15)
        a, b, c, d = (a + aa) & 0xFFFFFFFF, (b + bb) & 0xFFFFFFFF, (c + cc) & 0xFFFFFFFF, (d + dd) & 0xFFFFFFFF
    return struct.pack("<4I", a, b, c, d)


M64 = (1 << 64) - 1
XP1, XP2, XP3, XP4, XP5 = (11400714785074694791, 14029467366897019727, 1609587929392839161, 9650029242287828579,
                           2870177450012600261)


def xxh64(data, seed=0):
    """Pure-Python xxHash64."""
    def rotl(x, r): return ((x << r) | (x >> (64 - r))) & M64
    def rnd(acc, v): return (rotl((acc + v * XP2) & M64, 31) * XP1) & M64
    def merge(acc, v): return ((acc ^ rnd(0, v)) * XP1 + XP4) & M64
    n, i = len(data), 0
    if n >= 32:
        v = [(seed + XP1 + XP2) & M64, (seed + XP2) & M64, seed, (seed - XP1) & M64]
        while i + 32 <= n:
            v = [rnd(acc, x) for acc, x in zip(v, struct.unpack_from("<4Q", data, i))]
            i += 32
        h = (rotl(v[0], 1) + rotl(v[1], 7) + rotl(v[2], 12) + rotl(v[3], 18)) & M64
        for x in v:
            h = merge(h, x)
    else:
        h = (seed + XP5) & M64
    h = (h + n) & M64
    while i + 8 <= n:
        h = (rotl(h ^ rnd(0, struct.unpack_from("<Q", data, i)[0]), 27) * XP1 + XP4) & M64
        i += 8
    if i + 4 <= n:
        h = (rotl(h ^ ((struct.unpack_from("<I", data, i)[0] * XP1) & M64), 23) * XP2 + XP3) & M64
        i += 4
    while i < n:
        h = (rotl(h ^ ((data[i] * XP5) & M64), 11) * XP1) & M64
        i += 1
    h ^= h >> 33
    h = (h * XP2) & M64
    h ^= h >> 29
    h = (h * XP3) & M64
    h ^= h >> 32
    return h


def gen1_file_id(class_name, name, index=0):
    """fileID of an object inside a model imported with fileIdsGeneration 1: xxHash64 of
    "Type:<class>-><name><index>" as a signed int64, the root object named "//RootNode" (found in task 036). With
    fileIdsGeneration 2 only Meshes follow it."""
    v = xxh64(f"Type:{class_name}->{name}{index}".encode("utf-8"))
    return v - (1 << 64) if v >= 1 << 63 else v


def mesh_file_id(name, index=0):
    return gen1_file_id("Mesh", name, index)


def script_file_id(namespace, name):
    """fileID of a MonoScript inside a DLL: the first 4 bytes of MD4("s\\0\\0\\0" + namespace + name), little
    endian int32 (the known Unity rule; checked against the prefabs in hash_search)."""
    return struct.unpack("<i", md4(b"s\0\0\0" + (namespace + name).encode("utf-8"))[:4])[0]


def ints_of(digest):
    out = set()
    for off in range(0, len(digest) - 7, 8):
        chunk = digest[off:off + 8]
        out.add(struct.unpack("<q", chunk)[0])
        out.add(struct.unpack(">q", chunk)[0])
    if len(digest) >= 16:
        out.add(struct.unpack("<q", digest[:8])[0] ^ struct.unpack("<q", digest[8:16])[0])
    return out


def hash_search(fbx_objects):
    """Tries string / hash combinations for the model's file ids; returns the hits."""
    ids = {o["fileId"]: o for o in fbx_objects}
    hashes = {
        "md4": md4,
        "md5": lambda b: hashlib.md5(b).digest(),
        "sha1": lambda b: hashlib.sha1(b).digest(),
        "sha256": lambda b: hashlib.sha256(b).digest(),
        "xxh64": lambda b: struct.pack("<Q", xxh64(b)),
    }
    hits, tried = [], 0
    for o in fbx_objects:
        name, typ, cls = o["name"], o["type"], o["classId"]
        path = o["path"] or name
        rel = path.split("/", 1)[1] if "/" in path else ""
        subjects = {name, path, rel, "/" + rel, "//RootNode/" + rel, "//RootNode" + ("/" + rel if rel else "")}
        strings = set()
        for s in subjects:
            for t in {typ, str(cls), "UnityEngine." + typ}:
                for idx in ("", "0", "1"):
                    strings |= {f"Type:{t}->{s}{idx}", f"{t}->{s}{idx}", f"{t}:{s}{idx}", f"{t}{s}{idx}"}
            strings.add(s)
        for s in strings:
            for enc in ("utf-8", "utf-16-le"):
                data = s.encode(enc)
                for hn, fn in hashes.items():
                    tried += 1
                    for v in ints_of(fn(data)):
                        for cand in (v, v & 0x7FFFFFFFFFFFFFFF, -v):
                            if cand in ids:
                                hits.append({"string": s, "encoding": enc, "hash": hn, "fileId": cand,
                                             "object": f"{ids[cand]['type']} {ids[cand]['path']}"})
    return {"tried": tried, "hits": hits}


# --- fixtures ---

def meta_index(copy):
    """guid -> project path of every .meta under Packages/ (the VCC packages are embedded there)."""
    out = {}
    for folder, _, files in os.walk(os.path.join(copy, "Packages")):
        for n in files:
            if not n.endswith(".meta"):
                continue
            p = os.path.join(folder, n)
            with open(p, encoding="utf-8", errors="replace") as f:
                m = GUID_RE.search(f.read(400))
            if m:
                out[m.group(1)] = os.path.relpath(p[:-5], copy).replace(os.sep, "/")
    return out


SMALL_KEYS = ["unityVersion", "runner", "fbx", "gen1Fbx", "materials", "minimalMaterial", "variantRemoval", "nameTable",
              "meshFileIdRule", "gen1FileIdRule", "gen1TableUsed", "log", "referencedOutsideAssets"]


def small_skip(rel):
    """Files the small fixture (Unity 6) leaves out: the binaries (FBX, PNG; the 2022.3 fixture has the same bytes,
    their .meta files are kept), the generation 2 avatar, the name table copies and the notes. Kept: the generation
    1 avatar, the materials, the textures' and the FBX's .meta files."""
    parts = rel.replace(os.sep, "/").split("/")
    inner = parts[3:]  # below Assets/Avipack/AvipackReference
    if not inner:
        return False
    if rel.endswith((".fbx", ".png")):
        return True
    name = inner[0][:-5] if inner[0].endswith(".meta") else inner[0]
    if name.startswith(("NameTable", "notes.txt")):
        return True
    return len(inner) == 1 and name.endswith(".prefab")


def collect(copy, fixtures, report, small=False):
    """Rewrites the fixtures folder (its README.md is kept). `small` (Unity 6): only what small_skip keeps, and a
    reference.json with the SMALL_KEYS (name table results left out)."""
    readme = None
    if os.path.exists(os.path.join(fixtures, "README.md")):
        with open(os.path.join(fixtures, "README.md"), "rb") as f:
            readme = f.read()
    if os.path.exists(fixtures):
        shutil.rmtree(fixtures)
    os.makedirs(fixtures)
    if readme is not None:
        with open(os.path.join(fixtures, "README.md"), "wb") as f:
            f.write(readme)
    src_root = os.path.join(copy, "Assets", "Avipack")
    for folder, _, files in os.walk(src_root):
        for n in files:
            src = os.path.join(folder, n)
            rel = os.path.relpath(src, copy)
            if n.endswith(".fbx") and ("NameTable" in rel or "Gen1" in rel):
                continue  # the same bytes as the main FBX; only its .meta matters
            if n.startswith("Minimal.mat"):
                continue  # written by this script (MINIMAL_MAT); Unity saved it again in full (see reference.json)
            if small and small_skip(rel):
                continue
            dst = os.path.join(fixtures, rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(src, dst)
    shutil.copyfile(os.path.join(copy, "Assets", "Avipack.meta"), os.path.join(fixtures, "Assets", "Avipack.meta"))
    src_root = os.path.join(fixtures, "Assets", "Avipack")
    if small:
        report = {k: report[k] for k in SMALL_KEYS if k in report}
        report["nameTable"] = [{k: v for k, v in t.items() if k != "results"} for t in report.get("nameTable", [])]

    # what the prefabs and materials reference outside Assets/: keep only those .meta files
    index = meta_index(copy)
    used = set()
    for folder, _, files in os.walk(src_root):
        for n in files:
            if n.endswith((".prefab", ".mat")):
                with open(os.path.join(folder, n), encoding="utf-8") as f:
                    used |= set(GUID_RE.findall(f.read()))
    refs = {}
    for guid in sorted(used):
        path = index.get(guid)
        if not path:
            continue
        refs[guid] = path
        dst = os.path.join(fixtures, *path.split("/"))
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copyfile(os.path.join(copy, *path.split("/")) + ".meta", dst + ".meta")
        if path.endswith(".shader"):
            with open(os.path.join(copy, *path.split("/")), encoding="utf-8", errors="replace") as f:
                first = next(l for l in f if l.strip().startswith("Shader"))
            with open(dst, "w", encoding="utf-8", newline="\n") as f:
                f.write("// Stub for the reader tests (task 036): only the name line of the shipped shader.\n")
                f.write(first.rstrip() + "\n{\n}\n")
    for pkg in PACKAGES:
        src = os.path.join(copy, "Packages", pkg, "package.json")
        if os.path.exists(src):
            dst = os.path.join(fixtures, "Packages", pkg, "package.json")
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(src, dst)
    os.makedirs(os.path.join(fixtures, "ProjectSettings"), exist_ok=True)
    shutil.copyfile(os.path.join(copy, "ProjectSettings", "ProjectVersion.txt"),
                    os.path.join(fixtures, "ProjectSettings", "ProjectVersion.txt"))
    report["referencedOutsideAssets"] = refs
    with open(os.path.join(fixtures, "reference.json"), "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(report, indent=1, ensure_ascii=False) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--project", required=True, help="the Unity 2022.3 test project (only read)")
    ap.add_argument("--package", required=True, help="avipack-reference.unitypackage from unity_test_package")
    ap.add_argument("--fixtures", help="default: fixtures/unity2022-reference, fixtures/unity6-reference for Unity 6")
    ap.add_argument("--copy")
    ap.add_argument("--sync", action="store_true")
    ap.add_argument("--no-library", action="store_true")
    ap.add_argument("--quiet", type=int, default=120)
    ap.add_argument("--unity")
    ap.add_argument("--unity-version", help="editor version to run, or its start (6000.0.85f2, 6, 2022.3; default: "
                                            "the project's)")
    ap.add_argument("--timeout", type=int, default=3600)
    a = ap.parse_args()

    project = os.path.abspath(a.project)
    unity, ed_version, copy, library = ic.setup(project, a.unity, a.unity_version, a.copy, a.no_library)
    line = ic.version_line(ed_version) or "2022"
    fixtures = a.fixtures or (DEFAULT_FIXTURES if line == "2022" else os.path.join(FIXTURES, f"unity{line}-reference"))
    ic.copy_project(project, copy, a.sync, library, a.quiet)
    extra = ic.unity_args(copy, ed_version)

    avipack = os.path.join(copy, "Assets", "Avipack")
    shutil.rmtree(avipack, ignore_errors=True)
    if os.path.exists(avipack + ".meta"):
        os.remove(avipack + ".meta")
    extract(a.package, copy)
    prepare_gen1(copy)
    minimal_path, minimal_bytes = prepare_minimal_material(copy)
    install_builder(copy)

    work = os.path.join(os.path.dirname(copy), "runs")
    os.makedirs(work, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out = os.path.join(work, f"{stamp}-reference.json")
    log = os.path.join(work, f"{stamp}-reference-unity.log")
    cmd = [unity, "-batchmode", "-nographics", "-projectPath", copy, "-executeMethod",
           "AvipackReference.Builder.Run", "-avipackOut", out, "-quit", "-logFile", log] + extra
    print("running " + " ".join(cmd), file=sys.stderr)
    t = time.time()
    r = subprocess.run(cmd, timeout=a.timeout)
    print(f"Unity exited with {r.returncode} after {time.time() - t:.0f} s (log: {log})", file=sys.stderr)
    if not os.path.exists(out):
        ic.fail(f"Unity wrote no report; log: {log}\n" + "\n".join(ic.log_lines(log, "Assets/Avipack", a.package)[-40:]))
    with open(out, encoding="utf-8") as f:
        report = json.load(f)
    if "error" in report:
        ic.fail("the builder failed: " + report["error"])
    with open(minimal_path, "rb") as f:
        report.setdefault("minimalMaterial", {})["fileUnchanged"] = f.read() == minimal_bytes
    report["hashSearch"] = hash_search(report["fbx"])
    report["meshFileIdRule"] = [{"mesh": o["name"], "fileId": o["fileId"], "rule": mesh_file_id(o["name"]),
                                 "ok": mesh_file_id(o["name"]) == o["fileId"]}
                                for o in report["fbx"] if o["type"] == "Mesh"]
    # generation 1: every object of the plain copy (NameTable/Gen1, no table) by the rule
    gen1 = next((t for t in report["nameTable"] if t["name"] == "Gen1"), None)
    if gen1:
        rule = []
        for o in gen1["results"]:
            if o["type"] == "Avatar":
                continue
            name = "//RootNode" if o["path"] == o["name"] and "/" not in (o["path"] or "/") else o["name"]
            want = gen1_file_id(o["type"], name)
            rule.append({"object": f"{o['type']} {o['path'] or o['name']}", "fileId": o["fileId"], "rule": want,
                         "ok": want == o["fileId"]})
        report["gen1FileIdRule"] = rule
    # the generation 1 avatar's FBX: Unity used the table, i.e. the rule's ids
    if "gen1Fbx" in report:
        table = {(c, n): fid for c, n, fid in gen1_table(os.path.join(
            copy, "Assets", "Avipack", "AvipackReference", "Gen1", "AvipackReference.fbx"))}
        report["gen1TableUsed"] = [{"object": f"{o['type']} {o['path'] or o['name']}", "fileId": o["fileId"],
                                    "table": table.get((o["classId"], o["name"])),
                                    "ok": table.get((o["classId"], o["name"])) in (None, o["fileId"])}
                                   for o in report["gen1Fbx"]]
    report["runner"] = {"editorVersion": ed_version, "projectVersion": ic.project_version(copy)}
    collect(copy, os.path.abspath(fixtures), report, small=line != "2022")
    print(f"fixtures written to {fixtures}; project copy at {copy}", file=sys.stderr)


if __name__ == "__main__":
    main()
