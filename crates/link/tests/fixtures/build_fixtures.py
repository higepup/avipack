"""Builds the live link's test world (crates/link/tests/fixtures) from decoded .resonitepackage data trees.

Usage:  python build_fixtures.py <tree dir> <fixtures dir>

<tree dir> holds the whole decoded data trees (FrDT BSON as JSON, `tree.to_json()` of the core test reader):
  tree-ours.json     the avatar avipack's writer builds from tests/fixtures/resonite/avatar/humanoid.glb with
                     `config_with_every_variable()` (resonite_avatar.rs)
  tree-creator.json  tests/fixtures/resonite/avatar/humanoid-creator.resonitepackage (Resonite's Avatar Creator)
  tree-import.json   tests/fixtures/resonite/avatar/humanoid-import.resonitepackage (Resonite's model import only)
  tree-sample.json   the full sample of resonite_writer.rs (`write_full`): materials, toggles, dynamic bones,
                     no avatar setup
How to make them: temporary tests (not kept) that decode packages with the core test reader
(crates/core/tests/resonite/mod.rs):
  - in resonite_avatar.rs: write `humanoid()` with `config_with_every_variable()` through `write_with`; for that
    package and the humanoid-creator / humanoid-import fixtures write
    `decode_data_tree(&pkg.assets[&pkg.main_hash]).2.to_json()` as tree-ours.json, tree-creator.json,
    tree-import.json;
  - in resonite_writer.rs: `write_full(dir)`, then `resonite::dump::dump` of `Test Avatar.resonitepackage`; wrap its
    `types` and `tree` as {"Types", "Object", "Assets": []} in tree-sample.json;
then: python -I crates/link/tests/fixtures/build_fixtures.py <tree dir> crates/link/tests/fixtures

It writes:
  world.json         the `data` of `getSlot("Root", depth: -1, includeComponentData: true)` for a test world
  responses/*.json   literal example responses (Root at depth 0, one child at depth -1 without component data,
                     a getComponent, the two error shapes)

The conversion is approximate where a data tree does not say what ResoniteLink would: value `$type`s are guessed
from the BSON value (text -> "string", int32 -> "int", double -> "float", arrays -> float2/float3/floatQ/colorX),
reference `targetType`s from the target, non-persistent members become `empty`. Slot names, the slot tree,
component types and order, and which member references which element are exact.
"""

import json
import os
import re
import sys
from collections import OrderedDict

GUID = re.compile(r"^[0-9a-f]{8}-0000-0000-0000-000000000000$")
FE = "[FrooxEngine]FrooxEngine."


class Ids:
    """Hands out ResoniteLink-style ids (`Reso_<hex>`), one per data tree GUID."""

    def __init__(self, start):
        self.next = start
        self.map = {}

    def fresh(self):
        v = "Reso_%X" % self.next
        self.next += 1
        return v

    def of(self, scope, guid):
        key = (scope, guid)
        if key not in self.map:
            self.map[key] = self.fresh()
        return self.map[key]


def asset_provider(component_type):
    short = component_type.replace(FE, "")
    if short in ("StaticMesh", "SphereMesh", "BoxMesh") or short.endswith("Mesh"):
        return FE + "IAssetProvider<" + FE + "Mesh>"
    if short.endswith("Material"):
        return FE + "IAssetProvider<" + FE + "Material>"
    if short in ("StaticTexture2D",):
        return FE + "IAssetProvider<" + FE + "ITexture2D>"
    if short.startswith("PBS_") or short.startswith("XiexeToon") or short.startswith("Unlit"):
        return FE + "IAssetProvider<" + FE + "Material>"
    return None


VALUE_TAGS = {bool: "bool", str: "string", int: "int", float: "float"}


def value_of(member_name, data):
    """(ResoniteLink $type, value) of a data tree value."""
    if isinstance(data, bool):
        return "bool", data
    if isinstance(data, int):
        return ("long" if member_name == "OrderOffset" else "int"), data
    if isinstance(data, float):
        return "float", data
    if isinstance(data, str):
        if data.startswith("@packdb:///"):
            return "Uri", "resdb:///" + data[len("@packdb:///"):] + ".imported"
        return "string", data
    if data is None:
        return "string", None
    if isinstance(data, list):
        if len(data) == 5 and isinstance(data[4], str):
            r, g, b, a, profile = data
            return "colorX", {"r": r, "g": g, "b": b, "a": a, "profile": profile}
        if len(data) == 2:
            return "float2", {"x": data[0], "y": data[1]}
        if len(data) == 3:
            return "float3", {"x": data[0], "y": data[1], "z": data[2]}
        if len(data) == 4:
            if "Rotation" in member_name or member_name.endswith("Rot"):
                return "floatQ", {"x": data[0], "y": data[1], "z": data[2], "w": data[3]}
            return "float4", {"x": data[0], "y": data[1], "z": data[2], "w": data[3]}
    if isinstance(data, dict) and set(data) == {"Min", "Max"}:
        mn, mx = data["Min"], data["Max"]
        return "BoundingBox", {"min": {"x": mn[0], "y": mn[1], "z": mn[2]}, "max": {"x": mx[0], "y": mx[1], "z": mx[2]}}
    return "string", json.dumps(data)


