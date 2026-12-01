# Texture assignment warnings (avipack_core::textures::assign::codes). $file is a file name, $set a texture set,
# $material a material of the model, $role a texture role (its JSON name).

warn-assign-material-no-textures = No textures were found for the material { $material }. Choose a texture set for it, or leave it without textures.
warn-assign-ambiguous = Several texture sets fit the material { $material } equally well; { $set } is used, { $other } would fit too.
warn-assign-word-match = No texture set or file has the name of the material { $material }, so { $set } is used because some words of the names match. Check that it fits, or choose the textures by hand.
warn-assign-set-unused = The texture set { $set } is not used by any material. Assign it to a material by hand if it belongs to one.
warn-assign-map-unused = { $file } of texture set { $set } is not used: the material already gets another { $role ->
        [baseColor] base colour
        [opacity] opacity
        [normal] normal
        [normalDirectX] normal (DirectX)
        [metallic] metallic
        [roughness] roughness
        [smoothness] smoothness
        [metallicSmoothness] metallic/smoothness
        [emission] emission
        [occlusion] ambient occlusion
        [height] height
        [outlineMask] outline mask
        [shadowRampMask] shadow ramp mask
       *[other] mask
    } map.
warn-assign-file-unused = { $file } could not be assigned to a material. Assign it by hand if it belongs to one.
warn-assign-override-unknown-material = A texture choice is saved for the material { $material }, which the model no longer has.
warn-assign-override-unknown-set = The texture set { $set } chosen for { $material } is no longer among the inputs; the automatic match is used.
warn-assign-override-unknown-file = { $file } chosen for { $material } is no longer among the texture inputs, so it is not used.

# Raw Substance 3D Painter channels ($channel is the channel, e.g. user0; $label its user label, may be empty).
warn-texture-channel-unknown = { $file }: could not tell what channel { $channel } of texture set { $set } is for, so it is not used. Give the channel a label such as "Outline mask" in Substance 3D Painter, or assign it by hand.
warn-texture-channel-duplicate = { $file }: channel { $channel } of texture set { $set } looks like a { $role ->
        [opacity] opacity
        [metallic] metallic
        [roughness] roughness
        [smoothness] smoothness
        [emission] emission
        [occlusion] ambient occlusion
        [height] height
        [outlineMask] outline mask
        [shadowRampMask] shadow ramp mask
       *[other] texture
    } map, but the set already has one, so it is not used.
