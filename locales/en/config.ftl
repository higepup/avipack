# Config editors (crates/app/src/views/config): everything the user can change in avatar.json.

config-not-derived = Read the inputs first: the setup is filled in from what is found in them.
config-error-read = The saved setup (avatar.json) could not be read, so it is not changed: { $detail }
config-reset-broken = Replace it with a new setup from the inputs
config-reset-hint = Replace every setting below with what { $app } guesses from the inputs. The platforms and who sets up their toggles stay as they are.
config-reset-confirm = Replace all your changes with the guessed setup?
config-reset-yes = Yes, start over
config-reset-no = Keep my changes

## tabs

## shared
config-choose = Choose…
config-name-missing = { $name } (not in the model)
config-name-missing-hint = This name is not in the inputs any more. Pick another one, or read the inputs again.
config-remove = Remove
config-move-up = Move up
config-move-up-hint = Move up in this list (Alt+Up). Only the order shown here changes, not the avatar.
config-move-down = Move down
config-move-down-hint = Move down in this list (Alt+Down). Only the order shown here changes, not the avatar.
config-no-model = No model was read yet.
config-no-bones = The model has no armature bones.
config-no-materials = The model has no materials.
config-filter = Filter
config-label = Label
config-menu = Menu
config-menu-top = (top level)
config-default-value = Start value
config-saved = Saved
config-saved-hint = Keep the state when changing worlds or avatars (a saved VRChat parameter).
config-uv-discard = Hide faces
config-uv-discard-hint = Also hide the faces this shape key moves, with Poiyomi UV tile discard (VRChat only).
config-built-for = Made for
config-built-for-own = You set up the toggles for this platform yourself.
config-left-out = Not made for { $platforms }: it stays as it starts there.

## meshes
config-meshes-heading = Meshes
config-mesh = Mesh
config-triangles = Triangles
config-mesh-from = { $model }
config-mesh-from-hint = From the additional model { $model }{ $renamed ->
    [none] .
   *[other] , where it is called { $renamed }.
}
config-mesh-hidden-hint = Hidden in the model. It is still exported, so it can be turned on with a toggle.
config-mesh-toggle-open = Edit the toggle { $toggle } on the Toggles page
config-mesh-toggles-open = { $count } toggles show or hide this mesh: { $toggles }. Pick one to edit it on the Toggles page
config-ratio-hint = Share of triangles kept (1 = unchanged).
config-meshes-stale = Meshes set up but no longer in the model
config-stale-open = Show them
config-stale-close = Hide them
config-hidden-off-meshes = { $count ->
    [one] 1 entry hidden
   *[other] { $count } entries hidden
}
config-hidden-off-meshes-hint = They only belong to meshes that are Off in Meshes & variants. Their settings are kept. Turn the mesh on again in Meshes & variants to see and change them.
config-mesh-off-note = Off in Meshes & variants
config-archived = { $count ->
    [one] 1 entry archived
   *[other] { $count } entries archived
}
config-archived-hint = They act on meshes, shape keys or materials that are no longer in the model. Their settings are kept, and they are back here when the model has them again.

