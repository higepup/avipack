"""Dev testing only: import a .unitypackage into a copy of a Unity test project in batchmode and write the check
report (doc/testing/unity.md). Unity 2022.3 (task 028) and Unity 6 (task 027, `--unity-version 6`).

  python test/unity2022/import_check.py --project <test project> [--package <pkg.unitypackage>]
         [--report <report.json>] [--expected <pkg.expected.json>] [--previous <earlier report.json>]
         [--copy <folder>] [--sync] [--clean] [--unity <Unity.exe>] [--unity-version <version>]
         [--root Assets/Avipack]

The project itself is only read: it is copied (without Temp/, Logs/, UserSettings/ and the editor's lock files) to
--copy (default: <system temp>/avipack-unity<2022|6>/<project folder name>), and Unity runs on the copy, so the
project may stay open in the editor. Library/ is copied only after it has been unchanged for --quiet seconds (the
editor may be importing or compiling); --no-library leaves it out and Unity rebuilds it in the copy. A copy made
earlier is reused; --sync copies the project again (mirroring it, so earlier imports are gone), --clean only
removes the --root folder from the copy before importing.

The editor is the project's version unless --unity-version names another one (a version or its start: 6000.0.85f2,
6000, 6 for Unity 6, 2022.3). When it is newer than the project's, the copy is upgraded on its first open (Library/ is
then never copied, the new editor rebuilds it) and kept: later runs reuse the upgraded copy. Without --package the
copy is only opened (upgrade, compile) and the report lists the root and the dependencies Unity loaded.

The report is the C# check's (test/unity/Editor/AvipackCheck.cs) plus what only the runner sees: the Unity log's
lines about the import, and how Unity changed each .meta of the package. With --expected (written next to the
package by `cargo run -p avipack-core --example unity_test_package`) and --previous (the report of an earlier
import into the same copy) it also checks the result and lists what failed under "checks"; the exit code is 1
when a check failed, 2 when the run itself failed.
"""
import argparse
import difflib
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
CHECK_SCRIPT = os.path.join(HERE, "..", "unity", "Editor", "AvipackCheck.cs")
CHECK_DEST = os.path.join("Assets", "AvipackCheck", "Editor", "AvipackCheck.cs")
SKIP_DIRS = {"Temp", "Logs", "UserSettings"}
# Files of the running editor instance; a copy must not look like an open project.
SKIP_FILES = {"EditorInstance.json", "ArtifactDB-lock", "SourceAssetDB-lock", "ilpp.pid", "UnityLockfile"}


def fail(msg):
    print("error: " + msg, file=sys.stderr)
    sys.exit(2)


def norm(p):
    return os.path.normcase(os.path.realpath(os.path.abspath(p)))


def project_version(project):
    try:
        with open(os.path.join(project, "ProjectSettings", "ProjectVersion.txt"), encoding="utf-8") as f:
            m = re.search(r"m_EditorVersion:\s*(\S+)", f.read())
            return m.group(1) if m else None
    except OSError:
        return None


HUB_ROOTS = {
    "win32": [r"C:\Program Files\Unity\Hub\Editor\{v}\Editor\Unity.exe"],
    "darwin": ["/Applications/Unity/Hub/Editor/{v}/Unity.app/Contents/MacOS/Unity"],
}.get(sys.platform, [os.path.expanduser("~/Unity/Hub/Editor/{v}/Editor/Unity")])


def version_line(version):
    """'2022' for 2022.3.x, '6' for Unity 6 (6000.x), else the major number; None when unknown."""
    if not version:
        return None
    major = version.split(".")[0]
    return "6" if major == "6000" else major


def version_key(version):
    return [int(p) if p.isdigit() else p for p in re.findall(r"\d+|[a-z]+", version)]


def version_matches(version, wanted):
    w = "6000" if wanted == "6" else wanted
    return version == w or (version.startswith(w) and not version[len(w)].isdigit())


def hub_editors():
    """version -> executable of every editor in Unity Hub's default folders."""
    out = {}
    for r in HUB_ROOTS:
        prefix, suffix = r.split("{v}")
        for p in glob.glob(r.format(v="*")):
            out[p[len(prefix):len(p) - len(suffix)]] = os.path.normpath(p)
    return out


