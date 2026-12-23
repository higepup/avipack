# Config editors (crates/app/src/views/config): everything the user can change in avatar.json.

config-not-derived = Read the inputs first: the setup is filled in from what is found in them.
config-error-read = The saved setup (avatar.json) could not be read, so it is not changed: { $detail }
config-reset-broken = Replace it with a new setup from the inputs
config-reset-hint = Replace every setting below with what { $app } guesses from the inputs. The platforms stay as they are.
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
config-move-down = Move down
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
config-hidden-off-meshes-hint =
    They only belong to meshes that are Off in Meshes & variants. Their settings are kept.

    Turn the mesh on again in Meshes & variants to see and change them.
config-mesh-off-note = Off in Meshes & variants
config-archived = { $count ->
    [one] 1 entry archived
   *[other] { $count } entries archived
}
config-archived-open = Show the archived entries
config-archived-close = Hide the archived entries
config-archived-hint =
    They act on meshes, shape keys or materials that are no longer in the model.

    Their settings are kept, and they are back here when the model has them again. Open the list to change or delete them.

## shape keys
config-shape-keys-hint = Choose what each shape key is for. Keys are grouped by the sections of the model.
config-shape-keys-none = No shape keys to show.
config-shape-key-moves-nothing-hint = This shape key moves no vertices. Resonite drops such keys.
config-purpose-used-twice = This viseme or eyelid is also used by { $key }. Only one key can have it.
config-shape-keys-stale = Shape keys set up but no longer in the model
config-key-value = Value
config-key-value-hint =
    The value the shape key has when the avatar loads, in VRChat and Resonite (0 to 1).

    A toggle or slider that moves the key decides its value instead.
config-key-value-own-hint = This key's toggle or slider decides its value. Set its start in its settings below the table.
config-key-bake = Bake
config-key-bake-hint =
    Build the shape key into the mesh at its value and leave the key out of the avatar, in VRChat and Resonite.

    Fewer shape keys make a lighter avatar.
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
config-toggle-default-label = Toggle
config-toggle-label-taken = The menu label must be filled in and differ from every other toggle.

## toggles: the menu tree (task 057)
config-menu-new-submenu = New submenu
config-menu-add-where = New toggles and submenus go in { $level }, the level picked in the list.
config-menu-submenu-default = Submenu
config-menu-top-title = Top menu
config-menu-top-hint =
    The menu every toggle and slider is in.

    - VRChat: its button in the Expressions menu
    - Resonite: the avatar's entry in the context menu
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
config-menu-rename-hint =
    Enter or Rename applies the name, and every toggle and submenu in it follows.

    A / in the name makes nested submenus (Outfits/Winter).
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
config-menu-color-hint =
    The button's colour. Empty: the platform's default.

    The switch picks how it is written:
    - HEX: #rrggbb, the # can be left out
    - RGB
    - HSV
config-menu-key-hint = A slider on one shape key. Shape keys shows the same settings.
config-key-toggle-hint =
    An ordinary toggle with one shape key action, also on the Toggles page, where actions can be added.

    Its values come from the key's name: a key named "… off" is at 1 while the toggle is off and starts on.
config-key-toggle-none = No toggle moves this key. Pick the purpose Toggle again to make one, or add the key to a toggle on the Toggles page.
config-key-toggle-moved-by = Moved by { $toggles }. Toggles are edited on the Toggles page.
config-delete-named = Delete { $name }
config-toggle-delete-title = Delete { $name }?
config-toggle-delete-text = Its actions and settings go with it. Ctrl+Z in the tree brings it back.
config-key-delete-text = The shape key { $key } is then ignored, also when the files are read again. Shape keys can make it a toggle or slider again, with new settings.
config-toggle-delete-ok = Delete toggle
config-exclusive-group = Exclusive groups
config-exclusive-group-hint =
    Turning this toggle on turns off every other toggle that shares a group with it.

    - One group: the outfits of a set, only one is on.
    - Several groups: a dress in Tops and Bottoms turns off the shirt and the pants, but those two stay on together.
    - New group: type its name, then Add or Enter. Commas add several at once.
    - Pick: the groups other toggles are in.
