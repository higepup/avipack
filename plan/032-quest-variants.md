# 032 quest variants (low priority)
status: in progress
depends: 019

## goal
A Quest (Android) variant type: mobile materials, heavier decimation, Quest limits.

## scope
- in: VRChat mobile shaders, which maps carry over, Quest performance limits, the Quest prefab variant in the same package
- out: anything before the PC path works

## done when
- a Quest variant uploads after switching the project to Android

## spec
- doc/distribution.md: later / low priority
- doc/config/targets_variants.md: Quest variants; doc/unity_formats.md: Quest materials; doc/generation/build.md: performance rank;
  doc/app_control.md: import settings (Android override); doc/testing/unity.md: Quest variant

## progress (2026-12-01)
- built: `quest` on a variant (Unity only, schema-compatible default false), `quest::apply_preset` (copies
  decimated to ~10 000 triangles), `unity::quest` (VRChat/Mobile/Toon Standard materials from the Poiyomi ones, same
  texture files), the Quest prefab variant (Quest materials on every slot, material swaps with the Quest versions,
  no UV tile discard), the textures' Android override (`questMaxSize`, ASTC 6x6), the mobile rank limits and
  Android texture memory, the UI checkbox in Meshes & variants and "Rank (Quest)" in Validation; the import check's
  `--quest` / `--android` options
- checked against creators.vrchat.com (performance ranks, Android content limitations, Quest content
  optimization) on 2026-11-30
- checked in Unity 2022.3.22 on Android (batchmode import check with `--build`): 285/285, the Quest prefab builds
  with only mobile shaders and without the SDK's "Invalid Mobile Materials" dialog; the PC check still passes
  (214/214)
- still to check (by hand): a real upload of the Quest variant from Android in the VRChat SDK builder (the done-when);
  the SDK's mobile performance stats against the estimate; Unity 6 on Android
