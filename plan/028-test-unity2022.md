# 028 unity 2022.3 batchmode test workflow
status: done
depends: 016

## goal
The same checks as 027 for Unity 2022.3, through the command line instead of MCP.

## scope
- in: batchmode import (`-importPackage`), an editor check script in the test project that writes the JSON report
- out: Unity 6 (027)

## done when
- one command imports a package and returns the same report shape as 027

## spec
- doc/testing/testing.md

## notes
- workflow: `test/unity2022/import_check.py` (copies the project, imports in batchmode, writes the report, checks against the package's `expected.json` and an earlier report), editor script `test/unity/Editor/AvipackCheck.cs` (shared with 027), test package `crates/core/examples/unity_test_package.rs`, opt-in test `crates/core/tests/unity2022_import.rs` (`AVIPACK_UNITY2022_PROJECT`). Report shape and usage: doc/testing/unity.md
- batchmode findings: `-importPackage` with `-executeMethod`/`-quit` imports nothing, and `AssetDatabase.ImportPackage` only queues the import, so the check script imports itself and exits once `importPackageCompleted` fired (no `-quit`)
- results (Unity 2022.3.22, real VCC project copy): 60/60 checks on the first import, 63/63 on the reimport, after the two fixes in 016 (mtimes) and 017 (rest pose); see those task files
- `Library/` is copied only once it has been quiet for 120 s (`--quiet`), else the run stops; `--no-library` copies without it (the first run then rebuilds it: 139 s instead of ~14 s). Re-run on a fresh copy taken with the editor idle: 60/60 and 63/63 again, and 60/60 with `--no-library`
