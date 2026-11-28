# SPDX-License-Identifier: GPL-2.0-or-later
"""Shared helpers for the app's Blender scripts (derive.py, export.py). Written next to the script into the run's
work folder; avipack_bootstrap.py puts that folder on sys.path, so a script can `import avipack_scene`."""
import bpy


def load(path, kind):
    """FBX / glTF / GLB: import on an empty scene. .blend: already opened by the runner."""
    if kind == "blend":
        return
    bpy.ops.wm.read_homefile(use_empty=True)
    import_file(path, kind)


def import_file(path, kind):
    if kind == "fbx":
        patch_fbx_light_import()
        bpy.ops.import_scene.fbx(filepath=path)
    else:
        bpy.ops.import_scene.gltf(filepath=path)


def patch_fbx_light_import():
    """Blender 5.1's FBX importer sets light.cycles.cast_shadow, which Cycles no longer has, and fails on any FBX
    with a light. Give the settings a dummy property so the import goes through (lights are not exported anyway)."""
    probe = bpy.data.lights.new("avipack_probe", "POINT")
    try:
        settings = getattr(probe, "cycles", None)
        if settings is not None and "cast_shadow" not in settings.bl_rna.properties:
            type(settings).cast_shadow = bpy.props.BoolProperty(default=True)
    finally:
        bpy.data.lights.remove(probe)


def triangles(me):
    me.calc_loop_triangles()
    return len(me.loop_triangles)


def ordered_bones(arm):
    """Parents before children, siblings in Blender's order."""
    roots = [b for b in arm.data.bones if b.parent is None]
    out = []
    stack = list(reversed(roots))
    while stack:
        b = stack.pop()
        out.append(b)
        stack.extend(reversed(list(b.children)))
    return out
