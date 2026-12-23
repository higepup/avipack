# the colliders module (task 167)
Part of the live link's docs ([index](../resonite_link.md)): what `modules::colliders` owns, how it matches, compares,
sends and takes, and how the chains' lists stay right. The shared write path, module API and matching are in
[compare_sync.md](compare_sync.md).

Resonite's dynamic bones only know spheres (`DynamicBoneSphereCollider`), so everything here is **per sphere**: a
capsule of the project is several rows (`Rod 1`, `Rod 2`, …; doc/mapping.md, dynamic bones). Only colliders a chain
uses are in the package, so only those are compared; the Bones page says "No chain uses it" for the rest. The
project's side says which component is which collider's sphere (`KeyedTree::colliders`, filled by `expected()` from
what the writer built).

## owns
| Field | Owner |
| --- | --- |
| every member of every `DynamicBoneSphereCollider` | colliders |
| `Position` / `Rotation` / `Scale` of a slot that is there only for one: no other component, no children, not a bone | colliders |
| a chain's `StaticColliders` list, `Position` / `Rotation` of the bones a chain lists | dynamic bones |
| every other collider (`SphereCollider`, `CapsuleCollider`, …: the body, grabbing, equipping) | no module: never listed, changed or removed |

A bone is a slot a `SkinnedMeshRenderer` or a chain lists, a chain's own slot, or one a project collider is on. A test
(`owns_the_colliders_and_their_slots_not_the_lists_or_the_bones`) goes through every field of a tree with chains and
colliders and finds none owned twice.

## where a sphere is
A sphere is compared by what it does: its **bone** (the nearest bone at or above its slot), the **offset** of its
centre in that bone's axes and its **radius** there. Slots between are composed (position, rotation, scale), so one the
user moved into a holder still compares. The bone's own scale and everything above it are left out: both sides have the
same bones. The units and axes are the config's own (metres, the bone's axes, as the package writes them), so nothing is
converted either way. A slot in between that is stretched unevenly makes it "not comparable": no single radius.

## matching
`Module::counterparts` (new, default none) runs at the end of `compare::align`, after the slots are matched, and
gives pairs of **components**; every module reads them through `Context::counterpart(key)`. Each on what is left:
1. by hand ("Match with…"): the link pins the two components (`Link::components`, `Module::component_pin`), not slots
2. a slot of its own the shared matcher paired (path, name, evidence: its bone, the shape, its size), with its score
3. on the same bone, the most alike first: 0.3 for the bone + 0.4 size + 0.3 nearness. Always between two that are on
   the bone itself (they have no names), from 0.6 when only one is, from 0.85 between two named slots. Exact when it is
   the same place or the same size and offset; else a guess, at most 99 %

## compare
Fields: bone, radius, offset, switched on (floats within 1e-4). `UpdateOrder` is written on add, not compared. A value
the world drives is listed as driven, not compared. A switched-off slot is a note; a Send does not switch it on.

## Send
- **in place** wherever possible: the radius (divided by the scale in between; the world's scale stays), switched on,
  and the `Position` of a slot of its own. The component keeps its id, so every list that names it stays right
- **replaced** (removed and added in the same batch) only when it is on another bone, or its offset differs and it
  sits on the bone itself or on a slot with other things. Skipped when any value of it is driven
- **added** on the bone, or on a new slot under it (`addSlot`; an empty slot of that name is used again). Skipped with
  the reason when the bone is not in the world
- another shape needs no other component type: it is more or fewer spheres, so spheres are added, and those left over
  become "only in the game"
- **only in the game** is removed only when picked itself, never by Send all; its slot goes with it (`removeSlot`)
  when it was there only for it. The guard refuses to remove a slot that still holds a component or a child, and the
  avatar's root

## the chains' lists
The two modules never call each other, and this one never writes a list. What keeps the lists right:
- a chain finds its colliders by `Context::counterpart`, so one that sits elsewhere than the package would put it (on
  its own slot instead of the bone, another order, renamed) is no difference
- after an add or a replace the chain's list lacks the collider (a reference to a removed component is expected to
  read as an empty entry, not checked live). Before Write, the confirm names each of the project's chains that needs a
  Send after it, and each chain in the game that loses it. After it, the collider's row keeps saying so until the list
  has it, and the chain itself shows "Differs in the game"; its Send writes the list
- the other way round: a chain sent before its collider leaves the collider out and says to send it first

## Take
`modules::colliders::in_game(cx)` gives the page the spheres of the project's colliders in the world, those the world
lacks and those only the world has. Radius and offset go into the collider's `resoniteSpheres` (doc/config/physbones.md):
with VRChat a target that is the Dynamic Bone collider override, so VRChat's own shape stays. Not taken: the bone, switched
off (the config has neither), driven values, an offset from another bone.

One only in the game becomes a sphere collider, on the project's chains that name it in the world too. Not possible, with
the reason: not on a bone, its bone is not in the model, switched off, driven, stretched unevenly, or the project has
the same sphere on that bone already (also one no chain uses).

## not checked live
doc/testing/resonite.md, colliders (task 167): `addSlot` / `removeSlot` inside a batch, a removed component's
references, the radius under a scaled slot.
