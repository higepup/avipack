# SPDX-License-Identifier: MIT
"""Closes the open project without saving and, with args {"quit": true}, quits Painter afterwards
(avipack_core::tools::painter_session). Runs only in the app's own Painter instance.

project.close() drops unsaved changes; the app never saves. The quit is queued on Qt's event loop so this request
still gets its answer; when Qt can't be imported the app ends the process itself.
"""


def main(args):
    import substance_painter.project as project

    closed = False
    if project.is_open():
        project.close()
        closed = True
    quitting = False
    if args.get("quit"):
        try:
            from PySide6 import QtCore, QtWidgets
        except ImportError:
            try:
                from PySide2 import QtCore, QtWidgets
            except ImportError:
                QtCore = QtWidgets = None
        app = QtWidgets.QApplication.instance() if QtWidgets else None
        if app is not None:
            QtCore.QTimer.singleShot(0, app.quit)
            quitting = True
    return {"closed": closed, "quitting": quitting}
