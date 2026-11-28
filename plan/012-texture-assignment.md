# 012 texture assignment
status: todo
depends: 005, 010, 011

## goal
Match texture sets and files to the model's materials, with a confidence the UI can show.

## scope
- in: matching by material name, texture set name, mesh name, Unity project materials (015, if present), user overrides from config, warnings for unmatched textures and materials without textures
- out: repacking (013)

## done when
- tests with name variations (case, prefixes, suffixes, numbering)
- every texture and every material ends up either matched or in a warning

## spec
- doc/generation.md: image gathering
- doc/specification.md: user story (warnings)
