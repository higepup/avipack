# 003 config and derived data model
status: todo
depends: 001

## goal
Rust types (serde) and a JSON schema for the user's config and for the derived data, so every other task reads and writes the same shapes.

## scope
- in: config (blendshape purposes, decimation, clones, variants and overrides, physbones, texture assignment overrides, texture output settings, excluded meshes, slider steps, resonite shader choice), derived (meshes, materials, shape keys + sections, UV layers, bones, texture sets/maps, warnings), schema generation, a version field for later migrations
- out: the rules that fill them (014), UI (025)

## done when
- round-trip tests (serialize -> deserialize) for config and derived
- the JSON schema is generated from the types and checked in

## spec
- doc/config.md
- doc/generation.md