class Converter:
    def __init__(self, tree, ids, scope):
        self.tree = tree
        self.types = tree["Types"]
        self.ids = ids
        self.scope = scope
        # GUID -> what it is: ("slot", None), ("component", type), ("member", tag)
        self.kind = {}
        self._index(tree["Object"])
        for a in tree.get("Assets", []):
            self._index_component(a)
        # references to a GUID that is nowhere in the tree (filled by the caller): guid -> (id, targetType)
        self.external = {}

    # ---- pass 1: what each GUID is
    def _index(self, slot):
        self.kind[slot["ID"]] = ("slot", None)
        # slot fields: drives target them (`BooleanValueDriver<bool>.TargetField` -> a slot's Active)
        for key, tag in (("Name", "string"), ("Tag", "string"), ("Active", "bool"), ("Position", "float3"),
                         ("Rotation", "floatQ"), ("Scale", "float3"), ("OrderOffset", "long")):
            if key in slot:
                self.kind[slot[key]["ID"]] = ("member", tag)
        for c in slot["Components"]["Data"]:
            self._index_component(c)
        for ch in slot["Children"]:
            self._index(ch)

    def _index_component(self, c):
        ty = self.types[c["Type"]]
        d = c["Data"]
        self.kind[d["ID"]] = ("component", ty)
        for k, v in d.items():
            if k in ("ID", "persistent-ID") or k.endswith("-ID"):
                continue
            self._index_member(k, v)

    def _index_member(self, name, v):
        if not isinstance(v, dict) or "ID" not in v:
            return
        if "Data" in v:
            data = v["Data"]
            tag = None
            scalar_list = isinstance(data, list) and data and not any(isinstance(e, dict) for e in data)
            bounds = isinstance(data, dict) and set(data) == {"Min", "Max"}
            if data is not None and not (isinstance(data, str) and GUID.match(data)):
                if not isinstance(data, (list, dict)) or scalar_list or bounds:
                    tag = value_of(name, data)[0]
            self.kind[v["ID"]] = ("member", tag)
            if isinstance(data, list):
                for e in data:
                    self._index_member(name, e)
            elif isinstance(data, dict) and set(data) != {"Min", "Max"}:
                for e in data.values():
                    self._index_member(name, e)
        else:
            self.kind[v["ID"]] = ("member", None)
            for k, e in v.items():
                if k != "ID" and not k.endswith("-ID"):
                    self._index_member(k, e)

    # ---- pass 2: conversion
    def rid(self, guid):
        return self.ids.of(self.scope, guid)

    def target_type(self, guid):
        if guid in self.external:
            return self.external[guid][1]
        kind = self.kind.get(guid)
        if kind is None:
            return FE + "IWorldElement"
        if kind[0] == "slot":
            return FE + "Slot"
        if kind[0] == "component":
            return asset_provider(kind[1]) or kind[1]
        tag = kind[1] or "float"
        return FE + "IField<" + tag + ">"

    def reference(self, member_id, guid, null_type=None):
        if guid is None:
            return {"$type": "reference", "id": member_id, "targetId": None,
                    "targetType": null_type or FE + "IWorldElement"}
        if guid in self.external:
            target = self.external[guid][0]
        elif guid in self.kind:
            target = self.rid(guid)
        else:
            target = None
        return {"$type": "reference", "id": member_id, "targetId": target, "targetType": self.target_type(guid)}

    def member(self, name, v):
        if not isinstance(v, dict) or "ID" not in v:
            return None
        mid = self.rid(v["ID"])
        if "Data" not in v:
            members = OrderedDict()
            for k, e in v.items():
                if k == "ID":
                    continue
                if k.endswith("-ID"):
                    members[k[:-3]] = {"$type": "empty", "id": self.rid(e)}
                    continue
                m = self.member(k, e)
                if m is not None:
                    members[k] = m
            return {"$type": "syncObject", "id": mid, "members": members}
        data = v["Data"]
        if isinstance(data, str) and GUID.match(data):
            return self.reference(mid, data)
        if isinstance(data, list) and (not data or isinstance(data[0], dict)):
            return {"$type": "list", "id": mid, "elements": [self.member(name, e) for e in data]}
        if isinstance(data, dict) and set(data) == {"Target"}:
            return {"$type": "empty", "id": mid}
        if isinstance(data, dict) and set(data) != {"Min", "Max"}:
            return {"$type": "dictionary<enum>", "id": mid, "enumType": "BodyNode",
                    "elements": OrderedDict((k, self.member(k, e)) for k, e in data.items())}
        if data is None and self.kind.get(v["ID"], (None, None))[1] is None:
            return self.reference(mid, None, null_reference_type(name))
        tag, value = value_of(name, data)
        if data is None:
            tag = null_reference_tag(name) or tag
            if tag == "reference":
                return self.reference(mid, None, null_reference_type(name))
        return {"$type": tag, "id": mid, "value": value}

    def component(self, c):
        ty = self.types[c["Type"]]
        d = c["Data"]
        members = OrderedDict()
        members["persistent"] = {"$type": "bool", "id": self.rid(d.get("persistent-ID") or d["ID"] + "-p"), "value": True}
        for k, v in d.items():
            if k in ("ID", "persistent-ID", "persistent"):
                continue
            if k.endswith("-ID"):
                members[k[:-3]] = {"$type": "empty", "id": self.rid(v)}
                continue
            m = self.member(k, v)
            if m is not None:
                members[k] = m
        return OrderedDict([("id", self.rid(d["ID"])), ("isReferenceOnly", False),
                            ("componentType", ty), ("members", members)])

    def slot(self, s, parent_id, name=None):
        sid = self.rid(s["ID"])
        f = lambda key, t: OrderedDict([("id", self.rid(s[key]["ID"])), ("value", value_of(key, s[key]["Data"])[1] if t else s[key]["Data"])])
        out = OrderedDict()
        out["id"] = sid
        out["isReferenceOnly"] = False
        out["parent"] = OrderedDict([("id", self.rid(s["ID"] + "-parent")), ("targetId", parent_id),
                                     ("targetType", FE + "Slot")])
        out["position"] = f("Position", True)
        out["rotation"] = f("Rotation", True)
        out["scale"] = f("Scale", True)
        out["isActive"] = f("Active", False)
        out["isPersistent"] = OrderedDict([("id", self.rid(s["ID"] + "-persistent")), ("value", True)])
        out["name"] = f("Name", False)
        if name is not None:
            out["name"]["value"] = name
        out["tag"] = f("Tag", False)
        out["orderOffset"] = f("OrderOffset", False)
        out["components"] = [self.component(c) for c in s["Components"]["Data"]]
        out["children"] = [self.slot(ch, sid) for ch in s["Children"]]
        return out


