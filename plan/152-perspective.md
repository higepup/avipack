# 152 perspective view in the 3D previews
status: done
depends: 118, 119, 094

## goal
Asked for by the user (2026-12-22): "add perspective view to previews, add a toggle for it, [perspective |
orthographic], make perspective default".

## scope
- in:
    1. `[ Perspective | Orthographic ]` in every 3D preview, one choice for all of them, kept in `settings.json` on this
       computer; perspective by default
    2. turning, moving, zooming, framing, sorting, textures and the handles (colliders, a new slot) right in both
    3. what reaches past the camera is cut off
- out: a depth buffer or a GPU callback, a setting for the field of view

## done when
- tests in both lenses: a projected point leads back to itself, zooming and moving keep the point under the pointer,
  zooming in never gets into what is framed, a triangle and an edge past the camera are cut, a texture is in its right
  place on a large floor, a handle's drag gives the right distance off the middle, the setting's default and round trip
- a UI test: the switch in one preview changes the others and survives a restart, a collider follows the pointer
- the snapshots of a mesh, a textured material, a collider and a narrow preview looked at
- the time to build a frame of a dense model compared with before

## spec
- [ui/previews.md](../doc/ui/previews.md) "perspective and orthographic", "preview camera"
- [storage.md](../doc/storage.md) "what goes where"
