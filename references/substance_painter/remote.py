"""Run a Python file inside Substance 3D Painter through its remote-scripting server.

  python substance_painter/remote.py <script.py> [key=value ...] [--timeout 900]

Painter must be started with  "Adobe Substance 3D Painter.exe" --enable-remote-scripting  (port 60041).
key=value pairs are passed to the script as a dict named ARGS (prepended to the script text).
The script itself should write its results to a file; Painter's reply is printed (errors show up there).
"""
import base64, json, sys, urllib.request

args = sys.argv[1:]
timeout = 900.0
if "--timeout" in args:
    i = args.index("--timeout"); timeout = float(args[i + 1]); del args[i:i + 2]
script_path, pairs = args[0], args[1:]
params = dict(p.split("=", 1) for p in pairs)
# Painter runs the code with separate globals/locals, so top-level names aren't visible inside functions:
# hand ARGS over through builtins instead.
code = "import builtins\nbuiltins.ARGS = " + json.dumps(params) + "\n" + open(script_path, encoding="utf-8-sig").read()
payload = json.dumps({"python": base64.b64encode(code.encode()).decode()}).encode()
req = urllib.request.Request("http://localhost:60041/run.json", payload, {"Content-Type": "application/json"})
with urllib.request.urlopen(req, timeout=timeout) as r:
    reply = r.read().decode(errors="replace")
print(reply[:4000])
if '"error"' in reply:
    sys.exit(1)
