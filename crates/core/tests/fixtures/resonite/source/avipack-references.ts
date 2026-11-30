/**
 * Avipack task 021: build the Resonite reference item under one root slot "Avipack References".
 * Re-runnable: an existing "Avipack References" slot under Root is removed and rebuilt.
 *   npx tsx src/scripts/avipack-references.ts ws://localhost:51823 <texture folder>
 *   npx tsx src/scripts/avipack-references.ts ws://localhost:51823 --remove     (only removes the root slot)
 *
 * Contents (names / fields per avatar-maker doc/mapping.md):
 *   Model/Body       StaticMesh (imported with importMeshJSON) + SkinnedMeshRenderer, 5 submeshes, 5 materials,
 *                    6 bones, 3 blendshapes (Chest_Shrink_toggle, Belly_Bulge, Unused_Zero moves nothing),
 *                    DynamicBlendShapeDriver for the two used keys
 *   Model/Accessory  second skinned mesh (1 bone), toggled on/off by its slot's Active
 *   Model/Armature   Hips > Spine > Chest, Hips > Tail1 > Tail2 > Tail3; DynamicBoneChain on Tail1,
 *                    DynamicBoneSphereCollider on Hips and Spine
 *   Assets/Materials XiexeToon (cutout), PBS_Metallic (opaque), PBS_Specular (alpha), PBS_DualSidedMetallic (alpha clip),
 *                    PBS_DualSidedSpecular (opaque), XiexeToon double sided (accessory)
 *   Assets/Textures  StaticTexture2D per PNG (normal maps IsNormalMap)
 *   Context menu     RootContextMenuItem > ContextMenuItemSource + ContextMenuSubmenu, items:
 *                    Accessory (ButtonToggle on ValueField<bool>), Chest shrink (ButtonToggle), Belly bulge
 *                    (ButtonValueShift<float>, Delta 0.1, 0-1, WrapAround)
 *   Toggle logic     ValueCopy<bool> -> BooleanValueDriver<bool> (Accessory.Active),
 *                    ValueCopy<bool> -> BooleanValueDriver<float> (blendshape driver value), ValueCopy<float> (slider)
 *   (task 023)       Model/Hat A, Model/Hat B (accessory mesh again); Context menu/Hats submenu with an exclusive group:
 *                    ValueField<int> group state in Toggle logic, per item ButtonValueSet<int> (sets the group to its
 *                    index), ValueEqualityDriver<int> (group == index -> the item's ValueField<bool>),
 *                    BooleanValueDriver<int> on ButtonValueSet.SetValue (index, -1 when on: a second press turns it off).
 *                    Material swap toggle "Body swap": AssetMultiplexer<Material> on Body Materials[1]
 *                    (PBS metallic / Xiexe cutout), Index driven by BooleanValueDriver<int> from the toggle state.
 *                    State colour: on every toggle item a BooleanValueDriver<colorX> on ContextMenuItemSource.Color
 *                    (red off, green on), its State fed by a ValueCopy<bool> on the item slot
 */
import { join } from 'path';
import { v4 as uuidv4 } from 'uuid';
import { ResoniteLinkClient } from '../client.js';

const FE = '[FrooxEngine]FrooxEngine.';
const ROOT_NAME = 'Avipack References';
type V3 = [number, number, number];

