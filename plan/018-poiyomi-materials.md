# 018 poiyomi materials
status: done
depends: 013, 016

## goal
Write Poiyomi Toon (free) `.mat` files against the version the app ships data for.

## scope
- in: shipped shader GUID and property data for the built-against version, render modes (opaque / cutout / transparent), culling, texture slots from 013, UV tile discard settings from 008
- out: Quest materials (032)

## done when
- materials render correctly in Unity with the built-against Poiyomi version (property checks through the test workflows)

## spec
- doc/app_control.md: Unity row (dependencies)

## notes
- formats from the Unity-made reference materials (task 036): doc/unity_formats.md, Poiyomi materials. A minimal `.mat` (only the properties set) loads with shader defaults for the rest; the rendering preset `_Mode` needs its `on_value_actions` (render queue, RenderType tag, blend floats) written too, and `ThryToggle` properties that are on need their keyword
- done (2026-11-30): `avipack_core::unity::poiyomi`; decisions and checks in doc/unity_formats.md (Poiyomi materials, the writer). The import check's test package has two materials; 154/154 checks pass in Unity 2022.3.22 and 6000.0.85f2
