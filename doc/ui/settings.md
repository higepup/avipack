# Settings, updates, Substance Painter
Part of the UI docs ([index](../ui.md)): the Painter dialog and settings, the updater's settings and dialog.

## substance painter
- before Painter opens in a derive run: a dialog says that it opens in its own window, on a copy of the project
  (never the user's file), and closes by itself; "Open Painter and continue" or "Skip the .spp files this time"
  (app_control.md, Painter session)
- settings: "Never open Substance 3D Painter" (the `.spp` files get an info warning and are not read) and "Tell me
  before Substance 3D Painter opens"
- when Painter can't start or export, the warning says how to export the textures by hand and add the folder

## updates (task 030)
- **updates** (doc/distribution.md, updates): Settings › Updates has "Check for updates on start" and "Check now"
  (as in the settings mockup), this version, and what the last check said on its own wrapped line (a muted note when
  no updates are published for this build, the error colour for a real failure). A found release shows as
  "[ Update to x.y.z ]" in the top bar, left of Settings; it opens the update dialog (release notes, release page
  link, "Install and restart" / "Later"; progress and Cancel while it downloads). The check on start never opens the
  dialog by itself
