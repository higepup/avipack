# 052 a "Read files" button wherever reading is asked for
status: done
depends: 049, 050

## goal
A message that asks the user to read the files (again) has the button that does it next to it, so they don't have
to go to the Inputs tab.

## scope
- in: the 3D previews' placeholders (material preview: no preview, no faces for the texture; placement preview: no
  preview, a model not read yet), the Build tab ("The inputs changed…", "Read the files first."), the pages that
  show nothing before the first read (Avatar setup, Validation, Build), the drawer's rows whose warning says to read
  the inputs again
- out: tooltips that mention it (a tooltip can't hold a button); the Inputs tab's own button stays

## done when
- a UI test finds and clicks the button in each of these places and the inputs are read

## spec
- doc/ui.md: built (task 052)
