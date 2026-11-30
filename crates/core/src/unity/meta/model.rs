//! ModelImporter settings of the avatar FBX.

use std::fmt::Write as _;

use super::humanoid::{HumanoidMap, map_humanoid};
use super::skeleton::{SkeletonBone, rest_pose};
use super::yaml_str;
use crate::derived::{ModelData, Severity, Warning};
use crate::model::export::ExportedArmature;
use crate::unity::Meta;
use crate::unity::model_ids::{FbxObject, FbxObjects};

/// fileID of the model prefab inside an imported FBX (`{fileID: 100100000, guid: <fbx>, type: 3}`), the source
/// of the avatar prefab (task 019).
pub const MODEL_PREFAB_FILE_ID: i64 = 100100000;
/// fileID of the Avatar that the ModelImporter creates from the model (`m_Avatar` of the Animator).
pub const MODEL_AVATAR_FILE_ID: i64 = 9000000;

/// The rig the FBX imports with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rig {
    /// No armature: no avatar.
    None,
    /// Generic avatar from the model (the rig could not be mapped to a humanoid).
    Generic,
    /// Humanoid avatar with this bone mapping.
    Humanoid(HumanoidMap),
}

/// Import settings of the avatar FBX.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelImport {
    pub rig: Rig,
    /// Scale factor on top of the file's units. The FBX is exported in metres (doc/generation.md), so 1.
    pub global_scale: f32,
    /// Mesh Read/Write enabled. The VRChat SDK refuses to build an avatar whose meshes are not readable.
    pub readable: bool,
    /// The rest pose (`humanDescription.skeleton`); a humanoid rig needs it ([`Self::with_rest_pose`]).
    pub skeleton: Vec<SkeletonBone>,
    /// `internalIDToNameTable`: every object of the model but the root with its id ([`Self::with_name_table`]).
    pub name_table: Vec<FbxObject>,
}

impl ModelImport {
    /// Settings for the exported model: humanoid if its armature maps, else generic. The warnings say why a rig
    /// is not humanoid and which optional bones were left out.
    pub fn for_model(model: &ModelData) -> (Self, Vec<Warning>) {
        let (rig, warnings) = match &model.armature {
            None => (
                Rig::None,
                vec![Warning {
                    severity: Severity::Warning,
                    code: "warn-model-no-armature".into(),
                    args: Default::default(),
                    subject: None,
                }],
            ),
            Some(armature) => match map_humanoid(armature) {
                (Some(map), w) => (Rig::Humanoid(map), w),
                (None, w) => (Rig::Generic, w),
            },
        };
        (
            Self {
                rig,
                global_scale: 1.0,
                readable: true,
                skeleton: Vec::new(),
                name_table: Vec::new(),
            },
            warnings,
        )
    }

    /// Adds the rest pose of the exported armature (the export's `exported.armature`) for the FBX named
    /// `file_stem` in the project (its file name without `.fbx`). Unity only builds a humanoid avatar from the
    /// transforms listed there, so a humanoid rig needs this; other rigs ignore it.
    pub fn with_rest_pose(mut self, file_stem: &str, armature: &ExportedArmature) -> Self {
        if matches!(self.rig, Rig::Humanoid(_)) {
            self.skeleton = rest_pose(file_stem, armature);
        }
        self
    }

    /// Lists the model's objects in the name table, with the ids the prefabs reference them by
    /// (`unity::model_ids`).
    pub fn with_name_table(mut self, objects: &FbxObjects) -> Self {
        self.name_table = objects.name_table().to_vec();
        self
    }
}

