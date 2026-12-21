# 038 resonite avatar setup: root, rig, IK, proxies, body
status: done
depends: 023, 029

## goal
Make the `.resonitepackage` a wearable avatar: dropped in and equipped, it follows the user (head, hands, feet,
walking) without the Avatar Creator. Face parts (voice, visemes, eyes, face tracking) are task 039, the settings
in the UI task 040.

## scope
- in, first: the reference. Run Resonite's Avatar Creator on the app's package, export the result by hand and
  dump it through ResoniteLink (read only). Add it as a test fixture next to 021's, and answer every **to check** of
  doc/resonite_avatar.md in that doc: which parts are saved and which are filled on equip, two `AvatarRoot`s,
  `CenteredRoot`, the proxy `Target` placement, VRIK starting without solver state, `BodyNode` names, `HandPoser`
  compensations, collider ratios
- in: per doc/resonite_avatar.md, on the package root: `ObjectRoot`, `Grabbable`, `AvatarRoot`, `AvatarGroup`,
  `AvatarUserPositioner`, `Rig`, `BipedRig`, `VRIK` + `VRIKAvatar`, locomotion metrics, `MeshRendererMaterialRelay`,
  `DynamicVariableSpace` (`Avatar`); the proxies (head, hips, chest, hands, elbows, feet, knees) with their
  `Target`s; hands (`HandPoser`, `AvatarHandDataAssigner`, index tip touch source, tool / grab area / tool shelf
  anchors, facet anchors, hand collider); head (`SphereCollider`, `AvatarUserViewHeadOverride` and hiding the head
  in first person); body colliders; haptics; `SimpleAvatarProtection` (reassigned on import) and
  `SimpleAwayIndicator` with the away material. All derived from the humanoid mapping, the bones' rest pose and
  `rules::avatar_setup`
- in: a model without a humanoid mapping gets no avatar setup (warning `warn-resonite-no-humanoid`); every variant's
  package gets the setup
- out: visemes, voice, eyes, face tracking (039); UI settings (040); toggle states as dynamic variables (a possible
  later change to 023's toggles, see doc/resonite_avatar.md, toggles)

## done when
- the reference package and its dump are fixtures, and the doc's open points are answered
- tests compare the written components and fields with the reference (as 023 does with 021's)
- in Resonite (the check workflow 029, plus by hand): the test avatar and Example equip from the package without the
  Avatar Creator, follow head and hands in VR and desktop, walk with leg animation, hide the head in first person,
  and the importing user owns the protection

## spec
- doc/resonite_avatar.md
- doc/mapping.md: avatar setup
- doc/generation/build.md: avatar setup
- doc/resonite_package.md
