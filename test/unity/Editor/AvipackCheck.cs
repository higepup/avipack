// Dev testing only (doc/testing/unity.md): writes the import check report of the assets under one folder.
// Copied into the test project's Assets/AvipackCheck/Editor by the workflows; never part of a package the app writes.
//
//   Unity -batchmode -projectPath <copy> -executeMethod AvipackCheck.Report.Run [-avipackPackage <pkg>]
//         -avipackReport <report.json> [-avipackRoot Assets/Avipack] -logFile <log>      (no -quit: Run exits)
//
// The package is imported here (AssetDatabase.ImportPackage, not interactive) rather than with Unity's
// -importPackage: in 2022.3.22 -importPackage together with -executeMethod and -quit imported nothing. Unity 2022.3
// and Unity 6 alike (doc/testing/unity.md).
//
// From the editor: AvipackCheck.Report.Write("Assets/Avipack", "<report.json>").
// Report shape: doc/testing/unity.md (report). Only reads the assets, except a temporary prefab variant of each
// model under Assets/AvipackCheck/Temp (deleted again) to see the fileID a prefab gets for the model.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace AvipackCheck
{
    public static class Report
    {
        public const int FormatVersion = 1;
        const string TempFolder = "Assets/AvipackCheck/Temp";

        // Run's import in progress (package path) and when it started, kept over domain reloads.
        const string RunKey = "AvipackCheck.runImport";
        const string StartKey = "AvipackCheck.runImportStarted";
        const double ImportTimeout = 1200;

        /// Entry point for -executeMethod. Imports the package (if given), writes the report and exits the editor:
        /// 0 when the report was written, 1 otherwise. The import finishes on the editor loop after this returns,
        /// so the command line must not have -quit. A domain reload during the import (the VRChat SDK's first-run
        /// setup changes the define symbols, which recompiles the scripts) drops every callback, so the import is
        /// remembered in SessionState and ResumeAfterReload waits for it again.
        public static void Run()
        {
            var package = Arg("-avipackPackage", null);
            if (package == null) { Finish(); return; }
            try
            {
                SessionState.SetString(RunKey, package);
                Import(package, Continue, ImportTimeout);
            }
            catch (Exception e)
            {
                SessionState.EraseString(RunKey);
                Debug.LogError("AvipackCheck failed: " + e);
                EditorApplication.Exit(1);
            }
        }

        static string Arg(string name, string fallback)
        {
            var args = Environment.GetCommandLineArgs();
            var i = Array.IndexOf(args, name);
            return i >= 0 && i + 1 < args.Length ? args[i + 1] : fallback;
        }

        static void Continue(string error)
        {
            SessionState.EraseString(RunKey);
            if (error == null) Finish();
            else { Debug.LogError("AvipackCheck: package import failed: " + error); EditorApplication.Exit(1); }
        }

        static void Finish()
        {
            try
            {
                var output = Arg("-avipackReport", null);
                if (output == null) throw new ArgumentException("-avipackReport <path> is missing");
                Write(Arg("-avipackRoot", "Assets/Avipack"), output);
                EditorApplication.Exit(0);
            }
            catch (Exception e)
            {
                Debug.LogError("AvipackCheck failed: " + e);
                EditorApplication.Exit(1);
            }
        }

        /// Called after every domain reload (Resume): when Run's import was going on, waits for it again. Unity's
        /// completion event may have fired before the reload, so the import also counts as done once the package's
        /// files are in the project with its GUIDs and contents and the editor has been idle for a while.
        internal static void ResumeAfterReload()
        {
            var package = SessionState.GetString(RunKey, "");
            if (package == "") return;
            Debug.Log("AvipackCheck: scripts reloaded during the package import, waiting for it again");
            Wait(package, Continue, ImportTimeout, SessionState.GetFloat(StartKey, 0), true);
        }

        /// Imports a package without the import dialog. `done` gets null when the import completed, else the error.
        /// AssetDatabase.ImportPackage only queues the import (also when not interactive), so this returns at once.
        public static void Import(string package, Action<string> done, double timeoutSeconds = 1200)
        {
            if (!File.Exists(package)) throw new FileNotFoundException("no package", package);
            SessionState.SetFloat(StartKey, (float)EditorApplication.timeSinceStartup);
            Wait(package, done, timeoutSeconds, EditorApplication.timeSinceStartup, false);
            Debug.Log("AvipackCheck: importing package " + package);
            AssetDatabase.ImportPackage(package, false);
        }

        static void Wait(string package, Action<string> done, double timeoutSeconds, double started, bool checkFiles)
        {
            var finished = false;
            var byFiles = false;
            string error = null;
            double idleSince = -1, lastCheck = -1;
            AssetDatabase.ImportPackageCallback ok = null;
            AssetDatabase.ImportPackageFailedCallback failed = null;
            EditorApplication.CallbackFunction poll = null;
            ok = name => finished = true;
            failed = (name, message) => { finished = true; error = message ?? "failed"; };
            poll = () =>
            {
                var now = EditorApplication.timeSinceStartup;
                if (!finished && checkFiles)
                {
                    if (EditorApplication.isCompiling || EditorApplication.isUpdating) idleSince = -1;
                    else if (idleSince < 0) idleSince = now;
                    else if (now - idleSince > 2 && now - lastCheck > 1)
                    {
                        lastCheck = now;
                        finished = byFiles = PackageInProject(package);
                    }
                }
                if (!finished && now - started < timeoutSeconds) return;
                if (!finished) error = "timed out after " + timeoutSeconds + " s";
                AssetDatabase.importPackageCompleted -= ok;
                AssetDatabase.importPackageFailed -= failed;
                EditorApplication.update -= poll;
                if (error == null) AssetDatabase.Refresh(ImportAssetOptions.ForceSynchronousImport);
                Debug.Log("AvipackCheck: package import " + (error != null ? "failed: " + error
                    : byFiles ? "completed (its files are in the project)" : "completed"));
                done(error);
            };
            AssetDatabase.importPackageCompleted += ok;
            AssetDatabase.importPackageFailed += failed;
            EditorApplication.update += poll;
        }

        /// Every asset of the package is in the project at its path, with its GUID and the package's bytes, and
        /// every folder exists.
        static bool PackageInProject(string package)
        {
            foreach (var e in Package.Read(package))
            {
                if (AssetDatabase.AssetPathToGUID(e.Path) != e.Guid) return false;
                if (e.Asset == null) { if (!AssetDatabase.IsValidFolder(e.Path)) return false; continue; }
                var full = Path.GetFullPath(e.Path);
                if (!File.Exists(full) || !File.ReadAllBytes(full).SequenceEqual(e.Asset)) return false;
            }
            return true;
        }

        /// Writes the report of everything under `root` to `output`.
        public static void Write(string root, string output)
        {
            var messages = new List<object>();
            Application.LogCallback onLog = (text, trace, type) =>
            {
                if (type != LogType.Log)
                    messages.Add(Obj("type", type.ToString(), "message", text));
            };
            Application.logMessageReceived += onLog;
            Dictionary<string, object> report;
            try
            {
                AssetDatabase.Refresh(ImportAssetOptions.ForceSynchronousImport);
                report = Build(root);
            }
            finally
            {
                Application.logMessageReceived -= onLog;
            }
            report["checkLog"] = messages;
            report["dependencies"] = Dependencies();
            if (Arg("-avipackBuild", null) != null) report["builds"] = Builds(root);
            var dir = Path.GetDirectoryName(Path.GetFullPath(output));
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            File.WriteAllText(output, Json.Write(report), new UTF8Encoding(false));
        }

        static Dictionary<string, object> Build(string root)
        {
            var assets = new List<object>();
            var models = new List<object>();
            var textures = new List<object>();
            var materials = new List<object>();
            var prefabs = new List<object>();
            var texts = new List<object>();
            var missing = 0;
            var paths = AssetDatabase.IsValidFolder(root)
                ? AssetDatabase.FindAssets("", new[] { root }).Select(AssetDatabase.GUIDToAssetPath)
                    .Append(root).Distinct().OrderBy(p => p, StringComparer.Ordinal).ToList()
                : new List<string>();
            foreach (var path in paths)
            {
                var guid = AssetDatabase.AssetPathToGUID(path);
                var folder = AssetDatabase.IsValidFolder(path);
                var importer = AssetImporter.GetAtPath(path);
                var type = AssetDatabase.GetMainAssetTypeAtPath(path);
                assets.Add(Obj(
                    "path", path, "guid", guid, "folder", folder,
                    "type", type?.Name, "importer", importer?.GetType().Name,
                    "md5", folder ? null : Md5(path)));
                if (folder) continue;
                if (importer is ModelImporter mi) models.Add(Model(path, guid, mi));
                else if (importer is TextureImporter ti) textures.Add(Texture(path, guid, ti));
                if (type == typeof(Material)) materials.Add(MaterialInfo(path, guid));
                else if (type == typeof(TextAsset))
                    texts.Add(Obj("path", path, "guid", guid, "text", AssetDatabase.LoadAssetAtPath<TextAsset>(path).text));
                else if (path.EndsWith(".prefab", StringComparison.OrdinalIgnoreCase))
                {
                    var go = AssetDatabase.LoadAssetAtPath<GameObject>(path);
                    var count = go == null ? 0 : CountMissing(go);
                    missing += count;
                    var source = go == null ? null : PrefabUtility.GetCorrespondingObjectFromSource(go);
                    prefabs.Add(Obj("path", path, "guid", guid, "missingScripts", count,
                        "assetType", go == null ? null : PrefabUtility.GetPrefabAssetType(go).ToString(),
                        "source", source == null ? null : AssetDatabase.GetAssetPath(source),
                        "hierarchy", go == null ? null : Hierarchy(go)));
                }
            }
            return Obj(
                "formatVersion", FormatVersion,
                "unityVersion", Application.unityVersion,
                "buildTarget", EditorUserBuildSettings.activeBuildTarget.ToString(),
                "root", root,
                "assets", assets,
                "duplicates", Duplicates(paths),
                "models", models,
                "textures", textures,
                "materials", materials,
                "prefabs", prefabs,
                "textAssets", texts,
                "missingScripts", missing);
        }

        // --- models ---

        static Dictionary<string, object> Model(string path, string guid, ModelImporter mi)
        {
            var subAssets = new List<object>();
            Avatar avatar = null;
            var meshes = new List<object>();
            foreach (var o in AssetDatabase.LoadAllAssetsAtPath(path))
            {
                if (o == null) continue;
                AssetDatabase.TryGetGUIDAndLocalFileIdentifier(o, out string _, out long id);
                subAssets.Add(Obj("name", o.name, "type", o.GetType().Name, "fileId", id));
                if (o is Avatar a) avatar = a;
                if (o is Mesh m)
                {
                    var keys = new List<object>();
                    for (var i = 0; i < m.blendShapeCount; i++) keys.Add(m.GetBlendShapeName(i));
                    meshes.Add(Obj("name", m.name, "vertices", m.vertexCount, "subMeshes", m.subMeshCount,
                        "triangles", m.triangles.Length / 3, "blendShapes", keys,
                        "bounds", Vec(m.bounds.size)));
                }
            }
            var hd = mi.humanDescription;
            var human = (hd.human ?? new HumanBone[0])
                .Select(h => (object)Obj("human", h.humanName, "bone", h.boneName)).ToList();
            Dictionary<string, object> avatarInfo = null;
            if (avatar != null)
            {
                AssetDatabase.TryGetGUIDAndLocalFileIdentifier(avatar, out string _, out long aid);
                avatarInfo = Obj("name", avatar.name, "fileId", aid, "isValid", avatar.isValid,
                    "isHuman", avatar.isHuman,
                    "human", (avatar.humanDescription.human ?? new HumanBone[0])
                        .Select(h => (object)Obj("human", h.humanName, "bone", h.boneName)).ToList(),
                    "skeletonBones", avatar.humanDescription.skeleton?.Length ?? 0);
            }
            var root = AssetDatabase.LoadAssetAtPath<GameObject>(path);
            if (avatarInfo != null && avatar.isHuman && avatar.isValid && root != null)
                avatarInfo["restPose"] = RestPose(root, avatar);
            long rootId = 0;
            if (root != null) AssetDatabase.TryGetGUIDAndLocalFileIdentifier(root, out string _, out rootId);
            return Obj(
                "path", path, "guid", guid,
                "importer", Obj(
                    "animationType", mi.animationType.ToString(),
                    "avatarSetup", mi.avatarSetup.ToString(),
                    "humanBones", human.Count,
                    "skeletonBones", hd.skeleton?.Length ?? 0,
                    "importBlendShapes", mi.importBlendShapes,
                    "importBlendShapeNormals", mi.importBlendShapeNormals.ToString(),
                    "materialImportMode", mi.materialImportMode.ToString(),
                    "globalScale", mi.globalScale,
                    "useFileScale", mi.useFileScale,
                    "fileScale", mi.fileScale,
                    "useFileUnits", mi.useFileUnits,
                    "bakeAxisConversion", mi.bakeAxisConversion,
                    "isReadable", mi.isReadable,
                    "importAnimation", mi.importAnimation,
                    "importCameras", mi.importCameras,
                    "importLights", mi.importLights),
                "human", human,
                "skeleton", (hd.skeleton ?? new SkeletonBone[0]).Select(b => (object)Obj(
                    "name", b.name, "position", Vec(b.position),
                    "rotation", new List<object> { b.rotation.x, b.rotation.y, b.rotation.z, b.rotation.w },
                    "scale", Vec(b.scale))).ToList(),
                "avatar", avatarInfo,
                "rootFileId", rootId,
                "prefabFileId", PrefabSourceFileId(root, guid),
                "subAssets", subAssets,
                "meshes", meshes,
                "hierarchy", root == null ? null : Hierarchy(root));
        }

        /// The human pose (muscles) of the model in its own rest pose. With the rest pose as the avatar's skeleton
        /// this is the pose a T-posed model is supposed to read as; a wrong skeleton shows up as other muscles.
        static Dictionary<string, object> RestPose(GameObject model, Avatar avatar)
        {
            var go = UnityEngine.Object.Instantiate(model);
            try
            {
                var handler = new HumanPoseHandler(avatar, go.transform);
                var pose = new HumanPose();
                handler.GetHumanPose(ref pose);
                var muscles = new SortedDictionary<string, object>(StringComparer.Ordinal);
                for (var i = 0; i < pose.muscles.Length; i++)
                    muscles[HumanTrait.MuscleName[i]] = Math.Round(pose.muscles[i], 3);
                handler.Dispose();
                return Obj("bodyPosition", Vec(pose.bodyPosition),
                    "bodyRotation", new List<object> { pose.bodyRotation.x, pose.bodyRotation.y, pose.bodyRotation.z, pose.bodyRotation.w },
                    "muscles", muscles);
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(go);
            }
        }

        /// The fileID a prefab variant of the model uses for it (`m_SourcePrefab`), from a temporary variant.
        static object PrefabSourceFileId(GameObject model, string guid)
        {
            if (model == null) return null;
            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            var instance = (GameObject)PrefabUtility.InstantiatePrefab(model, scene);
            Directory.CreateDirectory(TempFolder);
            AssetDatabase.Refresh();
            var variant = TempFolder + "/" + guid + ".prefab";
            try
            {
                PrefabUtility.SaveAsPrefabAsset(instance, variant);
                var text = File.ReadAllText(variant);
                var m = Regex.Match(text, @"m_SourcePrefab: \{fileID: (-?\d+), guid: " + guid);
                return m.Success ? (object)long.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture) : null;
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(instance);
                AssetDatabase.DeleteAsset(TempFolder);
            }
        }

        // --- textures ---

        static Dictionary<string, object> Texture(string path, string guid, TextureImporter ti)
        {
            var tex = AssetDatabase.LoadAssetAtPath<Texture2D>(path);
            var p = ti.GetDefaultPlatformTextureSettings();
            var android = ti.GetPlatformTextureSettings("Android");
            var standalone = ti.GetPlatformTextureSettings("Standalone");
            return Obj(
                "path", path, "guid", guid,
                "importer", Obj(
                    "textureType", ti.textureType.ToString(),
                    "sRGB", ti.sRGBTexture,
                    "maxTextureSize", ti.maxTextureSize,
                    "mipmapEnabled", ti.mipmapEnabled,
                    "streamingMipmaps", ti.streamingMipmaps,
                    "alphaSource", ti.alphaSource.ToString(),
                    "alphaIsTransparency", ti.alphaIsTransparency,
                    "isReadable", ti.isReadable,
                    "textureCompression", ti.textureCompression.ToString(),
                    "crunchedCompression", ti.crunchedCompression,
                    "compressionQuality", ti.compressionQuality,
                    "wrapMode", ti.wrapMode.ToString(),
                    "filterMode", ti.filterMode.ToString(),
                    "npotScale", ti.npotScale.ToString(),
                    "defaultPlatform", Obj("maxTextureSize", p.maxTextureSize, "format", p.format.ToString(),
                        "textureCompression", p.textureCompression.ToString(), "overridden", p.overridden),
                    "android", Obj("maxTextureSize", android.maxTextureSize, "format", android.format.ToString(),
                        "overridden", android.overridden),
                    "standalone", Obj("maxTextureSize", standalone.maxTextureSize, "format", standalone.format.ToString(),
                        "crunchedCompression", standalone.crunchedCompression, "overridden", standalone.overridden)),
                "texture", tex == null ? null : Obj(
                    "width", tex.width, "height", tex.height, "format", tex.format.ToString(),
                    "graphicsFormat", tex.graphicsFormat.ToString(), "mipmapCount", tex.mipmapCount));
        }

        // --- materials ---

        static Dictionary<string, object> MaterialInfo(string path, string guid)
        {
            var mat = AssetDatabase.LoadAssetAtPath<Material>(path);
            var texs = new SortedDictionary<string, object>(StringComparer.Ordinal);
            foreach (var name in mat.GetTexturePropertyNames())
            {
                var t = mat.GetTexture(name);
                if (t == null) continue;
                var tp = AssetDatabase.GetAssetPath(t);
                texs[name] = Obj("path", tp, "guid", AssetDatabase.AssetPathToGUID(tp));
            }
            var shader = mat.shader;
            // every float / range / int property with its value (what the material holds, or the shader's default)
            var floats = new SortedDictionary<string, object>(StringComparer.Ordinal);
            if (shader != null)
                for (var i = 0; i < shader.GetPropertyCount(); i++)
                {
                    var type = shader.GetPropertyType(i);
                    if (type != UnityEngine.Rendering.ShaderPropertyType.Float
                        && type != UnityEngine.Rendering.ShaderPropertyType.Range
                        && type != UnityEngine.Rendering.ShaderPropertyType.Int) continue;
                    var name = shader.GetPropertyName(i);
                    floats[name] = (double)mat.GetFloat(name);
                }
            return Obj("path", path, "guid", guid,
                "shader", shader == null ? null : shader.name,
                "shaderSupported", shader != null && shader.isSupported,
                "shaderMissing", shader == null || shader.name == "Hidden/InternalErrorShader",
                "renderQueue", mat.renderQueue,
                "renderType", mat.GetTag("RenderType", false),
                "keywords", mat.shaderKeywords.OrderBy(k => k, StringComparer.Ordinal).Cast<object>().ToList(),
                "textures", texs,
                "floats", floats);
        }

        // --- hierarchy ---

        static List<object> Hierarchy(GameObject root)
        {
            var list = new List<object>();
            void Walk(Transform t, string prefix)
            {
                var p = prefix == null ? t.name : prefix + "/" + t.name;
                var comps = new List<object>();
                foreach (var c in t.GetComponents<Component>())
                {
                    if (c == null) { comps.Add(Obj("type", null, "missing", true)); continue; }
                    var info = Obj("type", c.GetType().FullName, "missing", false, "fileId", FileId(c));
                    if (c is SkinnedMeshRenderer smr)
                    {
                        info["mesh"] = smr.sharedMesh == null ? null : smr.sharedMesh.name;
                        info["bones"] = smr.bones.Length;
                        info["rootBone"] = smr.rootBone == null ? null : smr.rootBone.name;
                        info["materials"] = smr.sharedMaterials.Select(m => (object)(m == null ? null : AssetDatabase.GetAssetPath(m))).ToList();
                        info["enabled"] = smr.enabled;
                        var weights = new Dictionary<string, object>();
                        if (smr.sharedMesh != null)
                            for (var i = 0; i < smr.sharedMesh.blendShapeCount; i++)
                                weights[smr.sharedMesh.GetBlendShapeName(i)] = (double)smr.GetBlendShapeWeight(i);
                        info["blendShapeWeights"] = weights;
                    }
                    else if (c is Renderer r)
                    {
                        info["materials"] = r.sharedMaterials.Select(m => (object)(m == null ? null : AssetDatabase.GetAssetPath(m))).ToList();
                        info["enabled"] = r.enabled;
                    }
                    else if (c is Animator an)
                    {
                        info["avatar"] = an.avatar == null ? null : an.avatar.name;
                        info["isHuman"] = an.avatar != null && an.avatar.isHuman;
                    }
                    else if (c is Behaviour b) info["enabled"] = b.enabled;
                    if (c is MonoBehaviour) info["properties"] = Properties(c, root.transform);
                    comps.Add(info);
                }
                list.Add(Obj("path", p, "active", t.gameObject.activeSelf,
                    "fileId", FileId(t.gameObject), "transformFileId", FileId(t),
                    "position", Vec(t.localPosition), "rotation", Vec(t.localEulerAngles),
                    "quaternion", new List<object> { t.localRotation.x, t.localRotation.y, t.localRotation.z, t.localRotation.w },
                    "scale", Vec(t.localScale),
                    "components", comps));
                foreach (Transform child in t) Walk(child, p);
            }
            Walk(root.transform, null);
            return list;
        }

        // --- avatar builds (-avipackBuild) ---

        /// Runs the upload's preprocessing on a copy of every avatar prefab under `root`: the VRChat SDK's
        /// `VRCBuildPipelineCallbacks.OnPreprocessAvatar` (what an upload and VRCFury's "Build an Editor Test Copy"
        /// run: VRCFury's build, Thry's material locking, the SDK's own callbacks), then reports what it made.
        /// Found by name, so the script compiles without the SDK. Changes assets of the copy only (VRCFury's
        /// generated controllers and menus, Thry's locked shaders).
        static List<object> Builds(string root)
        {
            var list = new List<object>();
            var callbacks = FindType("VRC.SDKBase.Editor.BuildPipeline.VRCBuildPipelineCallbacks");
            var descriptorType = FindType("VRC.SDK3.Avatars.Components.VRCAvatarDescriptor");
            var preprocess = callbacks?.GetMethod("OnPreprocessAvatar", new[] { typeof(GameObject) });
            foreach (var path in AssetDatabase.FindAssets("t:Prefab", new[] { root }).Select(AssetDatabase.GUIDToAssetPath)
                         .OrderBy(p => p, StringComparer.Ordinal))
            {
                var prefab = AssetDatabase.LoadAssetAtPath<GameObject>(path);
                if (prefab == null || descriptorType == null || prefab.GetComponent(descriptorType) == null) continue;
                if (preprocess == null) { list.Add(Obj("path", path, "ok", false, "error", "no VRCBuildPipelineCallbacks")); continue; }
                var messages = new List<object>();
                Application.LogCallback onLog = (text, trace, type) =>
                {
                    if (type == LogType.Error || type == LogType.Exception || type == LogType.Assert)
                        messages.Add(Obj("type", type.ToString(), "message", text));
                };
                var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
                var instance = (GameObject)PrefabUtility.InstantiatePrefab(prefab, scene);
                var clone = UnityEngine.Object.Instantiate(instance);
                clone.name = instance.name + "(Clone)";
                object ok;
                Application.logMessageReceived += onLog;
                try { ok = preprocess.Invoke(null, new object[] { clone }); }
                catch (Exception e) { ok = false; messages.Add(Obj("type", "Exception", "message", e.ToString())); }
                finally { Application.logMessageReceived -= onLog; }
                var entry = Obj("path", path, "ok", ok, "errors", messages);
                var desc = clone == null ? null : clone.GetComponent(descriptorType);
                if (desc != null)
                {
                    var so = new SerializedObject(desc);
                    entry["menu"] = Menu(so.FindProperty("expressionsMenu").objectReferenceValue, 0);
                    entry["parameters"] = Parameters(so.FindProperty("expressionParameters").objectReferenceValue);
                    var layers = new List<object>();
                    var bl = so.FindProperty("baseAnimationLayers");
                    for (var i = 0; i < bl.arraySize; i++)
                    {
                        var l = bl.GetArrayElementAtIndex(i);
                        var t = l.FindPropertyRelative("type");
                        var c = l.FindPropertyRelative("animatorController").objectReferenceValue as UnityEditor.Animations.AnimatorController;
                        layers.Add(Obj("type", EnumName(t), "isDefault", l.FindPropertyRelative("isDefault").boolValue,
                            "layers", c == null ? null : c.layers.Select(x => (object)x.name).ToList()));
                    }
                    entry["animationLayers"] = layers;
                    entry["renderers"] = clone.GetComponentsInChildren<Renderer>(true).Select(r => (object)Obj(
                        "path", r.name, "active", r.gameObject.activeSelf,
                        "shaders", r.sharedMaterials.Select(m => (object)(m == null || m.shader == null ? null : m.shader.name)).ToList())).ToList();
                    entry["remaining"] = clone.GetComponentsInChildren<MonoBehaviour>(true)
                        .Where(b => b != null).Select(b => b.GetType().FullName).Distinct().OrderBy(n => n).Cast<object>().ToList();
                }
                if (clone != null) UnityEngine.Object.DestroyImmediate(clone);
                list.Add(entry);
            }
            return list;
        }

        static string EnumName(SerializedProperty p) =>
            p.enumValueIndex >= 0 && p.enumValueIndex < p.enumNames.Length ? p.enumNames[p.enumValueIndex] : p.intValue.ToString();

        static object Menu(UnityEngine.Object menu, int depth)
        {
            if (menu == null || depth > 8) return null;
            var controls = new SerializedObject(menu).FindProperty("controls");
            var list = new List<object>();
            for (var i = 0; i < controls.arraySize; i++)
            {
                var c = controls.GetArrayElementAtIndex(i);
                list.Add(Obj("name", c.FindPropertyRelative("name").stringValue,
                    "type", EnumName(c.FindPropertyRelative("type")),
                    "parameter", c.FindPropertyRelative("parameter.name").stringValue,
                    "subMenu", Menu(c.FindPropertyRelative("subMenu").objectReferenceValue, depth + 1)));
            }
            return list;
        }

        static object Parameters(UnityEngine.Object parameters)
        {
            if (parameters == null) return null;
            var ps = new SerializedObject(parameters).FindProperty("parameters");
            var list = new List<object>();
            for (var i = 0; i < ps.arraySize; i++)
            {
                var p = ps.GetArrayElementAtIndex(i);
                list.Add(Obj("name", p.FindPropertyRelative("name").stringValue,
                    "valueType", p.FindPropertyRelative("valueType").intValue,
                    "saved", p.FindPropertyRelative("saved").boolValue,
                    "defaultValue", (double)p.FindPropertyRelative("defaultValue").floatValue));
            }
            return list;
        }

        static Type FindType(string fullName) =>
            AppDomain.CurrentDomain.GetAssemblies().Select(a => a.GetType(fullName)).FirstOrDefault(t => t != null);

        /// Every serialized property of a script component (managed references included): property path -> value.
        /// References to objects of the prefab are `<path below the root>|<type>`, to assets the asset path.
        static Dictionary<string, object> Properties(Component c, Transform root)
        {
            var props = new Dictionary<string, object>();
            var so = new SerializedObject(c);
            var it = so.GetIterator();
            var enter = true;
            while (it.Next(enter))
            {
                enter = true;
                var path = it.propertyPath;
                if (path == "m_Script" || path.StartsWith("m_") && !path.StartsWith("m_Name")) { enter = false; continue; }
                switch (it.propertyType)
                {
                    case SerializedPropertyType.Integer: props[path] = it.longValue; break;
                    case SerializedPropertyType.Boolean: props[path] = it.boolValue; break;
                    case SerializedPropertyType.Float: props[path] = (double)it.floatValue; break;
                    case SerializedPropertyType.String: props[path] = it.stringValue; enter = false; break;
                    case SerializedPropertyType.Enum: props[path] = it.enumValueIndex; break;
                    case SerializedPropertyType.Vector3:
                        props[path] = Vec(it.vector3Value); enter = false; break;
                    case SerializedPropertyType.ObjectReference:
                        props[path] = RefName(it.objectReferenceValue, root); enter = false; break;
                    case SerializedPropertyType.ManagedReference:
                        props[path] = it.managedReferenceFullTypename; break;
                }
            }
            return props;
        }

        static object RefName(UnityEngine.Object o, Transform root)
        {
            if (o == null) return null;
            Transform t = o is GameObject g ? g.transform : o is Component k ? k.transform : null;
            if (t == null) return AssetDatabase.GetAssetPath(o);
            var names = new List<string>();
            for (var x = t; x != null && x != root; x = x.parent) names.Insert(0, x.name);
            return string.Join("/", names) + "|" + o.GetType().Name;
        }

        /// Local fileID of an object inside its asset (0 when it is not part of an asset).
        static long FileId(UnityEngine.Object o)
        {
            AssetDatabase.TryGetGUIDAndLocalFileIdentifier(o, out string _, out long id);
            return id;
        }

        static int CountMissing(GameObject go) =>
            go.GetComponentsInChildren<Transform>(true)
                .Sum(t => GameObjectUtility.GetMonoBehavioursWithMissingScriptCount(t.gameObject));

        // --- dependencies ---

        /// Whether the VRChat SDK, VRCFury and Poiyomi loaded: their assemblies, one key type each and the Poiyomi
        /// shader. A package whose scripts don't compile has no assembly, so its type is missing here.
        static Dictionary<string, object> Dependencies()
        {
            var loaded = AppDomain.CurrentDomain.GetAssemblies();
            var prefixes = new[] { "VRC", "VRCFury", "com.vrcfury", "Thry", "Poi", "ModularShaderSystem" };
            var assemblies = loaded.Select(a => a.GetName())
                .Where(n => prefixes.Any(p => n.Name.StartsWith(p, StringComparison.Ordinal)))
                .OrderBy(n => n.Name, StringComparer.Ordinal)
                .Select(n => (object)Obj("name", n.Name, "version", n.Version.ToString())).ToList();
            var types = new SortedDictionary<string, object>(StringComparer.Ordinal);
            foreach (var name in new[] {
                "VRC.SDK3.Avatars.Components.VRCAvatarDescriptor",
                "VRC.SDK3.Dynamics.PhysBone.Components.VRCPhysBone",
                "VF.Model.VRCFury",
                "Thry.ShaderEditor" })
            {
                var t = loaded.Select(a => a.GetType(name, false)).FirstOrDefault(x => x != null);
                types[name] = t == null ? null : t.Assembly.GetName().Name;
            }
            var shaders = new SortedDictionary<string, object>(StringComparer.Ordinal);
            foreach (var name in new[] { ".poiyomi/Poiyomi Toon" })
            {
                var s = Shader.Find(name);
                shaders[name] = s == null ? null : Obj("supported", s.isSupported,
                    "hasErrors", ShaderUtil.ShaderHasError(s), "path", AssetDatabase.GetAssetPath(s));
            }
            return Obj("assemblies", assemblies, "types", types, "shaders", shaders);
        }

        // --- helpers ---

        /// Files Unity renamed because the name was taken (`Body 1.png` next to `Body.png`): a reimport that did not
        /// overwrite in place.
        static List<object> Duplicates(List<string> paths)
        {
            var set = new HashSet<string>(paths, StringComparer.OrdinalIgnoreCase);
            var dups = new List<object>();
            foreach (var p in paths)
            {
                var m = Regex.Match(p, @"^(.*) \d+(\.[^/.]+)?$");
                if (m.Success && set.Contains(m.Groups[1].Value + m.Groups[2].Value)) dups.Add(p);
            }
            return dups;
        }

        static string Md5(string path)
        {
            var full = Path.GetFullPath(path);
            if (!File.Exists(full)) return null;
            using (var md5 = MD5.Create())
                return BitConverter.ToString(md5.ComputeHash(File.ReadAllBytes(full))).Replace("-", "").ToLowerInvariant();
        }

        static List<object> Vec(Vector3 v) => new List<object> { v.x, v.y, v.z };

        static Dictionary<string, object> Obj(params object[] kv)
        {
            var d = new Dictionary<string, object>();
            for (var i = 0; i + 1 < kv.Length; i += 2) d[(string)kv[i]] = kv[i + 1];
            return d;
        }
    }

    /// Picks Run's import up again after a domain reload.
    [InitializeOnLoad]
    static class Resume
    {
        static Resume() => Report.ResumeAfterReload();
    }

    /// The entries of a .unitypackage (gzip tar: `<guid>/asset`, `asset.meta`, `pathname`).
    static class Package
    {
        public class Entry
        {
            public string Guid, Path;
            public byte[] Asset;
        }

        public static List<Entry> Read(string package)
        {
            byte[] data;
            using (var gz = new GZipStream(File.OpenRead(package), CompressionMode.Decompress))
            using (var ms = new MemoryStream())
            {
                gz.CopyTo(ms);
                data = ms.ToArray();
            }
            var entries = new Dictionary<string, Entry>();
            string longName = null;
            for (var pos = 0; pos + 512 <= data.Length;)
            {
                var name = Text(data, pos, 100);
                if (name.Length == 0) break;
                var sizeText = Text(data, pos + 124, 12).Trim();
                var size = sizeText.Length == 0 ? 0 : Convert.ToInt64(sizeText, 8);
                var type = (char)data[pos + 156];
                var prefix = Text(data, pos + 345, 155);
                var body = pos + 512;
                if (type == 'L') longName = Text(data, body, (int)size);
                else
                {
                    var full = longName ?? (prefix.Length > 0 ? prefix + "/" + name : name);
                    longName = null;
                    var parts = full.Trim('.', '/').Split('/');
                    if ((type == '0' || type == '\0') && parts.Length == 2)
                    {
                        if (!entries.TryGetValue(parts[0], out var e)) entries[parts[0]] = e = new Entry { Guid = parts[0] };
                        var bytes = new byte[size];
                        Array.Copy(data, body, bytes, 0, size);
                        if (parts[1] == "asset") e.Asset = bytes;
                        else if (parts[1] == "pathname")
                            e.Path = Encoding.UTF8.GetString(bytes).Split('\n')[0].Trim();
                    }
                }
                pos = body + (int)((size + 511) / 512 * 512);
            }
            return entries.Values.Where(e => !string.IsNullOrEmpty(e.Path)).ToList();
        }

        static string Text(byte[] data, int start, int length)
        {
            var end = start;
            while (end < start + length && end < data.Length && data[end] != 0) end++;
            return Encoding.UTF8.GetString(data, start, end - start);
        }
    }

    /// Minimal JSON writer (Unity's JsonUtility can't write dictionaries or nested lists).
    static class Json
    {
        public static string Write(object value)
        {
            var sb = new StringBuilder();
            WriteValue(sb, value, 0);
            sb.Append('\n');
            return sb.ToString();
        }

        static void WriteValue(StringBuilder sb, object v, int indent)
        {
            switch (v)
            {
                case null: sb.Append("null"); break;
                case string s: WriteString(sb, s); break;
                case bool b: sb.Append(b ? "true" : "false"); break;
                case float f: sb.Append(Num(f)); break;
                case double d: sb.Append(Num(d)); break;
                case int _: case long _: case uint _: case short _: case byte _:
                    sb.Append(Convert.ToString(v, CultureInfo.InvariantCulture)); break;
                case IDictionary dict:
                    {
                        if (dict.Count == 0) { sb.Append("{}"); break; }
                        sb.Append("{\n");
                        var first = true;
                        foreach (DictionaryEntry e in dict)
                        {
                            if (!first) sb.Append(",\n");
                            first = false;
                            sb.Append(' ', indent + 1);
                            WriteString(sb, (string)e.Key);
                            sb.Append(": ");
                            WriteValue(sb, e.Value, indent + 1);
                        }
                        sb.Append('\n').Append(' ', indent).Append('}');
                        break;
                    }
                case IEnumerable list:
                    {
                        var items = list.Cast<object>().ToList();
                        if (items.Count == 0) { sb.Append("[]"); break; }
                        var simple = items.All(i => !(i is IDictionary) && (i is string || !(i is IEnumerable)));
                        if (simple)
                        {
                            sb.Append('[');
                            for (var i = 0; i < items.Count; i++)
                            {
                                if (i > 0) sb.Append(", ");
                                WriteValue(sb, items[i], indent);
                            }
                            sb.Append(']');
                            break;
                        }
                        sb.Append("[\n");
                        for (var i = 0; i < items.Count; i++)
                        {
                            if (i > 0) sb.Append(",\n");
                            sb.Append(' ', indent + 1);
                            WriteValue(sb, items[i], indent + 1);
                        }
                        sb.Append('\n').Append(' ', indent).Append(']');
                        break;
                    }
                default: WriteString(sb, v.ToString()); break;
            }
        }

        static string Num(double d) =>
            double.IsNaN(d) || double.IsInfinity(d) ? "null" : d.ToString("R", CultureInfo.InvariantCulture);

        static void WriteString(StringBuilder sb, string s)
        {
            sb.Append('"');
            foreach (var c in s)
            {
                switch (c)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < ' ') sb.Append("\\u").Append(((int)c).ToString("x4"));
                        else sb.Append(c);
                        break;
                }
            }
            sb.Append('"');
        }
    }
}
