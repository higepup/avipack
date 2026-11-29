# 036 unity reference files
status: done
depends: 015, 017, 028

## goal
Unity-serialized reference files for the Poiyomi material writer (018) and the prefab writer (019), and the open real-data checks of the Unity project reader (015), all made by Unity 2022.3 itself.

## scope
- in: a batchmode editor script (run on a copy of the test project through the 028 workflow) that builds a small reference avatar: a humanoid FBX with the app's `.meta`, a tail chain and blendshapes incl. visemes; Avatar Descriptor (visemes, eyelids, eye look, view position); PhysBone with a sphere and a capsule collider, non-default values and a curve; a Poiyomi Toon material with textures in several slots; a VRCFury toggle (object and blendshape) and a slider; the prefab and a prefab variant with an override and a removed GameObject (`m_RemovedGameObjects`, the variant decision of 033)
- in: the files Unity wrote as fixtures with a README (versions, script GUIDs / fileIDs, what each shows); the reader run on the result, fixes with tests on the fixtures; how Unity assigns hashed FBX file ids, or a fallback; the exact serialized formats 018 / 019 must write
- out: the writers themselves (018, 019), Unity 6 (027)

## done when
- the fixtures and their README are in the repo, small (no big binaries)
- the reader reads the reference avatar right (PhysBones, colliders, materials per slot, components, script GUIDs), checked by tests on the fixtures
- the hashed FBX file ids are explained, or the fallback is decided and checked in Unity
- the formats are documented (doc/unity_formats.md) and tasks 015 / 019 updated

## spec
- doc/app_control.md: Unity row, Unity project reader
- doc/testing/unity.md
- doc/unity_formats.md

## notes
- built with `test/unity2022/reference_build.py` + `test/unity2022/Editor/AvipackReference.cs` on the 028 project copy (`%TEMP%\avipack-unity2022\maker_test`, kept for reuse); input from `unity_test_package --reference` (`test/unity/make_humanoid.py` with `reference`). Fixtures and README: `crates/core/tests/fixtures/unity2022-reference`
- VRChat / VRCFury types can't be compiled against from `Assets/Editor` (VRCFury's assemblies are not auto-referenced): found by name, VRChat fields set through `SerializedObject`, VRCFury through its public API by reflection
- hashed FBX ids: generation 2 not derived (Meshes only); generation 1 = `xxHash64("Type:<class>-><name><n>")`, and a written name table is used there, so 019 writes generation 1 with its own table (`unity::fileid`); the reader resolves the reference avatar fully on that model. Also found: the DLL script fileID rule (MD4), the prefab stand-in rule (XOR), that `m_RemovedGameObjects` works in 2022.3, that a minimal Poiyomi `.mat` is enough
- Unity 6: not done here (027 / 015)
