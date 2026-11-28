# SPDX-License-Identifier: MIT
"""Opens the app's copy of a project (avipack_core::tools::painter_session).

args: {"path": <the copy in the app's cache>}. Runs only in the app's own Painter instance. A project that is
already open in that instance (an earlier copy) is closed without saving first. Nothing is ever saved.
"""


def main(args):
    import substance_painter.project as project

    if project.is_open():
        project.close()
    project.open(args["path"])
    return {"filePath": project.file_path()}
