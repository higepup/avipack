# 041 messages drawer: open rows, copy, filters
status: done
depends: 037

## goal
Make the messages drawer readable and controllable: long messages can be read whole, copied, and the list filtered
by kind.

## scope
- in: a row opens (click the row or its `▸`) to show the whole text wrapped; a `copy` button on the right of each row
  copies the whole message; the per-kind counts in the drawer's bar switch errors, warnings and notes on and off
- in: the decision whether the filter is saved (it is not, doc/ui/messages.md, warnings)
- out: grouping or sorting the messages, a search field, the updater's notices (they stay out of the drawer, task 030)

## done when
- UI tests open and close a row (the chevron and the row itself), copy two rows and check the clipboard text, and
  switch each kind off and on
- the snapshot renders of the open drawer were looked at

## spec
- [ui.md, warnings](../doc/ui/messages.md#the-messages-drawer-task-041)
- [architecture.md, UI](../doc/architecture.md#ui)
