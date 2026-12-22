# The layout and screens of the designed UI (doc/ui/shell.md, design): start screen, project menu, tabs, setup list,
# Validation and Build, and the editors' new parts.

## the window's buttons in the top bar
window-minimize = Minimize window
window-maximize = Maximize window
window-restore = Restore window
window-close = Close window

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
project-menu-hint = Rename, reset the avatar setup, move or show the project folder, close or delete this project.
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
dialog-delete-folder = The project folder { $folder } is deleted with it.

## the project folder (doc/storage.md, project folder): next to the model by default, or a folder the user picks
project-move-to-model = Move next to the model…
project-move-no-model = Add a model first.
project-move-already = The project folder is next to the model.
project-move-elsewhere = Move project folder…
project-show-folder = Show project folder
project-open = Open project…
project-open-hint =
    Open a project folder (pick its project.json), for example one someone sent you or one in your own folder under git, or an older .avipack.json project file.

    Its inputs are looked for next to it.
filter-project = Projects
project-open-failed = { $file } can't be opened as a project: { $detail }
project-locate-other = { $folder } is another project, not this one.
project-moved = The project folder is now { $folder }.
project-rename-taken = There is already a folder { $folder }; pick another name.
project-not-found = Not found
project-not-found-hint = The project folder is no longer at { $folder }. Locate it, or remove it from this list.
project-locate = Locate…
project-remove = Remove
project-remove-hint = Takes the project off this list. Nothing is deleted.
project-file-missing = The project file { $file } is gone; using the copy { $app } keeps.
project-file-broken = The project file { $file } can't be read; using the copy { $app } keeps: { $detail }
dialog-move-title = Move the project folder?
dialog-move-text = { $name } moves into { $folder }. Inputs in the folder that holds it are written relative to it, the others with their whole path.
dialog-move-ok = Move
dialog-old-title = Keep this project in a folder of its own?
dialog-old-text = { $name } is kept in { $app }'s own folders. In a project folder it can sit next to the model, go under git with it, or be sent to someone.
dialog-old-model = Next to the model
dialog-pick-folder = Pick a folder…
dialog-not-now = Not now
dialog-refused-title = The project folder can't go there
dialog-refused-read-only = { $folder } can't be written to. Pick another folder.
dialog-refused-input = { $folder } is a folder you gave as an input; { $app } only reads it. Pick another folder.
dialog-refused-unity = That place is in the { $folder } folder of the Unity project { $unity }. Unity imports or manages everything in that folder itself. Pick a place next to Assets instead.
dialog-refused-unity-outside = That place is in the { $folder } folder of the Unity project { $unity }. Unity imports or manages everything in that folder itself. Pick a folder outside this Unity project instead.
dialog-refused-use = Use { $folder }
dialog-missing-title = { $count ->
    [one] 1 input is not found
   *[other] { $count } inputs are not found
}
dialog-missing-text = They are neither next to the project folder nor at their old place. Pick a folder to look for them in: they are recognised by their content.
dialog-missing-locate = Locate…
inputs-located = { $count ->
    [one] 1 input was found again.
   *[other] { $count } inputs were found again.
}
inputs-locate-none = None of the missing inputs are in { $folder }.

