# 056 menu tree in the outputs: top menu name, icon, colour, submenus
status: done
depends: 019, 023

## goal
The user can rename the top menu of the toggles, give it an icon and a colour, and build a hierarchy of submenus
with their own icon, colour and order. The config (`AvatarConfig.menu`: `top` = label / icon / colour, `submenus` =
path / icon / colour) came with the editor work (057's UI); this task makes both writers use it.

## scope
- in: `avipack_core::menu` (shared paths, top label, submenu order, icons read as PNG, warnings
  `warn-menu-icon-unreadable` / `warn-menu-color-invalid`, `paths_in_use` for the UI's submenu list)
- in: Resonite: the top item's label and colour, the submenus' colours and order; icons left out with
  `warn-resonite-menu-icon` (no sprite type in the reference package)
- in: Unity: a top menu look puts every toggle in a submenu of the top menu's name; icons through VRCFury `SetIcon`
  with the image as a texture in the package; colours as a rich text rename (`MoveMenuItem`); listed submenus
  ordered with `ReorderMenuItem`
- out: the UI (the editor for the menu); Resonite icons (need a reference item with a `SpriteProvider`); icons or
  colours on single toggles; checking the VRCFury features in Unity / VRChat

## done when
- a toggle's `menu` path nests submenus on both platforms (tests on both writers)
- Resonite: the top item has the top label (else the avatar's name) and colour, submenus their colour, listed
  submenus come first in their order, unused ones build nothing (`the_menu_takes_its_look_from_the_config`)
- Unity: the toggles' names carry the top menu, `SetIcon` / `MoveMenuItem` / `ReorderMenuItem` components with the
  right paths, the icon a texture with its `.meta`; a variant drops the features of menus it no longer uses
  (`the_top_menu_and_submenus_get_their_look`, `menu_icons_are_textures_in_the_package`)
- warnings for an unreadable icon and an invalid colour, translated
- the existing generate tests pass

## spec
- [config.md](../doc/config.md), menu
- [mapping.md](../doc/mapping.md), menus
- [unity_formats.md](../doc/unity_formats.md), VRCFury menu features
- [resonite_package.md](../doc/resonite_package.md), writer components
