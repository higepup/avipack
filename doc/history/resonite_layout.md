# history: slots of the Resonite package
What the package's slot tree once was and was replaced; not read by default. The current state is in
[mapping.md](../mapping.md), toggles, and [config/resonite.md](../config/resonite.md), asset slots.

## the tree before the Assets page (tasks 022, 023, 038; replaced by task 147)
Avatars imported from a package of that time still have it; the live link compares them as before.

```text
<avatar>
  Assets/Textures, Assets/Materials     fixed places
  Model/...
  Context menu/<menu>/<item>            the button, and the item's state (`ValueField<bool / float / int>`)
  Toggle logic                          every driver of every toggle, slider, cycler and takeover, and the exclusive
                                        groups' index fields, all on this one slot
  Head Proxy, Hips Proxy, ...           the 11 proxies, right on the root
  Tag Haptics, Variables, Systems
```
