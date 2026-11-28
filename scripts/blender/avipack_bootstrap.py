# SPDX-License-Identifier: GPL-2.0-or-later
"""Runs one of the app's scripts inside headless Blender (see doc/app_control.md).

  blender -b --factory-startup -Y --python-exit-code 1 [<file.blend>] --python avipack_bootstrap.py
          -- <script.py> <args.json> <result.json>

The script defines main(args): it gets the parsed <args.json> and returns a JSON-serialisable value. It runs in
fresh globals; its folder (the run's work folder, where the runner also writes shared modules such as
avipack_scene.py) is put first on sys.path. <result.json> gets {"ok": true, "result": ...} or {"ok": false, "error": ..., "traceback": ...},
plus "pid" and "app" (Blender version). On an error the exception is raised again, so Blender exits with code 1.
"""
import json
import os
import sys
import traceback


def _avipack_run():
    argv = sys.argv[sys.argv.index("--") + 1:]
    script, args_path, result_path = argv[0], argv[1], argv[2]
    import bpy

    info = {"pid": os.getpid(), "app": bpy.app.version_string}

    def write(data):
        tmp = result_path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(data, f)
        os.replace(tmp, result_path)

    try:
        with open(args_path, encoding="utf-8") as f:
            args = json.load(f)
        sys.path.insert(0, os.path.dirname(os.path.abspath(script)))
        with open(script, encoding="utf-8") as f:
            code = compile(f.read(), script, "exec")
        scope = {"__name__": "__avipack_script__", "__file__": script}
        exec(code, scope)
        main = scope.get("main")
        if not callable(main):
            raise RuntimeError(os.path.basename(script) + " defines no main(args)")
        write(dict(info, ok=True, result=main(args)))
    except BaseException as e:
        write(dict(info, ok=False, error=f"{type(e).__name__}: {e}", traceback=traceback.format_exc()))
        raise


_avipack_run()
