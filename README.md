# Avipack

An app that builds a VRChat `.unitypackage` and Resonite `.resonitepackage` files from an avatar model and its textures.

- specification and design: `doc/` (start with `doc/specification.md`), code layout: `doc/architecture.md`
- development plan: `plan/README.md`

```
cargo run -p avipack
```

License: MIT (`LICENSE`), except `scripts/blender/` which is GPL-2.0-or-later.

Third-party data: the dance clips in `assets/animations/` come from the CMU Graphics Lab Motion Capture Database
(mocap.cs.cmu.edu, created with funding from NSF EIA-0196217) and keep their own terms; see
`assets/animations/NOTICE.md`.
