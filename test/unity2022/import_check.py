"""Dev testing only: import a .unitypackage into a copy of a Unity 2022.3 test project in batchmode and write the
check report (doc/testing/unity.md).

  python test/unity2022/import_check.py --project <test project> --package <pkg.unitypackage>
         [--report <report.json>] [--expected <pkg.expected.json>] [--previous <earlier report.json>]
         [--copy <folder>] [--sync] [--clean] [--unity <Unity.exe>] [--root Assets/Avipack]

The project itself is only read: it is copied (without Temp/, Logs/, UserSettings/ and the editor's lock files) to
--copy (default: <system temp>/avipack-unity2022/<project folder name>), and Unity runs on the copy, so the project
may stay open in the editor. Library/ is copied only after it has been unchanged for --quiet seconds (the editor may be importing or
compiling); --no-library leaves it out and Unity rebuilds it in the copy. A copy made earlier is reused; --sync
copies the project again (mirroring it, so
earlier imports are gone), --clean only removes the --root folder from the copy before importing.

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


def find_unity(version):
    """The editor for `version` (Unity Hub's default folders), else the newest 2022.3."""
    env = os.environ.get("AVIPACK_UNITY_2022")
    if env:
        return env
    roots = {
        "win32": [r"C:\Program Files\Unity\Hub\Editor\{v}\Editor\Unity.exe"],
        "darwin": ["/Applications/Unity/Hub/Editor/{v}/Unity.app/Contents/MacOS/Unity"],
    }.get(sys.platform, [os.path.expanduser("~/Unity/Hub/Editor/{v}/Editor/Unity")])
    for r in roots:
        if version and os.path.exists(r.format(v=version)):
            return r.format(v=version)
    found = sorted(p for r in roots for p in glob.glob(r.format(v="2022.3.*")))
    return found[-1] if found else None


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
            shutil.rmtree(dst)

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
    name = os.path.basename(package)
    out = []
    for line in lines:
        s = line.strip()
        if not s or LOG_NOISE.search(s):
            continue
        if root in s or name in s or LOG_PATTERNS.search(s):
            out.append(s)
    seen, unique = set(), []
    for s in out:
        if s not in seen:
            seen.add(s)
            unique.append(s)
    return unique[:400]


def run_unity(unity, copy, package, report, root, log, timeout):
    cmd = [unity, "-batchmode", "-nographics", "-projectPath", copy,
           "-executeMethod", "AvipackCheck.Report.Run", "-avipackPackage", os.path.abspath(package), "-avipackReport", report, "-avipackRoot", root,
           "-logFile", log]  # no -quit: the check exits once the import is done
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


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--project", required=True, help="the Unity 2022.3 test project (only read)")
    ap.add_argument("--package", required=True)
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
    ap.add_argument("--unity", help="Unity editor executable (default: AVIPACK_UNITY_2022, else Unity Hub's)")
    ap.add_argument("--root", default="Assets/Avipack", help="the folder the report covers")
    ap.add_argument("--timeout", type=int, default=3600)
    a = ap.parse_args()

    project = os.path.abspath(a.project)
    if not os.path.isdir(os.path.join(project, "Assets")) or not os.path.isdir(os.path.join(project, "ProjectSettings")):
        fail(f"{project} is not a Unity project")
    if not os.path.isfile(a.package):
        fail(f"no package at {a.package}")
    copy = os.path.abspath(a.copy or os.path.join(tempfile.gettempdir(), "avipack-unity2022",
                                                   os.path.basename(project.rstrip("\\/"))))
    pc, cc = norm(project), norm(copy)
    if cc == pc or cc.startswith(pc + os.sep) or pc.startswith(cc + os.sep):
        fail("the copy must be outside the project (Unity never runs on the project itself)")
    version = project_version(project)
    unity = a.unity or find_unity(version)
    if not unity or not os.path.exists(unity):
        fail(f"no Unity editor found for {version} (pass --unity or set AVIPACK_UNITY_2022)")

    copy_project(project, copy, a.sync, not a.no_library, a.quiet)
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
    code = run_unity(unity, copy, a.package, raw, a.root, log, a.timeout)
    if not os.path.exists(raw):
        tail = "\n".join(log_lines(log, a.root, a.package)[-40:])
        fail(f"Unity wrote no report (exit {code}); log: {log}\n{tail}")
    with open(raw, encoding="utf-8") as f:
        report = json.load(f)
    report["runner"] = {
        "workflow": "unity2022-batchmode",
        "unity": unity,
        "projectCopy": copy,
        "package": os.path.abspath(a.package),
        "exitCode": code,
        "logFile": log,
    }
    report["importLog"] = log_lines(log, a.root, a.package)
    report["metaChanges"] = meta_changes(a.package, copy)
    expected = previous = None
    if a.expected:
        with open(a.expected, encoding="utf-8") as f:
            expected = json.load(f)
    if a.previous:
        with open(a.previous, encoding="utf-8") as f:
            previous = json.load(f)
    if expected or previous:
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
