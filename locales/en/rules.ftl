# Default rules warnings (avipack_core::rules): what the app guessed before the user edited anything.

warn-rules-no-visemes = No viseme shape keys were found, so lip sync is not set up. Pick the viseme keys in the shape key list.
warn-rules-visemes-partial = The mesh { $mesh } has { $found } of the 15 visemes. Missing: { $missing }.
warn-rules-duplicate-key = The shape key { $key } on { $mesh } has the same meaning as { $used }; { $used } is used and { $key } is left unassigned.
warn-rules-no-eye-bones = No eye bones were found, so eye look is not set up.
warn-rules-view-from-head = The view position is estimated from the head bone. Check it in the avatar setup.
warn-rules-no-view-position = The view position could not be found (no head bone). Set it in Unity.
warn-rules-physbones-from-unity = { $count } PhysBones were taken from the Unity project ({ $file }).
warn-rules-physbone-unknown-bone = A PhysBone of the Unity project sits on the bone { $bone }, which is not in the model; it is left out.
warn-rules-physbones-guessed = { $count } PhysBone chains were guessed from bone names. Check them in the PhysBone list.
warn-rules-no-physbones = No PhysBone chains were found.
