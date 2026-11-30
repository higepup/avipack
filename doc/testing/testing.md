create mcp and script based workflows in a test directory for unity and resonite testing.

this can involve the importing of unitypackages and resonitepackages.

this is for dev testing, not for the user.

MCP is only used here, in dev testing. The app itself never uses MCP.

# test environment (installed by the user)
- unity 2022.3 and unity 6 test projects, each with the VRChat Avatars SDK, VRCFury and Poiyomi Toon (free) at the versions the app builds against
- unity 2022.3 and unity 6 (decided 2026-11-28: no MCP package for Unity): script based, through unity's command line (`-batchmode -projectPath <project> -importPackage <package> -executeMethod <check method> -quit -logFile <log>`), with a small editor check script that writes a JSON report (hierarchy, components, materials, missing scripts). It always runs on a copy of the test project (task 028, `test/unity2022/`), so the user's project can stay open in the editor; Unity 6 uses the same workflow and report shape (task 027, `--unity-version 6`, on its own copy that Unity 6 upgrades once)
- resonite with ResoniteLink for the resonite MCP. The port is the one Resonite shows when ResoniteLink is turned on
  and can change between sessions (51823 earlier, 37279 on 2026-11-29): ask the user, never assume it
# unity import checks
Workflow files, the report shape and how to run them: [unity.md](unity.md).
# resonite checks
Loading a package in the running Resonite, the report and how to run it: [resonite.md](resonite.md).
