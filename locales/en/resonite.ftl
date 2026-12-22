# Resonite package warnings (avipack_core::resonite::codes). $toggle is a toggle's label, $mesh a mesh, $key a
# shape key, $bone a bone, $collider a collider's name.

warn-resonite-texture-unreadable = { $file } could not be read for material { $material } in the Resonite package, so the material is made without it.
warn-resonite-material-swap = Toggle { $toggle } swaps material slot { $slot } of { $mesh } to { $material }, but that slot or material doesn't exist, so the swap is left out in Resonite.
warn-resonite-driven-twice = { $kind ->
        [mesh] Mesh { $mesh }
        [material] Material slot { $target } of { $mesh }
       *[key] Shape key { $target } on { $mesh }
    } is already switched by another toggle, so toggle { $toggle } leaves it alone in Resonite.
warn-resonite-key-missing = Toggle { $toggle } uses shape key { $key }, which { $mesh } doesn't have, so it is left out in Resonite.
warn-resonite-bone-missing = Bone { $bone } is not in the model, so its dynamic bones or collider are left out in Resonite.
warn-resonite-chain-empty = Bone { $bone } has no bones below or above it to move, so it gets no dynamic bones in Resonite.
warn-resonite-collider-missing = A PhysBone uses the collider { $collider }, which isn't set up, so it is left out in Resonite.
warn-resonite-collider-plane = Collider { $collider } is a plane; Resonite only has sphere colliders, so it is left out there.
warn-resonite-no-humanoid = The bones don't map to a humanoid (hips, spine, head, arms and legs), so the Resonite package gets no avatar setup: it can't be worn until it is set up in Resonite's Avatar Creator.
warn-resonite-menu-icon = The menu icons of { $menus } are not in the Resonite package yet; the menus show their names and colours only.
warn-resonite-asset-slot = The slot picked for { $target ->
        [materials] materials
        [textures] textures
        [proxies] the proxies
       *[toggles] toggle logic
    } on Resonite's Assets page can't be used, so the default slot is used instead.