config-exclusive-name = Group name
config-exclusive-add = + Add
config-exclusive-add-label = Add the exclusive group
config-exclusive-had = Already in { $groups }
config-exclusive-remove = Remove from { $group }
config-exclusive-turns-off = Turns off: { $toggles }
config-exclusive-pick = Pick
config-actions = Actions
config-actions-none = This toggle changes nothing yet.
config-action-add = Add action
config-action-mesh-on = Shown while on
config-action-mesh-on-hint =
    - Ticked: the mesh is shown while the toggle is on.
    - Unticked: it is hidden while on.
config-action-material-to = becomes
config-cycler-add = Add cycler
config-cycler-default-label = Cycler
config-cycler-hint =
    One menu item that steps through its options on every press, each option setting shape keys, meshes and materials its own way.

    Use it when several states share the same shape keys, e.g. a glove with and without claws.

    In VRChat it is a submenu with one button per option.
config-cycler-starts = Starts with
config-cycler-options-title = Options
config-cycler-options-hint =
    Pressed in Resonite, the item goes to the next option, after the last back to the first.

    What another option sets and this one doesn't goes back to its default:
    - Shape key: its value in Shape keys
    - Mesh: how the model has it
    - Material slot: its own material
config-cycler-option-default = Option
config-cycler-option-off = Off
config-cycler-option-name = Name
config-cycler-option-name-taken = The option name must be filled in and differ from the other options.
config-cycler-option-delete = Delete option "{ $option }"
config-cycler-option-add = Add option
config-cycler-shown = Shown
config-cycler-shown-hint =
    - Ticked: the mesh is shown in this option.
    - Unticked: it is hidden.
config-cycler-value = Value
config-cycler-material-shows = shows
config-slot = Slot { $index }: { $material }
config-slot-empty = empty
action-mesh = Show / hide mesh
action-shape-key = Set shape key
action-material = Swap material
# Takeovers (task 128): a toggle whose targets win over their own state while it is on.
config-takeover-add = Add takeover
config-takeover-default-label = Takeover
config-takeover-hint =
    While a takeover is on, what it takes over shows what the takeover says, whatever the toggles, sliders and cyclers there say.

    Turned off, everything shows its own state again: what was on before is on again.

    E.g. a bikini that hides the clothes, shows the bikini and sets a shape key.
config-takeover-takes = Takes over
config-takeover-takes-hint =
    Each target and what it gets while the takeover is on:
    - Toggles: a group (by their exclusive group) or one toggle, forced off or on
    - Mesh: shown or hidden
    - Shape key: at a value
    - Material: in a slot

    A forced toggle can still be pressed: it remembers its state and shows it once the takeover is off.
config-takeover-none = This takeover takes over nothing yet.
config-takeover-add-target = Add target
config-takeover-forced = forced
config-takeover-shown-hint =
    - Ticked: the mesh is shown while the takeover is on.
    - Unticked: it is hidden.
config-takeover-order = Order
config-takeover-order-hint = When several takeovers that are on take the same thing, the one higher in this list wins.
take-group = Group of toggles
take-toggle = Toggle

## variants
config-variants-hint =
    A variant is the avatar with some meshes decimated or removed.

    - VRChat: a prefab variant of Base
    - Resonite: its own package