def editor_version(exe):
    """The version in a Unity Hub editor path (<hub>/Editor/<version>/...), else None."""
    m = re.search(r"[\\/](\d{4}\.\d+\.\d+[a-z]\d+)[\\/]", exe)
    return m.group(1) if m else None


def find_editor(project_version, wanted=None):
    """(executable, version) of the editor to run: `wanted` (a version or its start), else the project's version,
    else the newest 2022.3. AVIPACK_UNITY_2022 / AVIPACK_UNITY_6 name the editor of that line and win over Unity
    Hub's folders."""
    line = version_line(wanted or project_version) or "2022"
    env = os.environ.get({"2022": "AVIPACK_UNITY_2022", "6": "AVIPACK_UNITY_6"}.get(line, ""))
    if env:
        return env, editor_version(env) or wanted or project_version
    editors = hub_editors()
    if not wanted and project_version in editors:
        return editors[project_version], project_version
    found = sorted((v for v in editors if version_matches(v, wanted or "2022.3")), key=version_key)
    return (editors[found[-1]], found[-1]) if found else (None, wanted or project_version)


def find_unity(version):
    """The editor for `version` (Unity Hub's default folders), else the newest 2022.3."""
    return find_editor(version)[0]


def setup(project, unity=None, unity_version=None, copy=None, no_library=False):
    """Picks the editor and the copy for `project`: (executable, editor version, copy folder, copy Library/). The
    copy defaults to <temp>/avipack-unity<2022|6>/<project folder name>. A project of another editor line (2022.3
    opened in Unity 6) gets no Library/ copied: it is rebuilt anyway, and leaving it out keeps the copy's own."""
    version = project_version(project)
    if unity:
        ed_version = editor_version(unity) or unity_version or version
    else:
        unity, ed_version = find_editor(version, unity_version)
    if not unity or not os.path.exists(unity):
        fail(f"no Unity editor found for {unity_version or version} (pass --unity or set AVIPACK_UNITY_2022 / "
             f"AVIPACK_UNITY_6)")
    line = version_line(ed_version) or "2022"
    copy = os.path.abspath(copy or os.path.join(tempfile.gettempdir(), f"avipack-unity{line}",
                                                os.path.basename(project.rstrip("\\/"))))
    pc, cc = norm(project), norm(copy)
    if cc == pc or cc.startswith(pc + os.sep) or pc.startswith(cc + os.sep):
        fail("the copy must be outside the project (Unity never runs on the project itself)")
    other_line = version_line(version) != line
    if other_line and not no_library:
        print(f"the project is a {version} project: its Library/ is not copied, Unity {ed_version} builds its own",
              file=sys.stderr)
    return unity, ed_version, copy, not no_library and not other_line


def unity_args(copy, ed_version):
    """Extra command-line flags for opening `copy` in the editor `ed_version`: when the copy comes from an older
    editor, -accept-apiupdate (without it the API updater doesn't run in batchmode; the upgrade itself needs no
    flag)."""
    before = project_version(copy)
    return ["-accept-apiupdate"] if ed_version and before != ed_version else []


def library_busy(src, quiet):
    """The newest file under Library/ changed less than `quiet` seconds ago (the editor is importing or
    compiling): (path, age) of it, else None. The editor's own lock/instance files are ignored."""
    newest, path = 0.0, None
    for folder, _, files in os.walk(os.path.join(src, "Library")):
        for n in files:
            if n in SKIP_FILES:
                continue
            try:
                m = os.stat(os.path.join(folder, n)).st_mtime
            except OSError:
                continue
            if m > newest:
                newest, path = m, os.path.join(folder, n)
    age = time.time() - newest
    return (path, age) if path and age < quiet else None


