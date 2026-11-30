// Dev testing only (task 020, doc/testing/unity.md): the VRChat SDK's own Avatar Performance stats of prefabs, to
// check the app's estimate (avipack_core::performance) against. Copied into a COPY of the test project by
// test/unity2022/performance_check.py, never into the project itself.
//
//   Unity -batchmode -nographics -projectPath <copy> -executeMethod AvipackPerformance.Stats.Run
//         -avipackPrefabs <a.prefab;b.prefab> -avipackOut <report.json> -quit -logFile <log>
//
// Per prefab: every stat of AvatarPerformanceStats (PC, isMobile false) and its rating per category, as the SDK
// build panel computes them (AvatarPerformance.CalculatePerformanceStats); plus what the estimate is built from:
// renderers (type, triangles, material slots, bones) and textures (size, format, mipmaps, runtime memory).
// The SDK's types live in DLLs that are not auto-referenced, so they are found by name (reflection).
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Profiling;

namespace AvipackPerformance
{
    public static class Stats
    {
        public static void Run()
        {
            var args = Environment.GetCommandLineArgs();
            string Arg(string name)
            {
                var i = Array.IndexOf(args, name);
                return i >= 0 && i + 1 < args.Length ? args[i + 1] : null;
            }
            var output = Arg("-avipackOut");
            var report = new Dictionary<string, object> { ["unityVersion"] = Application.unityVersion };
            try
            {
                var prefabs = new List<object>();
                foreach (var path in (Arg("-avipackPrefabs") ?? "").Split(';').Where(p => p.Length > 0))
                    prefabs.Add(Prefab(path));
                report["prefabs"] = prefabs;
            }
            catch (Exception e)
            {
                report["error"] = e.ToString();
            }
            if (output != null) File.WriteAllText(output, Json.Write(report));
        }

        static Type Find(string fullName) =>
            AppDomain.CurrentDomain.GetAssemblies().Select(a => a.GetType(fullName)).FirstOrDefault(t => t != null)
            ?? throw new Exception("type not found: " + fullName);

        static object Prefab(string path)
        {
            EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            var asset = AssetDatabase.LoadAssetAtPath<GameObject>(path) ?? throw new Exception("no prefab " + path);
            var go = (GameObject)PrefabUtility.InstantiatePrefab(asset);

            var statsType = Find("VRC.SDKBase.Validation.Performance.Stats.AvatarPerformanceStats");
            var perfType = Find("VRC.SDKBase.Validation.Performance.AvatarPerformance");
            var categoryType = Find("VRC.SDKBase.Validation.Performance.AvatarPerformanceCategory");
            var stats = Activator.CreateInstance(statsType, new object[] { false });
            var calc = perfType.GetMethods(BindingFlags.Public | BindingFlags.Static)
                .First(m => m.Name == "CalculatePerformanceStats" && m.GetParameters().Length == 4);
            calc.Invoke(null, new object[] { go.name, go, stats, false });

            var values = new SortedDictionary<string, object>();
            foreach (var f in statsType.GetFields(BindingFlags.Public | BindingFlags.Instance))
                values[f.Name] = Plain(f.GetValue(stats));
            var rating = statsType.GetMethod("GetPerformanceRatingForCategory");
            var ratings = new SortedDictionary<string, object>();
            foreach (var c in Enum.GetValues(categoryType))
            {
                try { ratings[c.ToString()] = rating.Invoke(stats, new[] { c }).ToString(); }
                catch (TargetInvocationException) { /* the count marker has no rating */ }
            }

            var renderers = new List<object>();
            var textures = new Dictionary<string, object>();
            foreach (var r in go.GetComponentsInChildren<Renderer>(true))
            {
                var mesh = r is SkinnedMeshRenderer s ? s.sharedMesh : r.GetComponent<MeshFilter>()?.sharedMesh;
                renderers.Add(new Dictionary<string, object>
                {
                    ["path"] = AnimationUtility.CalculateTransformPath(r.transform, go.transform),
                    ["type"] = r.GetType().Name,
                    ["active"] = r.gameObject.activeInHierarchy,
                    ["triangles"] = mesh == null ? 0 : Enumerable.Range(0, mesh.subMeshCount)
                        .Sum(i => (long)mesh.GetIndexCount(i)) / 3,
                    ["materialSlots"] = r.sharedMaterials.Length,
                    ["bones"] = r is SkinnedMeshRenderer sk ? sk.bones.Length : 0,
                    ["materials"] = r.sharedMaterials.Select(m => m == null ? null : m.name).ToList(),
                });
                foreach (var m in r.sharedMaterials.Where(m => m != null))
                foreach (var prop in m.GetTexturePropertyNames())
                {
                    var t = m.GetTexture(prop);
                    if (t == null) continue;
                    var tp = AssetDatabase.GetAssetPath(t);
                    if (textures.ContainsKey(tp)) continue;
                    textures[tp] = new Dictionary<string, object>
                    {
                        ["path"] = tp,
                        ["property"] = prop,
                        ["width"] = t.width,
                        ["height"] = t.height,
                        ["format"] = t is Texture2D t2 ? t2.format.ToString() : t.graphicsFormat.ToString(),
                        ["mipmaps"] = t.mipmapCount,
                        ["runtimeMemory"] = Profiler.GetRuntimeMemorySizeLong(t),
                    };
                }
            }
            var bones = new HashSet<Transform>();
            foreach (var s in go.GetComponentsInChildren<SkinnedMeshRenderer>(true))
                foreach (var b in s.bones) if (b != null) bones.Add(b);
            var result = new Dictionary<string, object>
            {
                ["path"] = path,
                ["stats"] = values,
                ["ratings"] = ratings,
                ["text"] = stats.ToString(),
                ["renderers"] = renderers,
                ["uniqueSkinBones"] = bones.Count,
                ["transforms"] = go.GetComponentsInChildren<Transform>(true).Length,
                ["textures"] = textures.Values.ToList(),
            };
            UnityEngine.Object.DestroyImmediate(go);
            return result;
        }

        /// A stat value as JSON-friendly data (nullable ints, floats, Bounds, nested stat structs).
        static object Plain(object v)
        {
            switch (v)
            {
                case null: return null;
                case int _: case long _: case float _: case double _: case bool _: case string _: return v;
                case Enum e: return e.ToString();
                case Bounds b:
                    return new Dictionary<string, object>
                    {
                        ["center"] = new[] { b.center.x, b.center.y, b.center.z },
                        ["size"] = new[] { b.size.x, b.size.y, b.size.z },
                    };
            }
            var t = v.GetType();
            if (t.IsValueType && !t.IsPrimitive)
            {
                var d = new SortedDictionary<string, object>();
                foreach (var f in t.GetFields(BindingFlags.Public | BindingFlags.Instance))
                    d[f.Name] = Plain(f.GetValue(v));
                return d;
            }
            return v.ToString();
        }
    }

    /// Minimal JSON writer (as in AvipackCheck.cs).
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
                case int _: case long _: case uint _: case ulong _: case short _: case byte _:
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
