# resonite avatar setup
What makes a Resonite item a wearable avatar, and what the app will write for it (tasks 038-040). Decided on
2026-11-30: the `.resonitepackage` is a ready-to-wear avatar. The user drops it in and equips it, with no Avatar
Creator step. This reverses the earlier rule that the user does the avatar setup in Resonite.

## how this was found
Two items in the user's world were compared through ResoniteLink (Resonite 2026.11.26.1331, 2026-11-30). The
comparison only read the world. Script: `resolink-mcp/src/scripts/avipack-dump-avatar.ts <url> <out dir> <name>...`,
which writes each named slot's subtree with component data to JSON.
- **Example**: the package the app wrote (task 023), lying in the world under `Root`. It has 487 slots and 426
  components: meshes, materials, the context menu, toggle logic and dynamic bones.
- **new puppy**: the same avatar, set up by hand through Resonite's Avatar Creator, then edited. The user was
  wearing it (under `User …/new puppy`). It has 588 slots and 493 components.

new puppy was worn while it was read, so some fields hold run-time state, such as proxy positions, the user's
references and VRIK's solver state. Those can't be told apart from saved values here. Its `RootNode` (the model)
has scale 1.8 and `AvatarRoot.Scale` is 0.61, because the user resized it. Its hierarchy is the Avatar Creator's:
`new puppy` > `CenteredRoot` > `RootNode` > `Armature` and the meshes, with the proxies next to `CenteredRoot`. The
app's package has `Example` > `Model` > `Armature` and the meshes, plus `Assets`, `Context menu` and `Toggle logic`
(`Toggles` and `Proxies` since task 147, below).

The open questions are marked **to check**. The first step of task 038 answers them with a reference made by
Resonite itself (see "reference" below).

## what new puppy has that Example lacks
Component names are short; in the package they are `[FrooxEngine]FrooxEngine.<Name>`. The avatar components are
`FrooxEngine.CommonAvatar.<Name>`, and VRIK is `FrooxEngine.FinalIK.<Name>`.

