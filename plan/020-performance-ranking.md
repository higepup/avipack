# 020 performance ranking estimate
status: done
depends: 005, 013

## goal
Estimate VRChat's Avatar Performance Ranking (PC) per variant.

## scope
- in: VRChat's PC limits (from the VRChat docs, shipped with the app), triangles, materials, meshes, bones, PhysBones, texture memory, per-stat rank and overall rank
- out: Quest limits (032)

## done when
- the estimate matches the SDK's own ranking for a test avatar

## spec
- doc/ui/statistics_build.md: result

## result
- `avipack_core::performance` (doc/generation/build.md, performance rank), shown on the Validation tab (doc/ui.md)
- checked against the SDK 3.10.6's own stats for the reference avatar (base Medium, variant Good; every stat and
  rating equal, texture memory within 0.01 MB): `tests/performance_reference.rs`, fixture from
  `test/unity2022/performance_check.py`
- found: every mesh copy counts in the base avatar's rank (it is in the base prefab, off); a heavily decimated copy
  for a light variant can push the base's triangles over the limit. Whether 019 should leave copies out of the base
  prefab (and add them in the variants that use them) is for 019 to decide