## shape keys
config-shape-keys-hint = Choose what each shape key is for. Keys are grouped by the sections of the model.
config-shape-keys-none = No shape keys to show.
config-shape-key-moves-nothing-hint = This shape key moves no vertices. Resonite drops such keys.
config-purpose-used-twice = This viseme or eyelid is also used by { $key }. Only one key can have it.
config-shape-keys-stale = Shape keys set up but no longer in the model
config-key-value = Value
config-key-value-hint = The value the shape key has when the avatar loads, in VRChat and Resonite (0 to 1). A toggle or slider that moves the key decides its value instead.
config-key-value-own-hint = This key's toggle or slider decides its value. Set its start in its settings below the table.
config-key-bake = Bake
config-key-bake-hint = Build the shape key into the mesh at its value and leave the key out of the avatar, in VRChat and Resonite. Fewer shape keys make a lighter avatar.
config-key-bake-used-hint = This key is used (it has a purpose, or a toggle moves it), so it stays a shape key and is not baked.
config-resonite-step = Step
config-resonite-step-hint = In Resonite the value goes up by this much each press and starts over after 1.
purpose-unassigned = Not set
purpose-ignored = Not used
purpose-viseme = Viseme (lip sync)
purpose-eyelid = Eyelid
purpose-toggle = Toggle
purpose-slider = Slider
purpose-expression = Face tracking
config-purpose-viseme-shown = Viseme { $viseme }
config-face-both =Used by both platforms: VRChat's Avatar Descriptor, and Resonite's lip sync and blinking.
config-lower-lid-resonite = Resonite doesn't use lower lids.
config-expression-unity = Resonite's face tracking moves this key; VRChat leaves it alone.
config-expression-hint = The face tracking expression that moves this key in Resonite (Resonite's names). It only moves with face tracking hardware.

## toggles
config-toggles-hint = A menu item that turns things on and off together. A toggle for one shape key is set in Shape keys.
config-toggle-add = Add toggle
config-own-toggles-unity = I set up the toggles in Unity myself
config-own-toggles-resonite = I set up the toggles in Resonite myself
config-own-toggles-hint = No toggles or sliders are made for this platform. Each one stays as it starts: a mesh that starts hidden is left out, a shape key keeps its start value.
config-toggle-default-label = Toggle
config-toggle-label-taken = The menu label must be filled in and differ from every other toggle.

## toggles: the menu tree (task 057)
config-menu-new-submenu = New submenu
config-menu-add-where = New toggles and submenus go in { $level }, the level picked in the list.
config-menu-submenu-default = Submenu
config-menu-top-title = Top menu
config-menu-top-hint = The menu every toggle and slider is in: in VRChat its button in the Expressions menu, in Resonite the avatar's entry in the context menu.
config-menu-top-level = { $name } (top)
config-menu-top-note = top menu
config-menu-items = { $count ->
    [one] 1 entry
   *[other] { $count } entries
}
config-menu-open = Open { $name }
config-menu-close = Close { $name }
config-menu-name = Name
config-menu-name-empty = The name must be filled in.
config-menu-rename = Rename
config-menu-rename-hint = Enter or Rename applies the name, and every toggle and submenu in it follows. A / in the name makes nested submenus (Outfits/Winter).
config-menu-rename-merge = { $name } is here already: renaming merges the two submenus.
config-menu-submenu-hint = A submenu: its toggles and submenus are listed under it on the left. Deleting it moves them up into { $parent }.
config-menu-in = In
config-menu-icon = Icon
config-menu-icon-none = no icon
config-menu-icon-hint = An image file (PNG or JPG) shown on the menu's button. It is read, never changed.
config-menu-icon-clear = Remove the icon
config-menu-color = Colour
config-menu-color-pick = Pick a colour
config-menu-color-clear = Back to the default colour
config-menu-color-invalid = Write the colour as #rrggbb, e.g. #a259f0.
config-menu-color-hint = The button's colour, written as HEX (#rrggbb, the # can be left out), RGB or HSV: the switch picks how. Empty: the platform's default.
config-menu-key-hint = A slider on one shape key. Shape keys shows the same settings.
config-key-toggle-hint = An ordinary toggle with one shape key action, also on the Toggles page, where actions can be added. Its values come from the key's name: a key named "… off" is at 1 while the toggle is off and starts on.
config-key-toggle-none = No toggle moves this key. Pick the purpose Toggle again to make one, or add the key to a toggle on the Toggles page.
config-key-toggle-moved-by = Moved by { $toggles }. Toggles are edited on the Toggles page.
config-toggle-delete-title = Delete { $name }?
config-toggle-delete-text = Its actions and settings go with it. Ctrl+Z in the tree brings it back.
config-key-delete-text = The shape key { $key } is then ignored, also when the files are read again. Shape keys can make it a toggle or slider again, with new settings.
config-toggle-delete-ok = Delete toggle
config-exclusive-group = Exclusive group
config-exclusive-group-hint = Toggles in the same group turn each other off, e.g. one of several outfits.
config-exclusive-none = None
config-exclusive-pick = Pick
config-actions = Actions
config-actions-none = This toggle changes nothing yet.
config-action-add = Add action
config-action-mesh-on = Shown while on
config-action-mesh-on-hint = Ticked: the mesh is shown while the toggle is on. Unticked: it is hidden while on.
config-action-material-to = becomes
config-cycler-add = Add cycler
config-cycler-default-label = Cycler
config-cycler-hint = One menu item that steps through its options on every press, each option setting shape keys, meshes and materials its own way. Use it when several states share the same shape keys, e.g. a glove with and without claws. In VRChat it is a submenu with one button per option.
config-cycler-starts = Starts with
config-cycler-options-title = Options
config-cycler-options-hint = Pressed in Resonite, the item goes to the next option, after the last back to the first. What another option sets and this one doesn't goes back to its default: a shape key to its value in Shape keys, a mesh to how the model has it, a material slot to its own material.
config-cycler-option-default = Option
config-cycler-option-off = Off
config-cycler-option-name = Name
config-cycler-option-name-taken = The option name must be filled in and differ from the other options.
config-cycler-option-remove = Remove option
config-cycler-option-add = Add option
config-cycler-option-none = This option sets nothing of its own: everything is at its default.
config-cycler-shown = Shown
config-cycler-shown-hint = Ticked: the mesh is shown in this option. Unticked: it is hidden.
config-cycler-value = Value
config-cycler-material-shows = shows
config-slot = Slot { $index }: { $material }
config-slot-empty = empty
action-mesh = Show / hide mesh
action-shape-key = Set shape key
action-material = Swap material

## variants
config-variants-hint = A variant is the avatar with some meshes decimated or removed. VRChat: a prefab variant of Base; Resonite: its own package.
config-variant-add = Add variant
config-variant-default-name = Variant
config-variant-name = Name
config-variant-name-taken = The name must be filled in and differ from every other variant.
config-variant-no-target = This variant is not made for any platform of this project.
config-variant-quest = Quest
config-variant-quest-check = Quest (Android) variant
config-variant-quest-resonite = A Quest variant is made for VRChat only.
config-variant-quest-hint = A VRChat-only variant for Quest and Android: VRChat's mobile materials, and every mesh it keeps decimated to about 10 000 triangles (change it below). Switch the Unity project to Android to upload it.
config-variant-toggles = Toggle start states
config-variant-no-toggles = There are no toggles yet.
config-variant-toggle-not-built = not made for this variant: starts as in Base
override-base = Unchanged
override-on = On
override-off = Off

## physbones
config-chain-add = Add chain
config-chain-root = Root bone
config-chain-no-root = Choose the root bone of the chain.
config-chain-leaf = The root bone has no bones below it.
config-chain-ignore-hint = Ticked bones are left out of the chain.
config-chain-colliders = Colliders
config-chain-resonite = Resonite
config-chain-per-child = One chain per child
config-chain-per-child-hint = In Resonite, each bone directly under the root gets its own dynamic bone chain instead of one chain on the root; a bone with nothing under it gets none. Several small chains cost less than one big chain. VRChat keeps one PhysBone on the root.
config-pb-pull = Pull
config-pb-spring = Spring
config-pb-stiffness = Stiffness
config-pb-gravity = Gravity
config-pb-radius = Radius (m)
config-pb-max-stretch = Max stretch
config-pb-grabbing = Grabbing
config-pb-self-collision = Self collision
chain-kind-hair = Hair
chain-kind-tail = Tail
chain-kind-ear = Ears
chain-kind-skirt = Skirt
chain-kind-breast = Breast
chain-kind-other = Other
chain-origin-user = changed by you
chain-origin-unity = from the Unity project
chain-origin-guessed = guessed from the bone name
config-collider-add = Add collider
config-collider-default-name = Collider
config-collider-name = Name
config-collider-bone = Bone
config-collider-height = Height (m)
config-collider-offset = Offset (m)
config-collider-plane-resonite = Not used in Resonite: it only has sphere colliders.
config-collider-name-taken = The name must be filled in and differ from every other collider.
collider-sphere = Sphere
collider-capsule = Capsule
collider-plane = Plane

## textures
config-textures-hint = Which textures each material uses. Automatic picks them from names and the Unity project.
config-preview = Preview · { $material }
config-preview-hint = The faces this material is on, with the rest of the model faint behind them. Click a material's name to show it here. Solid fills the faces in one colour, Texture with the material's base colour texture. Whole avatar shows the whole model: the material's edges on it, or with Solid or Texture every material's faces, Texture with each one's own texture. Drag to turn, Shift+drag or the middle button to move, scroll to zoom, double-click to frame it again. With the keyboard: arrow keys turn, + and - zoom, Home frames it again.
config-preview-label = Preview of { $material }
config-preview-value = turned { $yaw }°, tilted { $pitch }°, zoom { $zoom } %
config-preview-missing = No preview yet. Read the files again to make it.
config-preview-no-faces = This material is on no faces of the model.
config-preview-no-texture = no base colour texture: shaded only
config-preview-texture-loading = loading the texture…
config-preview-texture-failed = the texture could not be read: { $detail }
config-preview-material = Material
config-preview-whole = Whole avatar
config-preview-whole-title = Preview · whole avatar
config-preview-whole-label = Preview of the whole avatar
# the preview on the Meshes & variants page (task 062)
mesh-preview = Preview · { $mesh }
mesh-preview-whole-title = Preview · { $entry }
mesh-preview-label = Preview of { $mesh }
mesh-preview-whole-label = Preview of { $entry } as a whole
mesh-preview-hint = The picked mesh, with the rest of the model faint behind it. Click a mesh's name to show it here. Whole avatar shows what the Base or the variant picked on the left keeps: its meshes, with the picked one in the accent colour; the meshes it leaves out stay faint. Decimated shows the meshes that are decimated here with about the triangles they keep: an estimate made in the app, the export's decimation in Blender gives similar but not the same triangles. Off, they show with all their faces. Solid fills the faces in one colour, Texture with each material's base colour texture. Drag to turn, Shift+drag or the middle button to move, scroll to zoom, double-click to frame it again. With the keyboard: arrow keys turn, + and - zoom, Home frames it again.
mesh-preview-mesh = Mesh
mesh-preview-decimated = Decimated
physbone-preview = Preview · { $name }
physbone-preview-label = Preview of { $name }
physbone-preview-all = all bones
physbone-preview-hint = The bones over the faint model: the picked chain's bones in the accent colour, with its colliders, or the picked collider and its bone. Unity or Resonite shows the colliders as that platform gets them: Resonite has only spheres, so a capsule becomes a row of spheres and a plane is left out. An offset is in the bone's own axes (Y along the bone). Drag to turn, Shift+drag or the middle button to move, scroll to zoom, double-click to frame it again. With the keyboard: arrow keys turn, + and - zoom, Home frames it again.
physbone-preview-dropped = left out for Resonite: { $colliders }
physbone-preview-unplaced = Read files again to place offsets on the bones' own axes.
physbone-preview-no-bones = The model has no bones to show.
mesh-preview-no-faces = This mesh has no faces in the preview.
mesh-preview-not-kept = not in { $entry }
toggle-preview = Preview · { $toggle }
toggle-preview-hint = What the toggle changes, with the rest of the model faint behind it: the meshes it shows or hides in the accent colour. A toggle that moves shape keys shows its mesh twice, Off and On, with the keys at their off and on values and the edges they move in the accent colour. Drag to turn, Shift+drag or the middle button to move, scroll to zoom, double-click to frame it again. With the keyboard: arrow keys turn, + and - zoom, Home frames it again.
toggle-preview-off = Off
toggle-preview-on = On
toggle-preview-label = Preview of { $toggle }
toggle-preview-label-state = Preview of { $toggle }, { $state }
toggle-preview-no-keys = The preview has no shapes for { $keys } yet. Read the files again to see them.
config-texture-set-auto = As found
config-texture-add-map = Add a map
config-texture-browse = Browse…
config-texture-no-file = Choose a file.
texture-mode-automatic = Automatic
texture-mode-override = Chosen
texture-mode-none = None
match-unity = { $what } · as in the Unity project
match-similar-name = { $what } · similar name, check this
match-word-match = { $what } · only some words match, check this
config-size = { $size } px
config-texture-sizes = Texture size / format
config-texture-sizes-hint = The textures the avatar uses, as they are written for VRChat and Resonite. Give all of them, or some of them, a smaller size or another format: the packages, the texture memory, Validation and the previews follow.
config-max-size-all = Max size for all
config-max-size-hint = The longer side of a texture is at most this many pixels: a larger one is scaled down when it is written, for every platform. Smaller textures use less memory.
config-format-all = Format for all
config-format-hint = Compressed is what VRChat and Resonite usually use. High quality (VRChat only) keeps more detail for twice the memory; uncompressed keeps every pixel for four to eight times the memory.
texture-format-compressed = Compressed
texture-format-high-quality = High quality
texture-format-uncompressed = Uncompressed
config-texture = Texture
config-texture-used-by = Used by
config-texture-source-size = Source
config-texture-max-size = Max size
config-texture-output-size = Written at
config-texture-format = Format
config-texture-memory = Memory
config-texture-memory-hint = Memory the texture takes in VRChat (PC), as the performance rank counts it. An estimate.
config-texture-for-all = For all ({ $value })
config-texture-select-all = Select all
config-texture-select-hint = Select textures to give them a size or format together.
config-texture-selected = { $count ->
    [one] 1 selected:
   *[other] { $count } selected:
}
config-texture-set-size = Set the size…
config-texture-set-format = Set the format…
config-texture-clear-selection = Clear the selection
config-texture-sizes-none = No textures are used yet.
config-texture-count = { $count ->
    [one] 1 texture
   *[other] { $count } textures
}
config-texture-totals = { $count } · { $memory } in VRChat (PC)
config-write-loose-files = Also write the model (FBX) and textures (PNG) as separate files
config-write-loose-files-hint = Next to the packages, for setting things up by hand or using the files elsewhere. Most people don't need this.
role-base-color = Base colour
role-opacity = Opacity
role-normal = Normal
role-normal-directx = Normal (DirectX)
role-metallic = Metallic
role-roughness = Roughness
role-smoothness = Smoothness
role-metallic-smoothness = Metallic + smoothness
role-emission = Emission
role-occlusion = Ambient occlusion
role-outline-mask = Outline mask
role-shadow-ramp-mask = Shadow ramp mask
role-mask = Mask (unknown use)

## resonite
config-resonite-hint = XiexeToon is a toon shader; PBS looks realistic.
standard-title = Resonite avatar standard
standard-hint = The community's avatar standard: the avatar's parts get names other items and systems look for (Avatar/Material.Skin, Avatar/Bone.Hips, ...). Each name can be changed or switched off.
standard-enabled = Follow the avatar standard
standard-count = { $count ->
    [one] 1 variable written
   *[other] { $count } variables written
}
standard-variables = { $count ->
    [one] 1 variable
   *[other] { $count } variables
}
standard-context-on = Write these
standard-show-list = Show the list
standard-hide-list = Hide the list
standard-column-variable = Variable
standard-column-type = Type
standard-column-target = Target
standard-avatar = Avatar
standard-avatar-hint = The avatar's root slot, its name, the base it was made from and a Systems slot where systems that follow the standard are put.
standard-materials = Materials
standard-materials-hint = One variable per material, on the material's own slot. The meshes' material slots follow these variables, so changing one changes every slot that uses it. A slot a toggle swaps is left to the toggle. While the slots follow the variables, the grey look of an away wearer can't replace them. The Away variables name the material a system shows while the wearer is away.
standard-renderers = Meshes
standard-renderers-hint = The renderer of each mesh and its on / off. Renderers and Visible move every mesh under one slot that Visible switches; toggles keep working.
standard-bones = Bones
standard-bones-hint = Every bone, by its name.
standard-body-nodes = Body parts
standard-body-nodes-hint = The humanoid bones by Resonite's body part names (Hips, Head, LeftHand, ...).
standard-menu = Menu
standard-menu-hint = The root of the avatar's context menu and its colour (the top menu's, also set in the toggles' menu).
standard-target-root = The avatar
standard-target-name = The avatar's name
standard-target-systems = Systems slot
standard-target-no-material = No material
standard-target-menu = Context menu
standard-target-user = The wearer, filled when worn
standard-target-voice = The wearer's voice, filled when worn
standard-target-eye-data = The wearer's eye tracking, filled when worn
standard-target-mouth-data = The wearer's mouth tracking, filled when worn
standard-target-renderers = A Renderers slot that every mesh moves under
standard-target-proxy = { $node } proxy
standard-target-anchor = { $point } anchor, { $side } hand
standard-target-simplified-collider = The simplified collider
standard-target-rig-colliders = The body colliders
standard-target-viseme-analyzer = The head proxy's viseme analyser
standard-target-strength = The lip sync's strength (1)
standard-target-volume = The voice's loudness (a volume meter)
standard-target-blendshape = The key's weight, on every mesh that has it
standard-place = Add to
standard-place-own = Each on its part
standard-place-new = A new slot
standard-place-new-name = Variables
standard-place-hint = The slot these variables are added to. Each on its part: on the slot it points at (a bone's on the bone, a material's on the material's slot). A new slot is made under the avatar's root; boxes that name the same new slot share it. The names stay the standard's either way.
standard-column-proposal = Proposal
standard-status-written = Written
standard-status-off = Off
standard-status-needs-value = Needs a value
standard-status-needs-value-hint = Needs a value: fill in its field under Target. Until then it is not written.
standard-status-not-written = Not supported
standard-reason-no-avatar-setup = No avatar setup (the bones don't map to a humanoid)
standard-reason-no-away-state = Resonite has no component that gives the away state to a variable
standard-reason-no-fake-bones = The app makes no stand-in bones
standard-reason-no-hiding = For a system that hides body parts
standard-reason-voice-override = For a system that changes the voice
standard-reason-menu-icons = Menu icons are not built for Resonite yet
standard-reason-key-moved = A toggle, slider, cycler or the face moves this key already
standard-reason-key-missing = No mesh in the package has this key
standard-reason-material-missing = The away material is not in the package
standard-section-equip = Filled when worn
standard-section-equip-hint = Resonite fills these when someone wears the avatar. Each needs a component on the avatar, so each is off until you switch it on.
standard-section-armature = Armature
standard-section-armature-hint = The bones, body parts, proxies, tool anchors and the colliders' switches.
standard-section-avatar = Avatar
standard-section-avatar-hint = The avatar itself: its name and base, materials, meshes, shape keys, voice and menu.
standard-user = The wearer
standard-user-hint = The wearer (User, HasUser), their voice and their eye and mouth tracking, filled when the avatar is worn.
standard-proxies = Proxies
standard-proxies-hint = The avatar setup's proxies (where the head, hands and feet are tracked), by Resonite's body part names.
standard-anchors = Tool anchors
standard-anchors-hint = Where each hand holds tools and grabs, and its tool shelf.
standard-colliders = Colliders
standard-colliders-hint = Whether the simplified collider and the body colliders are on (the avatar setup switches them).
standard-blendshapes = Shape keys
standard-blendshapes-hint = A variable per shape key you pick, so a system can set it. Keys a toggle, slider, cycler or the face moves can't be picked.
standard-blendshape-add = Add a shape key
standard-blendshape-add-hint = Add shape keys only systems need: every variable has a cost. The visemes are moved by lip sync and can't be added.
standard-blendshape-remove = Remove
standard-voice = Voice
standard-voice-hint = The viseme analyser, its silence, the lip sync's strength and the voice's loudness, for systems such as face tracking.
standard-base-hint = e.g. the base model's name
standard-base-variant-hint = e.g. the base's variant
standard-away-none = None
standard-proposals = Proposals
standard-proposals-hint = Variables proposed for the standard but not part of it yet. The ones that need only a slot or a colour (Booper, MenuToggles, the colours) are written once you set them; the others are listed and not written.
standard-slot-unset = Not set
standard-slot-name = Name
standard-reason-slot-missing = The slot it points at is not in the package
standard-reason-bad-color = Not a #rrggbb colour
standard-reason-no-boop-button = Needs the booper's button, a component the app doesn't make
standard-reason-no-fonts = Fonts are assets the app doesn't read
standard-reason-no-user-expansion = Needs components that fill the user's id and name when worn, which the app doesn't write
standard-reason-no-name-list = Needs a list of the material names, which the app doesn't make
standard-reason-no-spatial = Needs overrides per area, which the app doesn't make
slot-place-open = Place in preview
slot-place-title = Place { $name }
slot-place-label = Placement of { $name }
slot-place-hint = The new slot on the whole avatar. Move: drag an arrow to move it along its parent's axis. Rotate: drag a ring to turn it about that axis. Dragging elsewhere turns the view, Shift+drag moves it, scrolling zooms. Red is X, green Y, blue Z.
slot-place-move = Move
slot-place-rotate = Rotate
slot-place-done = Done
slot-place-value = at { $x }, { $y }, { $z } cm, turned { $rx }°, { $ry }°, { $rz }°
custom-spaces = Custom spaces
custom-spaces-hint = Your own dynamic variable spaces beside the standard's, for systems that need parts the standard doesn't name, such as an attachment point (AvatarExt/Attach.Wrist) or a setting. Each space is its own space on the avatar's root; a system worn on the avatar reads from it.
custom-spaces-none = No custom space. Add one when a system you wear needs it.
custom-space-count = { $count ->
    [one] 1 space
   *[other] { $count } spaces
}
custom-space-add = Add a space
custom-space-title = Space { $name }
custom-space-name = Space name
custom-space-remove = Remove the space
custom-variable-add = Add a variable
custom-variable-name = Variable name
custom-variable-remove = Remove
custom-column-value = Value / points at
custom-holds-new-slot = Slot (new)
custom-slot-root = The avatar's root
custom-slot-systems = Systems slot
custom-slot-menu = Context menu
custom-new-slot-under = Under
custom-position = { $axis } cm
custom-rotation = { $axis } °
custom-value = Value
custom-value-on = On
custom-problem-no-name = Not written: it needs a name
custom-problem-duplicate = Not written: the name is taken
custom-problem-standard-space = Not written: Avatar is the standard's space
custom-problem-missing = Not written: not in the package
custom-problem-bad-color = Not written: not a #rrggbb colour
config-shader-all = All materials
config-shader-per-material = Per material
config-resonite-menu = Context menu
config-menu-page-size = Buttons per menu
config-menu-page-size-hint = The most buttons one menu shows in Resonite, the Back button included. A longer menu is split into pages.
config-resonite-avatar = Avatar
config-resonite-avatar-hint = The Resonite package is a ready-to-wear avatar: drop it in Resonite and equip it. This is what was found for it in the model.
config-found-humanoid = Humanoid bones
config-found-humanoid-no-hint = The bones don't map to a humanoid (hips, spine, head, arms and legs), so the package can't be worn until it is set up in Resonite's Avatar Creator.
config-found-eye-bones = Eye bones
config-found-visemes = Visemes
config-found-visemes-count = { $count } of 15
config-found-expressions = Face tracking keys
config-found-yes = found
config-found-no = not found
config-avatar-protection = Avatar protection
config-avatar-protection-hint = Only you can wear or save the avatar: whoever imports the package becomes its owner. Turn it off to let others wear or copy it.
config-eye-look = Eyes look around
config-eye-look-hint = The eyes follow where you look and turn to other people. Needs eye bones.
config-blink-keys = Blink keys
config-blink-keys-hint = The shape keys that close the eyes, one for both eyes or one per eye. They are the eyelid keys of Shape keys, which VRChat uses too.
config-blink-none = None
config-first-person = First person
config-first-person-hint = In your own view the parts of these meshes that move with the head are hidden, so the head doesn't block what you see. Auto: meshes weighted to the head bone. A copy of a mesh follows the mesh.
config-first-person-stale = Meshes set up but no longer in the model
first-person-auto = Auto
first-person-hide = Hide
first-person-show = Show
shader-same-as-all = Same as all
shader-xiexe = XiexeToon
shader-pbs-metallic = PBS Metallic
shader-pbs-specular = PBS Specular

## visemes (VRChat's names)
viseme-sil = sil (silence)
viseme-pp = PP
viseme-ff = FF
viseme-th = TH
viseme-dd = DD
viseme-kk = kk
viseme-ch = CH
viseme-ss = SS
viseme-nn = nn
viseme-rr = RR
viseme-aa = aa
viseme-e = E
viseme-i = I
viseme-o = O
viseme-u = U
eyelid-blink = Blink (both eyes)
eyelid-blink-left = Blink left
eyelid-blink-right = Blink right
eyelid-lower-left = Lower lid left
eyelid-lower-right = Lower lid right
