# 013 texture repacking per target
status: done
depends: 012

## goal
Write the textures each target shader needs from the matched maps.

## scope
- in: Poiyomi Toon layouts, XiexeToon, PBS Metallic, PBS Specular, normal OpenGL/DirectX conversion, roughness <-> smoothness, bit depth (source depth, max 16), EXR clamp with warning
- out: the materials themselves (018, 023)

## done when
- each target layout has a test with known input pixels -> expected output pixels

## spec
- doc/mapping.md: materials
- doc/config.md: textures
- built: doc/generation/textures.md, texture repacking