def null_reference_type(name):
    return {
        "Mesh": FE + "IAssetProvider<" + FE + "Mesh>",
        "User": FE + "User",
        "ProxyBoundsSource": FE + "SkinnedMeshRenderer",
    }.get(name, FE + "IWorldElement")


def null_reference_tag(name):
    return None


# ------------------------------------------------------------------ hand-made world parts

class World:
    def __init__(self):
        self.ids = Ids(0x100)

    def field(self, value):
        return OrderedDict([("id", self.ids.fresh()), ("value", value)])

    def slot(self, name, parent_id, components=(), children=(), sid=None, active=True, position=(0, 0, 0)):
        sid = sid or self.ids.fresh()
        out = OrderedDict()
        out["id"] = sid
        out["isReferenceOnly"] = False
        out["parent"] = OrderedDict([("id", self.ids.fresh()), ("targetId", parent_id), ("targetType", FE + "Slot")])
        out["position"] = self.field({"x": position[0], "y": position[1], "z": position[2]})
        out["rotation"] = self.field({"x": 0, "y": 0, "z": 0, "w": 1})
        out["scale"] = self.field({"x": 1, "y": 1, "z": 1})
        out["isActive"] = self.field(active)
        out["isPersistent"] = self.field(True)
        out["name"] = self.field(name)
        out["tag"] = self.field(None)
        out["orderOffset"] = self.field(0)
        out["components"] = [c(sid) if callable(c) else c for c in components]
        out["children"] = []
        for ch in children:
            out["children"].append(ch(sid) if callable(ch) else ch)
        return out

    def component(self, ty, members=(), cid=None):
        m = OrderedDict()
        m["persistent"] = {"$type": "bool", "id": self.ids.fresh(), "value": True}
        m["UpdateOrder"] = {"$type": "int", "id": self.ids.fresh(), "value": 0}
        m["Enabled"] = {"$type": "bool", "id": self.ids.fresh(), "value": True}
        for k, v in members:
            v = dict(v)
            v.setdefault("id", self.ids.fresh())
            m[k] = v
        return OrderedDict([("id", cid or self.ids.fresh()), ("isReferenceOnly", False),
                            ("componentType", FE + ty), ("members", m)])


