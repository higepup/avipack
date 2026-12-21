# 115 Bones preview: Resonite's chain simulated
status: done
depends: 110, 113, 114

## goal
On Resonite, the Bones preview simulates the picked chain as Resonite moves it, and a Swing switch sways the avatar
so the settings can be judged. VRChat is not simulated.

## scope
- in: `wireframe::swing` (own code, from studying Resonite's build): inertia, elasticity, damping, inertia force,
  gravity and local force, stiffness, sphere colliders, lengths, speed cap, terminal bones; fixed 1/60 s steps
- in: the Swing checkbox, the moving lines and offsets in `config::physbone_preview`
- out: VRChat PhysBones simulation; grabbing; player colliders; the avatar turning

## done when
- core tests: a still chain stays at rest; gravity bends it with lengths kept; stiffness 1 holds the shape; the
  sway makes the tip lag; a collider pushes bones out; left-out bones are not simulated
- UI test: VRChat simulates nothing; Resonite does, and Swing moves the chain
- docs updated; fmt, clippy, workspace tests pass

## spec
- [ui/bones_preview.md](../doc/ui/bones_preview.md) task 115
