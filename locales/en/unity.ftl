# Unity output: warnings about the model's import settings (avipack_core::unity::meta).

warn-model-no-armature = The model has no armature, so Unity gets no rig and it can't be used as an avatar.
warn-humanoid-not-mapped = The bones of { $armature } could not be matched to Unity's humanoid rig, so the model imports as a Generic rig. Rename the bones listed above or set the rig up in Unity.
warn-humanoid-missing-bone = No bone found for the humanoid bone { $bone }.
warn-humanoid-ambiguous-bone = Several bones could be the humanoid bone { $bone }: { $names }. None of them is used.
warn-humanoid-wrong-parent = The bone { $name } looks like the humanoid bone { $bone }, but it is not below { $parent }, so it is not used.