config-variant-add = Add variant
config-variant-default-name = Variant
config-variant-name = Name
config-variant-name-taken = The name must be filled in and differ from every other variant.
config-variant-no-target = This variant is not made for any platform of this project.
config-variant-quest = Quest
config-variant-quest-check = Quest (Android) variant
config-variant-quest-resonite = A Quest variant is made for VRChat only.
config-variant-quest-hint =
    A VRChat-only variant for Quest and Android:
    - VRChat's mobile materials
    - every mesh it keeps decimated to about 10 000 triangles (change it below)

    Switch the Unity project to Android to upload it.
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
config-chain-per-child-hint =
    In Resonite, each bone directly under the root gets its own dynamic bone chain instead of one chain on the root; a bone with nothing under it gets none.

    Several small chains cost less than one big chain.

    VRChat keeps one PhysBone on the root.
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
chain-kind-custom = Custom
config-starts-heading = Default
config-starts-heading-hint =
    Ticked: the toggle is on when the avatar loads. Drag over the boxes to set several.

    The boxes work like the menu in game:
    - Exclusive groups: turning a toggle on turns the others in its groups off
    - Takeovers: ticked, one forces the toggles it takes over, shown in a column of its own
config-groups-heading = Exclusive groups
config-groups-heading-hint = Toggles that share an exclusive group turn each other off, so only one of a group is on.
config-groups-of = { $toggle }, exclusive groups: { $groups }
config-forced-heading = Forced
config-forced-heading-hint =
    What a takeover that is on makes of the toggle, whatever its own box says.

    The box under Default is the toggle's own state. It can still be changed, and it shows again once the takeover is off.
config-forced-on = Forced on by { $takeover } while it is on
config-forced-off = Forced off by { $takeover } while it is on
config-forced-own-hint = The toggle's own state. It shows again once { $takeover } is off.
config-starts-on = { $toggle } starts on
config-curve-toggle = { $field } curve
config-curve-toggle-hint =
    A curve along the chain: the value is multiplied by it, from the root (left) to the end (right).

    Switched off, the curve is kept but not used.
config-curve-editor = { $field } curve along the chain
config-curve-flat = Flat
config-curve-ramp-up = Ramp up
config-curve-ramp-down = Ramp down
config-curve-ease = Ease
config-curve-help =
    How the value changes along the chain, from its root to its tip.

    - Click a key: pick it
    - Drag: move it or its tangent handles
    - Double-click empty space: add a key
    - Double-click a tangent's point: change its type (Free, Linear, Constant)
    - Double-click a key: change both tangents' type
    - Right-click: the key's menu, or Add key
config-curve-key-add = Add key
config-curve-key-delete = Delete key
config-curve-key-last = A curve keeps at least one key.
config-curve-key-edit = Edit key…
config-curve-key-time = Time
config-curve-key-value = Value
config-curve-clamped-auto = Clamped Auto
config-curve-auto = Auto
config-curve-free-smooth = Free Smooth
config-curve-flat-key = Flat
config-curve-broken = Broken
config-curve-left = Left tangent
config-curve-right = Right tangent
config-curve-both = Both tangents
config-curve-free = Free
config-curve-linear = Linear
config-curve-constant = Constant
config-curve-left-hint = Left tangent: { $type }. Double-click for { $next }.
config-curve-right-hint = Right tangent: { $type }. Double-click for { $next }.
config-curve-key-hint = Key: { $type }. Double-click to make both tangents { $next }.
config-curve-key-sides-hint = Key: { $left } (left), { $right } (right). Double-click to make both tangents { $next }.
config-db-group-bones = Per bone
config-db-bone = Bone
config-db-radius-modifier = Radius modifier
config-db-collide = Collide
config-db-collide-bone = { $bone } collides
config-pb-section = PhysBone
config-pb-section-hint = VRChat's PhysBone component, as it has it.
config-db-section = Dynamic Bone
config-db-section-hint = Resonite's DynamicBoneChain component, as it has it.
config-db-override = Dynamic Bone override
config-db-override-hint =
    Normally Resonite's dynamic bones are worked out from the PhysBone above.

    - Tick: set them yourself for this chain; the values start from what was worked out.
    - Untick: go back to the worked-out values.
config-collider-override = Dynamic Bone collider override
config-collider-override-hint =
    Resonite has only sphere colliders, so this collider becomes spheres worked out from its shape (a capsule a row of them, a plane none).

    - Tick: place the spheres yourself.
    - Untick: go back to the worked-out ones.
