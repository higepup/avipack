# SPDX-License-Identifier: MIT
"""Reports whether Painter is idle and which project it has open (avipack_core::tools::painter_session).

Read-only: nothing in Painter is changed. `ready` is true when no project is open and Painter is idle, or when the
open project can be worked with (`is_in_edition_state`) and nothing is computing (`is_busy`).
"""


def main(args):
    import substance_painter.project as project

    def call(name, default):
        fn = getattr(project, name, None)
        return bool(fn()) if callable(fn) else default

    is_open = call("is_open", False)
    busy = call("is_busy", False)
    editable = call("is_in_edition_state", True) if is_open else True
    return {
        "projectOpen": is_open,
        "filePath": project.file_path() if is_open else None,
        "busy": busy,
        "ready": editable and not busy,
    }