def copy_project(src, dst, sync, library, quiet):
    if os.path.exists(dst) and not sync:
        print(f"reusing the copy {dst}", file=sys.stderr)
        return
    if library:
        # Library/ is copied only while the editor leaves it alone: copied mid-write it can be inconsistent.
        busy = library_busy(src, quiet)
        if busy:
            fail(f"{busy[0]} changed {busy[1]:.0f} s ago: the editor is still importing or compiling. Wait until "
                 f"Library/ has been quiet for {quiet} s, or pass --no-library (the copy rebuilds it, slower)")
    print(f"copying {src} -> {dst}", file=sys.stderr)
    t = time.time()
    if sys.platform == "win32":
        # /XD takes folder names (matched at any depth; full paths did not match in tests).
        src, dst = os.path.normpath(src), os.path.normpath(dst)
        cmd = ["robocopy", src, dst, "/MIR" if sync else "/E", "/R:1", "/W:1", "/NFL", "/NDL", "/NJH", "/NJS", "/NP",
               "/XD"] + sorted(SKIP_DIRS | ({"Library"} if not library else set())) + ["/XF"] + sorted(SKIP_FILES)
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode >= 8:
            fail(f"robocopy failed ({r.returncode}): {r.stdout[-2000:]}{r.stderr[-2000:]}")
    else:
        if sync and os.path.exists(dst):
            # Library/ is kept when it isn't copied (as robocopy's /MIR keeps excluded folders).
            for n in os.listdir(dst):
                p = os.path.join(dst, n)
                if n == "Library" and not library:
                    continue
                if os.path.isdir(p) and not os.path.islink(p):
                    shutil.rmtree(p)
                else:
                    os.remove(p)

        def ignore(folder, names):
            top = norm(folder) == norm(src)
            skip = SKIP_DIRS | ({"Library"} if not library else set())
            return [n for n in names if n in SKIP_FILES or (top and n in skip)]

        shutil.copytree(src, dst, ignore=ignore, symlinks=True, dirs_exist_ok=True)
    print(f"copied in {time.time() - t:.0f} s", file=sys.stderr)


def install_check(copy):
    dst = os.path.join(copy, CHECK_DEST)
    with open(CHECK_SCRIPT, "rb") as f:
        code = f.read()
    if os.path.exists(dst):
        with open(dst, "rb") as f:
            if f.read() == code:
                return
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    with open(dst, "wb") as f:
        f.write(code)


def read_package(path):
    """guid -> (pathname, meta text) of every entry."""
    entries = {}
    with tarfile.open(path, "r:gz") as tar:
        for m in tar.getmembers():
            parts = m.name.strip("./").split("/")
            if len(parts) != 2 or not m.isfile():
                continue
            e = entries.setdefault(parts[0], {})
            data = tar.extractfile(m).read().decode("utf-8", "replace")
            if parts[1] == "pathname":
                e["path"] = data.splitlines()[0].strip()
            elif parts[1] == "asset.meta":
                e["meta"] = data
    return entries


def meta_changes(package, copy):
    """How the project's .meta of each package asset differs from the package's (Unity rewrites it on import)."""
    out = []
    for guid, e in sorted(read_package(package).items(), key=lambda kv: kv[1].get("path", "")):
        if "path" not in e:
            continue
        p = os.path.join(copy, e["path"] + ".meta")
        if not os.path.exists(p):
            out.append({"path": e["path"], "guid": guid, "missing": True})
            continue
        with open(p, encoding="utf-8", errors="replace") as f:
            after = f.read()
        before = e.get("meta", "")
        if after.replace("\r\n", "\n") == before.replace("\r\n", "\n"):
            continue
        diff = list(difflib.unified_diff(before.splitlines(), after.splitlines(), "package", "project", n=0,
                                         lineterm=""))
        out.append({"path": e["path"], "guid": guid, "diff": diff[2:]})
    return out


LOG_PATTERNS = re.compile(
    r"(error|exception|warning|failed|avatar|humanoid|importing package|missing|AvipackCheck)", re.I)
LOG_NOISE = re.compile(r"(Licensing::|\[Licensing|Package Manager|\[Package Manager\]|Shader warning|"
                       r"WarmupAllShaders|Mono path|ExtensionDirs|Refreshing native plugins|Assembly-CSharp)")


def log_lines(log, root, package):
    """Lines of the Unity log about the import: errors, warnings and anything naming the root or the package."""
    try:
        with open(log, encoding="utf-8", errors="replace") as f:
            lines = f.read().splitlines()
    except OSError:
        return []
    name = os.path.basename(package) if package else None
    out = []
    for line in lines:
        s = line.strip()
        if not s or LOG_NOISE.search(s):
            continue
        if root in s or (name and name in s) or LOG_PATTERNS.search(s):
            out.append(s)
    seen, unique = set(), []
    for s in out:
        if s not in seen:
            seen.add(s)
            unique.append(s)
    return unique[:400]