config-collider-spheres = Spheres
config-collider-spheres-hint = Resonite's sphere colliders for this collider: each a radius and a centre from the bone.
config-collider-sphere-add = Add sphere
config-collider-sphere-remove = Remove the sphere
config-collider-no-spheres = No spheres: the collider does nothing in Resonite.
config-override-mark = override
config-preset-title = Use the { $kind } preset?
config-preset-text = This chain has its own values (Custom). The preset replaces the values of the platform you pick; the others stay as they are.
config-preset-physbones = Override PhysBones (VRChat)
config-preset-dynamic-bones = Override Dynamic Bones (Resonite)
config-preset-both = Override both
config-pb-group-transforms = Transforms
config-pb-group-forces = Forces
config-pb-group-collision = Collision
config-pb-group-stretch = Stretch & squish
config-pb-group-limits = Limits
config-pb-group-grab = Grab & pose
config-pb-group-options = Options
config-pb-group-gravity = Gravity
config-pb-integration = Integration
config-pb-simplified = Simplified
config-pb-advanced = Advanced
config-pb-momentum = Momentum
config-pb-stiffness-advanced = Stiffness is used by the Advanced integration only.
config-pb-gravity-falloff = Gravity falloff
config-pb-immobile-type = Immobile type
config-pb-all-motion = All motion
config-pb-world = World
config-pb-immobile = Immobile
config-pb-others-collision = Others' hands
config-pb-own-hands = Own hands
config-pb-limit = Limit
config-pb-limit-none = None
config-pb-limit-angle = Angle
config-pb-limit-hinge = Hinge
config-pb-limit-polar = Polar
config-pb-max-angle-x = Max angle X (°)
config-pb-max-angle-z = Max angle Z (°)
config-pb-limit-rotation = Rotation (°)
config-pb-max-squish = Max squish
config-pb-stretch-motion = Stretch motion
config-pb-posing = Posing
config-pb-grab-movement = Grab movement
config-pb-snap-to-hand = Snap to hand
config-pb-multi-child = Several children
config-pb-multi-ignore = Ignore
config-pb-multi-first = First
config-pb-multi-average = Average
config-pb-is-animated = Is animated
config-pb-reset-when-disabled = Reset when disabled
config-pb-parameter = Parameter
config-pb-parameter-hint =
    A name for the avatar parameters VRChat sets while the chain is grabbed or posed (Name_IsGrabbed, Name_Angle, ...).

    Empty: none.
config-db-inertia = Inertia
config-db-inertia-force = Inertia force
config-db-damping = Damping
config-db-elasticity = Elasticity
config-db-stiffness = Stiffness
config-db-gravity = Gravity
config-db-user-gravity = User's gravity
config-db-local-force = Local force
config-db-bone-radius = Bone radius (m)
config-db-terminal-bones = Simulate end bones
config-db-player-collision = Collide with players
config-db-own-body = Own body
config-db-head = Head
config-db-body = Body
config-db-left-hand = Left hand
config-db-right-hand = Right hand
config-db-global-stretch = Global stretch
config-db-max-stretch-ratio = Max stretch ratio
config-db-stretch-restore = Stretch restore speed
config-db-grabbable = Grabbable
config-db-allow-steal = Allow steal
config-db-ignore-first-bone = Ignore grab on first bone
config-db-grab-tolerance = Grab radius tolerance
config-db-grab-release = Grab release distance
config-db-grab-slipping = Grab slipping
config-db-grab-end-bones = Grab end bones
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
# How every 3D preview's view is moved, the end of each preview's hint.
-preview-controls =
    The view:
    - Turn: drag (about what is shown), or the arrow keys
    - Move: Shift+drag, or drag with the middle button
    - Zoom toward the pointer: scroll, pinch or Ctrl+scroll, or + and -
    - Frame it again: double-click, F or Home
    - Perspective: near parts look larger, as the eye sees them
    - Orthographic: every part at the same scale, to compare sizes
