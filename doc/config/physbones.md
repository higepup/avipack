# data model: PhysBones
Part of the config docs; index: [config.md](../config.md).

## chains and colliders
- physbones: chains (root bone, ignored bones, kind, origin, PhysBone values) and named colliders the chains refer to.
  A chain's `resonitePerChild` (task 076, left out of the JSON when off) is Resonite only: the package gets one
  dynamic bone chain per child of the root instead of one on the root (doc/mapping.md, physbones); Unity ignores
  it (one PhysBone on the root as before). The editor shows it only when Resonite is a target; with Resonite off
  the flag stays in the file and changes nothing

## default system and overrides
- **default system and overrides** (task 110, decided 2026-12-19): the targets decide which system a chain and a
  collider are set up in. VRChat a target (alone or with Resonite): VRChat's PhysBone (`settings`, every field of
  the component but curves: integration, pull, spring / momentum, stiffness, gravity and falloff, immobile type and
  value, radius, own / others' hands, limit type, angles and rotation, stretch, squish, stretch motion, grabbing,
  posing, grab movement, snap to hand, several children, is animated, reset when disabled, parameter; older files
  get the component's defaults for the fields added). Only Resonite: Resonite's own values. A chain's `dynamicBone`
  (`DynamicBoneSettings`, the `DynamicBoneChain` component's fields; left out while none) replaces the values
  worked out from `settings` (doc/mapping.md): with VRChat a target it is the Resonite override, with only
  Resonite the setup itself, filled from the worked-out values on the first change (an old project converts once).
  A collider's `resoniteSpheres` (`ColliderSphere`: radius, offset; left out while none) does the same for its
  Resonite spheres. Old projects open unchanged: PhysBone values, nothing overridden. Switching an override off
  keeps its values (`dynamicBoneOff`, `resoniteSpheresOff`: true while off, left out while false; decided
  2026-12-19 so nothing is lost): they are not used (the values are worked out again) until it is switched on,
  which brings the same values back. Detect and a new root switch the override off, keeping it; a preset for both
  replaces Resonite's values only while the override is on (`PhysBoneChain::dynamic_bone_used`,
  `PhysBoneCollider::spheres_used`)

## per-bone Resonite settings
- **per-bone Resonite settings** (task 113): `dynamicBone.bones` (bone name -> `radiusModifier`, `collide`; left
  out while empty) sets single bones of the Resonite chain; a bone not listed gets its radius modifier from the
  PhysBone's Radius curve (1 without one) and collides (doc/mapping.md, physbones)

## curves
- **curves** (`settings.curves`, task 113; tangents task 116): a field's `PbCurve` has `keys` (in time order, at least
  one) and `off`. A `CurveKey` is `time`, `value` and its tangents: `left` / `right` (`linear` the default,
  `clampedAuto`, `auto`, `free`, `constant`), `inSlope` / `outSlope` (used by a `free` side) and `broken`; each left
  out while default, so curves from before task 116 read and write as they did (straight lines). Not broken, a
  smooth mode (`clampedAuto`, `auto`, `free`) is used on both sides with one slope (`inSlope`). Between two keys the
  curve is a cubic (Hermite) from the left key's out-slope and the right key's in-slope, a straight line when both
  are `linear`, a step when either is `constant`; beyond the ends the end values. Resonite takes the curve's value
  where it needs one (`PbCurve::eval`, doc/mapping.md); Unity gets the keys with their slopes (doc/unity_formats.md)

## kind and presets
- **kind and presets** (task 110): `kind` `custom` (read from `other` in older files) once a value differs from the
  type's preset: a changed value makes the kind Custom. Picking a type on a Custom chain asks which platform's
  values the preset replaces (PhysBone, Dynamic Bone, both; only the targets offered); on a chain of a type it
  replaces both (Resonite's own values only while it has them). The chain takes the type when the default
  system's values were replaced, else stays Custom. A Unity project's chain is of its name's kind only while its
  values are that preset's, else Custom
