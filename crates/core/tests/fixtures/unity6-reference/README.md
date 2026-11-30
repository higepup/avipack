# Unity 6 reference avatar (task 015)

The task 036 reference avatar built by Unity 6 instead of 2022.3, to compare what both editors write
(doc/unity_formats.md, Unity 6). Read by `tests/unity6_reference.rs`. Dev testing only.

| | Version |
| --- | --- |
| Unity | 6000.0.85f2 (Windows, batchmode), on the Unity 6 copy of the test project (upgraded from 2022.3, task 027) |
| VRChat Avatars SDK / Base SDK | 3.10.6 (VCC) |
| VRCFury | 1.1526.0 |
| Poiyomi Toon | 10.0.31 |

Made with:
```
cargo run -p avipack-core --example unity_test_package -- <out> --reference
python test/unity2022/reference_build.py --project <test project> --unity-version 6 --package <out>/avipack-reference.unitypackage
python test/unity2022/performance_check.py --unity-version 6
```

A **small** fixture (`reference_build.py` trims it for any editor but 2022.3): the generation 1 avatar
(`Gen1/AvipackReferenceGen1.prefab`, its variant, the FBX's `.meta` with the app's name table), the three materials
in full, the textures' `.meta` files and what the prefabs and materials reference in `Packages/` (as in the 2022.3
fixture). Left out: the FBX and PNG binaries (the same bytes as in `../unity2022-reference`), the generation 2
avatar, the name table copies. `reference.json` keeps the builder's FBX ids (both generations), the id rule checks,
the name table summaries, the variant removal and the minimal material; `performance.json` is the SDK's stats as in
the 2022.3 fixture. Rebuilding changes the random object ids and material GUIDs.
