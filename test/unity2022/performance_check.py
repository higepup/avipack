"""The VRChat SDK's own Avatar Performance stats of the reference avatar (task 020), for the estimate's test.

  python test/unity2022/performance_check.py [--copy <project copy>] [--unity <Unity.exe>] [--unity-version 6]

Runs on the project copy reference_build.py left (default <temp>/avipack-unity2022/maker_test, with the reference
avatar under Assets/Avipack/AvipackReference): installs test/unity2022/Editor/AvipackPerformance.cs there, runs
AvipackPerformance.Stats.Run in batchmode on the base prefab and its variant (the generation 1 ones too) and writes
the report to crates/core/tests/fixtures/unity2022-reference/performance.json (tests/performance_reference.rs).
With --unity-version 6 the defaults are the Unity 6 copy (<temp>/avipack-unity6/maker_test_6) and
fixtures/unity6-reference/performance.json.
The copy is the only thing changed; the test project itself is never touched.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_check as ic  # noqa: E402

SCRIPT = os.path.join(HERE, "Editor", "AvipackPerformance.cs")
SCRIPT_DEST = os.path.join("Assets", "AvipackPerformance", "Editor", "AvipackPerformance.cs")
ROOT = "Assets/Avipack/AvipackReference"
PREFABS = [f"{ROOT}/AvipackReference.prefab", f"{ROOT}/AvipackReference Variant.prefab",
           f"{ROOT}/Gen1/AvipackReferenceGen1.prefab", f"{ROOT}/Gen1/AvipackReferenceGen1 Variant.prefab"]
FIXTURES = os.path.join(HERE, "..", "..", "crates", "core", "tests", "fixtures")
DEFAULTS = {"2022": ("maker_test", "unity2022-reference"), "6": ("maker_test_6", "unity6-reference")}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--copy")
    ap.add_argument("--unity")
    ap.add_argument("--unity-version", default="2022", help="2022 (default) or 6: picks the default copy and out")
    ap.add_argument("--out")
    ap.add_argument("--timeout", type=int, default=1800)
    a = ap.parse_args()
    line = ic.version_line(a.unity_version) or "2022"
    if line not in DEFAULTS:
        ic.fail(f"no defaults for Unity {a.unity_version}: pass --copy and --out")
    name, fixtures = DEFAULTS[line]
    copy = os.path.abspath(a.copy or os.path.join(tempfile.gettempdir(), f"avipack-unity{line}", name))
    a.out = a.out or os.path.join(FIXTURES, fixtures, "performance.json")
    if not os.path.exists(os.path.join(copy, *ROOT.split("/"), "AvipackReference.prefab")):
        ic.fail(f"no reference avatar in {copy}: run reference_build.py first")
    unity = a.unity or ic.find_unity(ic.project_version(copy))
    if not unity or not os.path.exists(unity):
        ic.fail("no Unity editor found (pass --unity or set AVIPACK_UNITY_2022)")
    dst = os.path.join(copy, SCRIPT_DEST)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(SCRIPT, dst)

    work = os.path.join(os.path.dirname(copy), "runs")
    os.makedirs(work, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out = os.path.join(work, f"{stamp}-performance.json")
    log = os.path.join(work, f"{stamp}-performance-unity.log")
    cmd = [unity, "-batchmode", "-nographics", "-projectPath", copy, "-executeMethod",
           "AvipackPerformance.Stats.Run", "-avipackPrefabs", ";".join(PREFABS), "-avipackOut", out,
           "-quit", "-logFile", log]
    print("running " + " ".join(cmd), file=sys.stderr)
    t = time.time()
    r = subprocess.run(cmd, timeout=a.timeout)
    print(f"Unity exited with {r.returncode} after {time.time() - t:.0f} s (log: {log})", file=sys.stderr)
    if not os.path.exists(out):
        ic.fail(f"Unity wrote no report; log: {log}")
    with open(out, encoding="utf-8") as f:
        report = json.load(f)
    if "error" in report:
        ic.fail("the stats run failed: " + report["error"])
    with open(a.out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(report, f, indent=1)
        f.write("\n")
    print(f"written to {os.path.abspath(a.out)}", file=sys.stderr)


if __name__ == "__main__":
    main()
