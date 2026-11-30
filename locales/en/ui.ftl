# The layout and screens of the designed UI (doc/ui.md, design): start screen, project menu, tabs, setup list,
# Validation and Build, and the editors' new parts.

## start screen
project-new = New avatar
project-new-hint = Or drop a model file anywhere on this window.
card-no-model = no model yet
card-textures = { $count ->
    [one] 1 texture input
   *[other] { $count } texture inputs
}
card-not-read = Not read yet
card-read-now = Read just now
card-read-minutes = Read { $count ->
    [one] 1 minute
   *[other] { $count } minutes
} ago
card-read-hours = Read { $count ->
    [one] 1 hour
   *[other] { $count } hours
} ago
card-read-days = Read { $count ->
    [one] 1 day
   *[other] { $count } days
} ago
drop-files-new-project = Drop a model file to start a new avatar

## project menu and its dialogs
project-menu-hint = Rename, reset the avatar setup, close or delete this project.
project-rename = Rename…
project-reset = Reset avatar setup…
project-reset-not-read = Read the files first.
project-delete = Delete project…
dialog-rename-title = Rename the avatar
dialog-rename-name = Name
dialog-rename-ok = Rename
dialog-cancel = Cancel
dialog-delete-title = Delete { $name }?
dialog-delete-text = The project's settings are deleted. Your own files (model, textures, Unity project) are not touched.
dialog-delete-ok = Delete project

## tabs and the setup list
tab-inputs = Inputs
tab-setup = Avatar setup
tab-validation = Validation
tab-build = Build
setup-group-avatar = Avatar
setup-group-platforms = Platforms
setup-variants = Meshes & variants
setup-shape-keys = Shape keys
setup-toggles = Toggles
setup-physbones = PhysBones
setup-textures = Textures
setup-resonite = Resonite
setup-badge-hint = Warnings you can fix here
warnings-show = Show ▴
warnings-hide = Hide ▾

## inputs
inputs-change-model = Change…
inputs-change-unity = Change…
inputs-not-read = not read yet
inputs-model-read = √ read · { $meshes ->
    [one] 1 mesh
   *[other] { $meshes } meshes
}, { $bones ->
    [one] 1 bone
   *[other] { $bones } bones
}
inputs-spp-read = √ { $count ->
    [one] 1 texture set
   *[other] { $count } texture sets
}
inputs-texture-image = texture image
inputs-texture-folder = folder
derive-run-again = Read files again

## editors
config-delete = Delete
config-add = Add
config-search = Type to filter
config-filter-hint = Filter shape keys…
config-total = Total
config-keep = Keep
config-off = Off
config-on = On
config-starts = Starts
config-off-on-values = Off / on value
config-purpose = Purpose
config-shape-key = Shape key
config-shape-key-group = { $mesh } · { $section } ({ $count })
config-shape-key-group-none = { $mesh } ({ $count })
config-lip-sync-resonite = Lip sync and eyes are set up in Resonite itself.
variant-base = Base
variant-base-hint = The avatar itself. Every variant starts from it.
mesh-full = Full
mesh-decimated = Decimated
mesh-off = Off
mesh-unchanged = Unchanged
mesh-removed = Removed
config-in-avatar = In the avatar
config-in-variant = In this variant
config-triangles-after = After
config-meshes-base-hint = Off: the mesh is not part of the avatar at all. Decimated: fewer triangles everywhere; shape keys are kept.
config-meshes-variant-hint = Unchanged: the mesh as Base has it. Decimated: a copy with fewer triangles, shown instead of the mesh in this variant. Removed: not in this variant.
config-variant-toggles-hint = How each toggle starts in this variant: as in Base, or always off / on.
config-variant-toggle-gone = this toggle no longer exists
config-toggles-none = No toggles yet.
config-toggle-actions = { $count ->
    [one] 1 action
   *[other] { $count } actions
}
config-actions-hint = What the toggle changes while it is on.
config-saved-worlds = Saved between worlds
config-physbones-none = No PhysBone chains or colliders yet.
config-chain-new = New chain
config-chain-under = under { $bone }
config-chain-sits-under = Sits under
config-chain-type = Type
config-chain-detect = Detect
config-chain-detect-hint = Picking a type sets the movement values to that type's defaults. Detect puts the type and every value back to what { $app } guessed; it is greyed out while nothing differs from the guess.
config-chain-movement = Movement
config-chain-movement-hint = Values for VRChat PhysBones; Resonite dynamic bones are worked out from them.
config-chain-left-out = Bones left out
config-chain-more = ▸ { $count } more
config-chain-no-colliders = No colliders yet.
config-collider-item = Collider: { $name }
config-collider-shape = Shape
config-materials = Materials
config-material = Material
config-textures = Textures
config-texture-source = Source
config-texture-files = Texture files
config-texture-single-maps = Single maps ({ $count })…
config-textures-stale = These materials are set up but no longer in the model:
config-unused-files = Unused files
config-unused-files-hint = Texture files no material uses. Use one for a material, or remove it from the inputs.
config-unused-file = not used by any material
config-unused-no-role = (what it is for is unknown)
config-use-for = Use for…
config-advanced = Advanced
config-shader = Shader

