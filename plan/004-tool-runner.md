# 004 tool discovery and script runner
status: done
depends: 001

## goal
Find Blender 5.x and Substance Painter 11 on all three OSes and run shipped Python scripts with JSON arguments and JSON results.

## scope
- in: install detection (standard paths, registry on Windows, Steam libraries, user override in settings), version check, headless Blender runner (`-b --factory-startup --python-exit-code 1`), timeouts, result/error parsing, the runner for Painter remote scripts (HTTP to `localhost:60041`, fresh arguments per run, results via file)
- out: launching Painter itself (009), the scripts' content

## done when
- detection works on this machine (Blender from Steam, Painter in Program Files) and has tests with fake folders for Linux/macOS layouts
- a trivial Blender script round-trips JSON args -> JSON result; a failing script surfaces its traceback

## spec
- doc/app_control.md: Blender and Painter rows
- references/blender/*.py, references/substance_painter/remote.py
