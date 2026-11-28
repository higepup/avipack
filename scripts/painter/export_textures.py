# SPDX-License-Identifier: MIT
"""Exports the open project's textures with an export configuration made by the app (avipack_core::painter).

args: {"config": <the JSON config for substance_painter.export.export_project_textures>}. The app builds it: its own
presets, one per texture set, writing PNGs into a folder in the app's cache. The project is not changed and not
saved. Runs only in the app's own Painter instance, on the copy.

Returns {"status": <ExportStatus name>, "message": <text>, "files": {"<texture set>[/<stack>]": [paths]}}. Painter
reports success even for source maps it can't resolve, so the app checks every file itself.
"""


def main(args):
    import substance_painter.export as export

    def enum_name(value):
        name = getattr(value, "name", None)
        return name if isinstance(name, str) else str(value).split(".")[-1]

    result = export.export_project_textures(args["config"])
    files = {}
    for key, paths in (result.textures or {}).items():
        parts = key if isinstance(key, (tuple, list)) else (key,)
        name = "/".join(str(p) for p in parts if p)
        files[name] = [str(p).replace("\\", "/") for p in paths]
    return {"status": enum_name(result.status), "message": str(result.message or ""), "files": files}