### avatar root (on the item's root slot)
| Component | Fields that matter | App can derive |
| --- | --- | --- |
| `ObjectRoot` | none | yes |
| `Grabbable` | `Scalable` false, `ReparentOnRelease`, `PreserveUserSpace` true, the rest defaults | yes (defaults) |
| `AvatarRoot` (twice: one with `Scale` 0.61 and `_originalParent`, one with 1 / null) | `Scale` | yes, 1. **To check**: why there are two (probably one from equipping, one from the creator) |
| `AvatarGroup` | `OriginalParent` (null) | yes |
| `AvatarUserPositioner` | `PositionNode` / `RotationNode` `Feet`, `RotationReference` the Head Proxy's `Target`, `PreserveUp`, `OnManualEquipOnly` true | yes |
| `Rig` | `Bones`: every bone slot | yes (every bone) |
| `BipedRig` | `Bones`: dictionary `BodyNode` -> bone slot (Hips, Spine, Chest, Neck, Head, LeftEye/RightEye, shoulders, arms, hands, every finger phalanx, legs, feet, toes), `ForwardAxis` (the model's forward, here (0, 0.16, -0.99)) | yes: the humanoid mapping (`unity::meta::humanoid`) gives every bone. Unity bone names map onto `BodyNode` names (`LeftUpperArm`, `LeftIndexFinger_Proximal`, ...): **to check** the exact enum names |
| `VRIK` | `Solver.BoneReferences`: root (the `CenteredRoot` slot), pelvis, spine, chest, neck, head, shoulders, upper arms, forearms, hands, thighs, calves, feet, toes. The rest is solver state (`_initiated`, IK positions, axes) and `_drives` | the references yes; the solver state is computed by Resonite when VRIK starts. **To check**: whether a VRIK with `_initiated` false and only the references set starts on equip |
| `VRIKAvatar` | `IK` the VRIK, `AvatarHeight` (2.40, model height x scale), `HeightCompensation` 0.95, `Gaits` (two walk cycles, defaults), `FeetCalibrated` / `PelvisCalibrated`, foot float offsets (run-time) | height yes (head height from the bones); the rest defaults |
| `LocomotionAnimationFeetMetrics` | `FeetSeparation` (0.31) | yes (foot bone distance) |
| `LocomotionAnimationHandMetrics` | `ShoulderSeparation`, `ShoulderHeight`, `ShoulderOffset`, `ArmLength`, `HandOffset` 0.1 | yes (from the bones) |
| `SimpleAvatarProtection` | `User` (the owner), `ReassignUserOnPackageImport` true | yes. With the reassign flag, whoever imports the package becomes the owner, so the app writes no user. Also on every mesh slot (below). User setting: on / off (default on) |
| `MeshRendererMaterialRelay` | `Renderers`: every mesh renderer | yes |
| `FresnelMaterial` | the away material (`FarColor` 0.1 grey, `NearColor` black) | yes (fixed values) |
| `DynamicVariableSpace` | `SpaceName` `Avatar` | yes. new puppy's toggles use it (see toggles below) |

`CenteredRoot` (a slot between the root and the model) has a disabled `CapsuleCollider` (height 3.2, radius 0.81)
around the whole avatar. **To check**: whether the creator adds it.

### proxies (children of the root)
One slot per body node with `AvatarPoseNode` (`Node` = `Head`, `Hips`, `Chest`, `LeftHand`, `RightHand`,
`LeftLowerArm`, `RightLowerArm`, `LeftFoot`, `RightFoot`, `LeftLowerLeg`, `RightLowerLeg`) and a child `Target`. The
`Target` offset places the tracked point relative to the bone: Head `Target` (0, -0.154, -0.161) sits between the
eyes, the Hips proxy at the hips bone with its `Target` on it (0, 0, 0; the creator's humanoid package), the feet
(0, 0, 0.091). The `_objectSlot` / `_source` / `_position` /
`_rotation` fields are filled when the avatar is equipped. The hand proxies also have `AvatarObjectComponentProxy`
(`Target` = the hand bone).
- the app can derive: the proxy slots at the bones' rest positions, and the Head `Target` at the view position
  (`rules::avatar_setup`, the same point the VRChat view position uses). **To check**: how the creator places
  each `Target` (head: the headset's position in the creator; hands: the controllers' position)
- **Head Proxy** also holds the voice: `AudioOutput` (`AudioTypeGroup` Voice), `AvatarAudioOutputManager`
  (whisper / normal / shout / broadcast configs, defaults), `VolumeMeter`, `VisemeAnalyzer` (`PreferredAnalyzer`
  `OVRLipSync`, `Smoothing` 0.7), three `AvatarVoiceSourceAssigner` (they point the output, meter and analyser at the
  user's voice on equip), `AvatarVoiceRangeVisualizer` with a `Voice Range Visual` child (MeshRenderer,
  `PBS_IntersectMetallic`), and `AvatarUserReferenceAssigner` (`References`: every `SimpleAwayIndicator.User`). All
  of these are fixed setup with default values: the app can write them without user input
- `Tag Haptics` (`TagHapticPointMapper`, no points)

**Where the app puts them** (task 147; config/resonite.md, asset slots): the 11 proxies under `Proxies`, or the slot
picked on the Assets page: the root, `Systems` or a path below them, so the slot in between is at identity and every
proxy keeps the numbers it had on the root. Never a bone: the IK moves the bones from the proxies' targets. `Tag Haptics`
and everything that holds references (`VRIK`, `VRIKAvatar`, `Rig`, `AvatarUserPositioner`) stay on the root. The wiki
counts any slot under the avatar root with an `AvatarPoseNode`, "most often" a direct child
(wiki.resonite.com/Avatar, 2026-12-22). **Not checked in Resonite yet** (doc/testing/resonite.md, asset slots)

### bones
- **hands** (on `Hand.L` / `Hand.R`): `HandPoser` (`Side`; per finger and phalanx the bone, `OriginalRotation` and
  `CoordinateCompensation`; `HandForward`, `HandUp`, `HandRight`), `AvatarHandDataAssigner` (`TargetReference` the
  poser's `PoseSource`, the index tip's `TipTouchSource` and `VibrationDeviceRelay`, `Chirality`),
  `LocomotionAnimationColliderBlock`, a `Collider` child (`BoxCollider`), `Facet Anchor Top` / `Bottom` children
  (`AvatarFacetAnchor`, also on the forearms), and anchors for the user's tools: `Tool Anchor`, `GrabArea Anchor`
  and `Toolshelf Anchor` (`AvatarToolAnchor`, `AnchorPoint` Tool / GrabArea / Toolshelf).
    - the anchors' contents (`Tooltip Root` with laser, `Grabber`, `Shelf`: `InteractionLaser`, `Grabber`,
      `ItemShelf` and their meshes) look like the user's own tools moved in on equip, not part of the item.
      **To check**
    - index finger tip (`Left Index Distal.end`): `TipTouchSource`, `AvatarUserReferenceAssigner`,
      `VibrationDeviceRelay`. The model needs a tip bone. When the model has none, the app adds one: a slot past the
      last phalanx, along its direction
    - the app can derive: the finger bones from the humanoid mapping (fingers by number, Unity's three phalanges;
      thumb metacarpal = the thumb's first bone), the rest rotations, and the hand axes from the bone directions. The
      compensations follow from those. **To check**: the formula, by comparing with the reference
- **head** (`Head`): `SphereCollider` (radius 0.12, offset up and back), `AvatarUserViewHeadOverride` with two
  `RenderTransformOverride`s (`Context` UserView). One shifts the head slightly for the user's own view, the other
  scales the head bone to 0 for the user's own view on the meshes it lists. That hides the head in first person.
  (Built as one override, enabled on its own, not driven by the head override, see "first person in VR" below.)
  The app can derive the override. Which meshes it lists needs a rule (meshes weighted to the head bone) or a user
  setting
- **eyes**: an `Eye Manager` slot under the head at the eyes (`EyeManager` with blink and saccade timings,
  `LookTargetOffset`, `EyeSeparation` 0.065; `AvatarEyeDataSourceAssigner`; `AvatarUserReferenceAssigner`),
  `EyeRotationDriver` (per eye a pivot slot `Left Eye Pivot` / `Right Eye Pivot` added under the head, at the eye,
  with `Up` / `ForwardDirection` and the eye bone under it), and `EyeLinearDriver` (per eye `OpenCloseTarget` = a
  blend shape weight of the face mesh, `ClosedState` 1). The app can derive: the eye bones (humanoid), the pivots
  (rest position of the eye bones, forward = the model's forward), the blink keys (config eyelids: `blinkLeft` /
  `blinkRight`, else `blink` for both)
- **colliders**: a `CapsuleCollider` per hips, chest, upper and lower arm, upper and lower leg and foot (`Offset`
  half the bone length along it, `Height` the bone length, `Radius` a share of it), the hips and upper arms with
  `LocomotionAnimationBodyCollider` (`IgnoreForLeftHand` / `IgnoreForRightHand` on the arm's own side). The app can
  derive these from the bone lengths. **To check**: the radius ratios (new puppy: hips 0.5, chest 0.5, upper arm
  0.15, lower arm 0.15, upper leg 0.15, lower leg 0.15, foot 0.25 of the bone length)
- **haptics**: `TorsoHapticPointMapper` (hips to neck), `ArmHapticPointMapper` per upper arm (upper arm, forearm,
  hand), `LegHapticPointMapper` per upper leg (thigh, calf, foot), `HeadHapticPointMapper` (`HeadSize`,
  `HeadCenter`), each on its own child slot. The app can derive these from the bones; the sizes are defaults

### meshes
- every mesh slot: `SimpleAvatarProtection` and `SimpleAwayIndicator` (`AwayMaterial` the root's `FresnelMaterial`,
  `Renderer` the mesh). The app can derive both
- the face mesh (`Body`): `DirectVisemeDriver` (`Source` the Head Proxy's `VisemeAnalyzer`; one field per viseme
  `Silence PP FF TH DD kk CH SS nn RR aa E ih oh ou` + `Laugh`, each the `BlendShapeWeights` element of the key).
  The app can derive these: config visemes (the same 15 VRChat visemes; the names line up, VRChat's `sil` is
  `Silence`, `I` is `ih`, `O` is `oh`, `U` is `ou`)
- `AvatarExpressionDriver` (`ExpressionDrivers`: a list of `{Target, Expression, EstimateIfNotTracked, Min, Max}`,
  the expressions being Resonite's face tracking names such as `SmileLeft`, `JawOpen`, `TongueOut`,
  `LipRaiseUpperLeft`, `NoseWrinkle`, ...; new puppy has 30 or so). The app can derive these when the shape keys are
  named after a face tracking standard (ARKit, Unified Expressions). That needs a name rule and a new shape key
  purpose; the user picks or edits the expression in the UI
- a `MeshCollider` (`Type` NoCollision) on one mesh: not needed

### toggles (context menu)
These are not part of the avatar setup, but they differ in how they are built:
- each toggle state is a `DynamicValueVariable<bool>` (`Avatar/<name>`) in the root's `Avatar` space, not a
  `ValueField<bool>`. The drivers in `toggle_logic` read it through `DynamicValueVariableDriver<bool>`, so other
  items (and ProtoFlux) can read or set the states. mapping.md already names this as the alternative
- the item label shows the state as text (`StringConcatenationDriver` + `BooleanValueDriver<string>` +
  `ValueCopy<string>`); the app shows it as colour (023)
- a `DynamicReferenceVariable<Slot>` on the menu root, the user's own `Multitool` item and a `Settings` submenu
  (Hide Snoot in VR / Desktop): the user's own additions, not for the app

## what needs a new user setting
Nothing is required: every part above has a default the app can derive. Settings worth offering (task 040; built,
fields in doc/config/resonite.md, Resonite avatar setup, UI in doc/ui/resonite_pages.md, task 040):
- avatar protection on / off (default on)
- which meshes stay whole on the wearer's head in first person, a box per mesh, off by default (task 158). The rule
  for the others: a mesh whose skin has the head bone or a bone below it is listed in the head's
  `RenderTransformOverride`. Scaling the head bone to nothing only hides the vertices weighted to it, so listing a
  whole body mesh hides just its head. There is no "always hide": being listed does nothing else. The renderer
  (`Renderite.Unity.dll`, read 2026-12-22) only sets Unity's `forceMatrixRecalculationPerRender` on a listed mesh,
  so that it follows the head bone's override in that view; without head weights it looks the same listed or not
- the blink keys (the config eyelids, also editable on Resonite's Avatar page). Eye look is no choice (task 141): it
  is always set up when the eye bones map
- face tracking: which shape key drives which expression (the `expression` shape key purpose, default from names,
  picked in Shape keys' Resonite column)
- avatar height / scale: none. The model's height at scale 1 is what Resonite uses; the user scales in Resonite
- the head view point: the view position (`rules::avatar_setup`) already decides it; the user can move it in
  Resonite

## reference
Like the package format (021), the setup must follow what Resonite writes. Task 038 starts by making a reference:
1. drop the app's package (one with a mapped humanoid) in Resonite, run the Avatar Creator on it with default
   settings, then export the result as a `.resonitepackage` by hand without equipping it
2. read the saved item through ResoniteLink (read only) and put both (the exported package, a dump) next to the 021
   reference (`crates/core/tests/fixtures/`)
3. compare with the worn new puppy: what is run-time state (filled on equip) and what is saved

That answers every **to check** above. The reference is in `crates/core/tests/fixtures/resonite/avatar/`
(`humanoid.glb`, the importer's `humanoid-import.resonitepackage`, the creator's `humanoid-creator.resonitepackage`,
the user id replaced); `crates/core/tests/resonite_avatar.rs` compares the written package with it.

## what Resonite needs saved (live tests of task 038, Resonite 2026.11.26.1331, 2026-11-30)
The package must be saved the way the Avatar Creator saves it. Resonite does not finish a half set-up avatar on
load or on equip:
- **type versions**: every component type is written with the creator's version (`TypeVersions`; `VRIKAvatar` 25,
  `BipedRig` 2, `Grabbable` 2, ..., and VRIK's nested `IKSolverVR+Spine` 1). Without them Resonite runs every upgrade
  since version 0 on load: for `VRIKAvatar` those set the avatar up a second time (a second set of proxies, a second
  head override) and removed the `Model` subtree
- **`VRIKAvatar`'s links**: the pose node and the `Target` of every proxy, the default knee targets (`KneeTarget`
  under the foot targets), the VRIK solver fields it drives (head / pelvis / chest / hand / elbow / foot / knee
  targets, the weights, the foot and locomotion offsets), the simplified collider (`Model`'s disabled capsule) and
  the body colliders it switches (`_rigCollidersEnabledStates`: head sphere, hips, chest, per arm upper / lower /
  hand box, per leg upper / lower / foot). Left empty, `VRIKAvatar.OnStart` fails on load, Resonite disables it and
  the worn avatar keeps its rest pose
- **VRIK started**: `_initiated` and `componentInitiated` true, with the solver state VRIK's start-up computes from
  the rest pose (root space): head target and height, the spine's relative rotations and forward axes, per arm the
  wrist-to-palm and palm-to-thumb axes (the hand's local axis nearest the direction), the chest axes, the forearm
  twist axis (towards the hand) and its cross axis in the upper arm's and hand's frames (FinalIK's twist relaxer),
  per leg the calf bend normal, and the footsteps at the leg's last bone (the toes when mapped: their rotation and
  ground height). A VRIK saved un-started is not started on equip: the avatar follows the user but stays in its
  rest pose. The targets `VRIKAvatar` drives every frame (pelvis, chest goal, hands, feet) only need to be sane;
  the creator saves them in world space
- **VRIK's per-bone lists keep a place for every reference**: `defaultLocalPositions` / `defaultLocalRotations`
  (21: pelvis .. rightToes) and `_drives` (22: the root first) are indexed by the bone's place among FinalIK's
  references, so a missing bone (most often the toes) gets an empty entry (zero / identity / null references).
  Written without it, every later bone took the rest pose of the one after it once Resonite reset the pose: on a
  model without toe bones (Dergal, 2026-12-01) the right thigh got the calf's pose and pointed up into the body,
  and the calf the foot's
- **`HandPoser` compensation**: per phalanx, the bone's rest rotation seen from the poser's finger frame (`frame^-1 * bone`, root space). The frame has Z along the finger (to the next bone; the last bone keeps the one before's direction) and Y the back of the hand; for the thumb X is the back of the right hand / the palm side of the left one (Y = Z x X). Checked against the creator's humanoid (every phalanx within 0.1 degrees) and, the way round, live: read as `bone^-1 * frame` (with a thumb frame fitted to it) the humanoid matched too, because its finger compensations are half turns (their own inverse), but Dergal's are 120 degree turns and its worn fingers were turned by twice that at the knuckles (2026-12-01). The test turns the humanoid's finger bones 120 degrees to keep this apart
- **foot targets**: VRIK gives the leg's last bone the foot target's rotation. With toes, the target uses the
  creator's frame (forward, up being up: how toes rest); without toes the last bone is the foot, and the target keeps
  the foot's own rest rotation (root space). The toe frame on a foot turned the paws upside down (Dergal)
- **knee targets**: the `KneeTarget` under each foot target sits up and in front of the foot in root space (the
  creator's offset in its forward / up frame), whatever the target's rotation. Placed in the foot's own rest frame
  (no toes) it lay below the floor, and with full-body tracking the knees flipped backwards as soon as a foot turned
  (Cryoniz Keyrin, 2026-12-07)
- set on load, not saved: `VRIKAvatar` is off while nobody wears it; `SimpleAvatarProtection.User` becomes the
  importing user (`ReassignUserOnPackageImport`)
- **first person**: the head's `RenderTransformOverride` gets `ScaleOverride` (0, 0, 0), which scales the head bone
  to nothing in the wearer's own view (`Context` UserView) for the meshes it lists. The creator leaves it unset; the
  head then stays in front of the camera (on the test humanoid the eye point is inside the glasses, double-sided
  like most Blender materials, and the wearer sees nothing)
- **first person in VR** (task 048): the `RenderTransformOverride` is written enabled and nothing drives its
  `Enabled`. The creator writes it disabled with the `AvatarUserViewHeadOverride`'s `_overrideEnabled` driving it,
  and that component (read from the installed `FrooxEngine.dll`) sets it to `!IsUserPresentInVR` while the local
  user wears the avatar, false otherwise. So the creator's override is a desktop helper only: on desktop it moves
  the head to the unfiltered head pose in the wearer's view (`_posOverride` / `_rotOverride`); in VR it is off, and
  the scale override with it, so the head showed in VR (user report, fixed by unlinking `_overrideEnabled` by hand).
  Always enabled is safe for the other users: `RenderContextOverride.IsRenderable` is false for a `UserView`
  override that is not under the local user, so it only renders for the wearer (an avatar lying in the world is
  under nobody). The `AvatarUserViewHeadOverride` stays: it still drives the position and rotation overrides and
  registers with the `UserPoseController` as in the creator's setup (the listed meshes are scaled to nothing
  wherever it puts them); only `_overrideEnabled` is left empty. Not a second override just for hiding: two
  `RenderTransformOverride`s on the same bone and renderers would compete
- test in a fresh world: in the world of the first tries (broken drops, several test avatars) the worn avatar's left
  hand stayed put and its legs did not step, also with the creator's own package; in a new world the same package
  (`Avipack Avatar Test 4`) tracks both hands and walks

## the face (task 039)
What the package gets for voice, lip sync, eyes and face tracking, compared with the creator's reference
(`crates/core/tests/resonite_avatar.rs`, `face_matches_the_creators`; code `resonite::avatar::face`):
- **voice** (on the Head Proxy, the creator's order and values): `AvatarVoiceSourceAssigner` (-> `AudioOutput.Source`),
  `AvatarAudioOutputManager`, `AudioOutput`, `AvatarVoiceRangeVisualizer`, `VisemeAnalyzer`, a second
  `AvatarVoiceSourceAssigner` (-> `VisemeAnalyzer.Source`), then the `AvatarUserReferenceAssigner`, which also
  assigns the visual's away indicator. The creator writes no `VolumeMeter` (new puppy's was the user's addition).
  The `Voice Range Visual` child is inactive (the visualizer shows it) with `MeshRenderer`, `PBS_IntersectMetallic`
  and `SimpleAwayIndicator`; the visualizer drives the slot's `Scale` and the material's `EmissiveColor`. The
  creator keeps the sphere (`SphereMesh`) and a ring texture (`StaticTexture2D`, a 512² grey PNG from Resonite's
  own assets, the material's `EmissiveMap`) with the package's assets; the app puts the `SphereMesh` on the visual's
  slot and writes no texture (`EmissiveMap` null: the range shows as a plain tint), so no Resonite asset is copied
  into the package
- **lip sync**: a `DirectVisemeDriver` per mesh with viseme keys (normally the face mesh), between its
  `SimpleAvatarProtection` and `SimpleAwayIndicator`, `Source` the Head Proxy's `VisemeAnalyzer`, each viseme field
  the `BlendShapeWeights` element of the config's key (`sil` -> `Silence`, `I` -> `ih`, `O` -> `oh`, `U` -> `ou`, the
  rest by code). `Laugh` stays null (VRChat has no laugh viseme)
- **eyes**: `Eye Manager` under the head (before `Head Haptics`) at the Head Proxy's pose, scale 1 (the creator's
  1.13 is the headset's scale during set-up): `EyeManager` (`EyeReference` its own slot, the creator's timings and
  `EyeSeparation` 0.065), `AvatarEyeDataSourceAssigner` (-> `EyeDataSource`), `AvatarUserReferenceAssigner`
  (-> `SimulatingUser`), `EyeRotationDriver` and `EyeLinearDriver`. Written when the rig maps an eye bone or the
  config has a blink key
    - `EyeRotationDriver`: per mapped eye bone a pivot (`Left Eye Pivot` / `Right Eye Pivot`) under the head at the
      eye, the eye bone moved under it keeping its rest pose. The driver turns the **pivot** (`Rotation` is the
      pivot's), from `ForwardDirection` / `Up`, the Head Proxy's axes in the head's frame. The app's pivot rests
      turned like the head (local rotation identity); the creator's pivots were saved turned by the look of the
      moment (driven), so their rotation is no rest value
    - `EyeLinearDriver`: the config's eyelids. `blinkLeft` and `blinkRight` both set: one entry per eye (`Left`,
      `Right`); else `blink`: one `Combined` entry (the creator's); else whichever side there is. `ClosedState` 1.
      Lower lids are not used
- **face tracking**: per mesh with `expression` keys (doc/config/toggles.md) an `AvatarExpressionDriver` after the away
  indicator, one `ExpressionDrivers` entry per key: `Target` the key's weight, `Expression` Resonite's name. The
  creator's reference has none (its model has no face tracking keys), so members and values come from the Resonite
  wiki (Component:AvatarExpressionDriver, 2026-05; the `AvatarExpression` names from its table, which is longer than
  the Type:AvatarExpression page) and are guesses: `DataSource` null (like `DirectVisemeDriver.MouthTrackingSource`,
  which the creator also leaves null), `StrengthMultiplier` 1, no volume or silence source, per entry
  `EstimateIfNotTracked` false (without face tracking hardware the keys stay at 0; the visemes move the mouth),
  `Min` 0, `Max` 1, `VolumeSupressionStrength` 0. **To check** in Resonite with face tracking: that the driver
  picks up the wearer's mouth tracking with `DataSource` null; if not, find the assigner the creator would add
- keys a toggle or slider drives are left out of every face driver (one driver per value). In a variant, a key on a
  removed mesh acts on the clones shown in its place (`AvatarConfig::acted_on`), like toggles
- **not verified in Resonite yet** (task 039 ran where Resonite was not installed): the mouth following the voice,
  blinking, the eyes looking at other users, face tracking. The writer's components and links are checked against
  the creator's reference; the in-Resonite check (doc/testing/resonite.md) needs, as expected differences, the
  driven values that move at run time (the eye pivots' rotation, the driven blend shape weights, the visual's scale
  and colour)

## avatar standard (task 087)
The community's avatar standard (https://wiki.resonite.com/Avatar_standard, read 2026-12-17; a proposal page, no
version, nothing marked required) names the avatar's parts as dynamic variables `Avatar/<name>`, so systems and
tools find them on any avatar that follows it. The package gets the parts the app knows without user input; code
`resonite::standard`, settings in doc/config/resonite.md, UI in doc/ui/resonite_pages.md (task 087):
- **space**: a `DynamicVariableSpace` `SpaceName` `Avatar`, `OnlyDirectBinding` false, on the root, after the avatar
  setup's components (the wiki's tip to put it first only shortens look-ups). Every variable names it
  (`Avatar/...`), as the standard asks
- **Avatar**: `Root` (`DynamicReferenceVariable<Slot>` on the root, the root), `Name` (`DynamicField<string>` on the
  root, its `Name` member), `Systems` (a `Systems` slot under the root and a `Slot` variable on it: the standard
  installs systems by moving them under `Avatar/Systems`)
- **Materials**: `Material.<material>` (`DynamicReferenceVariable<IAssetProvider<Material>>`) on the material's own
  slot under `Assets/Materials`, or the slot picked for materials (one slot per material, which the package had already; a submesh without material:
  `Material.Default`). Every renderer's material slot gets a `DynamicReferenceVariableDriver<IAssetProvider<Material>>`
  on the mesh slot, `Target` the `Materials` element, `VariableName` the material's variable and `DefaultTarget`
  the material itself (so a slot keeps its material if the variable goes away). Changing a material variable (or
  overriding it from a system with `OverrideOnLink`) changes every slot that uses the material. Not driven: a slot a
  toggle or cycler swaps (its `AssetMultiplexer` drives it; one driver per value), and a slot whose variable is
  switched off. Known cost: `SimpleAwayIndicator` swaps the materials to the away material by writing the slots,
  which a driven slot doesn't take, so an away wearer keeps their look (the standard's `Material.<name>.Away` is the
  intended fix; not written yet). **To check** in Resonite
- **Meshes**: `Renderer.<mesh>` (`DynamicReferenceVariable<SkinnedMeshRenderer>`) on the mesh slot. The standard's
  `Renderers` slot (every renderer under one slot that `Avatar/Visible` switches) is not written: the meshes would
  have to leave `Model`
- **Bones**: `Bone.<bone>` (`Slot`) on each bone slot; **Body parts**: `BodyNode.<node>` (`Slot`, Resonite's
  `BodyNode` names as `BipedRig` uses them, `resonite::avatar::body_node`) on each mapped humanoid bone (non-thumb
  metacarpals are not listed)
- **Menu**: `Menu` (`Slot`) on the `Context menu` slot, when the package has one
- **names**: the standard's rule for bone names for every name: letters, digits, space, `-`, `.`, `_` stay, any
  other character becomes `_`. Two parts that clean to the same name get `_2`, `_3`, ... (they would share one
  variable). The names are fixed (task 093: the point of the standard); the user switches each off, per context or
  alone, and picks per context the new slot its variables are added to (task 157: always a new slot; `Variables`
  under the root unless changed, shared by boxes naming it). A variable component works anywhere inside
  the space, so where it sits changes nothing for the systems reading it
- **where the variables go** (task 127, the slot picker; config/resonite.md, ui/resonite_pages.md): always a new slot,
  a slot picker's slot, path and colour (`custom::placement_slot`, `path_slot`). Each slot of the path is looked up
  among the children by its name without rich text tags (`config::plain_name`) and made when missing, so pickers
  naming the same path share it; the slot the path ends in gets the colour as `<color=#rrggbb>Name</color>` when it
  is made here (the slots along the way plain names; a slot that is there already keeps its name). A new slot with
  an empty path is not written: the box's variables are "not written" (`Reason::NoSlotName`), a custom space with
  such a placement `Problem::NoSlotName`. When the picked slot is not in the package (a mesh that is Off, a bone)
  the variables go on the parts they point at
- **not written by task 087** (need Resonite to fill them on equip, user input, or are proposals): `User`,
  `HasUser`, `Voice`, `EyeData`, `MouthData`, `IsAway`, `Base`, `Visible`, `Renderer.<mesh>.Enabled`,
  `Blendshape.<name>`, `Proxy.*`, `Anchor.*`, `VisemeAnalyzer.*`, colours, fonts, the booper. Task 088 writes most
  of them (the standard page, below)
- switched off (`AvatarStandard::off`, or every context off) the package is the same as before task 087
  (`the_avatar_standard_switched_off_leaves_the_package_as_before`). The creator comparisons in
  `tests/resonite_avatar.rs` run with it off; `every_reference_resolves` runs with it on

## custom spaces beside the standard (design, 2026-12-18; built in task 089)
Worn systems can need parts the standard doesn't name (attachment points, settings). Decided:
- **a separate space**: such variables live in their own `DynamicVariableSpace` on the avatar root, beside `Avatar`,
  not as unprefixed or tagged names inside `Avatar/`. Rule: `Avatar/...` is always the standard, a custom space's
  names are always its own. It cannot collide with the standard however that grows, one switch leaves the whole
  space out, and a name the standard later adopts moves into `Avatar/`. Accepted cost: a system reads from two
  spaces. The app has no default custom space: a project starts with none, and the user adds one by name (custom
  spaces below)
- **systems are worn, not built in**: a system is parented under the avatar as a whole, like a bracelet, so the
  avatar's spaces reach it. It does not move its own parts into the avatar's hierarchy: parts follow the avatar
  through `VirtualParent.OverrideParent` driven from a slot variable. How a system adds its menu without moving it
  into the avatar is still open
- **toggles and draw calls** (the user's rule): every extra mesh is a draw call, so a part that can be on together
  with others is hidden with a blendshape on a shared mesh; a separate mesh switched off only pays when it is never
  on together with the others

## the standard page and custom spaces (design, 2026-12-18; the page built in task 088, custom spaces in 089)
Decided with the user: the Avatar Standards tab shows **every** variable the standard names, not only the ones the
package writes. A variable is either set up already or shows the field that sets it up. The variable list is the
wiki's of 2026-12-18 (oldid 124267); the main sections (user-assigned, armature, other) are the standard, the rest
are proposals.
- **set up already, no input** (the app knows them; each can still be switched off as in task 087):
  `Root`, `Name`, `Systems`, `Menu`, `Material.<n>`, `Renderer.<mesh>`, `Bone.<n>`, `BodyNode.<n>`, and the ones the
  avatar setup (tasks 038/039) already has the target for: `Proxy.<node>` (the proxies), `Anchor.<point>.<side>`
  (the tool anchors), `SimplifiedColliderEnabled` / `RigCollidersEnabled` (`VRIKAvatar`), `VisemeAnalyzer`,
  `VisemeAnalyzer.Silence`, `Volume` (the Head Proxy's `VolumeMeter`), `VisemeAnalyzer.Strength` (1)
- **switched on or off, nothing to fill** (need components Resonite fills on equip, or change the avatar's
  behaviour): `User` (`AvatarUserReferenceAssigner`), `HasUser` (`ReferenceEqualityDriver` on `User`), `Voice`
  (`AvatarVoiceSourceAssigner`), `EyeData`, `MouthData` (their assigners), `IsAway` (from the away indicator),
  `Renderer.<mesh>.Enabled`, `Visible` with the `Renderers` slot (moves the meshes; toggles must follow)
- **need a value from the user** (unset: the row shows the field, the variable is not written): `Base` and
  `Base.Variant` (text), `Material.<n>.Away` (a material dropdown), `Blendshape.<n>` (pick the shape keys; not
  visemes), the menu colour and icon (from the Menu tab)
- **proposals**, a closed box at the end, off by default: Booper (`Booper` slot target, `IsBooped`), `Color.*`,
  `Font*`, `MenuToggles`. `BodyNode.<n>.Bone`, `BodyNode.<n>.Hidden`, `VisemeAnalyzer.VoiceOverride` and the
  Avatar2 / spatial / user-expansion / name-list proposals are listed as "not written" with the reason
- **custom spaces** (a section of its own on the page, task 089): the user adds a space (a name, e.g.
  `AvatarExt`; none by default, a new project has no custom space; one `DynamicVariableSpace` on the root each), then variables under it: a name and what it holds.
  What a variable can hold (decided 2026-12-18, the user asked to think it through):
  - **a slot** (most of what systems need): a dropdown of the avatar's slots (root, bones, meshes, the proxies,
    `Systems`, the menu), or **a new slot** under one of them with a position and rotation (an attachment point
    such as `Attach.Wrist`: systems follow it through `VirtualParent`). A `DynamicReferenceVariable<Slot>` on the
    target slot (the standard's own pattern; it also works for a new slot)
  - **a value** a system reads: on/off, number, whole number, text, colour (`DynamicValueVariable<T>` on the root)
  - **a renderer or a material** (a mesh / material dropdown): cheap, the writer has both already
  - not offered: references a component fills on equip (user, voice: the standard's own), assets the app does not
    ingest (sounds, sprites other than the menu's)
- **type colours** (the user, 2026-12-18): the Type column and a custom variable's type use Resonite's own colours
  for the types, the ones its ProtoFlux wires show, so a Resonite user reads them at a glance. Colour is never the
  only sign: the type is always written out. Source: the wiki's `Module:ProtoFlux Type Color` (read 2026-12-18),
  which draws the wiki's node pictures and is translated from Resonite's `FrooxEngine.ProtoFlux.DatatypeColorHelper`.
  The rule (RGB 0-1, of the base type, generic arguments dropped):
  - fixed: `bool` 0.3 grey, `String` (0.639, 0.082, 0.082), `char` (0.639, 0.435, 0.082), `color` yellow (1, 1, 0),
    `colorX` orange (1, 0.5, 0), `Slot` (0.75, 1, 0.5), `User` (1, 0.5, 1), `decimal` blue (0, 0, 1)
  - numbers: black lerped to a base by `0.75 + 0.25 * rank / max rank`: signed ints green (0, 1, 0), `sbyte` 0 ..
    `long` 3; unsigned ints (0, 1, 0.5), `byte` 0 .. `ulong` 3; `float` 0 / `double` 1 of 1 on cyan (0, 1, 1), so
    `float` is (0, 0.75, 0.75), `int` (0, 0.917, 0). Vectors and matrices (`float3`, `float4x4`) take their element's
    colour; `floatQ` / `doubleQ` the same lerp on (0, 0.5, 1)
  - any other type (`IAssetProvider`, `SkinnedMeshRenderer`, `IWorldAudioDataSource`, ...): the CRC-32 (ISO-HDLC)
    of the base type name, `h` its low byte / 255, `s` lerp(0.25, 0.75, byte 2 / 255), `v` lerp(0.25, 1, byte 3 /
    255), HSV to RGB
  - the wiki brightens them by 1.5 at 60 % alpha on its dark node; the app uses the base colour as text on its dark
    theme, checked for contrast (a too dark one, `bool`, gets the muted text colour's lightness)
  - task 088: `resonite::standard::type_color` (bytes counted from the low one: `h` byte 0, `s` byte 2, `v`
    byte 3; namespaces and generics dropped, the primitives in any case, vectors / matrices by their element);
    the page lifts a colour whose HSL lightness is below the muted text's to that lightness, hue and saturation kept
    (`views/config/resonite.rs`, `type_color`)
- **no Extensions page** (decided 2026-12-18): the app does not read systems to list the variables they use; the
  user adds a system's variables to a custom space by hand (task 090 dropped)

## the standard page (task 088, built)
`resonite::standard::entries` lists every variable of the standard with a `Status` (written / off / needs a value /
not written with a `Reason`), for the writer and the page alike. Sections and contexts (each context its own switch,
doc/config/resonite.md): **filled when worn** (`User`), **armature** (`Bones`, `BodyNodes`, `Proxies`, `Anchors`,
`Colliders`), **avatar** (`Avatar`, `Materials`, `Renderers`, `Blendshapes`, `Voice`, `Menu`); the proposals
(`standard::PROPOSALS`, the wiki's Booper, MenuToggles, renderer spatial variables, user variable expansion, material
name list, colours, fonts) are listed only. The avatar setup records what the variables point at
(`Built::avatar`, `AvatarParts`: proxies by `BodyNode` name, tool anchors, the colliders' `Enabled`, the Head Proxy's
`AudioOutput` / `VisemeAnalyzer`, each `DirectVisemeDriver`'s `StrengthMultiplier`), the toggles the top menu
button's `Color` (`Built::menu_color`) and the menu's slot (`Built::menu`: a material or toggle can have its name). Without the avatar setup (no humanoid) the contexts that point at it are
"not written". What each writes (all in the `Avatar` space, `OverrideOnLink` false):
- **known, on by default**: `Proxy.<node>` (`Slot`, on the proxy: `Head`, `Hips`, `Chest`, `LeftHand`, `RightHand`,
  `LeftLowerArm` / `RightLowerArm` (the elbow proxies), `LeftFoot`, `RightFoot`, `LeftLowerLeg` / `RightLowerLeg`
  (the knee proxies)), `Anchor.<point>.<side>` (`Slot`, on each `AvatarToolAnchor`: `Tool`, `GrabArea`,
  `Toolshelf`; `Left` / `Right`), `SimplifiedColliderEnabled` and `RigCollidersEnabled` (`DynamicField<bool>` on the
  root, on the simplified capsule's `Enabled` and the head collider's: `VRIKAvatar` drives every body collider
  alike, so one stands for all; the fields are driven, so the variables read, writing them does nothing),
  `VisemeAnalyzer` (`DynamicReferenceVariable<VisemeAnalyzer>` on the Head Proxy), `VisemeAnalyzer.Silence`
  (`IField<float>`, the analyser's `Silence`), `VisemeAnalyzer.Strength` (`DynamicValueVariable<float>` 1 on the
  Head Proxy and a `DynamicValueVariableDriver<float>` per `DirectVisemeDriver` on its `StrengthMultiplier`,
  default 1), `Volume` (`IField<float>`: a `VolumeMeter` on the Head Proxy, `Source` the head's `AudioOutput`,
  `Smoothing` 0, `Power` 1, `Method` `Volume`; the variable holds its `Volume` output). **To check** in Resonite:
  the `VolumeMeter`'s members and `Method` value come from the wiki, and whether `AudioOutput` is an `IAudioSource`
  it reads
- **switched, off by default** (`AvatarStandard::on`): `User` (`DynamicReferenceVariable<User>` on the root and an
  `AvatarUserReferenceAssigner` on the root whose `References` is the variable's `Reference`), `HasUser`
  (`DynamicValueVariable<bool>` and a `ReferenceEqualityDriver<User>`: `TargetReference` the user reference,
  `Reference` null, `Target` the variable's `Value`, `Invert` true; without `User` a `ReferenceField<User>` with its
  own assigner holds the user), `Voice` / `EyeData` / `MouthData` (`IWorldAudioDataSource`,
  `IEyeDataSourceComponent`, `IMouthTrackingSourceComponent` reference variables on the root, each with its
  assigner's `TargetReference` on the variable's `Reference`), `Renderer.<mesh>.Enabled` (`DynamicField<bool>` on
  the renderer's `Enabled`), `Renderers` and `Visible`: either moves every mesh slot under a new `Model/Renderers`
  slot (identity transform; the bones and the toggles refer to the slots by ID, so skinning and toggles keep
  working), `Renderers` a `Slot` variable on it, `Visible` a `DynamicField<bool>` on its `Active`. Assigners on the
  root rather than a proxy, and the user / data source types' namespaces, are **to check** in Resonite
- **values** (written once set): `Base`, `Base.Variant` (`DynamicValueVariable<string>` on the root, trimmed;
  `Base.Variant(.<part>)` per part is not offered), `Material.<name>.Away` (`IAssetProvider<Material>` on the
  material's slot holding the picked material; nothing uses it in the package: `SimpleAwayIndicator` still swaps to
  its own away material, the variable is for systems), `Blendshape.<key>` (`DynamicField<float>` on the key's
  `BlendShapeWeights` element of every mesh that has it free; a key a toggle, slider, cycler or a purpose (viseme,
  eyelid, face tracking) moves is left alone, `standard::moved_keys`, "not written" when no mesh has it free;
  `float`, the standard's `bool` form for 0/1 keys is not offered), `Menu` `colorX` (`DynamicField<colorX>` on the
  top menu button's `ContextMenuItemSource.Color`, when `menu.top.color` is set)
- **not written**, with the reason on the page: `IsAway` (no component the app knows gives the away state to a
  field: `SimpleAwayIndicator` keeps it to itself and the wiki names no driver; it needs ProtoFlux, which the app
  doesn't write; decided 2026-12-18 while building, instead of a variable that never changes),
  `BodyNode.<node>.Bone` (the app makes no stand-in bones), `BodyNode.<node>.Hidden` (for a system that hides body
  parts), `VisemeAnalyzer.VoiceOverride` (for a voice effect system), `Menu` `IAssetProvider<Sprite>` (Resonite menu
  icons are not built yet)
- the menu's colour and icon share the menu's variable name (a dynamic variable is its name and type), so their
  config key is `Menu#colorX` / `Menu#Sprite` (`Entry::id`)
- switched off (`AvatarStandard::off`) the package is as before task 087; every context off is the same, also with
  switched variables on and values set (`the_avatar_standard_switched_off_leaves_the_package_as_before`). Tests:
  `standard.rs` (statuses, names, type colours), `tests/resonite_writer.rs`
  (`switched_and_value_variables_are_written`, `unset_values_write_nothing`), `tests/resonite_avatar.rs`
  (`the_standard_points_at_the_avatar_setup`; `every_reference_resolves` with every variable on)
- **proposals set up** (task 094): the proposals that need only a slot or a colour are written once set, like the
  standard's value variables, in their own context `Proposals` (its switch and "Add to" as the others):
  `Booper` and `MenuToggles` (`Slot`; a slot of the avatar, or a new slot: since task 127 the slot picker's path
  below a `SlotRef`, the slot it ends in at its position and rotation when made here, named by the path's last part
  (the variable's name at first; an empty path is not written, `Reason::NoSlotName`); the variable on it, as a
  custom space's new slot) and `Color.Primary` / `.Secondary` / `.Tertiary` (`DynamicValueVariable<colorX>` on the root, sRGB, alpha
  1). Unset they need a value ("not written"); a slot that is not in the package or a colour that is not
  `#rrggbb` is not written, with the reason. Still **not supported**, with the reason on the page (`Proposal::never`):
  `IsBooped` (the booper's button, a component the app doesn't make), the fonts (assets the app doesn't read), the
  user expansion (`User.UserId`, `User.Username`: components that fill them on equip), the material name list (a
  list the app doesn't make), the renderer spatial variables (per-area overrides). Tests:
  `standard.rs` (`proposals_with_a_slot_or_a_colour_are_written_once_set`), `tests/resonite_writer.rs`
  (`proposals_with_a_slot_or_a_colour_are_written`, `unset_values_write_nothing`); `every_reference_resolves` sets
  them too
- **not checked in Resonite yet** (Resonite was not installed where task 088 ran): task 092

## custom spaces (task 089, built)
Code `resonite::custom` (writer and checks), config `resonite.customSpaces` (doc/config/resonite.md), UI doc/ui/resonite_pages.md. Written
after the standard (`build_avatar`), whether the standard is on or not:
- per space a `DynamicVariableSpace` on the root (`SpaceName` the cleaned name, `OnlyDirectBinding` false), in the
  config's order, after the standard's space. Variables are `<space>/<name>`, `OverrideOnLink` false
- (task 109) the space's "Add to" picks where its variable components go, as a standard box's: a new slot under
  the root (default `Variables`, shared with the standard's boxes and other spaces naming it; made only when the
  space writes something). The space stays on the
  root, so every variable finds it; the variables still point at what they name (`custom::placement_slot`)
- **a slot**: `DynamicReferenceVariable<Slot>` pointing at the slot it names (`SlotRef`: the root, the `Systems` slot (made
  when the standard didn't make it), the context menu, a proxy of the avatar setup by `BodyNode` name, a mesh, a
  bone). **A new slot**: the slot picker's path below one of those (task 127; the variable's name at first, an
  empty path not written), the slot it ends in made at its position
  (metres) and rotation (Euler degrees X Y Z, applied Z, then X, then Y: Unity's order, `custom::euler`; that
  Resonite's inspector shows the same angles is **to check**) in the parent's space (a slot that is there already
  keeps its own), its `Slot` variable pointing at it
- **a value**: `DynamicValueVariable<T>`, `T` `bool`, `float`, `int`, `string` or `colorX` (the colour
  as `#rrggbb`, sRGB, alpha 1)
- **a renderer**: `DynamicReferenceVariable<SkinnedMeshRenderer>` pointing at the mesh's; **a material**:
  `DynamicReferenceVariable<IAssetProvider<Material>>` pointing at the material (its slot under `Assets/Materials`
  by default)
- `custom::check` gives each space and variable its cleaned name and what keeps it out (`Problem`): no name, a
  duplicate (a second space of the same cleaned name, or a second variable of the same name and type in the space:
  the first is written), a space named `Avatar` (the standard's), what it points at not in the package (a mesh that
  is Off, a bone, no menu, no avatar setup for a proxy), a colour that is not `#rrggbb`. The page shows it per row;
  the writer leaves those out
- none by default: a new project writes no custom space (`no_custom_space_by_default`); `custom_spaces_are_written`
  (`tests/resonite_avatar.rs`) checks every kind on the humanoid, and `every_reference_resolves` runs with a space
  of every kind. A worn system finding them is checked in Resonite in task 092
