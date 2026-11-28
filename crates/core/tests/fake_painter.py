"""Stand-in for Substance 3D Painter in the painter_session tests (never shipped).

  python fake_painter.py --enable-remote-scripting --port N --log <file> [--startup-delay S] [--busy-after-open S]
                         [--report-pid N] [--hang-on <script name>] [--no-qt] [--project <json>]

Serves POST /run.json on [::1] like Painter: decodes {"python": base64}, runs it with separate globals and locals,
one request at a time. A fake `substance_painter` module records project calls in the log file (one per line), so
the tests can check that nothing was saved. With --project it also has texture sets and an export (see below).
"""
import base64
import json
import os
import sys
import threading
import time
import types
from http.server import BaseHTTPRequestHandler, HTTPServer
import socket

argv = sys.argv[1:]


def opt(name, default=None):
    return argv[argv.index(name) + 1] if name in argv else default


assert "--enable-remote-scripting" in argv
PORT = int(opt("--port"))
LOG = opt("--log")
BUSY_AFTER_OPEN = float(opt("--busy-after-open", "0"))
REPORT_PID = opt("--report-pid")
HANG_ON = opt("--hang-on")


def log(line):
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(line + "\n")


state = {"path": None, "busy_until": 0.0}

project = types.ModuleType("substance_painter.project")
project.is_open = lambda: state["path"] is not None
project.file_path = lambda: state["path"]
project.is_busy = lambda: time.time() < state["busy_until"]
project.is_in_edition_state = lambda: state["path"] is not None and time.time() >= state["busy_until"]


def _open(path):
    log("open " + path)
    with open(path, "rb") as f:
        f.read()
    state["path"] = path
    state["busy_until"] = time.time() + BUSY_AFTER_OPEN


def _close():
    log("close " + str(state["path"]))
    state["path"] = None


def _save(*a, **k):
    log("SAVE")


project.open = _open
project.close = _close
project.save = _save
project.save_as = _save

application = types.ModuleType("substance_painter.application")
application.version_info = lambda: (11, 0, 2)

sp = types.ModuleType("substance_painter")
sp.project = project
sp.application = application
sys.modules.update({"substance_painter": sp, "substance_painter.project": project,
                    "substance_painter.application": application})

# ---- texture sets, export and JS, from --project <json> (painter_export tests)
#
# {"textureSets": [{"name", "width", "height", "layered", "uvTiles", "bakedAO": bool,
#                   "channels": [{"type": "BaseColor", "format": "sRGB8", "label": "", "flat": false}]}],
#  "exportPreset": <what getProjectExportPreset() returns>,
#  "resourcePresets": [{"url", "name", "maps": [<output map definitions>]}]}
#
# export_project_textures writes small PNGs: a map gets content when a source map resolves to a channel with
# content (document maps by export name, the virtual maps the app uses by the channels behind them); any other
# source name, e.g. a user label, gives an all-black map and the export still reports success, like Painter.
import enum
import struct
import zlib

PROJECT = json.load(open(opt("--project"), encoding="utf-8")) if opt("--project") else {"textureSets": []}

ChannelType = enum.Enum("ChannelType", sorted({c["type"] for s in PROJECT["textureSets"] for c in s["channels"]}
                                              | {"BaseColor"}))
ChannelFormat = enum.Enum("ChannelFormat", sorted({c["format"] for s in PROJECT["textureSets"]
                                                   for c in s["channels"]} | {"sRGB8"}))


def map_name(t):
    return "ambientOcclusion" if t == "AO" else t.lower()


class _Res:
    def __init__(self, w, h):
        self.width, self.height = w, h


class _Channel:
    def __init__(self, c):
        self._c = c

    def format(self):
        return ChannelFormat[self._c["format"]]

    def label(self):
        return self._c.get("label", "")


class _Stack:
    def __init__(self, s):
        self._s = s

    def all_channels(self):
        return {ChannelType[c["type"]]: _Channel(c) for c in self._s["channels"]}


class _TextureSet:
    def __init__(self, s):
        self._s = s

    def name(self):
        return self._s["name"]

    def get_resolution(self):
        return _Res(self._s["width"], self._s.get("height", self._s["width"]))

    def get_stack(self):
        return _Stack(self._s)

    def is_layered_material(self):
        return self._s.get("layered", False)

    def has_uv_tiles(self):
        return self._s.get("uvTiles", False)


def _sets():
    assert state["path"] is not None, "no project open"
    return [_TextureSet(s) for s in PROJECT["textureSets"]]


textureset = types.ModuleType("substance_painter.textureset")
textureset.all_texture_sets = _sets

js = types.ModuleType("substance_painter.js")


def _evaluate(code):
    log("js " + code)
    assert code == "alg.mapexport.getProjectExportPreset()", code
    return PROJECT.get("exportPreset")


js.evaluate = _evaluate


class _ResourceId:
    def __init__(self, p):
        self.name = p["name"]
        self._url = p["url"]

    def url(self):
        return self._url


class _ResourcePreset:
    def __init__(self, p):
        self._p = p
        self.resource_id = _ResourceId(p)

    def list_output_maps(self):
        return self._p["maps"]