config-preview-hint =
    The faces this material is on, with the rest of the model faint behind them. Click a material's name to show it here.

    - Solid: fills the faces in one colour.
    - Texture: fills them with the material's base colour texture.
    - Whole avatar: the whole model, with the material's edges on it, or with Solid or Texture every material's faces (Texture: each with its own).

    { -preview-controls }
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
mesh-preview-hint =
    The picked mesh, with the rest of the model faint behind it. Click a mesh's name to show it here.

    - Whole avatar: what the Base or the variant picked on the left keeps, with the picked mesh in the accent colour; the meshes it leaves out stay faint.
    - Decimated: the meshes that are decimated here with about the triangles they keep. It is an estimate made in the app: the export's decimation in Blender gives similar but not the same triangles. Off, they show with all their faces.
    - Solid: fills the faces in one colour.
    - Texture: fills them with each material's base colour texture.

    { -preview-controls }
mesh-preview-mesh = Mesh
mesh-preview-decimated = Decimated
physbone-preview = Preview · { $name }
physbone-preview-label = Preview of { $name }
physbone-preview-all = all bones
physbone-preview-hint =
    The bones over the model, with dots on their heads: the picked chain's bones in the accent colour, with its colliders, or the picked collider and its bone. The picked colliders are light blue, the avatar's others faint.

    - Unity / Resonite: the colliders as that platform gets them. Resonite has only spheres: a capsule becomes a row of them, a plane is left out.
    - Colliders: shows or hides them.
    - Bone radius: the chain's bones with the radius they collide with.
    - Depth: picks the bones that far below the chain's root and colours the model by their weight paint, grey to gold.
    - Play: a slow dance, to see the chain move with the avatar. On Resonite the chain is simulated as Resonite does it; VRChat's PhysBones are not simulated.

    Drag a collider's handles to edit it (an offset is in the bone's own axes, Y along the bone):
    - Arrows: move it along its bone's X, Y and Z
    - Round handle: its radius
    - Ring at a capsule's end: its height
    - Another collider's centre: click it to edit that one

    { -preview-controls }
physbone-preview-colliders = Colliders
physbone-preview-radius = Bone radius
physbone-gizmo-centre = Edit { $name }
physbone-gizmo-move = Move { $name } along { $axis }
physbone-gizmo-radius = Radius of { $name }
physbone-gizmo-height = Height of { $name }
physbone-preview-dropped = left out for Resonite: { $colliders }
physbone-preview-unplaced = Read files again to place offsets on the bones' own axes.
physbone-preview-no-bones = The model has no bones to show.
physbone-preview-depth = Depth
physbone-preview-depth-bones = { $depth } · { $bones }
physbone-preview-no-weights = Read files again to see the weight paint.
physbone-preview-play = Play
physbone-preview-pause = Pause
physbone-preview-rest = Rest pose
physbone-preview-dance-tip =
    A dance to play on the avatar, to see how the chain moves with it: simple ones, or dances captured from real dancers (motion capture).

    - Resonite: the chain is simulated as Resonite does it (gravity and the colliders act all the time).
    - VRChat: PhysBones are not simulated.
physbone-dance-sway = Sway
physbone-dance-step = Step
physbone-dance-twist = Twist
physbone-dance-wave = Wave
physbone-dance-group-simple = Simple
physbone-dance-group-captured = Motion capture
physbone-dance-slow-dance-1 = Slow dance 1
physbone-dance-slow-dance-2 = Slow dance 2
physbone-dance-lambada = Lambada
physbone-dance-salsa = Salsa
physbone-dance-chicken-dance = Chicken dance
physbone-dance-bear-dance = Bear dance
physbone-dance-idle-sway = Idle sway
physbone-dance-waiting = Waiting
mesh-preview-no-faces = This mesh has no faces in the preview.
mesh-preview-not-kept = not in { $entry }
toggle-preview = Preview · { $toggle }
toggle-preview-hint =
    What the picked menu entry does, with the rest of the model faint behind it. In the accent colour:
    - the meshes it shows
    - on the meshes whose shape keys it moves, the edges the keys move

    In grey: what the other entries show when the avatar loads. Exclusive groups and takeovers that are on act here too.

    Off and On (a cycler's options, a slider's value) only change what is shown here, not the avatar.

    { -preview-controls }
