# Warnings from reading the Unity project folder (avipack_core::unity::project).

warn-unity-file-unreadable = { $file } in the Unity project could not be read ({ $error }). Text serialization (Unity's default) is needed.
warn-unity-dependency-missing = { $package } is not installed in the Unity project.
warn-unity-dependency-older = The Unity project has { $package } { $installed }; the package is built against { $expected }. Update it in the Unity project.
warn-unity-dependency-newer = The Unity project has { $package } { $installed }, newer than { $expected } that the package is built against.
warn-unity-dependency-version-unknown = The installed version of { $package } could not be read; the package is built against { $expected }.
warn-unity-avatar-not-found = No avatar named { $avatar } was found in the Unity project; its PhysBones and materials are not taken over.
warn-unity-bone-unresolved = A PhysBone component in { $file } is on a bone whose name could not be read; it is left out.
warn-unity-model-hashed-ids = Unity gave the objects in { $model } ids that don't contain their names, so PhysBones and materials set on its bones and meshes in the Unity project can't be taken over.
warn-unity-material-missing = A material used by the avatar (GUID { $guid }) is not in the Unity project.
warn-unity-material-not-poiyomi = Material { $material } uses the shader { $shader }, not Poiyomi; its texture slots are only partly taken over.

# Unity output: warnings about the model's import settings (avipack_core::unity::meta).

warn-model-no-armature = The model has no armature, so Unity gets no rig and it can't be used as an avatar.
warn-humanoid-not-mapped = The bones of { $armature } could not be matched to Unity's humanoid rig, so the model imports as a Generic rig. Rename the bones listed above or set the rig up in Unity.
warn-humanoid-missing-bone = No bone found for the humanoid bone { $bone }.
warn-humanoid-ambiguous-bone = Several bones could be the humanoid bone { $bone }: { $names }. None of them is used.
warn-humanoid-wrong-parent = The bone { $name } looks like the humanoid bone { $bone }, but it is not below { $parent }, so it is not used.
warn-humanoid-hand-not-posed = Resonite can't pose the hand { $hand } from your fingers: it needs a thumb and at least three fingers, each of two bones or more. Fingers found (first bone): { $fingers }.
warn-unity-material-discard-shared = The material { $material } is used by { $meshes }, which hide different parts with UV tile discard; its tile settings follow the first one. Give each mesh its own material.

# Unity output: the prefabs (avipack_core::unity::prefab).

warn-unity-toggle-empty = The toggle { $toggle } acts on nothing that is in the avatar, so it is left out of the VRChat menu.
warn-unity-physbone-bone-missing = The bone { $bone } is not in the model; the PhysBone or collider on it is left out.

# Unity output: the Quest (Android) variants (avipack_core::unity::quest).

warn-unity-quest-transparency = The material { $material } is see-through on PC; VRChat's mobile shader is opaque, so it is solid on Quest.
warn-unity-quest-maps-dropped = VRChat's mobile shader has no place for these maps of { $material }, so they are left out on Quest: { $maps }.
warn-unity-quest-uv-discard = The Quest variant { $variant } can't hide parts with UV tile discard (Poiyomi only); the shape keys still move.