COMPILE_ERROR = re.compile(r"\berror CS\d{4}\b|Scripts have compiler errors")


def compile_errors(log):
    """The compiler errors in the Unity log, each once."""
    try:
        with open(log, encoding="utf-8", errors="replace") as f:
            lines = [s.strip() for s in f.read().splitlines()]
    except OSError:
        return []
    return list(dict.fromkeys(s for s in lines if COMPILE_ERROR.search(s)))


def run_unity(unity, copy, package, report, root, log, timeout, extra=()):
    cmd = [unity, "-batchmode", "-nographics", "-projectPath", copy,
           "-executeMethod", "AvipackCheck.Report.Run", "-avipackReport", report, "-avipackRoot", root,
           "-logFile", log]  # no -quit: the check exits once the import is done
    if package:
        cmd[cmd.index("-avipackReport"):cmd.index("-avipackReport")] = ["-avipackPackage", os.path.abspath(package)]
    cmd += list(extra)
    print("running " + " ".join(f'"{c}"' if " " in c else c for c in cmd), file=sys.stderr)
    t = time.time()
    try:
        r = subprocess.run(cmd, timeout=timeout)
    except subprocess.TimeoutExpired:
        fail(f"Unity did not finish within {timeout} s (log: {log})")
    print(f"Unity exited with {r.returncode} after {time.time() - t:.0f} s", file=sys.stderr)
    return r.returncode


# --- checks against the expected package contents ---

