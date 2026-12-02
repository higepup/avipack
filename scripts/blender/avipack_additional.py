# SPDX-License-Identifier: GPL-2.0-or-later
"""Additional models for the export (task 043, doc/generation.md "additional models"). Written next to export.py;
`import avipack_additional`.

The Rust side (avipack_core::model::additional::merge) decides every name; this module only carries it out on the
scene. Each spec (export.py's args["additional"]):
  {"path", "kind", "scene" (a .blend's scene derive read), "mode": "armatureLinked" | "parented",
   "armature": <its armature's name in the file> | null, "attachedTo": <main bone> | null,
   "offset": [x, y, z] (metres, world axes, task 050; missing = none),
   "meshes": {<name in the file>: <merged name>} (only the meshes the export keeps),
   "materials": {<name in the file>: <merged name>},
   "bones": {<name in the file>: <merged name>} (a shared bone matched by name or through the humanoid mapping,
            `J_Bip_C_Hips` -> `Hips` (task 044), or an added bone),
   "addedBones": [[<name in the file>, <merged name>, <merged parent> | null], ...] (parents first)}

load_all() brings every file into the open scene (FBX / glTF through the importers, a .blend by appending the
scene derive read; nothing is saved) with the merged names: before each import every existing object and
material is renamed out of the way, so the file's own names come in unchanged and can be looked up; then the
originals get their names back and the file's meshes and materials take their merged names. The file's top-level
objects are then moved by the spec's offset (children move with them), before export.py bakes the transforms. Other objects of the
file get `avipack_extra_<n>_<name>`, its armature `avipack_extra_<n>`.

bind() runs inside export.py's normalise, after every transform is baked: the added bones go into the main
armature (edit mode; head, tail, roll and deform flag of the file's bone), the meshes' vertex groups take the
merged bone names (a group already holding that name gets the weights added), and each mesh is skinned to the main armature: a mesh the file's armature deforms keeps its
weights (armature modifier pointed at the main armature), a mesh held by one of its bones gets that bone with full
weight, any other mesh of a parented model gets the bone it is attached to with full weight. The file's armature
is removed afterwards.
"""
import bpy
from mathutils import Vector

from avipack_scene import import_file

HOLD = "avipack~"


def _import(spec):
    """Imports or appends the file; returns the objects and materials it added."""
    before_o, before_m = set(bpy.data.objects), set(bpy.data.materials)
    if spec["kind"] == "blend":
        with bpy.data.libraries.load(spec["path"], link=False) as (src, dst):
            scene = spec.get("scene")
            dst.scenes = [scene] if scene in src.scenes else list(src.scenes[:1])
        coll = bpy.data.collections.new("avipack_extra")
        bpy.context.scene.collection.children.link(coll)
        for sc in dst.scenes:
            if sc is None:
                continue
            for o in sc.objects:
                if o.name not in coll.objects:
                    coll.objects.link(o)
            bpy.data.scenes.remove(sc)
    else:
        vl = bpy.context.view_layer
        vl.active_layer_collection = vl.layer_collection
        import_file(spec["path"], spec["kind"])
    added_o = [o for o in bpy.data.objects if o not in before_o]
    added_m = [m for m in bpy.data.materials if m not in before_m]
    return added_o, added_m


def take_name(idb, name, coll):
    """Gives `idb` the name; another datablock holding it (outside the export, the merge made the names unique)
    is renamed out of the way first."""
    if idb.name == name:
        return
    other = coll.get(name)
    if other is not None and other is not idb:
        other.name = name + ".avipack-renamed"
    idb.name = name


def load_one(index, spec):
    """Brings one file in; returns its armature object (or None) and its meshes by merged name."""
    held = []
    n = 0
    for coll in (bpy.data.objects, bpy.data.materials):
        for idb in list(coll):
            if idb.library is not None:
                continue  # linked from a library: can't be renamed (and is never exported under its name)
            held.append((idb, idb.name))
            idb.name = f"{HOLD}{n}"
            n += 1
    objects, materials = _import(spec)
    # the file's names, then move them aside while the originals get theirs back
    file_objects = [(o, o.name) for o in objects]
    file_materials = [(m, m.name) for m in materials]
    for i, (idb, _) in enumerate(file_objects + file_materials):
        idb.name = f"{HOLD}x{index}_{i}"
    for idb, name in held:
        idb.name = name

    arm, meshes = None, {}
    for o, name in file_objects:
        merged = spec["meshes"].get(name) if o.type == "MESH" else None
        if merged:
            take_name(o, merged, bpy.data.objects)
            meshes[merged] = o
        elif o.type == "ARMATURE" and name == spec.get("armature"):
            take_name(o, f"avipack_extra_{index}", bpy.data.objects)
            arm = o
        else:
            take_name(o, f"avipack_extra_{index}_{name}", bpy.data.objects)
    for m, name in file_materials:
        merged = spec["materials"].get(name)
        take_name(m, merged or f"avipack_extra_{index}_{name}", bpy.data.materials)
    move(objects, spec.get("offset"))
    return arm, meshes


