# 027 unity 6 command-line test workflow
status: done
depends: 016, 028

## goal
Run the task 028 command-line workflow (batchmode on a copy of the test project) against Unity 6, with the same JSON report, and finish the Unity 6 halves of the checks in 015, 016 and 017. No MCP package (decided, doc/testing/testing.md).

## scope
- in: making the 028 workflow work with Unity 6 (editor path, Unity 6 serialization differences in the report), the Unity 6 checks of 015 / 016 / 017 (the 2022.3 `.meta` serialization imports unchanged; TextureImporter rewritten as version 13), and the reference avatar of 036 built in Unity 6 to compare formats
- out: Unity 2022.3 (028)

## done when
- one command imports a package into a Unity 6 copy and returns the same report shape as 028

## spec
- doc/testing/testing.md

## notes
- workflow: `python test/unity2022/import_check.py --project <proj> --unity-version 6 [--package ..] [--expected ..] [--previous ..]`, copy `<temp>/avipack-unity6/<project>` (upgraded once, reused); opt-in test `unity6_import_and_reimport` (`AVIPACK_UNITY6_PROJECT`). Details: doc/testing/unity.md (unity 6)
- compile check (6000.0.85f2): SDK 3.10.6, VRCFury 1.1526.0, Poiyomi Toon 10.0.31 compile and load (only CS0618 warnings); VRChat still says SDK projects must stay on 2022.3.22f1 (doc/app_control.md, import settings)
- results: open 2/2, import 62/62, reimport 65/65, reimport after `--sync` with a domain reload mid-import 62/62; reader checked (015)
- found and fixed: the VRChat SDK's first-run setup recompiles mid-import and the check hung; `AvipackCheck` now resumes after a domain reload
- for 036 in Unity 6: `reference_build.py` hardcodes the `avipack-unity2022` copy and `find_unity(project_version)`; use `import_check.setup(project, unity, unity_version, copy, no_library)` and `unity_args(copy, version)` (adds `-accept-apiupdate`, no Library copy across editor lines), and make `AvipackReference.Builder.Run` survive a domain reload like `AvipackCheck.Report.Run`
- not rerun after these edits: the 2022.3 workflow (its copy was in use by 036); the change keeps its command line identical (no extra flags when versions match)
