# history: config
What the config docs once said and was replaced; not read by default. The current state is in
[config.md](../config.md) and its area files.

- "Reset avatar setup…" was called "Start over" ([config/targets_variants.md](../config/targets_variants.md),
  excluding toggles)
- textures, max size (task 080): Resonite used to get the full size; since task 080 it gets the file scaled down to
  the max size like Unity ([config/textures.md](../config/textures.md), size and compression)
- textures, compression (task 129): task 080 said wrongly that Resonite has no high quality choice (`BC7_LZMA`
  exists); Uncompressed is written as task 080 wrote it; task 080 crunched every Resonite texture, task 129 crunches
  only with the `crunch` option or Small. Task 080's format itself: [textures_format.md](textures_format.md)
- toggles, "I set up the toggles in Unity / Resonite myself" (task 034, `ownToggles: {unity, resonite}`): one switch per
  platform left out all its toggles and sliders. Removed for both platforms by task 137: it should never have been an
  option, whoever sets the toggles up themselves can ignore the built ones
  ([config/targets_variants.md](../config/targets_variants.md), excluding toggles)
- the toggles' list order was display only (until task 168): both packages' menus had the submenus `menu.submenus`
  lists first, then the other submenus and the items as first used in config order, whatever the Toggles page
  showed. Unity had a `ReorderMenuItem` for each listed submenu
  ([config/basics.md](../config/basics.md), list order)
