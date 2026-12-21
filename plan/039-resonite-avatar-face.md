# 039 resonite avatar face: voice, visemes, eyes, face tracking
status: in progress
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
- doc/config/default_rules.md: default rules, shape keys
- doc/mapping.md: avatar setup

## progress
- done: the writer (`resonite::avatar::face`): the Head Proxy's voice, the voice range visual, `DirectVisemeDriver`
  per mesh with viseme keys, the `Eye Manager` with `EyeRotationDriver` (eye pivots, the eye bones under them) and
  `EyeLinearDriver` (config eyelids), `AvatarExpressionDriver` per mesh with face tracking keys; the `expression`
  shape key purpose (`config::FaceExpression`) and its default rule from ARKit / Unified Expressions names, ARKit /
  UE blink names as eyelid aliases; decisions in doc/resonite_avatar.md (the face), doc/config.md, doc/mapping.md
- done: tests against the creator's reference (`face_matches_the_creators`: components, order and every link of the
  Head Proxy, the voice range visual, the Eye Manager and the viseme driver; the pivots and eye poses), the config
  rules (`face_follows_the_config`, `no_face_keys_no_face_drivers`, `rules::tests::face_tracking_names`)
- left: the in-Resonite check (Resonite was not installed where this was built): the mouth follows the voice, the
  avatar blinks and looks at other users; `check.mjs` needs the driven values as expected differences
  (doc/testing/resonite.md). Face tracking with hardware, or at least that `AvatarExpressionDriver` loads with the
  wiki's members and finds its data source with `DataSource` null (doc/resonite_avatar.md, **to check**)
