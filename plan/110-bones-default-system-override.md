# 110 Bones: a default system per target, overrides, granular PhysBones
status: done
depends: 023, 076, 081

## goal
Chains and colliders are set up in one system's own terms, picked by the targets: VRChat's PhysBone while VRChat
is a target, Resonite's Dynamic Bone with only Resonite. With both, Resonite's values are worked out from the
PhysBone or overridden per chain (and per collider where a shape can't map exactly) in a closed section opened by
its checkbox. The PhysBone section covers the component's fields; the page is renamed Bones.

## scope
- in: config `PhysBoneSettings` with every PhysBone field but curves, `PhysBoneChain.dynamicBone`,
  `PhysBoneCollider.resoniteSpheres`, `ChainKind::Custom` (reads `other`); schema
- in: the Unity writer and reader for the new PhysBone fields; the Resonite writer and the preview use a chain's or
  collider's own values; `resonite::bones::mapped`, `mapped_spheres`
- in: the Bones page: shared top box (bones left out, colliders included), the default system's box, the override
  boxes with a checkbox (`Section::check`), the "· override" note, Custom on a change, the preset question
- in: the mockup (doc/mockups `?tab=bones`)
- out: PhysBone curves; per-bone Resonite settings (radius modifiers); a Resonite override for the VRChat side (with
  VRChat a target, VRChat's PhysBone is always the default)

## done when
- core tests: mapped values follow the formulas; a chain's and a collider's own Resonite values are written (a plane
  with spheres included); the Unity writer's defaults for the new fields; a Unity project chain is Custom unless its
  values are its kind's preset
- UI test: the override opens with the worked-out values and is marked in the list; a change makes Custom; a type on
  a Custom chain asks (Cancel, Override both); a capsule's spheres can be overridden; only Resonite shows Dynamic
  Bone and converts on the first change
- doc/config.md, doc/mapping.md, doc/ui.md updated; fmt, clippy, workspace tests pass

## spec
- doc/config.md: physbones, default system and overrides; doc/mapping.md: physbones; doc/ui.md: built (task 110)