## how a material's textures were matched (doc/ui.md, design: plain words)
match-set-in = { $set } in { $source }
match-loose-files = single files
match-nothing = no textures found
match-same-name = { $what } · same name
match-similar-hint = The material is called { $material }, the texture set { $set }: the names only match in part.
match-chosen = { $what } (chosen)

## validation
validation-meshes = Meshes
validation-not-made = Not made for { $platform }
validation-rank = Rank (PC)
validation-triangles = Triangles
validation-materials = Materials
validation-physbones = PhysBones
validation-toggles = Toggles
validation-package = Package
validation-menu-items = Menu items
validation-not-yet = not worked out yet
validation-rank-set-by = set by { $stats }
validation-rank-hint = VRChat's Avatar Performance Rank on PC, worked out before Unity sees the files: every stat against VRChat's limits, the worst one sets the rank. Copies that are off still count, as in VRChat. ≈ marks a value that is estimated.
validation-stat-line = { $stat }: { $value } · { $rank }
validation-textures = Textures
validation-textures-hint = What each material gets on each platform: which shader, and which of its texture slots are filled. Crossed-out slots stay empty.
validation-from = From
validation-none-chosen = none (chosen)
validation-no-textures = no textures
validation-slot-empty = No map fills this slot.
shader-poiyomi = Poiyomi Toon
slot-main = Main
slot-albedo = Albedo
slot-normal = Normal
slot-reflections = Reflections
slot-metallic-gloss = Metallic / gloss
slot-metallic = Metallic
slot-specular = Specular
slot-emission = Emission
slot-occlusion = AO
slot-height = Height
slot-outline-mask = Outline mask
slot-shadow-ramp = Shadow ramp

## performance rank (task 020)
rank-excellent = Excellent
rank-good = Good
rank-medium = Medium
rank-poor = Poor
rank-very-poor = Very Poor
stat-triangles = triangles
stat-texture-memory = texture memory
stat-skinned-meshes = skinned meshes
stat-basic-meshes = basic meshes
stat-material-slots = material slots
stat-physbone-components = PhysBones
stat-physbone-transforms = PhysBone transforms
stat-physbone-colliders = PhysBone colliders
stat-physbone-collision-checks = PhysBone collision checks
stat-animators = animators
stat-bones = bones

## build
build-output = Output
build-output-hint = Where the packages are written. You pick the folder when you build.
build-folder = Folder
build-folder-none = chosen when you build
build-files = Files
build-variants = { $variants ->
    [0] No variants: only the base avatar.
    [one] 1 variant: in the Unity package as a prefab variant, for Resonite in its own package.
   *[other] { $variants } variants: in the Unity package as prefab variants, for Resonite each in its own package.
}
build-run = Build packages
build-not-yet = Writing the packages comes in a later version.