toggle-preview-off = Off
toggle-preview-on = On
toggle-preview-title = Preview
toggle-preview-value = Value
toggle-preview-pick = Pick a toggle, slider, cycler or takeover to see what it does.
toggle-preview-nothing = Nothing to show: this entry shows no meshes and moves no shape keys. Material swaps are not drawn here.
toggle-preview-no-model = No preview of the model yet. Read the files again to see it.
toggle-preview-label-state = Preview of { $toggle }, { $state }
toggle-preview-no-keys = The preview has no shapes for { $keys } yet. Read the files again to see them.
config-texture-set-auto = As found
config-texture-add-map = Add a map
config-texture-browse = Browse…
config-texture-no-file = Choose a file.
texture-mode-automatic = Automatic
texture-mode-override = Chosen
texture-mode-none = None
match-unity = as in the Unity project · { $what }
match-similar-name = similar name, check this · { $what }
match-word-match = only some words match, check this · { $what }
config-size = { $size } px
config-texture-sizes = Texture size / format
config-texture-sizes-hint =
    The textures the avatar uses, as they are written for VRChat and Resonite.

    Give all of them, or some of them, a smaller size or another format: the packages, the texture memory, Statistics and the previews follow.
config-max-size-all = Max size for all
config-max-size-hint =
    The longer side of a texture is at most this many pixels: a larger one is scaled down when it is written, for every platform.

    Smaller textures use less memory.
config-format-all = Compression for all
config-format-hint =
    How the textures are compressed. Each texture's row shows the format VRChat and Resonite will use.

    - Auto: the best format for each texture by what it holds, the least memory with the least loss.
    - Small: also crunches the textures for smaller downloads, with some loss.
    - Balanced: the same as Auto.
    - High quality: more detail for twice the memory of most textures.
    - Uncompressed: every pixel, for four to eight times the memory.
config-texture-crunch = Crunch for smaller downloads
config-texture-crunch-hint =
    Crunches the textures set to Auto or Balanced: the avatar downloads faster, with some loss. Memory stays the same.

    Small always crunches; High quality and Uncompressed never do.
texture-quality-auto = Auto
texture-quality-small = Small
texture-quality-balanced = Balanced
texture-quality-high = High quality
texture-quality-uncompressed = Uncompressed
texture-quality-compressed-as-before = Compressed (as before)
texture-quality-high-as-before = High quality (as before)
texture-format-with = { $name } ({ $format })
texture-format-platforms = Unity { $unity } · Resonite { $resonite }
texture-format-crunched = { $format } crunched
texture-format-resonite-automatic = automatic, crunched
config-texture-format-for-all = For all: { $value }
config-texture = Texture
config-texture-used-by = Material
config-texture-source-size = Source size
config-texture-max-size = Max size
config-texture-output-size = Result size
config-texture-format = Compression
config-texture-memory = Memory
config-texture-memory-hint = Memory the texture takes in VRChat (PC), as the performance rank counts it. An estimate.
config-texture-for-all = For all ({ $value })
config-texture-select-all = Select all
config-texture-selected = { $count ->
    [one] 1 selected:
   *[other] { $count } selected:
}
config-texture-set-size = Set the size…
config-texture-set-format = Set the compression…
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
standard-all = All
standard-all-hint =
    The community's Resonite avatar standard: the avatar's parts get fixed names other items and systems look for (Avatar/Material.Skin, Avatar/Bone.Hips, ...).

    Off, none of it is written; what you chose below is kept.
