# Messages drawer
Part of the UI docs ([index](../ui.md)): the messages drawer: rows, copy, filters.

## the messages drawer (task 041)
- the messages drawer at the bottom: closed, one line with the counts per kind (errors, warnings, notes) and the last
  status message (a warning or error: a refused file, a failed save); open (resizable), the list in its own scroll
  area, so a long list never grows the page. Only the rows in view are drawn; the translated rows are kept until the
  warnings or the language change, and an edit that changes no warning keeps the opened rows open
- each row (task 041) is one line (`▸`, kind, subject, the text cut off with the full text on hover, `copy` on
  the right). Clicking the row or its `▸` opens it: subject and text wrapped over as many lines as they need (`▾`
  closes it). `copy` puts the whole message on the clipboard as "Kind · Subject: text" and says "copied" until
  another row is copied. The counts in the bar are the filters: each kind (errors, warnings, notes) switches on its
  own, a filled dot while shown, a ring and a muted count while hidden; the counts always count every message. With
  every kind off the list says how many messages are hidden
- it lists `AppState::marks`' warnings, the same the setup's badges count (task 160): the live ones of the toggles and the
  texture assignment, and the last build's only while they still hold (shell.md, warnings are marked where they are
  fixed)
- the filter is **not saved** (decided 2026-12-01): every start shows all kinds again, so a
  kind switched off once can't hide a new error later. It stays while the app runs (also across projects), like the
  drawer being open