def checks(report, expected, previous):
    out = []

    def check(name, ok, detail=None):
        out.append({"check": name, "ok": bool(ok), "detail": detail})

    runner = report["runner"]
    if runner.get("editorVersion"):
        check(f"the copy is a {runner['editorVersion']} project",
              runner["projectVersion"]["after"] == runner["editorVersion"], runner["projectVersion"])
    check("scripts compile", not runner["compileErrors"], runner["compileErrors"][:20])
    assets = {a["path"]: a for a in report["assets"]}
    if expected:
        for e in expected["assets"]:
            a = assets.get(e["path"])
            check(f"imported {e['path']}", a is not None)
            if a:
                check(f"guid {e['path']}", a["guid"] == e["guid"], {"expected": e["guid"], "got": a["guid"]})
        extra = sorted(set(assets) - {e["path"] for e in expected["assets"]})
        check("no extra assets under the root", not extra, extra)
        check("no duplicates", not report["duplicates"], report["duplicates"])
        check("no missing scripts", report["missingScripts"] == 0, report["missingScripts"])

        em = expected["model"]
        model = next((m for m in report["models"] if m["path"] == em["path"]), None)
        check("model imported", model is not None)
        if model:
            imp = model["importer"]
            check("model animationType", imp["animationType"] == em["animationType"], imp["animationType"])
            # the VRChat SDK builder refuses meshes without Read/Write
            check("model isReadable", imp.get("isReadable") is True, imp.get("isReadable"))
            av = model["avatar"] or {}
            check("avatar valid", av.get("isValid"), av)
            check("avatar human", av.get("isHuman"), av.get("isHuman"))
            check("avatar fileID", av.get("fileId") == em["avatarFileId"], av.get("fileId"))
            check("prefab fileID", model["prefabFileId"] == em["prefabFileId"], model["prefabFileId"])
            got = {h["human"]: h["bone"] for h in av.get("human", [])}
            want = {h["human"]: h["bone"] for h in em["human"]}
            check("avatar human mapping", got == want,
                  {k: [want.get(k), got.get(k)] for k in sorted(set(got) | set(want)) if got.get(k) != want.get(k)})
            # the skeleton (rest pose) in the .meta must be the transforms Unity imported
            actual = {h["path"].split("/")[-1]: h for h in model["hierarchy"]}
            off = []
            for b in model.get("skeleton", []):
                h = actual.get(b["name"])
                if h is None:
                    if not b["name"].endswith("(Clone)"):
                        off.append({"bone": b["name"], "missing": True})
                    continue
                dp = max(abs(x - y) for x, y in zip(b["position"], h["position"]))
                dq = min(max(abs(x - y) for x, y in zip(b["rotation"], h["quaternion"])),
                         max(abs(x + y) for x, y in zip(b["rotation"], h["quaternion"])))
                ds = max(abs(x - y) for x, y in zip(b["scale"], h["scale"]))
                if max(dp, dq, ds) > 1e-4:
                    off.append({"bone": b["name"], "skeleton": [b["position"], b["rotation"]],
                                "imported": [h["position"], h["quaternion"]]})
            check("skeleton is the imported rest pose", model.get("skeleton") and not off, off)
            meshes = {m["name"]: m["blendShapes"] for m in model["meshes"]}
            for m in em["meshes"]:
                check(f"mesh {m['name']} blendshapes", meshes.get(m["name"]) == m["shapeKeys"],
                      {"expected": m["shapeKeys"], "got": meshes.get(m["name"])})

        texs = {t["path"]: t for t in report["textures"]}
        for et in expected["textures"]:
            t = texs.get(et["path"])
            check(f"texture {et['path']} imported", t is not None)
            if not t:
                continue
            imp = t["importer"]
            for k in ("sRGB", "textureType", "maxTextureSize", "alphaIsTransparency", "mipmapEnabled",
                      "streamingMipmaps", "crunchedCompression", "isReadable"):
                check(f"texture {os.path.basename(et['path'])} {k}", imp.get(k) == et[k],
                      {"expected": et[k], "got": imp.get(k)})
            tex = t.get("texture") or {}
            check(f"texture {os.path.basename(et['path'])} size <= max",
                  max(tex.get("width", 0), tex.get("height", 0)) <= et["maxTextureSize"], tex)
            if et.get("standalone"):
                # task 129: the format forced through the Standalone override, and on PC the texture as imported
                es, got = et["standalone"], imp.get("standalone") or {}
                check(f"texture {os.path.basename(et['path'])} standalone override",
                      got.get("overridden") is True and got.get("format") == es["format"]
                      and got.get("maxTextureSize") == et["maxTextureSize"], {"expected": es, "got": got})
                if report.get("buildTarget", "").startswith("Standalone"):
                    check(f"texture {os.path.basename(et['path'])} standalone import",
                          tex.get("format") == es["format"], {"expected": es["format"], "got": tex.get("format")})
            if et.get("android"):
                # Quest variants (task 032): the Android override, and on Android the texture as imported
                ea, got = et["android"], imp.get("android") or {}
                check(f"texture {os.path.basename(et['path'])} android override",
                      got.get("overridden") is True and got.get("maxTextureSize") == ea["maxTextureSize"]
                      and got.get("format") == ea["format"], {"expected": ea, "got": got})
                if report.get("buildTarget") == "Android":
                    check(f"texture {os.path.basename(et['path'])} android import",
                          max(tex.get("width", 0), tex.get("height", 0)) <= ea["maxTextureSize"]
                          and "ASTC" in str(tex.get("format")) and "6x6" in str(tex.get("format")), tex)

        mats = {m["path"]: m for m in report.get("materials", [])}
        for em in expected.get("materials", []):
            name = os.path.basename(em["path"])
            m = mats.get(em["path"])
            check(f"material {name} imported", m is not None)
            if not m:
                continue
            check(f"material {name} shader", m["shader"] == em["shader"] and m["shaderSupported"]
                  and not m["shaderMissing"], {k: m[k] for k in ("shader", "shaderSupported", "shaderMissing")})
            check(f"material {name} render queue", m.get("renderQueue") == em["renderQueue"], m.get("renderQueue"))
            check(f"material {name} RenderType", m.get("renderType") == em["renderType"], m.get("renderType"))
            # Unity adds the keywords of the shader's enum defaults itself
            missing = sorted(set(em["keywords"]) - set(m["keywords"]))
            check(f"material {name} keywords", not missing, {"missing": missing, "got": m["keywords"]})
            got = {k: v["guid"] for k, v in m["textures"].items()}
            off = {k: [v, got.get(k)] for k, v in em["textures"].items() if got.get(k) != v}
            check(f"material {name} textures", not off, off)
            floats = m.get("floats", {})
            off = {k: [v, floats.get(k)] for k, v in em["floats"].items()
                   if floats.get(k) is None or abs(floats[k] - v) > 1e-5}
            check(f"material {name} floats", not off, off)

        prefab_checks(report, expected.get("prefabs", []), check)
        if "builds" in report:
            build_checks(report["builds"], expected.get("prefabs", []), check)

        text = next((t for t in report["textAssets"] if t["path"] == expected["text"]["path"]), None)
        check("text asset contents", text and text["text"] == expected["text"]["contents"],
              text and text["text"])
    if previous:
        before = {a["path"]: a for a in previous["assets"]}
        check("reimport keeps the paths", sorted(before) == sorted(assets),
              {"new": sorted(set(assets) - set(before)), "gone": sorted(set(before) - set(assets))})
        check("reimport keeps the GUIDs",
              all(before[p]["guid"] == a["guid"] for p, a in assets.items() if p in before),
              [p for p, a in assets.items() if p in before and before[p]["guid"] != a["guid"]])
        changed = sorted(p for p, a in assets.items() if p in before and not a["folder"]
                         and before[p]["md5"] != a["md5"])
        check("reimport overwrote contents", bool(changed), changed)
    return out


