# 075 shape keys: a default value
status: todo
depends: 014, 023

## goal
In Shape keys each key can get a default value (0 to 1, default 0): the weight the key has when the avatar loads.
It is a fixed value, set on the mesh in the outputs: in Resonite the SkinnedMeshRenderer's blend shape weight.
A toggle or slider that drives the key still overrides it.

## scope
- in: the config field (optional, left out of JSON when 0; schema updated), the Shape keys editor (a value per key),
  the Resonite writer sets the blend shape weight
- in: Unity too if it is simple (the SkinnedMeshRenderer's m_BlendShapeWeights in the prefab); otherwise note it in
  doc/config.md as Resonite only and make the UI say so
- out: animating the value

## done when
- core unit tests: a key with a default value gets that weight in the Resonite package; 0 writes nothing new
- a UI test: setting the value changes the config
- doc/config.md and doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/config.md: shape keys; doc/mapping.md: sliders / meshes; doc/resonite_package.md; doc/ui.md: shape keys
