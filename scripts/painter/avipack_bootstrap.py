# SPDX-License-Identifier: MIT
"""Runs one of the app's scripts inside Substance 3D Painter through remote scripting (see doc/app_control.md).

The app sends this file followed by one call line:

  _avipack_run(<script name>, <script source>, <args as JSON text>, <result path>)

Painter keeps variables between remote scripts and runs the code with separate globals and locals, so
everything lives inside the one function and the script gets fresh globals and freshly parsed arguments on
every run. The script defines main(args) and returns a JSON-serialisable value. <result path> gets
{"ok": true, "result": ...} or {"ok": false, "error": ..., "traceback": ...}, plus "pid" (print output is not
returned by Painter, so the file is the only channel back).
"""


def _avipack_run(name, source, args_json, result_path):
    import json
    import os
    import traceback

    info = {"pid": os.getpid(), "app": None}
    try:
        import substance_painter

        info["app"] = ".".join(str(p) for p in substance_painter.application.version_info())
    except Exception:
        pass

    def write(data):
        tmp = result_path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(data, f)
        os.replace(tmp, result_path)

    try:
        args = json.loads(args_json)
        scope = {"__name__": "__avipack_script__", "__file__": name}
        exec(compile(source, name, "exec"), scope)
        main = scope.get("main")
        if not callable(main):
            raise RuntimeError(name + " defines no main(args)")
        write(dict(info, ok=True, result=main(args)))
    except BaseException as e:
        write(dict(info, ok=False, error=f"{type(e).__name__}: {e}", traceback=traceback.format_exc()))
