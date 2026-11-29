# platform mapping
How VRChat features are converted for Resonite. These are our own rules, meant to be adjusted.
Resonite type and field names were read live through ResoniteLink (Resonite 2026.11.25.1420, ResoniteLink 0.13.1.0). The formulas are starting values: tune them by testing.
Type names below are short; in the package they are `[FrooxEngine]FrooxEngine.<Name>`.

## variants
One `.resonitepackage` for the base avatar and one per variant built for Resonite. A mesh or clone the variant removes is not in the package at
all (no slot, no MeshX data, no materials used only by it); a kept clone whose source is removed takes the source's
place (shown at start, driven by the source's toggles). Toggles that only act on removed meshes are left out of the
menu. Rules: config.md (variants).

## physbones -> resonite dynamic bones
One VRChat PhysBone (one chain root) becomes one `DynamicBoneChain` on the same root bone, with `Bones` filled in chain order (ignored bones left out). Resonite scales differ from PhysBone's 0-1 values; defaults are shown so the formulas land near them for mid values.

| PhysBone (Simplified integration) | DynamicBoneChain field (Resonite default) | Formula / note |
| --- | --- | --- |
| Pull (0-1) | Elasticity (100) | `Elasticity = Pull * 200` |
| Spring / Momentum (0-1) | Damping (5), Inertia (0.2) | `Damping = (1 - Spring) * 10`, `Inertia = Spring * 0.4` |
| Stiffness (0-1) | Stiffness (0.2) | `Stiffness = Stiffness` |
| Gravity (0-1, world down) | Gravity float3 (0,0,0), UseUserGravityDirection (true) | `Gravity = (0, -Gravity * k, 0)`, `k` to tune; `UseUserGravityDirection = false` |
| Radius | BaseBoneRadius (0.025) | `BaseBoneRadius = Radius * avatar scale` |
| Max Stretch | MaxStretchRatio (1) | `MaxStretchRatio = 1 + MaxStretch` |
| Allow Grabbing | IsGrabbable (false) | true/false |
| Allow Collision with self | CollideWithOwnBody (false) | true/false |
| Sphere collider | `DynamicBoneSphereCollider` (Radius) on the same bone, referenced in `StaticColliders` | radius scaled like Radius |
| Capsule collider | several `DynamicBoneSphereCollider` along the capsule axis | Resonite has only sphere colliders for dynamic bones; spheres spaced at about one radius |
| Plane collider | none | dropped; warning in the UI |
| Curves on Pull/Spring/Stiffness/Radius | none on the chain; per-bone `RadiusModifier` for Radius | other curves: the value at the chain start is used; warning in the UI |
| Gravity Falloff, Immobile, limits (angle, hinge, polar), posing | none | dropped; warning in the UI |

## toggles
Toggles and sliders excluded for a platform (doc/config.md, excluding toggles) are not converted: only their start state is baked in.

In Unity every toggle and slider is a VRCFury Toggle component (VRCFury builds the animator, menu and parameters, and compresses parameters, so the 256-bit limit is not our problem).

In Resonite a toggle is a menu item that flips a bool, and drivers that follow that bool. No ProtoFlux needed:
- menu: `RootContextMenuItem` (on the avatar root) -> `ContextMenuItemSource` (Label, Sprite) with `ButtonToggle` on the same slot; groups of toggles in a `ContextMenuSubmenu`
- state: `ValueField<bool>` (or `DynamicValueVariable<bool>` inside a `DynamicVariableSpace` on the avatar root, so other items can read it)
- targets, each driven from the state:
    - object on/off -> `BooleanValueDriver<bool>` on the slot's `Active`
    - shape key -> `DynamicBlendShapeDriver` (matches blendshapes **by name**, so dropped zero-delta keys don't shift anything), its value driven by `BooleanValueDriver<float>` (FalseValue 0, TrueValue 1)
    - material swap on one slot -> `AssetMultiplexer<Material>` on `Materials[i]`, or `MaterialSet` for the whole list
    - several targets from one state -> `ValueMultiDriver<T>`
- exclusive groups (one of several outfits) -> `BooleanSwitcher` (ActiveIndex)
- UV tile discard (Poiyomi) -> Resonite has no tile discard; the hidden part is hidden with its shape key or by turning off its mesh

## sliders
A VRChat radial (float parameter 0-1) becomes a Resonite cycling value: each press steps the value, and after the max it wraps back to the min.
- state: `ValueField<float>`
- menu item with `ButtonValueShift<float>` (Delta = step, Min 0, Max 1, WrapAround true), or `ButtonValueCycle<float>` with the explicit list of values
- step size per slider, set in the UI, default 0.1 over 0-1 (11 values)
- the value drives the same blendshape (through `DynamicBlendShapeDriver`) or material property as in Unity; a non-linear Unity curve goes through `ValueGradientDriver<float>`

## materials
One material per slot in both platforms. The Resonite shader is chosen by the user, per material or for all.

| Setting from Blender / Unity | XiexeToonMaterial | PBS Metallic / Specular |
| --- | --- | --- |
| single-sided | `Culling = Back` | `PBS_Metallic` / `PBS_Specular` (always single-sided) |
| double-sided (no backface culling) | `Culling = Off` | `PBS_DualSidedMetallic` / `PBS_DualSidedSpecular` (`Culling = Off`) |
| opaque | `BlendMode = Opaque` | `BlendMode = Opaque` / dual-sided: `AlphaHandling = Opaque` |
| cutout (BaseMap alpha used) | `BlendMode = Cutout`, `AlphaClip` | `BlendMode = Cutout`, `AlphaCutoff` / dual-sided: `AlphaHandling = AlphaClip`, `AlphaClip` |
| transparent | `BlendMode = Alpha` | `BlendMode = Alpha` / dual-sided: `AlphaHandling = AlphaBlend` |

Texture fields per shader:

| Map | XiexeToonMaterial | PBS_Metallic | PBS_Specular |
| --- | --- | --- | --- |
| albedo + alpha | MainTexture | AlbedoTexture | AlbedoTexture |
| normal | NormalMap | NormalMap | NormalMap |
| metallic / smoothness | MetallicGlossMap (R metallic, A smoothness) | MetallicMap | SpecularMap (RGB specular, A smoothness) |
| emission | EmissionMap (+ EmissionColor) | EmissiveMap (+ EmissiveColor) | EmissiveMap (+ EmissiveColor) |
| occlusion | OcclusionMap | OcclusionMap | OcclusionMap |
| outline mask | OutlineMask (Outline style, width, colour) | - | - |
| shadow ramp mask | ShadowRampMask | - | - |
| height | - | HeightMap (single-sided only) | HeightMap (single-sided only) |

Textures are `StaticTexture2D` providers; normal maps set `IsNormalMap = true`. The packed layouts of these files (which
channel holds what, PBS Specular's conversion from metallic) are in generation.md, texture repacking. Normal maps are
OpenGL (Y+), as in Unity.

## mesh
Per mesh slot in the package:
- `StaticMesh` (URL to the MeshX asset)
- `SkinnedMeshRenderer`: `Mesh` -> the StaticMesh, `Materials` -> the material providers in slot order, `Bones` -> the bone slots in the mesh's bone-index order, `BlendShapeWeights` (one float per blendshape, in mesh order, no names)
