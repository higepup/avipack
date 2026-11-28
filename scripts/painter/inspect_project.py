# SPDX-License-Identifier: MIT
"""Lists the open project's texture sets, their channels and the project's export preset (avipack_core::painter).

Read-only: nothing in Painter or the project is changed. Runs only in the app's own Painter instance, on the copy.

Returns:
  {"textureSets": [{"name", "width", "height", "layered", "uvTiles",
                    "channels": [{"type": <ChannelType name>, "label": <user label or "">, "format": <ChannelFormat name>}]}],
   "exportPreset": {"id": <what getProjectExportPreset() returned, or None>, "installed": bool,
                    "maps": [{"fileName", "channels": [{"destChannel", "srcChannel", "srcMapType", "srcMapName"}]}],
                    "error": <text or None>}}
Enum values are reported by name (ChannelType.User0 -> "User0"); the app maps them to export map names.
"""


def main(args):
    import substance_painter.textureset as textureset

    def enum_name(value):
        name = getattr(value, "name", None)
        return name if isinstance(name, str) else str(value).split(".")[-1]

    def call(obj, name, default):
        fn = getattr(obj, name, None)
        if not callable(fn):
            return default
        try:
            return fn()
        except Exception:
            return default

    sets = []
    for ts in textureset.all_texture_sets():
        res = ts.get_resolution()
        channels = []
        for ctype, channel in ts.get_stack().all_channels().items():
            label = call(channel, "label", "") or ""
            channels.append({
                "type": enum_name(ctype),
                "label": str(label),
                "format": enum_name(call(channel, "format", "")),
            })
        sets.append({
            "name": ts.name(),
            "width": int(res.width),
            "height": int(res.height),
            "layered": bool(call(ts, "is_layered_material", False)),
            "uvTiles": bool(call(ts, "has_uv_tiles", False)),
            "channels": channels,
        })
    return {"textureSets": sets, "exportPreset": _project_preset()}


def _project_preset():
    import json

    out = {"id": None, "installed": False, "maps": [], "error": None}
    try:
        import substance_painter.js as js

        preset = js.evaluate("alg.mapexport.getProjectExportPreset()")
    except Exception as e:
        out["error"] = f"{type(e).__name__}: {e}"
        return out
    if preset in (None, ""):
        return out
    out["id"] = preset if isinstance(preset, str) else json.dumps(preset, default=str)

    def ids(p):
        """The url and name of an export preset (ResourceExportPreset or PredefinedExportPreset)."""
        found = []
        rid = getattr(p, "resource_id", None)
        for obj in (rid, p):
            if obj is None:
                continue
            for attr in ("url", "name"):
                v = getattr(obj, attr, None)
                if callable(v):
                    try:
                        v = v()
                    except Exception:
                        v = None
                if isinstance(v, str) and v:
                    found.append(v)
        return found

    def matches(p):
        want = out["id"]
        for i in ids(p):
            if i == want or want.endswith("/" + i) or i.endswith("/" + want):
                return True
        return False

    try:
        import substance_painter.export as export

        candidates = list(export.list_resource_export_presets())
        lister = getattr(export, "list_predefined_export_presets", None)
        if callable(lister):
            candidates += list(lister())
        preset_obj = next((p for p in candidates if matches(p)), None)
        if preset_obj is None:
            return out
        try:
            output_maps = list(preset_obj.list_output_maps())
        except TypeError:
            # Painter's predefined presets (export-preset-generator://...) build their maps per stack: the maps of
            # every texture set, once each.
            import substance_painter.textureset as textureset

            output_maps, seen = [], set()
            for t in textureset.all_texture_sets():
                for m in preset_obj.list_output_maps(t.get_stack()):
                    key = json.dumps(m, sort_keys=True, default=str)
                    if key not in seen:
                        seen.add(key)
                        output_maps.append(m)
        maps = []
        for m in output_maps:
            maps.append({
                "fileName": str(m.get("fileName", "")),
                "channels": [{k: str(c.get(k, "")) for k in ("destChannel", "srcChannel", "srcMapType", "srcMapName")}
                             for c in m.get("channels", [])],
            })
        out["installed"] = True
        out["maps"] = maps
    except Exception as e:
        out["error"] = f"{type(e).__name__}: {e}"
    return out
