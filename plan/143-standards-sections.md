# 143 Avatar Standards as nested sections with checkboxes
status: done
depends: 088, 089, 094

## goal
Asked for by the user (2026-12-22): the Avatar Standards page is one section "All" with its subsections, each
collapsible and each switched by a checkbox in its title line.

## scope
- in:
    - "All" (the master switch), in it User-Assigned (was "Filled when worn"), Armature, Avatar and Proposals, in
      those the contexts (Bones, Body parts, ...); the checkbox left of the name replaces "Write these"
    - "n variables" (those that will be written) only while a section is closed, with a warning mark when a value is
      still needed in it; opening it shows the list, "Show the list" goes
    - a section's checkbox is worked out from its contexts: on, off or mixed
    - All off greys the subsections and keeps their choices
    - custom spaces fold the same way, below All
    - `widgets::Fold` and a mixed checkbox, for reuse
- out: what is written to the package, the project file, the tables' columns and fields

## done when
- UI test: the count only when closed, a section's three states, All off keeps the choices, the keyboard opens and
  closes; `cargo test -p avipack` passes
- snapshots of the page as first opened, with Bones open, mixed, and All off look right

## spec
`doc/ui/resonite_pages.md` "Avatar Standards as nested parts", `doc/config/resonite.md` "avatar standard"