def value_matches(got, want):
    """A reported property value against an expected one: numbers within 1e-4, object references
    (`<path>|<type>`) by their end when the expected one starts with "/"."""
    if isinstance(want, bool) or isinstance(got, bool):
        return got == want
    if isinstance(want, (int, float)) and isinstance(got, (int, float)):
        return abs(got - want) < 1e-4
    if isinstance(want, list) and isinstance(got, list):
        return len(got) == len(want) and all(value_matches(g, w) for g, w in zip(got, want))
    if isinstance(want, str) and isinstance(got, str) and want.startswith("/"):
        return got.endswith(want)
    return got == want


def props_match(props, want):
    """Every expected property is in `props`; a key starting with "*" matches the end of any property path."""
    off = {}
    for key, value in want.items():
        if key.startswith("*"):
            hits = [v for p, v in props.items() if p.endswith(key[1:])]
            if not any(value_matches(v, value) for v in hits):
                off[key] = {"expected": value, "got": hits[:6]}
        elif not value_matches(props.get(key), value):
            off[key] = {"expected": value, "got": props.get(key)}
    return off


def prefab_checks(report, expected, check):
    """The prefabs (task 019): asset type and source, objects and their active state, removed objects, blendshape
    weights, materials, components and their serialized values (`prefab_expectation` in the example)."""
    prefabs = {p["path"]: p for p in report.get("prefabs", [])}
    for ep in expected:
        name = os.path.basename(ep["path"])
        p = prefabs.get(ep["path"])
        check(f"prefab {name} imported", p is not None and p["hierarchy"] is not None)
        if not p or not p["hierarchy"]:
            continue
        check(f"prefab {name} guid", p["guid"] == ep["guid"], p["guid"])
        check(f"prefab {name} is a prefab variant", p.get("assetType") == "Variant", p.get("assetType"))
        check(f"prefab {name} source", p.get("source") == ep["source"], p.get("source"))
        check(f"prefab {name} no missing scripts", p["missingScripts"] == 0, p["missingScripts"])
        root = p["hierarchy"][0]
        # by path below the root; by name too, except the toggles' objects (a toggle may be named like its mesh)
        by_path = {h["path"].split("/", 1)[-1]: h for h in p["hierarchy"][1:]}
        by_name = {path.split("/")[-1]: h for path, h in by_path.items() if not path.startswith("Toggles/")}
        off = {o: [a, by_name.get(o, {}).get("active")] for o, a in ep["objects"].items()
               if o not in by_name or by_name[o]["active"] != a}
        check(f"prefab {name} objects active", not off, off)
        present = [o for o in ep["removed"] if o in by_name or o in by_path]
        check(f"prefab {name} removed objects", not present, present)

        def components(obj):
            h = root if obj == "" else by_name.get(obj) or by_path.get(obj)
            return [c for c in (h or {}).get("components", []) if c.get("type")]

        def renderer(obj):
            return next((c for c in components(obj) if c["type"].endswith("MeshRenderer")), None)

        for obj, weights in ep["weights"].items():
            r = renderer(obj) or {}
            got = r.get("blendShapeWeights", {})
            off = {k: [v, got.get(k)] for k, v in weights.items()
                   if got.get(k) is None or abs(got[k] - v) > 1e-3}
            check(f"prefab {name} {obj} blendshape weights", r and not off, off)
        for obj, mats in ep["materials"].items():
            if obj not in by_name:
                continue
            r = renderer(obj) or {}
            check(f"prefab {name} {obj} materials", r.get("materials") == mats,
                  {"expected": mats, "got": r.get("materials")})
        for i, ec in enumerate(ep["components"]):
            cands = [c for c in components(ec["object"]) if c["type"] == ec["type"]]
            misses = [props_match(c.get("properties", {}), ec["properties"]) for c in cands]
            ok = any(not m for m in misses)
            label = ec["properties"].get("*.name") or ec["type"].split(".")[-1]
            check(f"prefab {name} component {label} on '{ec['object']}'", ok,
                  None if ok else {"candidates": len(cands), "closest": min(misses, key=len, default=None)})
        counts = {}
        for h in p["hierarchy"]:
            for c in h["components"]:
                if c.get("type"):
                    counts[c["type"]] = counts.get(c["type"], 0) + 1
        off = {t: [n, counts.get(t, 0)] for t, n in ep["componentCounts"].items() if counts.get(t, 0) != n}
        check(f"prefab {name} component counts", not off, off)


