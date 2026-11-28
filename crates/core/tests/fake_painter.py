"""Stand-in for Substance 3D Painter in the painter_session tests (never shipped).

  python fake_painter.py --enable-remote-scripting --port N --log <file> [--startup-delay S] [--busy-after-open S]
                         [--report-pid N] [--hang-on <script name>] [--no-qt]

Serves POST /run.json on [::1] like Painter: decodes {"python": base64}, runs it with separate globals and locals,
one request at a time. A fake `substance_painter` module records project calls in the log file (one per line), so
the tests can check that nothing was saved.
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


time.sleep(float(opt("--startup-delay", "0")))
server = V6Server(("::1", PORT), Handler)
log("listening")
server.serve_forever()
