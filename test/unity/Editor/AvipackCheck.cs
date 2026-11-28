// Dev testing only (doc/testing/unity.md): writes the import check report of the assets under one folder.
// Copied into the test project's Assets/AvipackCheck/Editor by the workflows; never part of a package the app writes.
//
//   Unity -batchmode -projectPath <copy> -executeMethod AvipackCheck.Report.Run [-avipackPackage <pkg>]
//         -avipackReport <report.json> [-avipackRoot Assets/Avipack] -logFile <log>      (no -quit: Run exits)
//
// The package is imported here (AssetDatabase.ImportPackage, not interactive) rather than with Unity's
// -importPackage: in 2022.3.22 -importPackage together with -executeMethod and -quit imported nothing.
//
// From the editor (Unity 6 / MCP): AvipackCheck.Report.Write("Assets/Avipack", "<report.json>").
// Report shape: doc/testing/unity.md (report). Only reads the assets, except a temporary prefab variant of each
// model under Assets/AvipackCheck/Temp (deleted again) to see the fileID a prefab gets for the model.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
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

        /// Entry point for -executeMethod. Imports the package (if given), writes the report and exits the editor:
        /// 0 when the report was written, 1 otherwise. The import finishes on the editor loop after this returns,
        /// so the command line must not have -quit.
        public static void Run()
        {
            var args = Environment.GetCommandLineArgs();
            string Arg(string name, string fallback)
            {
                var i = Array.IndexOf(args, name);
                return i >= 0 && i + 1 < args.Length ? args[i + 1] : fallback;
            }
            var output = Arg("-avipackReport", null);
            var root = Arg("-avipackRoot", "Assets/Avipack");
            var package = Arg("-avipackPackage", null);
            void Finish()
            {
                try
                {
                    if (output == null) throw new ArgumentException("-avipackReport <path> is missing");
                    Write(root, output);
                    EditorApplication.Exit(0);
                }
                catch (Exception e)
                {
                    Debug.LogError("AvipackCheck failed: " + e);
                    EditorApplication.Exit(1);
                }
            }
            if (package == null) { Finish(); return; }
            try
            {
                Import(package, error =>
                {
                    if (error == null) Finish();
                    else { Debug.LogError("AvipackCheck: package import failed: " + error); EditorApplication.Exit(1); }
                });
            }
            catch (Exception e)
            {
                Debug.LogError("AvipackCheck failed: " + e);
                EditorApplication.Exit(1);
            }
        }

        /// Imports a package without the import dialog. `done` gets null when the import completed, else the error.
        /// AssetDatabase.ImportPackage only queues the import (also when not interactive), so this returns at once.
        public static void Import(string package, Action<string> done, double timeoutSeconds = 1200)
        {
            if (!File.Exists(package)) throw new FileNotFoundException("no package", package);
            var finished = false;
            string error = null;
            var started = EditorApplication.timeSinceStartup;
            AssetDatabase.ImportPackageCallback ok = null;
            AssetDatabase.ImportPackageFailedCallback failed = null;
            EditorApplication.CallbackFunction poll = null;
            ok = name => finished = true;
            failed = (name, message) => { finished = true; error = message ?? "failed"; };
            poll = () =>
            {
                if (!finished && EditorApplication.timeSinceStartup - started < timeoutSeconds) return;
                if (!finished) error = "timed out after " + timeoutSeconds + " s";
                AssetDatabase.importPackageCompleted -= ok;
                AssetDatabase.importPackageFailed -= failed;
                EditorApplication.update -= poll;
                if (error == null) AssetDatabase.Refresh(ImportAssetOptions.ForceSynchronousImport);
                Debug.Log("AvipackCheck: package import " + (error == null ? "completed" : "failed: " + error));
                done(error);
            };
            AssetDatabase.importPackageCompleted += ok;
            AssetDatabase.importPackageFailed += failed;
            EditorApplication.update += poll;
            Debug.Log("AvipackCheck: importing package " + package);
            AssetDatabase.ImportPackage(package, false);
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
                    prefabs.Add(Obj("path", path, "guid", guid, "missingScripts", count,
                        "hierarchy", go == null ? null : Hierarchy(go)));
                }
            }
            return Obj(
                "formatVersion", FormatVersion,
                "unityVersion", Application.unityVersion,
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
                        "textureCompression", p.textureCompression.ToString(), "overridden", p.overridden)),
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
            return Obj("path", path, "guid", guid,
                "shader", shader == null ? null : shader.name,
                "shaderSupported", shader != null && shader.isSupported,
                "shaderMissing", shader == null || shader.name == "Hidden/InternalErrorShader",
                "keywords", mat.shaderKeywords.OrderBy(k => k, StringComparer.Ordinal).Cast<object>().ToList(),
                "textures", texs);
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

        /// Local fileID of an object inside its asset (0 when it is not part of an asset).
        static long FileId(UnityEngine.Object o)
        {
            AssetDatabase.TryGetGUIDAndLocalFileIdentifier(o, out string _, out long id);
            return id;
        }

        static int CountMissing(GameObject go) =>
            go.GetComponentsInChildren<Transform>(true)
                .Sum(t => GameObjectUtility.GetMonoBehavioursWithMissingScriptCount(t.gameObject));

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
