# 039 resonite avatar face: voice, visemes, eyes, face tracking
status: todo
depends: 038

## goal
The worn avatar talks, blinks and looks around: voice output and lip sync from the config's visemes, blinking from
its eyelids, eye look from the eye bones, and face tracking where the shape keys allow it.

## scope
- in: the Head Proxy's voice (`AudioOutput`, `AvatarAudioOutputManager`, `VolumeMeter`, `VisemeAnalyzer`, the voice
  source assigners, the voice range visual, `AvatarUserReferenceAssigner`); `DirectVisemeDriver` on the face mesh
  (config visemes, by blend shape name); `Eye Manager` with `EyeManager`, `EyeRotationDriver` (an eye pivot slot
  per eye bone) and `EyeLinearDriver` (blink keys from the config eyelids: per eye, else `blink` for both)
- in: face tracking: a shape key purpose for Resonite face expressions, a default rule from shape key names (ARKit /
  Unified Expressions names) and `AvatarExpressionDriver` entries for them (Resonite only, Unity has no use for it)
- out: the UI for these settings (040)

## done when
- tests compare the written components with the 038 reference
- in Resonite: the test avatar's mouth follows the voice, it blinks, its eyes look at other users; a model with
  ARKit-named keys drives them from face tracking (when hardware is at hand, else checked by the drivers' fields)

## spec
- doc/resonite_avatar.md: proxies, bones (eyes), meshes
- doc/config.md: default rules, shape keys
- doc/mapping.md: avatar setup
