# 120 Bones preview: motion-capture dance clips
status: done
depends: 117

## goal
The Bones preview plays real dances (motion capture) besides the procedural ones, retargeted onto any humanoid
avatar, so a chain can be judged on natural movement.

## scope
- in: `wireframe::clip`: a compact clip format (world turns per humanoid bone, the hips' shift in hips heights,
  30 fps, quantised), embedded clips in `assets/animations/`, a looping player and retargeting that makes up for
  another rest pose (A-pose avatar, T-pose capture)
- in: `clip::bvh` (BVH reader, conversion, loop search) and the dev tool `examples/dance_clips`; the BVH files are
  not committed
- in: 6 to 10 clips from the CMU Graphics Lab Motion Capture Database, under 1 MB together, credited in
  `assets/animations/NOTICE.md`; 100STYLE if a small download exists
- in: the dance dropdown lists the clips (translatable names) under their own heading; Play / Pause / Rest pose and
  Resonite's simulation work with them
- out: fingers, foot contact (IK), VRChat simulation, clips from the user's own files

## done when
- core tests: the BVH parser reads a tiny inline BVH; a BVH becomes a clip; a clip round-trips through its file;
  retargeting turns the arms on T- and A-pose rigs; every embedded clip loops (end ≈ start) and moves the arms
- UI test: a clip picked in the dropdown plays, the model moves, Rest pose puts it back, Resonite's chain moves
- NOTICE.md, distribution.md (license), README credit; docs updated; fmt, clippy, workspace tests pass

## spec
- [ui/bones_preview.md](../doc/ui/bones_preview.md) task 120, task 117; [generation.md](../doc/generation.md) material
  preview, dance clips; [distribution.md](../doc/distribution.md) license
