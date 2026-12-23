# 168 free order in the toggles' menu
status: done
depends: 057, 069, 101

## goal
A submenu can stand anywhere among the toggles of its level (reported by the user 2026-12-23: a submenu below eleven
toggles couldn't be moved), and both packages' menus have the order the Toggles page shows.

## scope
- in: one order per level for toggles, cyclers, takeovers, sliders and submenus; drag and drop, Up / Down, paste,
  duplicate, rename and delete with it; the menu of the Unity package and the Resonite context menu; Statistics
- out: picking submenus together with entries; copying sliders

## done when
- an older project shows the order it had, and stale, repeated or missing names in the stored order heal
- a submenu is dropped before, after and between toggles, and an entry before, after and into a submenu; after an open
  submenu is after what is in it
- Up / Down move entries and submenus past each other
- a deleted submenu's contents stand where it stood
- the Unity menu (with takeovers) and the Resonite menu (over split pages) have the list's order

## spec
`doc/config/basics.md` "list order", `doc/ui/toggles.md` "one order per level" and "edited like a file tree",
`doc/mapping.md` "menus"