standard-variables = { $count ->
    [0] none written
    [one] 1 variable
   *[other] { $count } variables
}
standard-write = Write { $name }
standard-write-all = Write all of { $name }
standard-column-variable = Variable
standard-column-type = Type
standard-column-target = Target
standard-avatar = Avatar
standard-avatar-hint = The avatar's root slot, its name, the base it was made from and a Systems slot where systems that follow the standard are put.
standard-materials = Materials
standard-materials-hint =
    One variable per material, on the material's own slot. The meshes' material slots follow these variables, so changing one changes every slot that uses it.

    - A slot a toggle swaps is left to the toggle.
    - While the slots follow the variables, the grey look of an away wearer can't replace them.
    - The Away variables name the material a system shows while the wearer is away.
standard-renderers = Meshes
standard-renderers-hint =
    The renderer of each mesh and its on / off.

    Renderers and Visible move every mesh under one slot that Visible switches; toggles keep working.
standard-bones = Bones
standard-bones-hint = Every bone, by its name.
standard-body-nodes = Body parts
standard-body-nodes-hint = The humanoid bones by Resonite's body part names (Hips, Head, LeftHand, ...).
standard-menu = Menu
standard-menu-hint = The root of the avatar's context menu and its colour (the top menu's, also set in the toggles' menu).
standard-target-root = Avatar root
standard-target-name = Avatar name
standard-target-systems = Systems slot
standard-target-no-material = No material
standard-target-menu = Context menu
standard-target-user = Wearer (when worn)
standard-target-voice = Wearer voice (when worn)
standard-target-eye-data = Eye tracking (when worn)
standard-target-mouth-data = Mouth tracking (when worn)
standard-target-renderers = Renderers slot
standard-target-proxy = { $node } proxy
standard-target-anchor = { $point } anchor - { $side } hand
standard-target-simplified-collider = Simplified collider
standard-target-rig-colliders = Body colliders
standard-target-viseme-analyzer = Head proxy - viseme analyser
standard-target-strength = Lip sync - strength
standard-target-volume = Voice - loudness
standard-target-blendshape = Blendshape (shared)
standard-place = Add to
standard-place-new = New slot
standard-place-hint = The new slot these variables go on, made below the slot picked here. Boxes and custom spaces that name the same slot share it.
slot-picker-color = colour
slot-picker-no-color = No colour
slot-picker-color-disabled = The colour is for the named slot: type a name first
slot-picker-name = slot name
slot-picker-name-hint = Name
slot-picker-name-tip-new = The new slot's name, made below the picked slot. Use / for deeper levels: Systems/Meshes
slot-picker-name-tip-target =
    The name of a slot below the picked one, made when it is missing.

    - Empty: the picked slot itself
    - Deeper levels: put / between the names, as in Systems/Meshes
slot-picker-name-required = A new slot needs a name: type it after the slash
slot-picker-root-warning = Avatar Root is not recommended as a target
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
standard-section-equip = User-Assigned
standard-section-equip-hint =
    Resonite fills these when someone wears the avatar.

    Each needs a component on the avatar, so each is off until you switch it on in the list; the checkbox here only allows those to be written, it switches none on.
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
standard-proposals-hint =
    Variables proposed for the standard but not part of it yet.

    The ones that need only a slot or a colour (Booper, MenuToggles, the colours) are written once you set them; the others are listed and not written.
standard-slot-unset = Not set
standard-reason-slot-missing = The slot it points at is not in the package
standard-reason-bad-color = Not a #rrggbb colour
standard-reason-no-slot-name = The new slot it goes on needs a name
standard-reason-no-boop-button = Needs the booper's button, a component the app doesn't make
standard-reason-no-fonts = Fonts are assets the app doesn't read
standard-reason-no-user-expansion = Needs components that fill the user's id and name when worn, which the app doesn't write
standard-reason-no-name-list = Needs a list of the material names, which the app doesn't make
standard-reason-no-spatial = Needs overrides per area, which the app doesn't make
slot-place-open = Place in preview
slot-place-title = Place { $name }
slot-place-label = Placement of { $name }
slot-place-hint =
    The new slot on the whole avatar.

    - Move: drag an arrow to move it along its parent's axis.
    - Rotate: drag a ring to turn it about that axis.
    - Colours: red is X, green Y, blue Z.

    The view:
    - Turn about the avatar: drag elsewhere
    - Move: Shift+drag
    - Zoom toward the pointer: scroll
    - Frame it again: double-click or F
