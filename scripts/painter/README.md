# Painter scripts

Python scripts the app runs inside Substance 3D Painter through remote scripting (see doc/app_control.md).
Adobe's API carries no licence condition on scripts, so this folder is MIT like the rest of the repository.

Each script defines `main(args)` and returns a JSON value; `avipack_bootstrap.py` is sent with it and writes the
result to a file, since Painter does not return `print` output. Scripts are added by the Painter tasks
(plan/009 onwards: `status.py`, `open_project.py`, `close_project.py` for the session; plan/010: `inspect_project.py`, `export_textures.py` for the texture export); `references/substance_painter/` only holds example code.
