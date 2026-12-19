# 118 previews: the camera turns around what is focused, smoother zoom and pan
status: done
depends: 049, 117

## goal
Every 3D preview turns about the centre of what it focuses (the picked bones or collider, the material, the mesh,
the toggle's meshes, the model), also after moving or zooming; zoom goes toward the pointer and is smooth; framing
again glides; F frames the focused part.

## scope
- in: `View::with_pivot`, `View::zoom_at`, `View::lerp`, `Glide` (core); `Scene::focus` and the camera in
  `wire_view` (pivot glide on a new focus, zoom toward the pointer, pinch / Ctrl+scroll, eased keyboard zoom,
  double-click / F / Home glide to the focus); the focus of each preview; the hint strings
- out: a perspective camera; fly / walk navigation; saving the camera

## done when
- core tests: turning keeps the pivot in place and a new pivot keeps the picture; zooming keeps the point under the
  pointer (also at the limits); a glide reaches its target, eased, the short way round
- UI test: zoom toward a point keeps it under the pointer; F and a double-click frame the focus again
- docs updated; fmt, clippy, workspace tests pass

## spec
- [ui.md](../doc/ui.md) "built (task 118)", "built (task 049)"
