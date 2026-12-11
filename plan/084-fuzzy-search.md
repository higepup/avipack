# 084 Fuzzy search in the search fields
status: done
depends: 025

## goal
Searching in the app's fields finds an entry when the letters typed appear in it in that order, not only as one
piece: `hatof` finds `hat_off`, `vrcaa` finds `vrc.v_aa`. Asked for by the user.

## scope
- in: the search field of long dropdowns (every dropdown with one) and the Shape keys filter
- in: words typed apart each match, in any order; case ignored; in dropdowns the best matches first
- out: typos (a letter that isn't there never matches)

## done when
- unit tests: matching and ranking (`fuzzy`)
- UI test: the Shape keys filter finds a key by letters in order and not in another order
- doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: dropdowns, shape keys