## tabs and the setup list
tab-inputs = Inputs
tab-setup = Avatar setup
tab-statistics = Statistics
tab-build = Build
setup-group-avatar = Avatar
setup-group-resonite = Resonite
setup-variants = Meshes & variants
setup-shape-keys = Shape keys
setup-toggles = Toggles
setup-physbones = Bones
setup-textures = Textures
setup-resonite-avatar = Avatar
setup-resonite-assets = Assets
setup-resonite-standards = Avatar Standards
setup-badge = Warnings you can fix here
setup-badge-hint = { $count ->
    [one] A warning you can fix here. Click to go to it.
   *[other] Warnings you can fix here: { $count }. Click to go to the next one.
}
setup-nav-resize = Resize the setup list
setup-nav-resize-hint = Drag to make the list wider or narrower, far to the left to show only the icons. Double-click for the usual width.
setup-nav-expand-hint = Drag to the right or double-click to show the names.
setup-nav-warnings = { $count ->
    [one] 1 warning you can fix here
   *[other] { $count } warnings you can fix here
}
warnings-show = Show ▴
warnings-hide = Hide ▾
messages-filter-errors = Errors
messages-filter-warnings = Warnings
messages-filter-notes = Notes
messages-filter-shown = { $kind }: { $count } · shown, click to hide them
messages-filter-hidden = { $kind }: { $count } · hidden, click to show them
messages-all-hidden = The { $count } messages are hidden. Switch a kind back on in the bar above.
messages-expand = Show the whole message
messages-collapse = Show one line
messages-copy = copy
messages-copied = copied
messages-copy-hint = Copy the whole message
messages-copy-text = { $severity }: { $text }
messages-copy-text-subject = { $severity } · { $subject }: { $text }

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
inputs-collections = Collections: { $picked } of { $total }
inputs-collections-hint =
    Which collections of this .blend are read. Everything in a collection left out is left out of the avatar, as if it were not in the file.

    Collections excluded in Blender's outliner are left out until you pick them.
inputs-collections-holds = { $meshes ->
    [0] {""}
    [one] 1 mesh
   *[other] { $meshes } meshes
}{ $meshes ->
    [0] {""}
   *[other] { $armatures ->
        [0] {""}
       *[other] ,{" "}
    }
}{ $armatures ->
    [0] {""}
    [one] 1 armature
   *[other] { $armatures } armatures
}
inputs-collections-excluded = excluded in Blender
inputs-collections-parent-off = Its parent collection is left out, so this one is too.
inputs-additional = Additional models
inputs-additional-hint =
    Clothing, hair or other pieces in model files of their own (.blend, FBX, glTF, GLB), used like the model's own meshes.

    - Follows the armature: rigged to the model's bones (clothing), found by name, else by what they are in a humanoid rig (J_Bip_C_Hips is Hips); bones the model lacks are added.
    - Attached to a bone: moves with one bone of the model (hair, props) and stays where it was modelled; its own bones are added below that bone.

    A name the model already uses gets the file's name added.