// ---------- mesh data (Resonite: left-handed, Y up; front face = (p1-p0)x(p2-p0) along the normal, like Unity)
type Vtx = { position: any; normal: any; tangent: any; uvs: any[]; boneWeights: any[] };
const FACES: { n: V3; u: V3; v: V3 }[] = [
  { n: [1, 0, 0], u: [0, 0, -1], v: [0, 1, 0] }, { n: [-1, 0, 0], u: [0, 0, 1], v: [0, 1, 0] },
  { n: [0, 1, 0], u: [1, 0, 0], v: [0, 0, -1] }, { n: [0, -1, 0], u: [1, 0, 0], v: [0, 0, 1] },
  { n: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0] }, { n: [0, 0, -1], u: [-1, 0, 0], v: [0, 1, 0] },
];
const xyz = (p: V3) => ({ x: p[0], y: p[1], z: p[2] });
/** box from centre c and half sizes h; weights(p) gives the bone weights of a corner */
function box(verts: Vtx[], c: V3, h: V3, weights: (p: V3) => [number, number][]): number[] {
  const tris: number[] = [];
  for (const f of FACES) {
    const base = verts.length;
    const corners: [number, number][] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
    for (const [a, b] of corners) {
      const p: V3 = [0, 1, 2].map((i) => c[i] + (f.n[i] + f.u[i] * a + f.v[i] * b) * h[i]) as V3;
      verts.push({
        position: xyz(p), normal: xyz(f.n), tangent: { ...xyz(f.u), w: 1 },
        uvs: [{ $type: '2D', uv: { x: (a + 1) / 2, y: (b + 1) / 2 } }],
        boneWeights: weights(p).map(([boneIndex, weight]) => ({ boneIndex, weight })),
      });
    }
    tris.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
  return tris;
}
const tri = (t: number[]) => ({ $type: 'trianglesFlat', vertexIndices: t });

// bones: name, parent, world position (mesh space = model space, no rotation)
const BONES: { name: string; parent: string | null; pos: V3 }[] = [
  { name: 'Hips', parent: null, pos: [0, 0.15, 0] },
  { name: 'Spine', parent: 'Hips', pos: [0, 0.45, 0] },
  { name: 'Chest', parent: 'Spine', pos: [0, 0.75, 0] },
  { name: 'Tail1', parent: 'Hips', pos: [0, 0.15, -0.1] },
  { name: 'Tail2', parent: 'Tail1', pos: [0, 0.15, -0.3] },
  { name: 'Tail3', parent: 'Tail2', pos: [0, 0.15, -0.5] },
];
const bindPose = (p: V3) => ({ m00: 1, m01: 0, m02: 0, m03: -p[0], m10: 0, m11: 1, m12: 0, m13: -p[1],
  m20: 0, m21: 0, m22: 1, m23: -p[2], m30: 0, m31: 0, m32: 0, m33: 1 });

function bodyMesh() {
  const verts: Vtx[] = [];
  const sub: number[][] = [];
  // 0 hips box (top corners shared 50/50 with Spine), 1 spine box, 2 chest box, 3 tail1 box, 4 tail2 box
  sub.push(box(verts, [0, 0.15, 0], [0.15, 0.15, 0.1], (p) => (p[1] > 0.2 ? [[0, 0.5], [1, 0.5]] : [[0, 1]])));
  const spineStart = verts.length;
  sub.push(box(verts, [0, 0.45, 0], [0.15, 0.15, 0.1], () => [[1, 1]]));
  const chestStart = verts.length;
  sub.push(box(verts, [0, 0.75, 0], [0.15, 0.15, 0.1], () => [[2, 1]]));
  const chestEnd = verts.length;
  sub.push(box(verts, [0, 0.15, -0.2], [0.04, 0.04, 0.1], () => [[3, 1]]));
  sub.push(box(verts, [0, 0.15, -0.4], [0.03, 0.03, 0.1], () => [[4, 1]]));
  const zero = () => ({ x: 0, y: 0, z: 0 });
  const shrink = verts.map((v, i) => (i >= chestStart && i < chestEnd ? { x: -v.position.x * 0.5, y: 0, z: -v.position.z * 0.5 } : zero()));
  const bulge = verts.map((v, i) => (i >= spineStart && i < chestStart ? { x: v.position.x * 0.5, y: 0, z: v.position.z * 0.8 } : zero()));
  return {
    vertices: verts,
    submeshes: sub.map(tri),
    bones: BONES.map((b) => ({ name: b.name, bindPose: bindPose(b.pos) })),
    blendshapes: [
      { name: 'Chest_Shrink_toggle', frames: [{ position: 1, positionDeltas: shrink }] },
      { name: 'Belly_Bulge', frames: [{ position: 1, positionDeltas: bulge }] },
      { name: 'Unused_Zero', frames: [{ position: 1, positionDeltas: verts.map(zero) }] },
    ],
  };
}
function accessoryMesh() {
  const verts: Vtx[] = [];
  const t = box(verts, [0, 0.95, 0], [0.08, 0.05, 0.08], () => [[0, 1]]);
  return { vertices: verts, submeshes: [tri(t)], bones: [{ name: 'Chest', bindPose: bindPose([0, 0.75, 0]) }], blendshapes: [] };
}

/** importMeshRawData message + binary payload (JSON importMeshJSON rejects UVs in this ResoniteLink build).
 *  Payload order (ImportMeshRawData.ComputeBufferOffsets): positions f3, normals f3, tangents f4, [colors], uv channels,
 *  bone weights (vertexCount x boneWeightCount of int index + float weight), submesh indices i32, blendshape frame deltas f3. */
const BW = 2;
function toRaw(m: any) {
  const n = m.vertices.length;
  const f32: number[] = [];
  const i32at: Set<number> = new Set();
  for (const v of m.vertices) f32.push(v.position.x, v.position.y, v.position.z);
  for (const v of m.vertices) f32.push(v.normal.x, v.normal.y, v.normal.z);
  for (const v of m.vertices) f32.push(v.tangent.x, v.tangent.y, v.tangent.z, v.tangent.w);
  for (const v of m.vertices) f32.push(v.uvs[0].uv.x, v.uvs[0].uv.y);
  for (const v of m.vertices) for (let k = 0; k < BW; k++) { const w = v.boneWeights[k]; i32at.add(f32.length); f32.push(w ? w.boneIndex : 0); f32.push(w ? w.weight : 0); }
  for (const sm of m.submeshes) for (const ix of sm.vertexIndices) { i32at.add(f32.length); f32.push(ix); }
  for (const bs of m.blendshapes) for (const fr of bs.frames) for (const d of fr.positionDeltas) f32.push(d.x, d.y, d.z);
  const buf = Buffer.alloc(f32.length * 4);
  f32.forEach((x, i) => (i32at.has(i) ? buf.writeInt32LE(x, i * 4) : buf.writeFloatLE(x, i * 4)));
  const msg = { $type: 'importMeshRawData', vertexCount: n, hasNormals: true, hasTangents: true, hasColors: false, boneWeightCount: BW,
    uvChannelDimensions: [2], submeshes: m.submeshes.map((sm: any) => ({ $type: 'triangles', triangleCount: sm.vertexIndices.length / 3 })),
    blendshapes: m.blendshapes.map((bs: any) => ({ name: bs.name, hasNormalDeltas: false, hasTangentDeltas: false, frames: bs.frames.map((fr: any) => ({ position: fr.position })) })),
    bones: m.bones };
  return { msg, buf };
}

// ---------- helpers
const f = (v: number) => ({ $type: 'float', value: v });
const b = (v: boolean) => ({ $type: 'bool', value: v });
const s = (v: string) => ({ $type: 'string', value: v });
const ref = (id: string) => ({ $type: 'reference', targetId: id });
const en = (v: string, t: string) => ({ $type: 'enum', value: v, enumType: t });
const col = (r: number, g: number, bl: number, a = 1) => ({ $type: 'colorX', value: { r, g, b: bl, a, profile: 'sRGB' } });

async function main() {
  const [url, texDir] = process.argv.slice(2);
  if (!url || !texDir) throw new Error('usage: <ws-url> <texture folder> | --remove');
  const c = new ResoniteLinkClient({ url });
  await c.connect();
  const send = (m: any, payload?: Buffer) => (c as any).sendMessage({ ...m, messageId: uuidv4() }, payload);
  const ok = (r: any, what: string) => { if (!r.success) throw new Error(`${what}: ${r.errorInfo}`); return r; };
  const add = async (slot: string, type: string) => ok(await c.addComponent({ containerSlotId: slot, componentType: FE + type }), 'add ' + type).entityId as string;
  const members = async (id: string) => ((await c.getComponent(id)) as any).data.members as Record<string, any>;
  const upd = async (id: string, m: any) => ok(await c.updateComponent({ id, members: m }), 'update ' + id);
  const slot = async (parent: string, name: string, pos?: V3) =>
    ok(await c.addSlot({ parentId: parent, name, position: pos ? xyz(pos) : undefined }), 'slot ' + name).entityId as string;
  /** set a reference list in two passes (elements added first come back with a null target) */
  const setRefList = async (comp: string, field: string, targets: string[]) => {
    await upd(comp, { [field]: { $type: 'list', elements: targets.map((t) => ref(t)) } });
    const els = (await members(comp))[field].elements;
    await upd(comp, { [field]: { $type: 'list', elements: els.map((e: any, i: number) => ({ $type: 'reference', id: e.id, targetId: targets[i] })) } });
  };

  try {
    const root: any = (await c.getSlot({ slotId: 'Root', depth: 1 })).data;
    for (const ch of root.children ?? []) if (ch.name?.value === ROOT_NAME) { await c.removeSlot(ch.id); console.log('removed old', ch.id); }
    if (texDir === '--remove') return;
    const user = (root.children ?? []).find((ch: any) => /^User /.test(ch.name?.value ?? ''));
    const up = user?.position?.value ?? { x: 0, y: 0, z: 0 };
    const top = await slot('Root', ROOT_NAME, [up.x, up.y, up.z + 1]);

    // ---- assets: textures and materials
    const assets = await slot(top, 'Assets');
    const texSlot = await slot(assets, 'Textures');
    const matSlot = await slot(assets, 'Materials');
    const tex: Record<string, string> = {};
    const SRGB = new Set(['xiexe_albedo', 'metallic_albedo', 'specular_albedo', 'dsmetallic_albedo', 'dsspecular_albedo', 'emission']);
    for (const name of [...SRGB, 'normal', 'metallicgloss', 'metallic', 'specular', 'occlusion', 'height', 'outlinemask', 'shadowrampmask']) {
      const imp: any = ok(await c.importTexture2DFile({ filePath: join(texDir, name + '.png') }), 'texture ' + name);
      const ts = await slot(texSlot, name);
      const id = await add(ts, 'StaticTexture2D');
      await upd(id, { URL: { $type: 'Uri', value: imp.assetURL }, IsNormalMap: b(name === 'normal'),
        PreferredProfile: { $type: 'enum?', value: SRGB.has(name) ? 'sRGB' : 'Linear', enumType: 'ColorProfile' } });
      tex[name] = id;
    }
    const mat = async (label: string, type: string, m: any) => {
      const ms = await slot(matSlot, label);
      const id = await add(ms, type);
      await upd(id, m);
      return id;
    };
    const xiexe = await mat('Xiexe cutout', 'XiexeToonMaterial', {
      MainTexture: ref(tex.xiexe_albedo), Color: col(1, 1, 1), NormalMap: ref(tex.normal), MetallicGlossMap: ref(tex.metallicgloss),
      EmissionMap: ref(tex.emission), EmissionColor: col(1, 1, 1), OcclusionMap: ref(tex.occlusion),
      OutlineMask: ref(tex.outlinemask), Outline: en('Lit', 'OutlineStyle'), OutlineWidth: f(0.3), OutlineColor: col(0, 0, 0),
      ShadowRampMask: ref(tex.shadowrampmask), BlendMode: en('Cutout', 'BlendMode'), AlphaClip: f(0.5), Culling: en('Back', 'Culling') });
    const pbsMetal = await mat('PBS metallic opaque', 'PBS_Metallic', {
      AlbedoTexture: ref(tex.metallic_albedo), AlbedoColor: col(1, 1, 1), NormalMap: ref(tex.normal), MetallicMap: ref(tex.metallic),
      EmissiveMap: ref(tex.emission), EmissiveColor: col(1, 1, 1), OcclusionMap: ref(tex.occlusion), HeightMap: ref(tex.height),
      BlendMode: en('Opaque', 'BlendMode') });
    const pbsSpec = await mat('PBS specular alpha', 'PBS_Specular', {
      AlbedoTexture: ref(tex.specular_albedo), AlbedoColor: col(1, 1, 1), NormalMap: ref(tex.normal), SpecularMap: ref(tex.specular),
      SpecularColor: col(1, 1, 1), EmissiveMap: ref(tex.emission), EmissiveColor: col(1, 1, 1), OcclusionMap: ref(tex.occlusion),
      BlendMode: en('Alpha', 'BlendMode') });
    const dsMetal = await mat('PBS dual-sided metallic alpha clip', 'PBS_DualSidedMetallic', {
      AlbedoTexture: ref(tex.dsmetallic_albedo), AlbedoColor: col(1, 1, 1), NormalMap: ref(tex.normal), MetallicMap: ref(tex.metallic),
      EmissiveMap: ref(tex.emission), OcclusionMap: ref(tex.occlusion), Culling: en('Off', 'Culling'),
      AlphaHandling: en('AlphaClip', 'AlphaHandling'), AlphaClip: f(0.5) });
    const dsSpec = await mat('PBS dual-sided specular opaque', 'PBS_DualSidedSpecular', {
      AlbedoTexture: ref(tex.dsspecular_albedo), AlbedoColor: col(1, 1, 1), NormalMap: ref(tex.normal), SpecularMap: ref(tex.specular),
      EmissiveMap: ref(tex.emission), OcclusionMap: ref(tex.occlusion), Culling: en('Off', 'Culling'), AlphaHandling: en('Opaque', 'AlphaHandling') });
    const xiexeDouble = await mat('Xiexe double sided opaque', 'XiexeToonMaterial', {
      MainTexture: ref(tex.xiexe_albedo), Color: col(0.8, 0.9, 1), BlendMode: en('Opaque', 'BlendMode'), Culling: en('Off', 'Culling') });

    // ---- armature
    const model = await slot(top, 'Model');
    const armature = await slot(model, 'Armature');
    const boneSlot: Record<string, string> = {};
    for (const bn of BONES) {
      const parent = bn.parent ? BONES.find((x) => x.name === bn.parent)! : null;
      const local: V3 = parent ? [0, 1, 2].map((i) => bn.pos[i] - parent.pos[i]) as V3 : bn.pos;
      boneSlot[bn.name] = await slot(parent ? boneSlot[parent.name] : armature, bn.name, local);
    }

    // ---- meshes
    const meshSlot = async (name: string, data: any, mats: string[], bones: string[]) => {
      const raw = toRaw(data);
      const r: any = ok(await send(raw.msg, raw.buf), 'mesh ' + name);
      const ms = await slot(model, name);
      const sm = await add(ms, 'StaticMesh');
      await upd(sm, { URL: { $type: 'Uri', value: r.assetURL } });
      const smr = await add(ms, 'SkinnedMeshRenderer');
      await upd(smr, { Mesh: ref(sm) });
      await setRefList(smr, 'Materials', mats);
      await setRefList(smr, 'Bones', bones.map((n) => boneSlot[n]));
      return { slot: ms, smr, url: r.assetURL };
    };
    const body = await meshSlot('Body', bodyMesh(), [xiexe, pbsMetal, pbsSpec, dsMetal, dsSpec], BONES.map((x) => x.name));
    const acc = await meshSlot('Accessory', accessoryMesh(), [xiexeDouble], ['Chest']);
    const hatA = await meshSlot('Hat A', accessoryMesh(), [xiexeDouble], ['Chest']);
    const hatB = await meshSlot('Hat B', accessoryMesh(), [dsSpec], ['Chest']);

    // blendshape weights appear once the mesh asset has loaded
    let weights: any[] = [];
    for (let i = 0; i < 40 && weights.length < 3; i++) { await new Promise((r) => setTimeout(r, 250)); weights = (await members(body.smr)).BlendShapeWeights?.elements ?? []; }
    const bsd = await add(body.slot, 'DynamicBlendShapeDriver');
    await upd(bsd, { Renderer: ref(body.smr), BlendShapes: { $type: 'list', elements: ['Chest_Shrink_toggle', 'Belly_Bulge'].map((n) => ({
      $type: 'syncObject', members: { BlendShapeName: s(n), Value: f(0) } })) } });
    let bsEls = (await members(bsd)).BlendShapes.elements;
    if (bsEls.some((e: any) => !e.members?.BlendShapeName?.value)) {
      await upd(bsd, { BlendShapes: { $type: 'list', elements: bsEls.map((e: any, i: number) => ({ $type: 'syncObject', id: e.id, members: {
        BlendShapeName: { $type: 'string', id: e.members.BlendShapeName.id, value: ['Chest_Shrink_toggle', 'Belly_Bulge'][i] } } })) } });
      bsEls = (await members(bsd)).BlendShapes.elements;
    }

    // ---- dynamic bones
    const colliders: string[] = [];
    for (const [bn, r] of [['Hips', 0.12], ['Spine', 0.1]] as [string, number][]) {
      const id = await add(boneSlot[bn], 'DynamicBoneSphereCollider');
      await upd(id, { Radius: f(r) });
      colliders.push(id);
    }
    const chain = await add(boneSlot.Tail1, 'DynamicBoneChain');
    const chainBones = ['Tail2', 'Tail3'];
    const boneEl = (n: string, id?: string, m?: any) => ({ $type: 'syncObject', ...(id ? { id } : {}), members: {
      BoneSlot: { $type: 'reference', ...(m ? { id: m.BoneSlot.id } : {}), targetId: boneSlot[n] },
      OrigPosition: { $type: 'float3', ...(m ? { id: m.OrigPosition.id } : {}), value: { x: 0, y: 0, z: -0.2 } },
      OrigRotation: { $type: 'floatQ', ...(m ? { id: m.OrigRotation.id } : {}), value: { x: 0, y: 0, z: 0, w: 1 } },
      RadiusModifier: { $type: 'float', ...(m ? { id: m.RadiusModifier.id } : {}), value: 1 } } });
    await upd(chain, { Inertia: f(0.16), InertiaForce: f(2), Damping: f(6), Elasticity: f(60), Stiffness: f(0.1),
      Gravity: { $type: 'float3', value: { x: 0, y: -0.5, z: 0 } }, UseUserGravityDirection: b(false), BaseBoneRadius: f(0.03),
      MaxStretchRatio: f(1.2), IsGrabbable: b(true), CollideWithOwnBody: b(false), Bones: { $type: 'list', elements: chainBones.map((n) => boneEl(n)) } });
    const cEls = (await members(chain)).Bones.elements;
    if (cEls.some((e: any) => !e.members?.BoneSlot?.targetId))
      await upd(chain, { Bones: { $type: 'list', elements: cEls.map((e: any, i: number) => boneEl(chainBones[i], e.id, e.members)) } });
    await setRefList(chain, 'StaticColliders', colliders);

    // ---- context menu
    const cm = await slot(top, 'Context menu');
    const cmSrc = await add(cm, 'ContextMenuItemSource');
    await upd(cmSrc, { Label: s('Avipack test'), Color: col(0.37, 0.25, 0.9) });
    const cmSub = await add(cm, 'ContextMenuSubmenu');
    await upd(cmSub, { ItemsRoot: ref(cm) });
    const rci = await add(cm, 'RootContextMenuItem');
    await upd(rci, { Item: ref(cmSrc) });
    const item = async (name: string, color: any, parent = cm) => {
      const it = await slot(parent, name);
      const src = await add(it, 'ContextMenuItemSource');
      await upd(src, { Label: s(name), Color: color });
      return it;
    };
    /** red / green item colour from a toggle state */
    const stateColour = async (it: string, state: string) => {
      const src = ((await c.getSlot({ slotId: it, depth: 0, includeComponentData: true })) as any).data.components
        .find((x: any) => /ContextMenuItemSource/.test(x.componentType));
      const cd = await add(it, 'BooleanValueDriver<colorX>');
      await upd(cd, { TargetField: ref(src.members.Color.id), FalseValue: col(0.8, 0.2, 0.2), TrueValue: col(0.2, 0.8, 0.3) });
      const vc = await add(it, 'ValueCopy<bool>');
      await upd(vc, { Source: ref(state), Target: ref((await members(cd)).State.id), WriteBack: b(false) });
    };
    const toggle = async (name: string, start: boolean) => {
      const it = await item(name, col(0.2, 0.8, 0.3));
      const vf = await add(it, 'ValueField<bool>');
      await upd(vf, { Value: b(start) });
      const bt = await add(it, 'ButtonToggle');
      const v = (await members(vf)).Value.id;
      await upd(bt, { TargetValue: ref(v) });
      await stateColour(it, v);
      return v;
    };
    const accState = await toggle('Accessory', true);
    const shrinkState = await toggle('Chest shrink', false);
    const sl = await item('Belly bulge', col(0.9, 0.6, 0.2));
    const sf = await add(sl, 'ValueField<float>');
    const sv = (await members(sf)).Value.id;
    const shift = await add(sl, 'ButtonValueShift<float>');
    await upd(shift, { TargetValue: ref(sv), Delta: f(0.1), Min: f(0), Max: f(1), WrapAround: b(true) });
    const swapState = await toggle('Body swap', false);
    // exclusive group in a submenu
    const hats = await slot(cm, 'Hats');
    const hatsSrc = await add(hats, 'ContextMenuItemSource');
    await upd(hatsSrc, { Label: s('Hats'), Color: col(0.37, 0.25, 0.9) });
    const hatsSub = await add(hats, 'ContextMenuSubmenu');
    await upd(hatsSub, { ItemsRoot: ref(hats) });
    const groupItem = async (name: string) => {
      const it = await item(name, col(0.2, 0.8, 0.3), hats);
      const vf = await add(it, 'ValueField<bool>');
      const set = await add(it, 'ButtonValueSet<int>');
      const state = (await members(vf)).Value.id as string;
      await stateColour(it, state);
      return { state, set };
    };
    const hatItems = [await groupItem('Hat A'), await groupItem('Hat B')];

    // ---- toggle logic
    const logic = await slot(top, 'Toggle logic');
    const copy = async (type: 'bool' | 'float', from: string, to: string) => {
      const vc = await add(logic, `ValueCopy<${type}>`);
      await upd(vc, { Source: ref(from), Target: ref(to), WriteBack: b(false) });
    };
    const accActive = ((await c.getSlot({ slotId: acc.slot, depth: 0 })) as any).data.isActive.id;
    const d1 = await add(logic, 'BooleanValueDriver<bool>');
    await upd(d1, { TargetField: ref(accActive), FalseValue: b(false), TrueValue: b(true) });
    await copy('bool', accState, (await members(d1)).State.id);
    const d2 = await add(logic, 'BooleanValueDriver<float>');
    await upd(d2, { TargetField: ref(bsEls[0].members.Value.id), FalseValue: f(0), TrueValue: f(1) });
    await copy('bool', shrinkState, (await members(d2)).State.id);
    await copy('float', sv, bsEls[1].members.Value.id);
    // material swap
    const mats = (await members(body.smr)).Materials.elements;
    const mux = await add(logic, 'AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>');
    await upd(mux, { Target: ref(mats[1].id), Index: { $type: 'int', value: 0 } });
    await setRefList(mux, 'Assets', [pbsMetal, xiexe]);
    const d3 = await add(logic, 'BooleanValueDriver<int>');
    await upd(d3, { TargetField: ref((await members(mux)).Index.id), FalseValue: { $type: 'int', value: 0 }, TrueValue: { $type: 'int', value: 1 } });
    await copy('bool', swapState, (await members(d3)).State.id);
    // exclusive group: Hat A on at start (index 0)
    const group = await add(logic, 'ValueField<int>');
    await upd(group, { Value: { $type: 'int', value: 0 } });
    const groupValue = (await members(group)).Value.id;
        for (const [i, [h, hat]] of ([[hatItems[0], hatA], [hatItems[1], hatB]] as const).entries()) {
      await upd(h.set, { TargetValue: ref(groupValue), SetValue: { $type: 'int', value: i } });
      const eq = await add(logic, 'ValueEqualityDriver<int>');
      await upd(eq, { TargetValue: ref(groupValue), Reference: { $type: 'int', value: i }, Target: ref(h.state) });
      const sd = await add(logic, 'BooleanValueDriver<int>');
      await upd(sd, { TargetField: ref((await members(h.set)).SetValue.id), FalseValue: { $type: 'int', value: i }, TrueValue: { $type: 'int', value: -1 } });
      await copy('bool', h.state, (await members(sd)).State.id);
      const active = ((await c.getSlot({ slotId: hat.slot, depth: 0 })) as any).data.isActive.id;
      const ad = await add(logic, 'BooleanValueDriver<bool>');
      await upd(ad, { TargetField: ref(active), FalseValue: b(false), TrueValue: b(true) });
      await copy('bool', h.state, (await members(ad)).State.id);
    }

    console.log(JSON.stringify({ root: top, bodyMesh: body.url, accessoryMesh: acc.url, blendShapeWeights: weights.length,
      materials: 6, textures: Object.keys(tex).length, bones: BONES.length }));
  } finally { c.disconnect(); }
  process.exit(0);
}
main().catch((e) => { console.error(e); process.exit(1); });