def converted(world, tree, scope, parent_id, name=None, externals=None):
    conv = Converter(tree, world.ids, scope)
    if externals:
        conv.external.update(externals)
    return conv, conv.slot(tree["Object"], parent_id, name)


def asset_slot(world, conv, tree, name, parent_id):
    """The record-level assets of a package (meshes, materials outside the slot tree) on one slot, as Resonite
    keeps an imported model's assets on `Root/Assets/<name> - Assets` (avideck, live)."""
    comps = [conv.component(a) for a in tree["Assets"]]
    return world.slot(name, parent_id, components=comps)


def main():
    src, out = sys.argv[1], sys.argv[2]
    load = lambda n: json.load(open(os.path.join(src, "tree-%s.json" % n), encoding="utf-8"), object_pairs_hook=OrderedDict)
    ours, creator, imported, sample = load("ours"), load("creator"), load("import"), load("sample")

    w = World()
    root_id = "Root"

    # Root's own component: the shared shadow ramp texture Resonite points new XiexeToon materials at (avideck,
    # live 2026-12-06: `outside:Root#[FrooxEngine]FrooxEngine.StaticTexture2D[n]`).
    ramp = w.component("StaticTexture2D", [
        ("URL", {"$type": "Uri", "value": "resdb:///0000000000000000000000000000000000000000000000000000000000000000.png"}),
        ("IsNormalMap", {"$type": "bool", "value": False}),
    ])

    # The worn avatar: the creator's package. Its meshes and materials sit on `Root/Assets/<name> - Assets`.
    user_a = w.ids.fresh()
    worn_conv = Converter(creator, w.ids, "creator")
    user_ref_target = "Reso_FFFF0"  # a User object: not a slot or component, never in a getSlot answer
    worn = worn_conv.slot(creator["Object"], user_a)
    # Worn: SimpleAvatarProtection.User.User points at the wearing User (run-time link, not an asset).
    for c in worn["components"]:
        if c["componentType"].endswith("CommonAvatar.AvatarRoot"):
            # worn: where it came from (avideck, live: `_originalParent` -> "Root")
            c["members"]["_originalParent"]["targetId"] = "Root"
            c["members"]["_originalParent"]["targetType"] = FE + "Slot"
            break
    for c in worn["components"]:
        if c["componentType"].endswith("SimpleAvatarProtection"):
            c["members"]["User"]["members"]["User"]["targetId"] = user_ref_target
            c["members"]["User"]["members"]["User"]["targetType"] = FE + "User"
            c["members"]["User"]["members"]["_userId"]["value"] = "U-TestHost"
    # And one material pointing at the shared ramp on Root (outside, followed).
    worn_assets = asset_slot(w, worn_conv, creator, "Avipack Humanoid.glb - Assets", None)
    for c in worn_assets["components"]:
        if c["componentType"].endswith("PBS_Metallic"):
            c["members"]["EmissiveMap"] = {"$type": "reference", "id": w.ids.fresh(), "targetId": ramp["id"],
                                           "targetType": FE + "IAssetProvider<" + FE + "ITexture2D>"}
            break

    # The imported (not set up) model on a shelf: BipedRig, no AvatarRoot; its assets slot has the same name.
    imp_conv = Converter(imported, w.ids, "import")
    imp_assets = asset_slot(w, imp_conv, imported, "Avipack Humanoid.glb - Assets", None)

    def with_parent(slot, parent):
        slot["parent"]["targetId"] = parent
        return slot

    user_root = lambda: w.component("UserRoot", [
        ("_user", {"$type": "reference", "targetId": None, "targetType": FE + "User"}),
    ])
    user_slot_a = w.slot("User <noparse=8>TestHost (ID2B00)", root_id, sid=user_a,
                         components=[user_root()],
                         children=[lambda p: with_parent(worn, p),
                                   lambda p: w.slot("LeftController", p),
                                   lambda p: w.slot("RightController", p)])
    user_slot_b = w.slot("User <noparse=7>Visitor (ID2C00)", root_id, components=[user_root()],
                         children=[lambda p: w.slot("LeftController", p)])

    assets_slot = w.slot("Assets", root_id, children=[lambda p: with_parent(worn_assets, p),
                                                      lambda p: with_parent(imp_assets, p)])

    _, standing = converted(w, ours, "ours", root_id)
    _, sample_slot = converted(w, sample, "sample", root_id)
    imported_slot = imp_conv.slot(imported["Object"], None)
    props = w.slot("Props", root_id, children=[
        lambda p: w.slot("Shelf", p, children=[lambda q: with_parent(imported_slot, q)])])

    light = w.slot("Light", root_id, components=[w.component("Light", [
        ("LightType", {"$type": "enum", "enumType": "LightType", "value": "Directional"})])])
    ground = w.slot("Ground", root_id, components=[
        w.component("BoxMesh", []), w.component("PBS_Metallic", []), w.component("MeshRenderer", [])])
    # the ground's renderer uses its own mesh and material
    mesh_c, mat_c, ren_c = ground["components"]
    ren_c["members"]["Mesh"] = {"$type": "reference", "id": w.ids.fresh(), "targetId": mesh_c["id"],
                                "targetType": FE + "IAssetProvider<" + FE + "Mesh>"}
    ren_c["members"]["Materials"] = {"$type": "list", "id": w.ids.fresh(), "elements": [
        {"$type": "reference", "id": w.ids.fresh(), "targetId": mat_c["id"],
         "targetType": FE + "IAssetProvider<" + FE + "Material>"}]}

    root = w.slot("Root", None, sid=root_id, components=[ramp], children=[
        light, ground, user_slot_a, user_slot_b, assets_slot,
        with_parent(standing, root_id), with_parent(sample_slot, root_id), props])
    root["parent"]["targetId"] = None

    os.makedirs(os.path.join(out, "responses"), exist_ok=True)
    with open(os.path.join(out, "world.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(root, f, separators=(",", ":"))
        f.write("\n")

    # ---- literal example responses
    def ref_slot(s):
        return OrderedDict([("id", s["id"]), ("isReferenceOnly", True), ("parent", None), ("position", None),
                            ("rotation", None), ("scale", None), ("isActive", None), ("isPersistent", None),
                            ("name", s["name"]), ("tag", None), ("orderOffset", None),
                            ("components", None), ("children", None)])

    def ref_component(c):
        return OrderedDict([("id", c["id"]), ("isReferenceOnly", True), ("componentType", c["componentType"]),
                            ("members", None)])

    def cut(s, depth, data):
        o = OrderedDict((k, v) for k, v in s.items() if k not in ("components", "children"))
        o["components"] = [c if data else ref_component(c) for c in s["components"]]
        if depth == 0:
            o["children"] = [ref_slot(ch) for ch in s["children"]]
        else:
            o["children"] = [cut(ch, depth - 1, data) for ch in s["children"]]
        return o

    def write(name, value):
        with open(os.path.join(out, "responses", name), "w", encoding="utf-8", newline="\n") as f:
            json.dump(value, f, indent=1)
            f.write("\n")

    write("getSlot-root-depth0.json", OrderedDict([("$type", "slotData"), ("depth", 0),
                                                   ("data", cut(root, 0, False)), ("sourceMessageId", "m-1"),
                                                   ("success", True), ("errorInfo", None)]))
    write("getSlot-user-depth-1-nodata.json", OrderedDict([("$type", "slotData"), ("depth", -1),
                                                           ("data", cut(user_slot_b, -1, False)),
                                                           ("sourceMessageId", "m-2"), ("success", True),
                                                           ("errorInfo", None)]))
    write("getComponent-ramp.json", OrderedDict([("$type", "componentData"), ("data", ramp),
                                                 ("sourceMessageId", "m-3"), ("success", True),
                                                 ("errorInfo", None)]))
    # error shapes as seen live by avideck (2026-12-02, ResoniteLink 0.13.1.0)
    write("error-slot-not-found.json", OrderedDict([("$type", "slotData"), ("depth", 0), ("data", None),
                                                    ("sourceMessageId", "m-4"), ("success", False),
                                                    ("errorInfo", "Slot with ID 'Reso_DEADBEEF00' not found.")]))
    write("error-component-not-found.json", OrderedDict([("$type", "componentData"), ("data", None),
                                                         ("sourceMessageId", "m-5"), ("success", False),
                                                         ("errorInfo", "Component with ID 'Reso_DEADBEEF01' not found.")]))


if __name__ == "__main__":
    main()