inputs-pick-additional = Add models…
inputs-change-additional = Change…
inputs-additional-linked = Follows the armature
inputs-additional-parented = Attached to a bone
inputs-additional-bone = Bone
inputs-additional-bone-auto = Automatic ({ $bone })
inputs-additional-bone-auto-none = Automatic
inputs-additional-bone-unknown = This bone is not in the model's armature: the automatic bone is used.
inputs-additional-read = √ read · { $meshes ->
    [one] 1 mesh
   *[other] { $meshes } meshes
}{ $matched ->
    [0] {""}
    [one] , 1 bone matched
   *[other] , { $matched } bones matched
}{ $bones ->
    [0] {""}
    [one] , 1 bone added
   *[other] , { $bones } bones added
}
inputs-additional-humanoid = · { $count ->
    [one] 1 through the humanoid rig
   *[other] { $count } through the humanoid rig
}
inputs-additional-humanoid-hint = These bones are named differently from the model's; they were matched by what they are in a humanoid rig (hips, upper arm…):
inputs-additional-renamed = · { $count ->
    [one] 1 name changed
   *[other] { $count } names changed
}
inputs-additional-renamed-hint = These names were already taken, so the file's name was added:
inputs-additional-show = Click to show it in the placement preview.
inputs-additional-offset = Offset
inputs-additional-offset-hint =
    Moves the whole model, in centimetres, before it is attached (Blender's axes):
    - X: to the model's left
    - Y: to its back
    - Z: up

    Use it when a piece was made for another body or exported somewhere else. Read the files again to use it.
inputs-additional-offset-reset = Reset
inputs-placement = Placement · { $model }
inputs-placement-hint =
    Where the additional model sits on the model: the model faint, this one in colour, the other additional models dimmer. Follows the offset as you change it. Click a model's name to show it here.

    - Solid: fills the faces, this model in colour and the others in grey.
    - Texture: shows each material's base colour texture where one was found.

    { -preview-controls }
inputs-placement-label = Placement of { $model }
inputs-placement-missing = No preview yet. Read the files to make it.
inputs-placement-not-read = { $model } was not read yet. Read the files again to see it here.
inputs-placement-off = Every mesh of { $model } is Off in Meshes & variants, so the preview leaves it out.
inputs-placement-no-textures = no base colour textures found yet: shaded only
inputs-texture-image = texture image
inputs-texture-folder = folder
derive-run-again = Read files again
inputs-read-again = Read again
inputs-read-again-hint =
    Read this input again now, even if its file didn't change.

    The other inputs keep what was read before, even if their files changed since.
inputs-read-again-first = Read the files first.
inputs-read-textures-again = Read textures again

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
variant-base = Base
variant-base-hint = The avatar itself. Every variant starts from it.
mesh-on = On
mesh-full = Full
mesh-decimated = Decimated
mesh-visible = Visible
mesh-hidden = Hidden
mesh-off = Off
mesh-unchanged = Unchanged
mesh-removed = Removed
config-in-avatar = In the avatar
config-in-variant = In this variant
config-mesh-detail = Detail
config-mesh-start = At start
config-triangles-after = After
config-meshes-base-hint =
    What each mesh is in the avatar:
    - Off: not part of the avatar at all; its other settings are kept for when it is on again.
    - Decimated: fewer triangles everywhere; shape keys are kept.
    - Hidden: in the avatar, but its toggle starts off.
config-meshes-variant-hint =
    What each mesh is in this variant:
    - Removed: not in this variant.
    - Unchanged: the mesh as Base has it.
    - Decimated: a copy with fewer triangles, shown instead of the mesh.
    - Hidden: its toggle starts off.
config-variant-toggles-hint = How each toggle starts in this variant: as in Base, or always off / on.
config-variant-toggle-gone = this toggle no longer exists
config-toggles-none = No toggles yet.
preview-resize = Resize the preview
preview-resize-hint = Drag to resize this page's preview. Double-click for the usual size.
config-list-resize = Resize the list
config-list-resize-hint = Drag to make the list wider or narrower. Double-click for the usual width.
config-actions-hint = What the toggle changes while it is on.
config-saved-worlds = Saved between worlds
config-physbones-none = No PhysBone chains or colliders yet.
config-chain-new = New chain
config-chain-under = under { $bone }
config-chain-sits-under = Sits under
config-chain-type = Type
config-chain-detect = Detect
config-chain-detect-hint =
    Picking a type sets the values to that type's defaults; changing a value makes the type Custom.

    Detect puts the type and every value back to what { $app } guessed; it is greyed out while nothing differs from the guess.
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
config-unused-files = Unused files
config-unused-files-open = Show the unused files
config-unused-files-close = Hide the unused files
config-unused-files-hint = Texture files and texture sets no material uses. Use one for a material, or remove it from the inputs.
config-unused-file = not used by any material
config-unused-no-role = (what it is for is unknown)
config-use-for = Use for…
config-texture-single-files = Single files
config-texture-role-unknown = use unknown

## right-click menus of textures, texture sets and materials (doc/ui/textures.md, textures: right-click menus)
texture-menu-hint = Right-click (or Shift+F10) to assign
texture-menu-back = ◂ Back
texture-menu-use-file = Use { $name } for
texture-menu-use-set = Use set { $name } for
texture-menu-file-as = { $file } for { $material } as
texture-menu-which-map = Which map of { $material }
texture-menu-which-file = { $material } · { $role }: which file
texture-menu-sets = Texture sets
texture-menu-more = More
texture-menu-other-material = Another material…
texture-menu-other-file = Another file as { $role }…
texture-menu-no-textures = No textures
texture-menu-set-map = Set a single map…
config-advanced = Advanced

## how a material's textures were matched (doc/ui/textures.md, design: plain words)
match-set-in = { $set } in { $source }
match-loose-files = single files
match-nothing = no textures found
match-same-name = same name · { $what }
match-similar-hint = The material is called { $material }, the texture set { $set }: the names only match in part.
match-word-hint =
    Nothing is named like the material { $material }; these textures were picked because some words of their names match.

    Choose others if they don't fit.
match-chosen = chosen · { $what }

## validation
validation-meshes = Meshes
validation-not-made = Not made for { $platform }
validation-rank = Rank (PC)
validation-rank-quest = Rank (Quest)
validation-rank-hint-quest =
    VRChat's Avatar Performance Rank on Quest and Android, worked out before Unity sees the files: every stat against VRChat's mobile limits, the worst one sets the rank.

    - Above Poor: the avatar is hidden by default.
    - Above the Poor PhysBone limits: every PhysBone is removed.
    - Texture memory: as the Android import makes it.
    - ≈: the value is estimated.
validation-triangles = Triangles
validation-materials = Materials
validation-texture-memory = Texture memory
validation-physbones = PhysBones
validation-toggles = Toggles
validation-package = Package
validation-menu-items = Menu items
validation-avatar = Avatar
validation-wearable = wearable
validation-not-wearable = not wearable
validation-avatar-without = Without
validation-missing-humanoid = the bones don't map to a humanoid
validation-missing-eye-bones = eye look (no eye bones)
validation-missing-visemes = lip sync (no visemes)
validation-missing-blink-keys = blinking (no blink keys)
validation-rank-set-by = set by { $stats }
validation-rank-hint =
    VRChat's Avatar Performance Rank on PC, worked out before Unity sees the files: every stat against VRChat's limits, the worst one sets the rank.

    - Copies that are off still count, as in VRChat.
    - ≈: the value is estimated.
validation-stat-line = { $stat }: { $value } · { $rank }
validation-textures = Textures
validation-textures-hint = What each material gets on each platform: which shader, and which of its texture slots are filled. Crossed-out slots stay empty.
validation-from = From
validation-none-chosen = none (chosen)
validation-no-textures = no textures
validation-slot-empty = No map fills this slot.

## validation: what the build comes out as
results-meshes = Meshes
results-meshes-hint =
    Each mesh as read from the model, and as the last build exported it: modifiers applied, decimated, copies made.

    Meshes that are Off are not in the avatar; they are folded away under the table.
results-meshes-off = { $count ->
    [one] 1 mesh that is Off
   *[other] { $count } meshes that are Off
}
results-mesh = Mesh
results-original = In the model
results-exported = Exported
results-counts = { $vertices } vertices · { $triangles } triangles
results-copy-of = copy of { $mesh }
results-off = off
results-not-built = not built yet
results-not-built-hint = The exported numbers show after the first build.
results-unity = VRChat · Unity package
results-unity-hint =
    What the Base prefab holds once Unity imports the package:
    - every object with its components and materials
    - the toggles VRCFury turns into the menu
results-hierarchy = Hierarchy
results-root = Avatar Descriptor
results-toggle-objects = { $toggles ->
    [one] 1 VRCFury toggle, on its own object
   *[other] { $toggles } VRCFury toggles, each on its own object, grouped like the menu
}
results-bones = { $count } bones
results-physbone = PhysBone ({ $count } bones)
results-collider = PhysBone collider { $name }
results-toggled-by = toggled by { $toggles }
results-copy-off = copy, off in the base
results-toggles = Toggles
results-no-toggles = No toggles.
results-starts-on = starts on
results-starts-off = starts off
results-slider-start = slider, starts at { $value }
results-cycler = cycler, { $count ->
    [one] { $count } option
   *[other] { $count } options
}, starts at { $option }
results-step = step { $step }
results-group = one of { $group }
results-resonite = Resonite · base package
results-resonite-hint = What the base avatar's package holds: the context menu items, the dynamic bone chains and each material's shader.
results-menu = Context menu
results-dynamic-bones = Dynamic bones
results-no-chains = No dynamic bones.
results-chain = { $bone }: { $count ->
    [one] 1 bone swings
   *[other] { $count } bones swing
}
results-shaders = Shaders
results-dependencies = Dependencies
results-dependencies-hint =
    The Unity package is made for these versions. Install them in your Unity project (the VRChat SDK through the VRChat Creator Companion).

    Other versions may work; an older one may miss what the package uses.
results-dep-name = Package
results-dep-built-against = Made for
results-dep-installed = In your Unity project
results-dep-get = Get it
results-dep-no-project = no Unity project given
results-dep-missing = not installed
results-dep-same = same
results-dep-older = older
results-dep-newer = newer
results-dep-unknown = version unknown
dep-vrchat-avatars = VRChat Avatars SDK
dep-vrchat-base = VRChat Base SDK
dep-vrcfury = VRCFury
dep-poiyomi-toon = Poiyomi Toon
dep-poiyomi-pro = Poiyomi Pro
dep-unknown = unknown package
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
build-output-hint =
    Where the packages are written: the model's folder unless you choose another.

    Files already there are only replaced after you agree, and your input files are never replaced.
build-folder = Folder
build-folder-none = no folder chosen
build-choose = Choose folder…
build-open-folder = Open folder
build-files = Files
build-no-files = Nothing to write.
build-kind-unity = VRChat · Unity package
build-kind-resonite = Resonite · base avatar
build-kind-resonite-variant = Resonite · { $variant }
build-kind-model = model file
build-kind-texture = textures
build-textures-count = { $count ->
    [one] 1 PNG file
   *[other] { $count } PNG files
}
build-exists = replaced
build-exists-hint = A file of this name is already in the folder. You are asked before it is replaced.
build-run = Build packages
build-busy = A step is running.
build-needs-derive = The inputs changed: read the files again first.
build-no-folder = Choose an output folder first.
build-folder-in-inputs = The output folder is in a texture folder you gave: choose another folder.
build-folder-in-unity = The output folder is in a folder of the Unity project that Unity imports or manages itself (like Assets or Library): choose another folder, for example next to Assets.
build-overwrites-input = A file the build writes would replace one of your input files: choose another folder.
build-not-ready = Read the files first.
build-replace-title = { $count ->
    [one] Replace 1 file?
   *[other] Replace { $count } files?
}
build-replace-more = and { $count } more
build-replace-ok = Replace and build
build-result = Last build · { $date } { $time }
build-result-summary = √ { $count } files · { $size }
build-result-warnings = { $count ->
    [one] 1 warning, listed in the messages below.
   *[other] { $count } warnings, listed in the messages below.
}
build-step-export = Exporting the model in Blender
build-step-textures = Packing the textures
build-step-unity = Writing the Unity package
build-step-resonite = Writing the Resonite packages
build-step-loose = Copying the model and texture files
build-step-cleaning = Cleaning up
build-error = The packages could not be built: { $detail }
build-error-no-model = The model has not been read yet.
build-error-exists = { $count } files in the output folder would be replaced.
build-error-write = Could not write { $file }: { $detail }

## 3D previews (the material preview and the placement preview, task 054)
preview-wireframe = Wireframe
preview-perspective = Perspective
preview-orthographic = Orthographic
preview-solid = Solid
preview-texture = Texture
preview-no-surface = No faces to fill yet. Read the files again to see them filled.
preview-textures-loading = loading the textures…
preview-textures-failed = { $count ->
    [one] one texture could not be read: shaded only
   *[other] { $count } textures could not be read: shaded only
}