def menu_paths(menu, prefix=""):
    for c in menu or []:
        path = prefix + c["name"]
        yield path
        yield from menu_paths(c.get("subMenu"), path + "/")


def build_checks(builds, expected, check):
    """The upload's preprocessing on each avatar prefab (--build): it succeeded without errors, VRCFury built a menu
    with every toggle of the prefab and an FX controller, and left none of its components behind."""
    by_path = {b["path"]: b for b in builds}
    for ep in expected:
        name = os.path.basename(ep["path"])
        b = by_path.get(ep["path"])
        check(f"build {name} ran", b is not None)
        if not b:
            continue
        # batchmode only: progress windows without a graphics device, Thry's first-run dialog cancelled
        errors = [e for e in b["errors"] if not e["message"].startswith("No graphic device")
                  and not e["message"].startswith("Cancelling DisplayDialog")]
        check(f"build {name} succeeded", b["ok"] is True and not errors, errors[:10])
        paths = set(menu_paths(b.get("menu")))
        toggles = [c["properties"]["*.name"] for c in ep["components"] if c["type"] == "VF.Model.VRCFury"]
        missing = [t for t in toggles if t not in paths]
        check(f"build {name} menu has every toggle", not missing, {"missing": missing, "menu": sorted(paths)})
        fx = [l for l in b.get("animationLayers", []) if l["type"] == "FX"]
        check(f"build {name} FX controller", fx and fx[0]["layers"], fx)
        # VRCFuryTest is VRCFury's own mark on a built copy
        left = [t for t in b.get("remaining", []) if t.startswith("VF.Model.") and t != "VF.Model.VRCFuryTest"]
        check(f"build {name} no VRCFury components left", not left, left)
        if ep.get("mobile"):
            # a Quest variant: Android takes only VRChat's mobile shaders on avatars
            other = sorted({s for r in b.get("renderers", []) for s in r.get("shaders") or []
                            if s is None or not s.startswith("VRChat/Mobile/")}, key=str)
            check(f"build {name} only mobile shaders", not other, other)
            # the dialog the build shows for PC shaders on Android (cancelled in batchmode, so not an error above)
            invalid = [e["message"][:200] for e in b["errors"] if "Invalid Mobile Materials" in e["message"]]
            check(f"build {name} no invalid mobile materials", not invalid, invalid)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--project", required=True, help="the Unity test project (only read)")
    ap.add_argument("--package", help="the package to import (default: none, only open the copy and report)")
    ap.add_argument("--report", help="where to write the report (default: stdout)")
    ap.add_argument("--expected", help="<package>.expected.json from the unity_test_package example")
    ap.add_argument("--previous", help="report of an earlier import into the same copy (reimport check)")
    ap.add_argument("--copy", help="the project copy Unity runs on")
    ap.add_argument("--sync", action="store_true", help="copy the project again (drops earlier imports)")
    ap.add_argument("--no-library", action="store_true",
                    help="copy without Library/ (Unity rebuilds it in the copy; slower, safe while the editor works)")
    ap.add_argument("--quiet", type=int, default=120,
                    help="seconds Library/ must be unchanged before it is copied (default 120)")
    ap.add_argument("--clean", action="store_true", help="remove the root folder from the copy before importing")
    ap.add_argument("--unity", help="Unity editor executable (default: AVIPACK_UNITY_2022 / AVIPACK_UNITY_6, else "
                                    "Unity Hub's)")
    ap.add_argument("--unity-version", help="editor version to run, or its start (6000.0.85f2, 6000, 6, 2022.3; "
                                            "default: the project's)")
    ap.add_argument("--root", default="Assets/Avipack", help="the folder the report covers")
    ap.add_argument("--build", action="store_true",
                    help="also run the upload's preprocessing (VRCFury, Thry, the SDK) on a copy of every avatar "
                         "prefab and report what it made (task 019)")
    ap.add_argument("--android", action="store_true",
                    help="open the copy with the Android build target (Quest variants, task 032; the first run "
                         "reimports every asset for Android)")
    ap.add_argument("--timeout", type=int, default=3600)
    a = ap.parse_args()

    project = os.path.abspath(a.project)
    if not os.path.isdir(os.path.join(project, "Assets")) or not os.path.isdir(os.path.join(project, "ProjectSettings")):
        fail(f"{project} is not a Unity project")
    if a.package and not os.path.isfile(a.package):
        fail(f"no package at {a.package}")
    unity, ed_version, copy, library = setup(project, a.unity, a.unity_version, a.copy, a.no_library)
    line = version_line(ed_version) or "2022"
    copy_project(project, copy, a.sync, library, a.quiet)
    before = project_version(copy)
    if a.clean:
        root = os.path.join(copy, *a.root.split("/"))
        shutil.rmtree(root, ignore_errors=True)
        if os.path.exists(root + ".meta"):
            os.remove(root + ".meta")
    install_check(copy)

    work = os.path.join(os.path.dirname(copy), "runs")
    os.makedirs(work, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    raw = os.path.join(work, f"{stamp}-check.json")
    log = os.path.join(work, f"{stamp}-unity.log")
    extra = unity_args(copy, ed_version)
    if extra:
        print(f"the copy is a {before} project: Unity {ed_version} upgrades it on this open", file=sys.stderr)
    if a.build:
        extra = list(extra) + ["-avipackBuild", "1"]
    if a.android:
        extra = list(extra) + ["-buildTarget", "Android"]
    code = run_unity(unity, copy, a.package, raw, a.root, log, a.timeout, extra)
    errors = compile_errors(log)
    if not os.path.exists(raw):
        tail = "\n".join((errors or log_lines(log, a.root, a.package))[-40:])
        fail(f"Unity wrote no report (exit {code}); log: {log}\n{tail}")
    with open(raw, encoding="utf-8") as f:
        report = json.load(f)
    report["runner"] = {
        "workflow": f"unity{line}-batchmode",
        "unity": unity,
        "editorVersion": ed_version,
        "projectCopy": copy,
        "projectVersion": {"before": before, "after": project_version(copy)},
        "package": os.path.abspath(a.package) if a.package else None,
        "exitCode": code,
        "logFile": log,
        "compileErrors": errors,
    }
    report["importLog"] = log_lines(log, a.root, a.package)
    report["metaChanges"] = meta_changes(a.package, copy) if a.package else []
    expected = previous = None
    if a.expected:
        with open(a.expected, encoding="utf-8") as f:
            expected = json.load(f)
    if a.previous:
        with open(a.previous, encoding="utf-8") as f:
            previous = json.load(f)
    report["checks"] = checks(report, expected, previous)
    text = json.dumps(report, indent=1, ensure_ascii=False)
    if a.report:
        with open(a.report, "w", encoding="utf-8") as f:
            f.write(text + "\n")
    else:
        print(text)
    failed = [c for c in report.get("checks", []) if not c["ok"]]
    for c in failed:
        print(f"FAILED {c['check']}: {json.dumps(c['detail'], ensure_ascii=False)}", file=sys.stderr)
    if report.get("checks"):
        print(f"{len(report['checks']) - len(failed)}/{len(report['checks'])} checks passed", file=sys.stderr)
    sys.exit(1 if failed or code != 0 else 0)


if __name__ == "__main__":
    main()
