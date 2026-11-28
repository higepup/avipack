# Warnings from reading the Unity project folder (avipack_core::unity::project).

warn-unity-file-unreadable = { $file } in the Unity project could not be read ({ $error }). Text serialization (Unity's default) is needed.
warn-unity-dependency-missing = { $package } is not installed in the Unity project.
warn-unity-dependency-older = The Unity project has { $package } { $installed }; the package is built against { $expected }. Update it in the Unity project.
warn-unity-dependency-newer = The Unity project has { $package } { $installed }, newer than { $expected } that the package is built against.
warn-unity-dependency-version-unknown = The installed version of { $package } could not be read; the package is built against { $expected }.
warn-unity-avatar-not-found = No avatar named { $avatar } was found in the Unity project; its PhysBones and materials are not taken over.
warn-unity-bone-unresolved = A PhysBone component in { $file } is on a bone whose name could not be read; it is left out.
warn-unity-material-missing = A material used by the avatar (GUID { $guid }) is not in the Unity project.
warn-unity-material-not-poiyomi = Material { $material } uses the shader { $shader }, not Poiyomi; its texture slots are only partly taken over.
