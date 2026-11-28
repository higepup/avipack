# 007 decimation and clones
status: todo
depends: 006

## goal
Decimate meshes and create decimated clones while keeping every shape key.

## scope
- in: per-mesh decimation ratio from config, clones with their own ratio (for variants), shape keys preserved with the same names and order, triangle counts before/after into derived data
- out: choosing what to decimate (UI, 025)

## done when
- a decimated mesh keeps all shape keys and they still deform the expected regions (test)
- clones appear as separate meshes in the FBX with stable names

## spec
- doc/generation.md
