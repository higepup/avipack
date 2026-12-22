# 146 readable hints
status: done
depends: 037

## goal
Asked for by the user (2026-12-22): the hints on hover are one line broken by the text box and hard to read. Long ones
get paragraphs and lists; what they say stays mostly the same.

## scope
- in: every text shown on hover: the ⓘ hints, hover texts of buttons, names and marks, lists built in code
- in: one helper that draws them (width, paragraphs, list items with a hanging indent, option names set apart)
- in: long hints stay inside the window, also at its smallest size
- in: the slot picker's texts as task 145 left them
- out: messages and dialogs

## done when
- no hint of more than two lines is one paragraph (i18n test)
- the longest hints are completely inside the window at 1100 x 720 and 480 x 320 (UI test)
- screen readers get the text without markup

## spec
`doc/ui/shell.md` "hints"
