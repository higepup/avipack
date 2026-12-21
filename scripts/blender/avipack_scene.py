# SPDX-License-Identifier: GPL-2.0-or-later
"""Shared helpers for the app's Blender scripts (derive.py, export.py). Written next to the script into the run's
work folder; avipack_bootstrap.py puts that folder on sys.path, so a script can `import avipack_scene`."""
import re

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


SIDE_WORD = re.compile(r"(?:^|[^a-z])(l|left|r|right)(?:[^a-z]|$)")
SIDE_GLUED = re.compile(r"^(left|right)[a-z]|[a-z](left|right)$")


def bone_side(name):
    """+1 for a bone of the character's left (`Hand.L`, `LeftArm`, `arm_left`), -1 for the right, 0 for none."""
    low = name.lower()
    m = SIDE_WORD.search(low)
    word = m.group(1) if m else None
    if word is None:
        g = SIDE_GLUED.search(low)
        word = (g.group(1) or g.group(2)) if g else None
    if word is None and len(name) > 1 and name[-2].islower() and name[-1] in "LR":
        word = name[-1].lower()
    if word in ("l", "left"):
        return 1
    if word in ("r", "right"):
        return -1
    return 0


def faces_backwards(arm, arm_world):
    """The character faces +Y: its left-side bones are at -X on average (facing -Y, the left is at +X). Only when
    both sides have bones and they are clearly apart."""
    left, right = [], []
    for b in arm.data.bones:
        s = bone_side(b.name)
        x = (arm_world @ b.head_local).x
        if s > 0:
            left.append(x)
        elif s < 0:
            right.append(x)
    if not left or not right:
        return False
    gap = sum(left) / len(left) - sum(right) / len(right)
    return gap < -1e-3