export = types.ModuleType("substance_painter.export")
export.list_resource_export_presets = lambda: [_ResourcePreset(p) for p in PROJECT.get("resourcePresets", [])]
export.list_predefined_export_presets = lambda: []
export.ExportStatus = enum.Enum("ExportStatus", ["Success", "Cancelled", "Warning", "Error"])


def _has_content(s, src):
    # "exportName": the name this fake Painter knows the channel by, to simulate a name the app guesses wrong.
    chans = {c.get("exportName", map_name(c["type"])): not c.get("flat", False) for c in s["channels"]}
    name = src["srcMapName"]
    if src["srcMapType"] == "documentMap":
        return chans.get(name, False)
    if name == "Normal_OpenGL":
        return chans.get("normal", False) or chans.get("height", False)
    if name == "Glossiness":
        return chans.get("glossiness", False) or chans.get("roughness", False)
    if name == "AO_Mixed":
        return s.get("bakedAO", False) or chans.get("ambientOcclusion", False)
    return False


def _png(path, mode, content):
    channels = {"L": 1, "RGB": 3, "RGBA": 4}[mode]
    color_type = {"L": 0, "RGB": 2, "RGBA": 6}[mode]
    w = h = 4
    rows = b""
    for y in range(h):
        row = bytearray([0])
        for x in range(w):
            v = (x * 60 + y * 5) if content else 0
            row += bytes([v] * channels if mode != "RGBA" else [v, v, v, 255])
        rows += bytes(row)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, color_type, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


class _ExportResult:
    def __init__(self, textures):
        self.status = export.ExportStatus.Success
        self.message = ""
        self.textures = textures


def _export(config):
    log("export " + json.dumps(config, sort_keys=True))
    presets = {p["name"]: p for p in config["exportPresets"]}
    sets = {s["name"]: s for s in PROJECT["textureSets"]}
    textures = {}
    for entry in config["exportList"]:
        s = sets[entry["rootPath"]]
        files = []
        for m in presets[entry["exportPreset"]]["maps"]:
            dests = {c["destChannel"] for c in m["channels"]}
            mode = "RGBA" if "A" in dests else ("RGB" if dests & {"R", "G", "B"} else "L")
            content = any(_has_content(s, c) for c in m["channels"])
            if not content and all(c["srcMapName"] == "AO_Mixed" for c in m["channels"]):
                continue  # like Painter: nothing baked and no AO channel, so no file at all
            path = config["exportPath"] + "/" + m["fileName"].replace("$textureSet", s["name"]) + ".png"
            _png(path, mode, content)
            files.append(path)
        textures[(s["name"], "")] = files
    return _ExportResult(textures)


export.export_project_textures = _export
sp.textureset, sp.js, sp.export = textureset, js, export
sys.modules.update({"substance_painter.textureset": textureset, "substance_painter.js": js,
                    "substance_painter.export": export})

if REPORT_PID:
    real_getpid = os.getpid
    os.getpid = lambda: int(REPORT_PID)

server = None

if "--no-qt" not in argv:
    def _quit():
        log("quit")
        threading.Thread(target=lambda: (time.sleep(0.2), os._exit(0))).start()

    class _App:
        @staticmethod
        def instance():
            return _App()

        def quit(self):
            _quit()

    qtcore = types.ModuleType("PySide6.QtCore")
    qtcore.QTimer = types.SimpleNamespace(singleShot=lambda ms, fn: threading.Timer(ms / 1000, fn).start())
    qtwidgets = types.ModuleType("PySide6.QtWidgets")
    qtwidgets.QApplication = _App
    pyside = types.ModuleType("PySide6")
    pyside.QtCore, pyside.QtWidgets = qtcore, qtwidgets
    sys.modules.update({"PySide6": pyside, "PySide6.QtCore": qtcore, "PySide6.QtWidgets": qtwidgets})
else:
    sys.modules.update({"PySide6": None, "PySide2": None})


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        assert self.path == "/run.json"
        body = self.rfile.read(int(self.headers["Content-Length"]))
        code = base64.b64decode(json.loads(body)["python"]).decode()
        name = code.split("_avipack_run(\"", 1)[1].split("\"", 1)[0] if "_avipack_run(\"" in code else "?"
        log("run " + name)
        if HANG_ON and name == HANG_ON:
            time.sleep(3600)
        exec(code, {"__builtins__": __builtins__}, {})
        reply = b"{}"
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


class V6Server(HTTPServer):
    address_family = socket.AF_INET6

    def server_bind(self):
        # HTTPServer.server_bind calls socket.getfqdn("::1") between bind() and listen(): a reverse DNS lookup that
        # can stall for ~30 s on macOS CI runners, while the port is bound but not listening yet (the app's startup
        # wait then times out). The handler never needs the name, so skip the lookup.
        import socketserver
        socketserver.TCPServer.server_bind(self)
        self.server_name = "localhost"
        self.server_port = self.server_address[1]


log("started")
time.sleep(float(opt("--startup-delay", "0")))
server = V6Server(("::1", PORT), Handler)
log("listening")
server.serve_forever()