slot-place-move = Move
slot-place-rotate = Rotate
slot-place-done = Done
slot-place-value = at { $x }, { $y }, { $z } cm, turned { $rx }°, { $ry }°, { $rz }°
custom-spaces = Custom spaces
custom-spaces-hint =
    Your own dynamic variable spaces beside the standard's, for systems that need parts the standard doesn't name, such as an attachment point (AvatarExt/Attach.Wrist) or a setting.

    Each space is its own space on the avatar's root; a system worn on the avatar reads from it.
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
custom-slot-root = Avatar root
custom-slot-systems = Systems slot
custom-slot-menu = Context menu
custom-position = { $axis } cm
custom-rotation = { $axis } °
custom-value = Value
custom-value-on = On
custom-problem-no-name = Not written: it needs a name
custom-problem-duplicate = Not written: the name is taken
custom-problem-standard-space = Not written: Avatar is the standard's space
custom-problem-missing = Not written: not in the package
custom-problem-bad-color = Not written: not a #rrggbb colour
custom-problem-no-slot-name = Not written: the new slot needs a name
assets-hint =
    The slots that parts of the avatar go under in Resonite. Slots that are missing are made.

    - Materials: a slot for each material
    - Textures: a slot for each texture
    - Proxies: the points the head, hands, hips and feet follow
    - Toggles: what makes the toggles work, a slot for each, in folders like your menu

    A mesh, a proxy or the context menu can't be picked. Proxies can't go on a bone either, because they move the bones.
assets-materials = Materials
assets-textures = Textures
assets-proxies = Proxies
assets-toggles = Toggles
assets-problem-not-allowed = Can't go on a mesh, a proxy or the context menu. Using { $default } instead.
assets-problem-proxies-on-bone = Proxies move the bones, so they can't go on one. Using { $default } instead.
assets-problem-bone-missing = The model has no bone with this name. Using { $default } instead.
assets-problem-reserved = The avatar already uses the names Model and Context menu. Using { $default } instead.
config-resonite-materials = Materials
config-shader-all = All materials
config-resonite-menu = Context menu
config-menu-page-size = Buttons per menu
config-menu-page-size-hint = The most buttons one menu shows in Resonite, the Back button included. A longer menu is split into pages.
config-resonite-avatar = Avatar
config-resonite-avatar-hint = The Resonite package is a ready-to-wear avatar: drop it in Resonite and equip it.
config-avatar-protection = Avatar protection
config-avatar-protection-hint =
    Only you can wear or save the avatar: whoever imports the package becomes its owner.

    Turn it off to let others wear or copy it.
config-blink-keys = Blink keys
config-blink-keys-hint =
    The shape keys that close the eyes, one for both eyes or one per eye.

    They are the eyelid keys of Shape keys, which VRChat uses too.
config-blink-none = None
config-first-person = First person
config-first-person-hint =
    In first person your own head is hidden from you, with everything that moves with it, so it doesn't block your view.

    - Checked: you see all of this mesh, also what is on your head. For a hat brim or hair you want to see.
    - Copies: a copy of a mesh follows the mesh until you change the copy's own box.

    Others always see everything.
config-first-person-stale = Meshes set up but no longer in the model
config-first-person-show = Show on my head in first person
# The box's name for screen readers
config-first-person-show-mesh = Show { $mesh } on my head in first person
# After a copy's name
config-first-person-copy = copy of { $mesh }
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
