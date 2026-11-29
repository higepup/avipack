// Dev testing only (task 036, doc/unity_formats.md): builds the Unity reference avatar the prefab and material
// writers (018 / 019) copy their formats from. Copied into a COPY of the test project by
// test/unity2022/reference_build.py, never into the project itself and never part of a package the app writes.
//
//   Unity -batchmode -nographics -projectPath <copy> -executeMethod AvipackReference.Builder.Run
//         -avipackOut <report.json> -quit -logFile <log>
//
// Needs the reference package's files extracted under Assets/Avipack/AvipackReference (FBX with the app's .meta,
// textures). Builds there:
//   Materials/Body.mat, Hat.mat, Glasses.mat   Poiyomi Toon: cutout with textures in four slots, default, fade
//   AvipackReference.prefab                    prefab variant of the FBX: descriptor, PhysBone + two colliders,
//                                              VRCFury toggle and slider, materials, Hat off
//   AvipackReference Variant.prefab            prefab variant of that: overrides and the removed GameObject Glasses
//   Gen1/AvipackReferenceGen1*.prefab          the same avatar on a copy of the FBX with fileIdsGeneration 1 and a
//                                              name table (made by reference_build.py), the recipe for task 019
//   NameTable/<case>/AvipackReference.fbx      FBX copies: does Unity keep our own internalIDToNameTable ids?
// and writes a JSON report: every object of the FBX with its local file id, GlobalObjectIds of the prefabs' objects,
// the name table check, and what was set.
//
// VRChat's components live in DLLs and VRCFury's runtime / API assemblies are not auto-referenced, so nothing here
// is compiled against them: types are found by full name (reflection), VRChat fields are set through
// SerializedObject by their serialized names (exactly the YAML keys), VRCFury through its public API
// (com.vrcfury.api.FuryComponents) called by reflection.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace AvipackReference
{
    public static class Builder
    {
        const string Root = "Assets/Avipack/AvipackReference";
        const string Fbx = Root + "/AvipackReference.fbx";
        const string Base = Root + "/AvipackReference.prefab";
        const string Variant = Root + "/AvipackReference Variant.prefab";
        const string NameTableFolder = Root + "/NameTable";
        const string Gen1Fbx = Root + "/Gen1/AvipackReference.fbx";
        const string Gen1Base = Root + "/Gen1/AvipackReferenceGen1.prefab";
        const string Gen1Variant = Root + "/Gen1/AvipackReferenceGen1 Variant.prefab";
        const string PoiyomiShader = ".poiyomi/Poiyomi Toon";

        static readonly string[] Visemes =
            { "sil", "pp", "ff", "th", "dd", "kk", "ch", "ss", "nn", "rr", "aa", "e", "ih", "oh", "ou" };

        static readonly List<object> Log = new List<object>();

        public static void Run()
        {
            var args = Environment.GetCommandLineArgs();
            var i = Array.IndexOf(args, "-avipackOut");
            var output = i >= 0 && i + 1 < args.Length ? args[i + 1] : null;
            var report = new Dictionary<string, object>();
            var code = 0;
            try
            {
                if (output == null) throw new ArgumentException("-avipackOut <path> is missing");
                Build(report);
            }
            catch (Exception e)
            {
                Debug.LogError("AvipackReference failed: " + e);
                report["error"] = e.ToString();
                code = 1;
            }
            report["log"] = Log;
            if (output != null) File.WriteAllText(output, Json.Write(report));
            EditorApplication.Exit(code);
        }

        static void Note(string s)
        {
            Log.Add(s);
            Debug.Log("AvipackReference: " + s);
        }

        static void Build(Dictionary<string, object> report)
        {
            report["unityVersion"] = Application.unityVersion;
            var model = AssetDatabase.LoadAssetAtPath<GameObject>(Fbx);
            if (model == null) throw new Exception("no model at " + Fbx);
            report["fbx"] = ModelObjects(Fbx);

            // --- materials ---
            var shader = Shader.Find(PoiyomiShader);
            if (shader == null) throw new Exception("shader " + PoiyomiShader + " not found");
            Directory.CreateDirectory(Root + "/Materials");
            AssetDatabase.Refresh();
            var tex = new Func<string, Texture>(n => AssetDatabase.LoadAssetAtPath<Texture>(Root + "/Textures/" + n));
            var body = NewMaterial(shader, "Body", 1, m =>
            {
                m.SetTexture("_MainTex", tex("Body_BaseColor.png"));
                m.SetTexture("_BumpMap", tex("Body_Normal.png"));
                m.SetTexture("_OutlineMask", tex("Body_Mask.png"));
                m.SetTexture("_EmissionMap", tex("Body_Emission.png"));
                m.SetColor("_Color", new Color(1f, 0.9f, 0.8f, 1f));
                m.SetFloat("_BumpScale", 0.75f);
                m.SetFloat("_Cull", 0f);
                m.SetFloat("_Cutoff", 0.3f);
                m.SetFloat("_EnableOutlines", 1f);
                m.SetFloat("_EnableEmission", 1f);
                m.SetColor("_EmissionColor", new Color(1f, 0.5f, 0.2f, 1f));
                m.SetFloat("_EmissionStrength", 2f);
                m.SetTextureScale("_MainTex", new Vector2(2f, 1f));
            });
            var hat = NewMaterial(shader, "Hat", 0, null);
            var glasses = NewMaterial(shader, "Glasses", 2, m => m.SetColor("_Color", new Color(0.4f, 0.6f, 1f, 0.5f)));
            report["materials"] = new[] { body, hat, glasses }.Select(MaterialInfo).ToList();

            report["minimalMaterial"] = MinimalMaterialCheck(shader);
            var mats = new[] { body, hat, glasses };
            var main = BuildAvatar(model, Base, Variant, "AvipackReference", mats);
            report["prefabs"] = main["prefabs"];
            report["variantRemoval"] = main["variantRemoval"];

            // the same avatar on the generation 1 copy of the FBX (prepared by reference_build.py: fileIdsGeneration
            // 1 and a name table with the xxHash64 ids), the recipe task 019 follows
            var gen1 = AssetDatabase.LoadAssetAtPath<GameObject>(Gen1Fbx);
            if (gen1 != null)
            {
                report["gen1Fbx"] = ModelObjects(Gen1Fbx);
                var g = BuildAvatar(gen1, Gen1Base, Gen1Variant, "AvipackReferenceGen1", mats);
                report["gen1Prefabs"] = g["prefabs"];
            }
            else Note("no " + Gen1Fbx + ": generation 1 avatar skipped");

            report["nameTable"] = new List<object>
            {
                NameTableCheck("Gen2Table", 2, true),
                NameTableCheck("Gen1Table", 1, true),
                NameTableCheck("Gen1", 1, false),
            };
            report["hashCandidates"] = HashCandidates((List<object>)report["fbx"]);
            AssetDatabase.SaveAssets();
        }

        /// The base prefab (a prefab variant of `model`) with every component, and a variant of it with overrides
        /// and the removed GameObject Glasses.
        static Dictionary<string, object> BuildAvatar(GameObject model, string basePath, string variantPath,
            string rootName, Material[] mats)
        {
            var body = mats[0];
            var hat = mats[1];
            var glasses = mats[2];
            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            var inst = (GameObject)PrefabUtility.InstantiatePrefab(model, scene);
            Transform T(string name) => inst.GetComponentsInChildren<Transform>(true).First(t => t.name == name);
            var bodySmr = T("Body").GetComponent<SkinnedMeshRenderer>();
            bodySmr.sharedMaterials = new[] { body };
            T("Hat").GetComponent<SkinnedMeshRenderer>().sharedMaterials = new[] { hat };
            T("Glasses").GetComponent<SkinnedMeshRenderer>().sharedMaterials = new[] { glasses };
            T("Hat").gameObject.SetActive(false);
            var mesh = bodySmr.sharedMesh;
            int Shape(string n)
            {
                var k = mesh.GetBlendShapeIndex(n);
                if (k < 0) throw new Exception("no blendshape " + n);
                return k;
            }

            // Avatar Descriptor (VRCSDK3A.dll)
            var desc = Add(inst, "VRC.SDK3.Avatars.Components.VRCAvatarDescriptor");
            var eyeL = T("Eye.L");
            var eyeR = T("Eye.R");
            var eyes = inst.transform.InverseTransformPoint((eyeL.position + eyeR.position) / 2);
            var view = eyes + inst.transform.InverseTransformDirection(inst.transform.forward) * 0.03f;
            Set(desc, so =>
            {
                P(so, "ViewPosition").vector3Value = view;
                P(so, "lipSync").intValue = 3; // VisemeBlendShape
                P(so, "VisemeSkinnedMesh").objectReferenceValue = bodySmr;
                var vis = P(so, "VisemeBlendShapes");
                vis.arraySize = Visemes.Length;
                for (var v = 0; v < Visemes.Length; v++)
                    vis.GetArrayElementAtIndex(v).stringValue = "vrc.v_" + Visemes[v];
                P(so, "enableEyeLook").boolValue = true;
                P(so, "customEyeLookSettings.leftEye").objectReferenceValue = eyeL;
                P(so, "customEyeLookSettings.rightEye").objectReferenceValue = eyeR;
                P(so, "customEyeLookSettings.eyelidType").intValue = 2; // Blendshapes
                P(so, "customEyeLookSettings.eyelidsSkinnedMesh").objectReferenceValue = bodySmr;
                var lids = P(so, "customEyeLookSettings.eyelidsBlendshapes");
                lids.arraySize = 3;
                lids.GetArrayElementAtIndex(0).intValue = Shape("Blink");
                lids.GetArrayElementAtIndex(1).intValue = Shape("LookUp");
                lids.GetArrayElementAtIndex(2).intValue = Shape("LookDown");
            });

            // PhysBone colliders and the tail PhysBone (VRC.SDK3.Dynamics.PhysBone.dll)
            const string colliderType = "VRC.SDK3.Dynamics.PhysBone.Components.VRCPhysBoneCollider";
            var sphere = Add(T("Hips").gameObject, colliderType);
            Set(sphere, so =>
            {
                P(so, "shapeType").intValue = 0; // Sphere
                P(so, "radius").floatValue = 0.12f;
                P(so, "position").vector3Value = new Vector3(0f, 0.02f, -0.05f);
            });
            var capsule = Add(T("UpperLeg.L").gameObject, colliderType);
            Set(capsule, so =>
            {
                P(so, "shapeType").intValue = 1; // Capsule
                P(so, "radius").floatValue = 0.06f;
                P(so, "height").floatValue = 0.4f;
                P(so, "position").vector3Value = new Vector3(0f, 0.2f, 0f);
                P(so, "rotation").quaternionValue = Quaternion.Euler(0f, 0f, 10f);
            });
            var tail = T("Tail");
            var pb = Add(tail.gameObject, "VRC.SDK3.Dynamics.PhysBone.Components.VRCPhysBone");
            Set(pb, so =>
            {
                P(so, "rootTransform").objectReferenceValue = tail;
                var ignore = P(so, "ignoreTransforms");
                ignore.arraySize = 1;
                ignore.GetArrayElementAtIndex(0).objectReferenceValue = T("Tail.002");
                P(so, "pull").floatValue = 0.3f;
                P(so, "pullCurve").animationCurveValue = new AnimationCurve(new Keyframe(0f, 1f), new Keyframe(1f, 0.5f));
                P(so, "spring").floatValue = 0.4f;
                P(so, "stiffness").floatValue = 0.1f;
                P(so, "gravity").floatValue = 0.1f;
                P(so, "radius").floatValue = 0.03f;
                P(so, "maxStretch").floatValue = 0.2f;
                P(so, "allowGrabbing").intValue = 1; // AdvancedBool.True
                P(so, "allowCollision").intValue = 1;
                var cols = P(so, "colliders");
                cols.arraySize = 2;
                cols.GetArrayElementAtIndex(0).objectReferenceValue = sphere;
                cols.GetArrayElementAtIndex(1).objectReferenceValue = capsule;
            });

            // VRCFury: a toggle (Hat on + blendshape Smile) and a slider (blendshape Cheeks), public API by reflection
            var api = FindType("com.vrcfury.api.FuryComponents");
            var toggle = Call(api, null, "CreateToggle", inst);
            Call(toggle.GetType(), toggle, "SetMenuPath", "Clothes/Hat");
            Call(toggle.GetType(), toggle, "SetSaved");
            var actions = Call(toggle.GetType(), toggle, "GetActions");
            Call(actions.GetType(), actions, "AddTurnOn", T("Hat").gameObject);
            Call(actions.GetType(), actions, "AddBlendshape", "Smile", 100f, bodySmr);
            var slider = Call(api, null, "CreateToggle", inst);
            Call(slider.GetType(), slider, "SetMenuPath", "Face/Cheeks");
            Call(slider.GetType(), slider, "SetSlider", true);
            var sliderActions = Call(slider.GetType(), slider, "GetActions");
            Call(sliderActions.GetType(), sliderActions, "AddBlendshape", "Cheeks", 100f, bodySmr);

            inst.name = rootName;
            Directory.CreateDirectory(Path.GetDirectoryName(basePath));
            var basePrefab = PrefabUtility.SaveAsPrefabAsset(inst, basePath, out var ok);
            if (!ok) throw new Exception("saving " + basePath + " failed");
            Note("saved " + basePath + ": " + PrefabUtility.GetPrefabAssetType(basePrefab));
            UnityEngine.Object.DestroyImmediate(inst);

            // --- variant of the base: overrides and a removed GameObject ---
            var vi = (GameObject)PrefabUtility.InstantiatePrefab(basePrefab, scene);
            Transform VT(string name) => vi.GetComponentsInChildren<Transform>(true).First(t => t.name == name);
            var vBody = VT("Body").GetComponent<SkinnedMeshRenderer>();
            vBody.SetBlendShapeWeight(Shape("Smile"), 50f);
            VT("Hat").GetComponent<SkinnedMeshRenderer>().sharedMaterials = new[] { glasses };
            VT("Hat").gameObject.SetActive(true);
            var vpb = VT("Tail").GetComponents<Component>().First(c => c != null && c.GetType().Name == "VRCPhysBone");
            Set(vpb, so => P(so, "pull").floatValue = 0.6f);
            var removed = "none";
            try
            {
                UnityEngine.Object.DestroyImmediate(VT("Glasses").gameObject);
                removed = "DestroyImmediate";
            }
            catch (Exception e)
            {
                Note("DestroyImmediate on a prefab instance child failed: " + e.Message);
                Undo.DestroyObjectImmediate(VT("Glasses").gameObject);
                removed = "Undo.DestroyObjectImmediate";
            }
            Note("removed Glasses with " + removed);
            vi.name = rootName + " Variant";
            var variantPrefab = PrefabUtility.SaveAsPrefabAsset(vi, variantPath, out ok);
            if (!ok) throw new Exception("saving " + variantPath + " failed");
            UnityEngine.Object.DestroyImmediate(vi);

            // reload from disk and check the removal survived
            AssetDatabase.ImportAsset(variantPath, ImportAssetOptions.ForceUpdate);
            variantPrefab = AssetDatabase.LoadAssetAtPath<GameObject>(variantPath);
            var reloadedGlasses = variantPrefab.GetComponentsInChildren<Transform>(true).Any(t => t.name == "Glasses");
            var reloadedBase = AssetDatabase.LoadAssetAtPath<GameObject>(basePath);
            return Obj(
                "prefabs", new List<object> { PrefabInfo(basePath, reloadedBase), PrefabInfo(variantPath, variantPrefab) },
                "variantRemoval", Obj("method", removed, "glassesInVariant", reloadedGlasses,
                    "glassesInBase", reloadedBase.GetComponentsInChildren<Transform>(true).Any(t => t.name == "Glasses")));
        }

        // --- materials ---

        /// A Poiyomi material with rendering preset `mode`, applied like Thry's editor does: the preset's
        /// on_value_actions (render queue, RenderType tag, blend / z-write properties) and the keywords of ThryToggle
        /// properties that are on.
        static Material NewMaterial(Shader shader, string name, int mode, Action<Material> edit)
        {
            var m = new Material(shader) { name = name };
            m.SetFloat("_Mode", mode);
            ApplyPreset(m, shader, mode);
            edit?.Invoke(m);
            ApplyToggleKeywords(m, shader);
            var path = Root + "/Materials/" + name + ".mat";
            AssetDatabase.CreateAsset(m, path);
            return AssetDatabase.LoadAssetAtPath<Material>(path);
        }

        /// Materials/Minimal.mat (written by reference_build.py with only _MainTex, _Mode, _Cull, _Cutoff and _Color):
        /// what Unity makes of a material that leaves out every other Poiyomi property.
        static Dictionary<string, object> MinimalMaterialCheck(Shader shader)
        {
            var m = AssetDatabase.LoadAssetAtPath<Material>(Root + "/Materials/Minimal.mat");
            if (m == null) return Obj("loaded", false);
            var defaults = new Material(shader);
            var floats = new Dictionary<string, object>();
            foreach (var n in new[] { "_Mode", "_Cull", "_Cutoff", "_BumpScale", "_EnableEmission", "_ZWrite", "_SrcBlend", "_DstBlend", "_AlphaForceOpaque" })
                floats[n] = Obj("value", m.GetFloat(n), "shaderDefault", defaults.GetFloat(n));
            var main = m.GetTexture("_MainTex");
            return Obj("loaded", true, "shader", m.shader.name, "shaderSupported", m.shader.isSupported,
                "renderQueue", m.renderQueue, "renderType", m.GetTag("RenderType", false),
                "mainTex", main == null ? null : AssetDatabase.GetAssetPath(main),
                "color", new List<object> { m.color.r, m.color.g, m.color.b, m.color.a },
                "floats", floats,
                "toonRamp", m.GetTexture("_ToonRamp") == null ? null : AssetDatabase.GetAssetPath(m.GetTexture("_ToonRamp")),
                "toonRampDefault", defaults.GetTexture("_ToonRamp") == null ? null : AssetDatabase.GetAssetPath(defaults.GetTexture("_ToonRamp")),
                "keywords", m.shaderKeywords.Cast<object>().ToList());
        }

        static void ApplyPreset(Material m, Shader shader, int mode)
        {
            var i = shader.FindPropertyIndex("_Mode");
            var desc = shader.GetPropertyDescription(i);
            var block = Regex.Match(desc, @"\{value:" + mode + @",actions:\[(.*?)\]\}", RegexOptions.Singleline);
            if (!block.Success) throw new Exception("no on_value_actions for _Mode " + mode);
            foreach (Match a in Regex.Matches(block.Groups[1].Value, @"data:([^=}]+)=([^}]*)\}"))
            {
                var key = a.Groups[1].Value.Trim();
                var value = a.Groups[2].Value.Trim();
                if (key == "render_queue") m.renderQueue = int.Parse(value, CultureInfo.InvariantCulture);
                else if (key == "render_type") m.SetOverrideTag("RenderType", value);
                else m.SetFloat(key, float.Parse(value, CultureInfo.InvariantCulture));
            }
        }

        static void ApplyToggleKeywords(Material m, Shader shader)
        {
            for (var i = 0; i < shader.GetPropertyCount(); i++)
            {
                foreach (var attr in shader.GetPropertyAttributes(i))
                {
                    var k = Regex.Match(attr, @"^ThryToggle\(([A-Za-z0-9_]+)");
                    if (!k.Success) continue;
                    var on = m.GetFloat(shader.GetPropertyName(i)) != 0f;
                    if (on) m.EnableKeyword(k.Groups[1].Value);
                    else m.DisableKeyword(k.Groups[1].Value);
                }
            }
        }

        static Dictionary<string, object> MaterialInfo(Material m)
        {
            var path = AssetDatabase.GetAssetPath(m);
            return Obj("path", path, "guid", AssetDatabase.AssetPathToGUID(path), "shader", m.shader.name,
                "renderQueue", m.renderQueue, "renderType", m.GetTag("RenderType", false),
                "keywords", m.shaderKeywords.OrderBy(k => k, StringComparer.Ordinal).Cast<object>().ToList(),
                "savedFloats", m.GetPropertyNames(MaterialPropertyType.Float).Length,
                "savedTextures", m.GetPropertyNames(MaterialPropertyType.Texture).Length);
        }

        // --- the model's objects and their file ids ---

        static List<object> ModelObjects(string path)
        {
            var list = new List<object>();
            foreach (var o in AssetDatabase.LoadAllAssetsAtPath(path))
            {
                if (o == null) continue;
                AssetDatabase.TryGetGUIDAndLocalFileIdentifier(o, out string _, out long id);
                string goPath = null;
                if (o is GameObject go) goPath = PathOf(go.transform);
                else if (o is Component c) goPath = PathOf(c.transform);
                list.Add(Obj("name", o.name, "type", o.GetType().Name, "classId", ClassId(o), "fileId", id,
                    "path", goPath));
            }
            return list.OrderBy(x => (string)((Dictionary<string, object>)x)["type"], StringComparer.Ordinal)
                .ThenBy(x => (string)((Dictionary<string, object>)x)["path"] ?? (string)((Dictionary<string, object>)x)["name"], StringComparer.Ordinal)
                .ToList();
        }

        static string PathOf(Transform t)
        {
            var parts = new List<string>();
            for (; t != null; t = t.parent) parts.Insert(0, t.name);
            return string.Join("/", parts);
        }

        static int ClassId(UnityEngine.Object o)
        {
            switch (o)
            {
                case GameObject _: return 1;
                case Transform _: return 4;
                case SkinnedMeshRenderer _: return 137;
                case MeshRenderer _: return 23;
                case MeshFilter _: return 33;
                case Mesh _: return 43;
                case Animator _: return 95;
                case Avatar _: return 90;
                case Material _: return 21;
                default: return -1;
            }
        }

        /// The same FBX under NameTable/<name>/ with fileIdsGeneration `generation` and, with `table`, our own
        /// internalIDToNameTable for every GameObject, Transform, SkinnedMeshRenderer and Mesh: does Unity give its
        /// objects our ids, and does the avatar still build?
        static Dictionary<string, object> NameTableCheck(string name, int generation, bool table)
        {
            var folder = NameTableFolder + "/" + name;
            Directory.CreateDirectory(folder);
            var dst = folder + "/AvipackReference.fbx";
            File.Copy(Fbx, dst, true);
            var meta = File.ReadAllText(Fbx + ".meta");
            meta = Regex.Replace(meta, @"guid: [0-9a-f]{32}", "guid: " + GUID.Generate().ToString());
            meta = meta.Replace("fileIdsGeneration: 2", "fileIdsGeneration: " + generation);
            var objects = ModelObjects(Fbx).Cast<Dictionary<string, object>>()
                .Where(o => new[] { 1, 4, 43, 137 }.Contains((int)o["classId"])).ToList();
            var want = new Dictionary<string, long>();
            var sb = new StringBuilder("  internalIDToNameTable:\n");
            var n = 0;
            foreach (var o in objects)
            {
                var cls = (int)o["classId"];
                var objName = (string)o["name"];
                var key = cls + ":" + objName;
                if (want.ContainsKey(key)) continue;
                var id = 7300000000000000000L + cls * 1000L + n++;
                want[key] = id;
                sb.Append("  - first:\n      ").Append(cls).Append(": ").Append(id).Append("\n    second: ")
                    .Append(objName).Append('\n');
            }
            if (table) meta = meta.Replace("  internalIDToNameTable: []\n", sb.ToString());
            File.WriteAllText(dst + ".meta", meta);
            AssetDatabase.ImportAsset(dst, ImportAssetOptions.ForceUpdate);
            var got = ModelObjects(dst).Cast<Dictionary<string, object>>().ToList();
            var results = new List<object>();
            var matched = 0;
            foreach (var o in got)
            {
                var key = o["classId"] + ":" + o["name"];
                if (!want.TryGetValue(key, out var id)) continue;
                var same = (long)o["fileId"] == id;
                if (same) matched++;
                results.Add(Obj("object", key, "path", o["path"], "table", id, "imported", o["fileId"], "same", same));
            }
            var metaAfter = File.ReadAllText(dst + ".meta");
            var avatar = AssetDatabase.LoadAllAssetsAtPath(dst).OfType<Avatar>().FirstOrDefault();
            return Obj("name", name, "fileIdsGeneration", generation, "table", table,
                "entries", table ? want.Count : 0, "matched", table ? matched : 0,
                "metaKeptTable", metaAfter.Contains("7300000000000"),
                "metaGeneration", Regex.Match(metaAfter, @"fileIdsGeneration: (\d+)").Groups[1].Value,
                "avatarValid", avatar != null && avatar.isValid, "avatarHuman", avatar != null && avatar.isHuman,
                "results", table ? results : got.Cast<object>().ToList());
        }

        /// A few Hash128 candidates for the hashed ids (MD4 / MD5 / SHA candidates run in reference_build.py).
        static List<object> HashCandidates(List<object> fbx)
        {
            var ids = new HashSet<long>(fbx.Cast<Dictionary<string, object>>().Select(o => (long)o["fileId"]));
            var hits = new List<object>();
            foreach (var o in fbx.Cast<Dictionary<string, object>>())
            {
                var name = (string)o["name"];
                var path = (string)o["path"] ?? name;
                var type = (string)o["type"];
                var cls = (int)o["classId"];
                var rel = path.Contains("/") ? path.Substring(path.IndexOf('/') + 1) : "";
                foreach (var s in new[]
                {
                    name, path, rel, "Type:" + type + "->" + path, "Type:" + type + "->" + path + "0",
                    "Type:" + type + "->" + rel + "0", "Type:" + type + "->" + name + "0",
                    "Type:" + type + "->//RootNode/" + rel + "0", type + ":" + path, cls + ":" + path,
                })
                {
                    var h = Hash128.Compute(s).ToString();
                    foreach (var v in HexToLongs(h))
                        if (ids.Contains(v)) hits.Add(Obj("string", s, "hash", "Hash128", "id", v));
                }
            }
            return hits;
        }

        static IEnumerable<long> HexToLongs(string hex)
        {
            var bytes = new byte[16];
            for (var i = 0; i < 16; i++) bytes[i] = Convert.ToByte(hex.Substring(i * 2, 2), 16);
            for (var off = 0; off <= 8; off += 8)
            {
                var le = BitConverter.ToInt64(bytes, off);
                yield return le;
                var be = bytes.Skip(off).Take(8).Reverse().ToArray();
                yield return BitConverter.ToInt64(be, 0);
            }
            yield return BitConverter.ToInt64(bytes, 0) ^ BitConverter.ToInt64(bytes, 8);
        }

        // --- prefabs ---

        static Dictionary<string, object> PrefabInfo(string path, GameObject prefab)
        {
            var objects = new List<object>();
            foreach (var t in prefab.GetComponentsInChildren<Transform>(true))
            {
                objects.Add(GlobalId(t.gameObject, PathOf(t)));
                objects.Add(GlobalId(t, PathOf(t)));
                foreach (var c in t.GetComponents<Component>())
                    if (c != null && !(c is Transform)) objects.Add(GlobalId(c, PathOf(t)));
            }
            var source = PrefabUtility.GetCorrespondingObjectFromSource(prefab);
            return Obj("path", path, "guid", AssetDatabase.AssetPathToGUID(path),
                "assetType", PrefabUtility.GetPrefabAssetType(prefab).ToString(),
                "source", source == null ? null : AssetDatabase.GetAssetPath(source),
                "missingScripts", prefab.GetComponentsInChildren<Transform>(true)
                    .Sum(t => GameObjectUtility.GetMonoBehavioursWithMissingScriptCount(t.gameObject)),
                "objects", objects);
        }

        static Dictionary<string, object> GlobalId(UnityEngine.Object o, string path)
        {
            var g = GlobalObjectId.GetGlobalObjectIdSlow(o);
            AssetDatabase.TryGetGUIDAndLocalFileIdentifier(o, out string _, out long local);
            var src = PrefabUtility.GetCorrespondingObjectFromSource(o);
            long srcId = 0;
            string srcPath = null;
            if (src != null)
            {
                AssetDatabase.TryGetGUIDAndLocalFileIdentifier(src, out string _, out srcId);
                srcPath = AssetDatabase.GetAssetPath(src);
            }
            return Obj("path", path, "type", o.GetType().FullName, "localFileId", local,
                "targetObjectId", (long)g.targetObjectId, "targetPrefabId", (long)g.targetPrefabId,
                "sourceAsset", srcPath, "sourceFileId", srcId);
        }

        // --- reflection / SerializedObject helpers ---

        static Type FindType(string fullName)
        {
            foreach (var a in AppDomain.CurrentDomain.GetAssemblies())
            {
                var t = a.GetType(fullName, false);
                if (t != null) return t;
            }
            throw new Exception("type " + fullName + " not found (package missing?)");
        }

        static Component Add(GameObject go, string type)
        {
            var c = go.AddComponent(FindType(type));
            if (c == null) throw new Exception("AddComponent " + type + " on " + go.name + " returned null");
            return c;
        }

        static void Set(UnityEngine.Object o, Action<SerializedObject> edit)
        {
            var so = new SerializedObject(o);
            edit(so);
            so.ApplyModifiedPropertiesWithoutUndo();
        }

        static SerializedProperty P(SerializedObject so, string path) =>
            so.FindProperty(path) ?? throw new Exception("no serialized property " + path + " on " + so.targetObject.GetType().FullName);

        static object Call(Type type, object target, string method, params object[] args)
        {
            var m = type.GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static)
                .FirstOrDefault(x => x.Name == method && x.GetParameters().Length >= args.Length
                    && x.GetParameters().Skip(args.Length).All(p => p.IsOptional));
            if (m == null) throw new Exception(type.FullName + "." + method + " not found");
            var full = args.Concat(m.GetParameters().Skip(args.Length).Select(p => p.DefaultValue)).ToArray();
            return m.Invoke(target, full);
        }

        static Dictionary<string, object> Obj(params object[] kv)
        {
            var d = new Dictionary<string, object>();
            for (var i = 0; i + 1 < kv.Length; i += 2) d[(string)kv[i]] = kv[i + 1];
            return d;
        }
    }

    /// Minimal JSON writer (as in AvipackCheck.cs; Unity's JsonUtility can't write dictionaries).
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
