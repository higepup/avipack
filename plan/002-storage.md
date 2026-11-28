# 002 storage folders and projects
status: todo
depends: 001

## goal
The app knows its config, data, cache and output folders on every OS, and can create, open and list avatar projects.

## scope
- in: `directories`-based paths from the identity, project folder per avatar (`avatar.json`, `derived.json`, `inputs.json`), input hashing, cache clearing, old-name folder migration
- out: the content of config/derived (003)

## done when
- tests cover path resolution per OS (mocked) and project create/open/list
- nothing is ever written next to an input file (test with a read-only input folder)

## spec
- doc/storage.md
- doc/distribution.md: naming (migration)
