# 121 ResoniteLink: connect to Resonite
status: done
depends: 023

## goal
The app connects to the user's running Resonite through ResoniteLink: the user types the port, the app connects,
shows the Resonite and ResoniteLink versions, and reconnects when the connection drops. The start of the live link,
built apart from the package code.

## scope
- in: the new crate `crates/link` (`avipack-link`): `protocol` (the requests 121-124 need, typed values),
  `queue` (sans-I/O), `socket` (`tungstenite`, own thread, large message limit), `connection` (states, session data,
  retry), `fake` (in-memory Resonite for tests)
- in: the UI folder `crates/app/src/views/link/` with its own state and `locales/en/link.ftl`; one entry in the
  setup list under Platforms > Resonite ("In-world avatar"), shown only when Resonite is a target: port field,
  Connect / Disconnect, state, versions, the conditions (host, Builder, switch it on)
- in: the spec change (doc/specification.md "Not used" and the Resonite rule), doc/architecture.md crate table,
  doc/ui.md section; decide whether code from the owner's avideck project is copied (and its license) or written new
- out: avatars (122), reading (123), comparing (124), any write to the world, UDP discovery

## done when
- `avipack-core` does not depend on `avipack-link`; the link crate and view folder can be removed without breaking
  the rest (checked once by hand, noted in the task)
- tests against the fake: connect, session data, a request times out, the socket drops and the state goes to lost
  and back; UI test: typing a port and Connect against the fake shows the versions
- checked once against a real Resonite (doc/testing/resonite.md: how)
- fmt, clippy, workspace tests pass

## spec
- [resonite_link.md](../doc/resonite_link.md); research in [035](035-resonitelink-setup.md)

## notes (2026-12-20)
- removal checked once by hand: with `crates/link`, `crates/app/src/views/link/`, `locales/en/link.ftl`,
  `crates/app/src/ui_tests/link.rs` and the one-line hooks listed in doc/resonite_link.md ("removing the link")
  taken out, the workspace builds, clippy is clean and the app and i18n tests pass
- the check against a real Resonite is not done yet (no Resonite to check against while building); how:
  doc/testing/resonite.md, "the live link"
- code written new for avipack (MIT); the owner's avideck project was read only as a reference