def move(objects, offset):
    """Moves the objects without a parent among `objects` by `offset` in world space; their children follow."""
    if not offset or not any(offset):
        return
    # metres; the scene's objects are in its units (export.py's normalise scales them to metres later)
    d = Vector(offset) / (bpy.context.scene.unit_settings.scale_length or 1.0)
    added = set(objects)
    # an appended .blend's world matrices are only worked out by an update: without it the rig's own place is lost
    bpy.context.view_layer.update()
    for o in objects:
        if o.parent is None or o.parent not in added:
            o.matrix_world.translation += d


def load_all(specs):
    """Every additional model; returns per spec {"spec", "armature", "meshes"} and the owner of each mesh."""
    loaded, owner = [], {}
    for i, spec in enumerate(specs):
        arm, meshes = load_one(i, spec)
        entry = {"spec": spec, "armature": arm, "meshes": meshes}
        loaded.append(entry)
        for name in meshes:
            owner[name] = entry
    return loaded, owner


def deformed_by(o, arm):
    return any(m.type == "ARMATURE" and m.object == arm for m in o.modifiers) or (
        o.parent == arm and o.parent_type == "ARMATURE")


def bone_holder(o, arm):
    p = o
    while p.parent is not None:
        if p.parent == arm and p.parent_type == "BONE" and p.parent_bone:
            return p.parent_bone
        p = p.parent
    return None


def binding(o, entry):
    """How a mesh of an additional model is skinned, worked out before the parents are cleared:
    ("deform", None), ("bone", <merged bone>) or ("rigid", <merged bone> | None)."""
    xarm, spec = entry["armature"], entry["spec"]
    if xarm is not None:
        if o.parent == xarm and o.parent_type == "ARMATURE" and not any(
                m.type == "ARMATURE" and m.object == xarm for m in o.modifiers):
            o.modifiers.new("Armature", "ARMATURE").object = xarm
        if deformed_by(o, xarm):
            return ("deform", None)
        holder = bone_holder(o, xarm)
        if holder is not None:
            return ("bone", spec["bones"].get(holder, holder))
    return ("rigid", spec.get("attachedTo"))


def add_bones(arm, loaded):
    """The added bones of every file into the main armature (its data already in world space, like theirs)."""
    todo = [(e["armature"], b) for e in loaded if e["armature"] is not None for b in e["spec"]["addedBones"]]
    if arm is None or not todo:
        return
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    arm.select_set(True)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    edit = arm.data.edit_bones
    for xarm, (name, merged, parent) in todo:
        b = xarm.data.bones[name]
        e = edit.new(merged)
        e.head = b.head_local
        e.tail = b.tail_local
        if (e.tail - e.head).length < 1e-5:
            e.tail = e.head + b.matrix_local.to_3x3().col[1].normalized() * 0.01
        e.align_roll(b.matrix_local.to_3x3().col[2])
        e.use_deform = b.use_deform
        e.use_connect = False
        if parent and parent in edit:
            e.parent = edit[parent]
    bpy.ops.object.mode_set(mode="OBJECT")


def full_weight(o, bone, arm):
    bones = {b.name for b in arm.data.bones}
    for g in list(o.vertex_groups):
        if g.name in bones:
            o.vertex_groups.remove(g)
    g = o.vertex_groups.new(name=bone)
    g.add(list(range(len(o.data.vertices))), 1.0, "REPLACE")
    o.modifiers.new("Armature", "ARMATURE").object = arm


def merge_group(o, src, dst):
    """Adds the weights of vertex group `src` to `dst` and removes `src` (a group already named like the bone the
    merge matched, e.g. a leftover group without a bone of its own)."""
    for v in o.data.vertices:
        for g in v.groups:
            if g.group == src.index and g.weight > 0.0:
                dst.add([v.index], g.weight, "ADD")
    o.vertex_groups.remove(src)


def bind(arm, loaded, bindings):
    """Skins every additional mesh to the main armature and removes the files' armatures."""
    add_bones(arm, loaded)
    for entry in loaded:
        xarm, spec = entry["armature"], entry["spec"]
        renames = {k: v for k, v in spec["bones"].items() if k != v}
        for name, o in entry["meshes"].items():
            # vertex groups take the merged bone names (through a temporary name, so swaps can't collide)
            groups = [g for g in o.vertex_groups if g.name in renames]
            for g in groups:
                g.name = f"{HOLD}{g.name}"
            for g in groups:
                target = renames[g.name[len(HOLD):]]
                other = o.vertex_groups.get(target)
                if other is not None and other != g:
                    merge_group(o, g, other)
                else:
                    g.name = target
            kind, bone = bindings.get(name, ("rigid", None))
            for m in list(o.modifiers):
                if m.type == "ARMATURE" and (m.object is None or m.object == xarm):
                    if kind == "deform" and arm is not None and m.object == xarm:
                        m.object = arm
                    else:
                        o.modifiers.remove(m)
            if arm is not None and kind in ("bone", "rigid") and bone:
                full_weight(o, bone, arm)
        if xarm is not None:
            bpy.data.objects.remove(xarm)
