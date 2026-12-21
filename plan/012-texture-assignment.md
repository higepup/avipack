# 012 texture assignment
status: done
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
- doc/generation/textures.md: image gathering
- doc/specification.md: user story (warnings)

## progress
- `avipack_core::textures::assign` (`resolve_channel_roles`, `assign`, `apply`, `name_key`, `name_score`), tests in `assign/tests.rs`; wired as the last derive step (`Step::Assigning`)
- derive now keeps Painter texture sets when loose files are also given (ingest used to replace them)
- open: Unity texture properties of Poiyomi packed maps (`_MochieMetallicMaps`, masks) are not mapped; Unity textures not among the inputs are not read from the project