/// The `.meta` importer settings of the FBX.
///
/// - materials: not imported (`materialImportMode: 0`); the prefab sets the Poiyomi materials on the renderers
/// - blendshapes imported, blendshape normals not (`None`, smaller meshes; the visemes and toggles look the same)
/// - file units used, no axis baking, hierarchy kept; fileIDs by Unity's generation 1 rule
///   (`fileIdsGeneration: 1`, `xxHash64("Type:<class>-><name>0")`), with every object but the root in
///   `internalIDToNameTable` holding that id ([`ModelImport::with_name_table`]), so the prefabs can reference the
///   model's objects (doc/unity_formats.md, file ids)
/// - no animation, cameras or lights; rig: humanoid with the bone mapping, generic or none ([`Rig`]). A humanoid
///   rig lists the rest pose in `skeleton` ([`ModelImport::with_rest_pose`]): Unity 2022.3 fails to build the
///   avatar from an empty list
pub fn model_meta(m: &ModelImport) -> Meta {
    let (animation_type, avatar_setup) = match m.rig {
        Rig::None => (0, 0),
        Rig::Generic => (2, 1),
        Rig::Humanoid(_) => (3, 1),
    };
    let mut human = String::new();
    match &m.rig {
        Rig::Humanoid(map) if !map.is_empty() => {
            human.push('\n');
            for (bone, name) in map.iter() {
                let _ = write!(
                    human,
                    "    - boneName: {}
      humanName: {}
      limit:
        min: {{x: 0, y: 0, z: 0}}
        max: {{x: 0, y: 0, z: 0}}
        value: {{x: 0, y: 0, z: 0}}
        length: 0
        modified: 0
",
                    yaml_str(name),
                    yaml_str(&bone.unity_name()),
                );
            }
        }
        _ => human.push_str(" []\n"),
    }
    let mut skeleton = String::new();
    if m.skeleton.is_empty() || !matches!(m.rig, Rig::Humanoid(_)) {
        skeleton.push_str(" []\n");
    } else {
        skeleton.push('\n');
        for b in &m.skeleton {
            let [px, py, pz] = b.position;
            let [rx, ry, rz, rw] = b.rotation;
            let [sx, sy, sz] = b.scale;
            let parent = if b.parent.is_empty() {
                String::new()
            } else {
                yaml_str(&b.parent)
            };
            let _ = write!(
                skeleton,
                "    - name: {}
      parentName: {parent}
      position: {{x: {px}, y: {py}, z: {pz}}}
      rotation: {{x: {rx}, y: {ry}, z: {rz}, w: {rw}}}
      scale: {{x: {sx}, y: {sy}, z: {sz}}}
",
                yaml_str(&b.name),
            );
        }
    }
    let mut table = String::new();
    if m.name_table.is_empty() {
        table.push_str(" []\n");
    } else {
        table.push('\n');
        for o in &m.name_table {
            let _ = write!(
                table,
                "  - first:\n      {}: {}\n    second: {}\n",
                o.class,
                o.file_id,
                yaml_str(&o.name)
            );
        }
    }
    let readable = u8::from(m.readable);
    let scale = m.global_scale;
    Meta::Importer(format!(
        "ModelImporter:
  serializedVersion: 22200
  internalIDToNameTable:{table}  externalObjects: {{}}
  materials:
    materialImportMode: 0
    materialName: 0
    materialSearch: 1
    materialLocation: 1
  animations:
    legacyGenerateAnimations: 4
    bakeSimulation: 0
    resampleCurves: 1
    optimizeGameObjects: 0
    removeConstantScaleCurves: 0
    motionNodeName: {e}
    rigImportErrors: {e}
    rigImportWarnings: {e}
    animationImportErrors: {e}
    animationImportWarnings: {e}
    animationRetargetingWarnings: {e}
    animationDoRetargetingWarnings: 0
    importAnimatedCustomProperties: 0
    importConstraints: 0
    animationCompression: 1
    animationRotationError: 0.5
    animationPositionError: 0.5
    animationScaleError: 0.5
    animationWrapMode: 0
    extraExposedTransformPaths: []
    extraUserProperties: []
    clipAnimations: []
    isReadable: {readable}
  meshes:
    lODScreenPercentages: []
    globalScale: {scale}
    meshCompression: 0
    addColliders: 0
    useSRGBMaterialColor: 1
    sortHierarchyByName: 1
    importPhysicalCameras: 0
    importVisibility: 0
    importBlendShapes: 1
    importCameras: 0
    importLights: 0
    nodeNameCollisionStrategy: 1
    fileIdsGeneration: 1
    swapUVChannels: 0
    generateSecondaryUV: 0
    useFileUnits: 1
    keepQuads: 0
    weldVertices: 1
    bakeAxisConversion: 0
    preserveHierarchy: 0
    skinWeightsMode: 0
    maxBonesPerVertex: 4
    minBoneWeight: 0.001
    optimizeBones: 1
    meshOptimizationFlags: -1
    indexFormat: 0
    secondaryUVAngleDistortion: 8
    secondaryUVAreaDistortion: 15.000001
    secondaryUVHardAngle: 88
    secondaryUVMarginMethod: 1
    secondaryUVMinLightmapResolution: 40
    secondaryUVMinObjectScale: 1
    secondaryUVPackMargin: 4
    useFileScale: 1
    strictVertexDataChecks: 0
  tangentSpace:
    normalSmoothAngle: 60
    normalImportMode: 0
    tangentImportMode: 3
    normalCalculationMode: 4
    legacyComputeAllNormalsFromSmoothingGroupsWhenMeshHasBlendShapes: 0
    blendShapeNormalImportMode: 2
    normalSmoothingSource: 0
  referencedClips: []
  importAnimation: 0
  humanDescription:
    serializedVersion: 3
    human:{human}    skeleton:{skeleton}    armTwist: 0.5
    foreArmTwist: 0.5
    upperLegTwist: 0.5
    legTwist: 0.5
    armStretch: 0.05
    legStretch: 0.05
    feetSpacing: 0
    globalScale: 1
    rootMotionBoneName: {e}
    hasTranslationDoF: 0
    hasExtraRoot: 0
    skeletonHasParents: 1
  lastHumanDescriptionAvatarSource: {{instanceID: 0}}
  autoGenerateAvatarMappingIfUnspecified: 0
  animationType: {animation_type}
  humanoidOversampling: 1
  avatarSetup: {avatar_setup}
  addHumanoidExtraRootOnlyWhenUsingAvatar: 1
  importBlendShapeDeformPercent: 1
  remapMaterialsIfMaterialImportModeIsNone: 0
  additionalBone: 0
  userData: {e}
  assetBundleName: {e}
  assetBundleVariant: {e}
",
        e = ""
    ))
}
