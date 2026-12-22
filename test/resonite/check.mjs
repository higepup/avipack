#!/usr/bin/env node
// Dev test (task 029, doc/testing/resonite.md): check a generated .resonitepackage in the user's running Resonite
// world through ResoniteLink. Node 22+, no dependencies (built-in WebSocket).
//
//   node test/resonite/check.mjs --url ws://localhost:<port> --dump <pkg.dump.json> --report <report.json>
//        [--timeout <s>] [--keep]
//   node test/resonite/check.mjs --world <saved .world.json> --dump <pkg.dump.json> --report <report.json>
//   node test/resonite/check.mjs --self-test --dump <pkg.dump.json>
//
// <pkg.dump.json> comes from `cargo run -p avipack-core --example resonite_package_dump -- <package> <out>`.
// ResoniteLink can't import a package, so the user drops it into the world once the script asks; the script
// waits for a new child of Root with the package's name, compares it with the package, exercises every menu
// state (ValueField a Button* component targets), restores the states and removes the item again. It only
// reads the world, writes the item's own state fields and removes the item it waited for: nothing else.

import { readFileSync, writeFileSync } from 'node:fs';

// ------------------------------------------------------------------------------------------------ arguments
const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : undefined; };
const flag = (name) => argv.includes(name);
const dumpPath = opt('--dump');
if (!dumpPath) usage();
const dump = JSON.parse(readFileSync(dumpPath, 'utf8'));
const reportPath = opt('--report');
const timeoutS = Number(opt('--timeout') ?? 600);
function usage() {
  console.error('usage: check.mjs (--url ws://localhost:<port> | --world <file> | --self-test) --dump <dump.json> [--report <out.json>] [--timeout <s>] [--keep]');
  process.exit(2);
}

// ------------------------------------------------------------------------------------------------ type names
// Resonite / ResoniteLink write types as "[FrooxEngine]FrooxEngine.ValueField<bool>", sometimes with .NET names
// for the generic arguments: compare the short form.
const NET = { Boolean: 'bool', Single: 'float', Double: 'double', Int32: 'int', Int64: 'long', String: 'string', Byte: 'byte', UInt32: 'uint', UInt64: 'ulong' };
export function shortType(t) {
  return String(t)
    .replace(/\[[^\]<>]*\]/g, '')
    .replace(/\b(FrooxEngine|Elements\.Core|Elements\.Assets|System|Renderite\.Shared)\./g, '')
    .replace(/\b(Boolean|Single|Double|Int32|Int64|String|Byte|UInt32|UInt64)\b/g, (m) => NET[m])
    .replace(/\s+/g, '');
}

// ------------------------------------------------------------------------------------------------ normal form
// Both trees become: node {name, fields: {name, active, ...: M}, components: [{type, id, members}], children}
// M = {kind: 'value'|'ref'|'list'|'object', id, value | target | elements | members, $type}
const SLOT_FIELDS = { Name: 'name', Active: 'active', Tag: 'tag', Position: 'position', Rotation: 'rotation', Scale: 'scale', OrderOffset: 'orderOffset' };
const GUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function packageIds(slot, ids = new Set()) {
  const walk = (v) => {
    if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v === 'object') {
      if (typeof v.ID === 'string') ids.add(v.ID);
      for (const [k, x] of Object.entries(v)) if (k !== 'ID') walk(x);
    }
  };
  walk(slot);
  return ids;
}

export function fromPackage(d) {
  const ids = packageIds(d.tree);
  const member = (x) => {
    if (x && typeof x === 'object' && !Array.isArray(x) && 'ID' in x && 'Data' in x) {
      const v = x.Data;
      if (Array.isArray(v) && (v.length === 0 || (v[0] && typeof v[0] === 'object' && !Array.isArray(v[0]) && 'ID' in v[0])))
        return { kind: 'list', id: x.ID, elements: v.map(member) };
      if (v && typeof v === 'object' && !Array.isArray(v)) return { kind: 'object', id: x.ID, members: members(v) };
      if (typeof v === 'string' && GUID.test(v) && ids.has(v)) return { kind: 'ref', id: x.ID, target: v };
      return { kind: 'value', id: x.ID, value: v };
    }
    if (x && typeof x === 'object' && !Array.isArray(x)) return { kind: 'object', id: x.ID, members: members(x) };
    return { kind: 'value', value: x };
  };
  const members = (o) => {
    const out = {};
    for (const [k, v] of Object.entries(o)) {
      if (k === 'ID' || k === 'persistent-ID' || k.endsWith('-ID')) continue;
      out[k] = member(v);
    }
    return out;
  };
  const slot = (s) => {
    const fields = {};
    for (const [k, f] of Object.entries(SLOT_FIELDS)) if (s[k]) fields[f] = member(s[k]);
    return {
      id: s.ID,
      name: s.Name?.Data ?? null,
      fields,
      components: (s.Components?.Data ?? []).map((c) => ({ type: shortType(d.types[c.Type]), id: c.Data.ID, members: members(c.Data) })),
      children: (s.Children ?? []).map(slot),
    };
  };
  return slot(d.tree);
}

export function fromWorld(w) {
  const member = (x) => {
    if (!x || typeof x !== 'object') return { kind: 'value', value: x };
    if (x.$type === 'empty') return null;
    // a dictionary (BipedRig.Bones) comes as an object of entries; the package keeps it as one too
    if ('elements' in x && x.elements && !Array.isArray(x.elements))
      return { kind: 'object', id: x.id, $type: x.$type, members: members(x.elements) };
    if ('elements' in x) return { kind: 'list', id: x.id, $type: x.$type, elements: (x.elements ?? []).map(member) };
    if ('members' in x) return { kind: 'object', id: x.id, $type: x.$type, members: members(x.members) };
    if ('targetId' in x || x.$type === 'reference') return { kind: 'ref', id: x.id, $type: x.$type, target: x.targetId ?? null };
    // an array value (VRIK's `defaultLocalPositions`, `float3[]`) comes as `values`
    return { kind: 'value', id: x.id, $type: x.$type, value: Array.isArray(x.values) ? x.values : x.value };
  };
  const members = (o) => {
    const out = {};
    for (const [k, v] of Object.entries(o ?? {})) { const m = member(v); if (m) out[k] = m; }
    return out;
  };
  const WF = { name: 'name', isActive: 'active', tag: 'tag', position: 'position', rotation: 'rotation', scale: 'scale', orderOffset: 'orderOffset' };
  const slot = (s) => {
    const fields = {};
    for (const [k, f] of Object.entries(WF)) if (s[k]) fields[f] = member(s[k]);
    return {
      id: s.id,
      name: s.name?.value ?? null,
      fields,
      components: (s.components ?? []).map((c) => ({ type: shortType(c.componentType), rawType: c.componentType, id: c.id, members: members(c.members) })),
      children: (s.children ?? []).map(slot),
    };
  };
  return slot(w);
}

// ------------------------------------------------------------------------------------------------ locations
// A location names a slot / component / member by path, so both trees can be compared: "/Item/Model/Body",
// "/Item/Model/Body#SkinnedMeshRenderer", "...#SkinnedMeshRenderer.Materials[1]", "/Item.@active".
// Siblings with the same name get "~n", components of the same type on a slot "[n]".
export function index(root) {
  const byId = new Map(); // id -> location
  const slots = []; // {loc, node}
  const comps = []; // {loc, slotLoc, comp}
  const leaves = []; // {loc, m}
  const walkMember = (loc, m) => {
    if (!m) return;
    if (m.id) byId.set(m.id, loc);
    if (m.kind === 'list') m.elements.forEach((e, i) => walkMember(`${loc}[${i}]`, e));
    else if (m.kind === 'object') for (const [k, x] of Object.entries(m.members)) walkMember(`${loc}.${k}`, x);
    else leaves.push({ loc, m });
  };
  const walk = (node, loc) => {
    if (node.id) byId.set(node.id, loc);
    slots.push({ loc, node });
    for (const [k, m] of Object.entries(node.fields)) walkMember(`${loc}.@${k}`, m);
    const seen = {};
    for (const c of node.components) {
      const n = (seen[c.type] = (seen[c.type] ?? -1) + 1);
      const cl = `${loc}#${c.type}${n ? `[${n}]` : ''}`;
      if (c.id) byId.set(c.id, cl);
      comps.push({ loc: cl, slotLoc: loc, comp: c });
      for (const [k, m] of Object.entries(c.members)) walkMember(`${cl}.${k}`, m);
    }
    const names = {};
    for (const ch of node.children) {
      const n = (names[ch.name] = (names[ch.name] ?? -1) + 1);
      walk(ch, `${loc}/${ch.name}${n ? `~${n}` : ''}`);
    }
  };
  walk(root, `/${root.name}`);
  const at = new Map();
  for (const l of leaves) at.set(l.loc, l.m);
  return { byId, slots, comps, leaves, at, compAt: new Map(comps.map((c) => [c.loc, c])), slotAt: new Map(slots.map((s) => [s.loc, s])) };
}

const refLoc = (ix, target) => (target == null ? null : ix.byId.get(target) ?? 'outside');

// normalise a value for comparing: vectors / colours as arrays, numbers rounded
function norm(v) {
  if (v && typeof v === 'object' && !Array.isArray(v)) {
    const order = ['x', 'y', 'z', 'w', 'r', 'g', 'b', 'a'];
    const keys = [...order.filter((k) => k in v), ...Object.keys(v).filter((k) => !order.includes(k) && k !== '$type')];
    return keys.map((k) => v[k]);
  }
  return v;
}
function same(a, b) {
  a = norm(a); b = norm(b);
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b)) return false;
    // a colour may carry a profile in one form and not the other
    const n = Math.min(a.length, b.length);
    if (Math.abs(a.length - b.length) > 1) return false;
    for (let i = 0; i < n; i++) if (!same(a[i], b[i])) return false;
    return true;
  }
  if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) <= 1e-4 * Math.max(1, Math.abs(a), Math.abs(b));
  if (typeof a === 'string' && typeof b === 'string') return a === b;
  if (a == null && b == null) return true;
  if (typeof a === 'number' && typeof b === 'string') return false;
  return a === b;
}
const show = (v) => { const s = JSON.stringify(norm(v)); return s && s.length > 120 ? s.slice(0, 117) + '...' : s; };

// ------------------------------------------------------------------------------------------------ comparison
// Differences Resonite makes on its own when it loads an item; listed in the report, not failures.
export const EXPECTED_DIFFS = [
  // a dropped item is placed in front of the user
  { re: /^\/[^/]+\.@(position|rotation|scale)$/, why: 'the dropped item is placed by Resonite' },
  // asset URLs become local / resdb URLs once imported
  { re: /\.URL$/, pkg: /^@?packdb:/, why: 'asset URLs are rewritten on import (packdb -> local / resdb)' },
  // the avatar setup (038): the importing user becomes the owner (`ReassignUserOnPackageImport`)
  { re: /#CommonAvatar\.SimpleAvatarProtection\.User\.(User|_userId)$/, why: 'avatar protection is reassigned to the importing user' },
  // Resonite keeps the avatar's VRIKAvatar off while nobody wears it
  { re: /#FinalIK\.VRIKAvatar\.Enabled$/, why: 'VRIKAvatar is off until the avatar is equipped' },
];

export function compare(pkgRoot, worldRoot) {
  const P = index(pkgRoot), W = index(worldRoot);
  // a reference to an id the package doesn't hold (Resonite's own assets, e.g. Xiexe's default shadow ramp)
  const pkgOutside = (v) => (typeof v === 'string' && GUID.test(v) && !P.byId.has(v) ? 'outside' : null);
  const failures = [], expected = [], info = [];
  // the slots a DynamicBoneChain moves: their transforms are run-time state
  const boneSlots = new Set();
  const refsIn = (m) => {
    if (!m) return;
    if (m.kind === 'ref') { const l = refLoc(P, m.target); if (l && l !== 'outside') boneSlots.add(l.includes('#') ? l.split('#')[0] : l.replace(/\.@\w+$/, '')); }
    for (const e of m.elements ?? []) refsIn(e);
    for (const e of Object.values(m.members ?? {})) refsIn(e);
  };
  for (const { loc, comp } of P.comps) if (/#DynamicBoneChain/.test(loc)) for (const m of Object.values(comp.members)) refsIn(m);
  const dynamicBoneSlot = (loc) => /\.@(position|rotation)$/.test(loc) && boneSlots.has(loc.replace(/\.@\w+$/, ''));
  // slots
  for (const { loc } of P.slots) if (!W.slotAt.has(loc)) failures.push({ what: 'slot missing', at: loc });
  for (const { loc } of W.slots) if (!P.slotAt.has(loc)) info.push({ what: 'slot added by Resonite', at: loc });
  // components
  for (const { loc } of P.comps) if (!W.compAt.has(loc)) failures.push({ what: 'component missing', at: loc });
  for (const { loc } of W.comps) if (!P.compAt.has(loc)) info.push({ what: 'component added by Resonite', at: loc });
  // members
  const missingMembers = {};
  for (const { loc, m } of P.leaves) {
    const w = W.at.get(loc);
    const owner = loc.replace(/\.[^.#]*$/, '');
    if (!w) {
      if (P.compAt.has(owner.split('.')[0]) && W.compAt.has(owner.split('.')[0])) {
        const t = loc.match(/#([^.[]+)/)?.[1] ?? 'slot';
        const name = loc.slice(loc.indexOf('.', loc.indexOf('#')) + 1).replace(/\[\d+\]/g, '[]');
        (missingMembers[`${t}.${name}`] ??= 0);
        missingMembers[`${t}.${name}`]++;
      }
      continue;
    }
    if (m.kind === 'ref' || w.kind === 'ref') {
      const a = m.kind === 'ref' ? refLoc(P, m.target) : m.value == null ? null : pkgOutside(m.value) ?? `value ${show(m.value)}`;
      const b = w.kind === 'ref' ? refLoc(W, w.target) : w.value == null ? null : `value ${show(w.value)}`;
      if (a !== b && !(a === 'outside' && b === 'outside')) {
        const rule = EXPECTED_DIFFS.find((r) => !r.pkg && r.re.test(loc));
        if (rule) expected.push({ at: loc, package: a, world: b, why: rule.why });
        else failures.push({ what: 'reference differs', at: loc, package: a, world: b });
      }
      continue;
    }
    if (!same(m.value, w.value)) {
      const rule = EXPECTED_DIFFS.find((r) => r.re.test(loc) && (!r.pkg || r.pkg.test(String(m.value))))
        ?? (dynamicBoneSlot(loc) ? { why: 'a dynamic bone moves its slot' } : null);
      const d = { at: loc, package: show(m.value), world: show(w.value) };
      if (rule) expected.push({ ...d, why: rule.why });
      else failures.push({ what: 'value differs', ...d });
    }
  }
  // list lengths
  for (const { loc, comp } of P.comps) {
    const wc = W.compAt.get(loc);
    if (!wc) continue;
    for (const [k, m] of Object.entries(comp.members)) {
      const w = wc.comp.members[k];
      if (m.kind === 'list' && w?.kind === 'list' && m.elements.length !== w.elements.length)
        failures.push({ what: 'list length differs', at: `${loc}.${k}`, package: m.elements.length, world: w.elements.length });
    }
  }
  for (const [k, n] of Object.entries(missingMembers)) info.push({ what: 'member not reported by ResoniteLink', member: k, count: n });
  return { failures, expected, info, P, W };
}

// ------------------------------------------------------------------------------------------------ summary
function meshOf(P, rendererLoc) {
  const c = P.compAt.get(rendererLoc)?.comp;
  const mesh = c && refLoc(P, c.members.Mesh?.target);
  const url = mesh && P.compAt.get(mesh)?.comp.members.URL?.value;
  const hash = String(url ?? '').match(/[0-9a-f]{64}/)?.[0];
  return hash ? dump.meshes[hash] : undefined;
}
const val = (m) => (m?.kind === 'value' ? norm(m.value) : m?.kind === 'ref' ? m.target : undefined);

export function summary(P, W) {
  const ix = W ?? P;
  const ref = (m) => (m?.kind === 'ref' ? refLoc(ix, m.target) : null);
  const out = { slots: ix.slots.length, components: ix.comps.length, hierarchy: [], meshes: [], materials: [], textures: [], dynamicBones: [], colliders: [], menu: [] };
  for (const { loc, node } of ix.slots)
    out.hierarchy.push({ at: loc, active: val(node.fields.active), components: node.components.map((c) => c.type) });
  for (const { loc, comp } of ix.comps) {
    const m = comp.members;
    if (comp.type === 'SkinnedMeshRenderer' || comp.type === 'MeshRenderer') {
      const mesh = meshOf(P, loc);
      const meshComp = ix.compAt.get(ref(m.Mesh))?.comp;
      out.meshes.push({
        at: loc, mesh: ref(m.Mesh), meshUrl: val(meshComp?.members.URL) ?? null,
        materials: (m.Materials?.elements ?? []).map((e) => { const l = ref(e); return l && { at: l, type: ix.compAt.get(l)?.comp.type }; }),
        bones: m.Bones?.elements?.length ?? 0,
        blendShapeWeights: m.BlendShapeWeights?.elements?.length ?? 0,
        packageMesh: mesh ? { vertices: mesh.vertices, submeshes: mesh.submeshes, bones: mesh.bones.length, blendshapes: mesh.blendshapes } : null,
      });
    } else if (/Material$|^PBS_/.test(comp.type)) {
      const tex = {}, vals = {};
      for (const [k, x] of Object.entries(m)) {
        if (x.kind === 'ref') { const l = ref(x); if (l && ix.compAt.get(l)?.comp.type.includes('Texture')) tex[k] = l; }
        else if (x.kind === 'value' && /Mode|Culling|Handling|Clip|Cutoff|Color$|Normal/i.test(k)) vals[k] = norm(x.value);
      }
      out.materials.push({ at: loc, type: comp.type, textures: tex, settings: vals });
    } else if (comp.type === 'StaticTexture2D') {
      out.textures.push({ at: loc, url: val(m.URL) ?? null, isNormalMap: val(m.IsNormalMap), profile: val(m.PreferredProfile) ?? null });
    } else if (comp.type === 'DynamicBoneChain') {
      out.dynamicBones.push({
        at: loc, bones: (m.Bones?.elements ?? []).length,
        colliders: (m.StaticColliders?.elements ?? []).map(ref),
        values: Object.fromEntries(['Elasticity', 'Damping', 'Inertia', 'Stiffness', 'Gravity', 'BaseBoneRadius', 'MaxStretchRatio', 'IsGrabbable', 'CollideWithOwnBody', 'UseUserGravityDirection'].filter((k) => m[k]).map((k) => [k, val(m[k])])),
      });
    } else if (/Collider$/.test(comp.type)) {
      out.colliders.push({ at: loc, type: comp.type, radius: val(m.Radius) });
    } else if (comp.type === 'ContextMenuItemSource') {
      const slot = ix.slotAt.get(loc.split('#')[0]).node;
      out.menu.push({ at: loc.split('#')[0], label: val(m.Label), kinds: slot.components.map((c) => c.type).filter((t) => /^Button|Submenu/.test(t)) });
    }
  }
  return out;
}

// menu states: the Value of a ValueField<T> that a Button* component targets
export function states(ix) {
  const out = [];
  for (const { loc, comp } of ix.comps) {
    if (!/^Button/.test(comp.type)) continue;
    for (const [k, m] of Object.entries(comp.members)) {
      if (m.kind !== 'ref') continue;
      const target = refLoc(ix, m.target);
      const field = target && target.match(/^(.*#ValueField<(bool|float|int)>(?:\[\d+\])?)\.Value$/);
      if (!field) continue;
      let s = out.find((x) => x.field === field[1]);
      if (!s) out.push((s = { field: field[1], type: field[2], buttons: [], values: [], sets: [] }));
      s.buttons.push(`${loc}.${k}`);
      if (/^ButtonValueSet/.test(comp.type)) { const v = val(comp.members.SetValue); if (typeof v === 'number') { s.values.push(v); s.sets.push({ slot: loc.split('#')[0], value: v }); } }
      if (/^ButtonValueShift/.test(comp.type)) { s.min = val(comp.members.Min); s.max = val(comp.members.Max); s.delta = val(comp.members.Delta); }
    }
  }
  for (const s of out) {
    const label = (ix.slotAt.get(s.buttons[0].split('#')[0])?.node.components.find((c) => c.type === 'ContextMenuItemSource')?.members.Label);
    s.label = val(label) ?? null;
  }
  return out;
}

// ------------------------------------------------------------------------------------------------ ResoniteLink
class Link {
  constructor(url) { this.url = url; this.pending = new Map(); this.n = 0; }
  open() {
    if (typeof WebSocket === 'undefined') throw new Error('Node 22 or newer is needed (built-in WebSocket)');
    return new Promise((resolve, reject) => {
      this.ws = new WebSocket(this.url);
      this.ws.onopen = () => resolve();
      this.ws.onerror = (e) => reject(new Error(`can't connect to ${this.url}: ${e.message ?? 'error'}`));
      this.ws.onclose = () => { for (const p of this.pending.values()) p.reject(new Error('connection closed')); this.pending.clear(); };
      this.ws.onmessage = (ev) => {
        if (typeof ev.data !== 'string') return;
        const r = JSON.parse(ev.data);
        const p = this.pending.get(r.sourceMessageId);
        if (p) { this.pending.delete(r.sourceMessageId); p.resolve(r); }
      };
    });
  }
  send(type, body) {
    const messageId = crypto.randomUUID();
    return new Promise((resolve, reject) => {
      const t = setTimeout(() => { this.pending.delete(messageId); reject(new Error(`${type} timed out`)); }, 60000);
      this.pending.set(messageId, { resolve: (r) => { clearTimeout(t); r.success === false ? reject(new Error(`${type}: ${r.errorInfo}`)) : resolve(r); }, reject });
      this.ws.send(JSON.stringify({ $type: type, messageId, ...body }));
    });
  }
  slot(slotId, depth, includeComponentData) { return this.send('getSlot', { slotId, depth, includeComponentData }).then((r) => r.data); }
  close() { this.ws?.close(); }
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const count = (s) => 1 + (s.children ?? []).reduce((a, c) => a + count(c), 0);

// ------------------------------------------------------------------------------------------------ exercise
function flat(ix) {
  const m = new Map();
  for (const { loc, node } of ix.slots) if (node.fields.active) m.set(`${loc}.@active`, show(node.fields.active.value));
  for (const { loc, m: x } of ix.leaves) {
    if (/\.@(position|rotation|scale)$/.test(loc)) continue; // bones move (dynamic bones), not a toggle effect
    if (/\.@/.test(loc) && !/\.@active$/.test(loc)) continue;
    m.set(loc, x.kind === 'ref' ? `-> ${refLoc(ix, x.target)}` : show(x.value));
  }
  return m;
}
function diff(a, b, P) {
  const out = [];
  for (const [k, v] of b) if (a.get(k) !== v) {
    const d = { at: k, from: a.get(k) ?? null, to: v };
    const bs = k.match(/^(.*#SkinnedMeshRenderer(?:\[\d+\])?)\.BlendShapeWeights\[(\d+)\]$/);
    if (bs) d.blendshape = meshOf(P, bs[1])?.blendshapes[Number(bs[2])] ?? null;
    out.push(d);
  }
  return out;
}

async function exercise(link, itemId, P, wantStates) {
  const read = async () => { const w = fromWorld(await link.slot(itemId, -1, true)); return index(w); };
  let ix = await read();
  const start = flat(ix);
  const results = [];
  for (const s of wantStates) {
    const cl = s.field;
    const comp = ix.compAt.get(cl)?.comp;
    if (!comp) { results.push({ ...s, error: 'state field not found in the world' }); continue; }
    const vm = comp.members.Value;
    const startValue = vm.value;
    const tries = s.type === 'bool' ? [!startValue]
      : s.type === 'float' ? [...new Set([s.max ?? 1, ((s.min ?? 0) + (s.max ?? 1)) / 2])].filter((v) => v !== startValue)
      // a cycler (ButtonValueShift<int>): every option; an exclusive group: every SetValue and none (-1)
      : s.delta !== undefined ? Array.from({ length: s.max - s.min + 1 }, (_, k) => s.min + k).filter((v) => v !== startValue)
      : [...new Set([...s.values, -1])].filter((v) => v !== startValue);
    // a toggle in several exclusive groups is on only while all of them point at it: with one group's value go the
    // values its button writes into the others
    const together = (v) => {
      const slots = s.sets.filter((x) => x.value === v && v !== -1).map((x) => x.slot);
      return wantStates.filter((o) => o !== s && ix.compAt.has(o.field)).flatMap((o) => {
        const set = o.sets.find((x) => slots.includes(x.slot) && x.value !== -1);
        return set ? [{ comp: ix.compAt.get(o.field).comp, field: o.field, value: set.value }] : [];
      });
    };
    const put = (c, value) => link.send('updateComponent', { data: { id: c.id, members: { Value: { $type: c.members.Value.$type ?? s.type, value } } } });
    const r = { label: s.label, field: cl, type: s.type, cycler: s.type === 'int' && s.delta !== undefined, start: startValue, steps: [] };
    for (const v of tries) {
      const others = together(v);
      await put(comp, v);
      for (const o of others) await put(o.comp, o.value);
      await sleep(400);
      const now = flat(await read());
      const set = [cl, ...others.map((o) => o.field)].map((f) => `${f}.Value`);
      r.steps.push({ value: v, changes: diff(start, now, P).filter((d) => !set.includes(d.at)) });
      for (const o of others) await put(o.comp, o.comp.members.Value.value);
    }
    await put(comp, startValue);
    await sleep(400);
    results.push(r);
  }
  const end = flat(await read());
  return { results, restored: diff(start, end, P) };
}

// ------------------------------------------------------------------------------------------------ main
function checks(cmp, ex) {
  const failures = [...cmp.failures];
  for (const r of ex?.results ?? []) {
    if (r.error) failures.push({ what: 'state not exercised', at: r.field, error: r.error });
    else if ((r.type !== 'int' || r.cycler) && r.steps.every((s) => s.changes.length === 0)) failures.push({ what: 'menu state changes nothing', at: r.field, label: r.label });
    for (const s of r.steps ?? []) for (const c of s.changes) if ('blendshape' in c && c.blendshape == null)
      failures.push({ what: 'blendshape weight without a name in the mesh', at: c.at });
  }
  if (ex && ex.restored.length) failures.push({ what: 'states not restored', changes: ex.restored });
  return failures;
}

function write(report) {
  const json = JSON.stringify(report, null, 1);
  if (reportPath) writeFileSync(reportPath, json + '\n');
  const f = report.failures;
  console.log(`${report.item?.name ?? dump.name}: ${report.summary?.slots ?? '?'} slots, ${report.summary?.components ?? '?'} components, ` +
    `${report.exercise?.results.length ?? 0} menu states exercised, ${f.length} failure(s)` + (reportPath ? ` -> ${reportPath}` : ''));
  for (const x of f.slice(0, 20)) console.log('  FAIL', JSON.stringify(x));
  if (f.length > 20) console.log(`  ... ${f.length - 20} more in the report`);
  process.exitCode = f.length ? 1 : 0;
}

async function live(url) {
  const link = new Link(url);
  await link.open();
  const report = { package: dump.package, name: dump.name, url, startedAt: new Date().toISOString() };
  let itemId = null;
  try {
    const rootKids = async () => (await link.slot('Root', 1, false)).children.map((c) => ({ id: c.id, name: c.name?.value ?? null, persistent: c.isPersistent?.value ?? null }));
    report.rootChildrenBefore = await rootKids();
    const before = report.rootChildrenBefore.map((c) => c.id);
    console.log(`Connected. Drop "${dump.package}" into the world now (waiting up to ${timeoutS} s for a new slot "${dump.name}" under Root).`);
    const deadline = Date.now() + timeoutS * 1000;
    while (!itemId) {
      if (Date.now() > deadline) throw new Error(`no new slot "${dump.name}" under Root after ${timeoutS} s`);
      await sleep(1000);
      const root = await link.slot('Root', 1, false);
      const fresh = root.children.filter((c) => !before.includes(c.id));
      const hits = fresh.filter((c) => c.name?.value === dump.name);
      if (hits.length > 1) throw new Error(`${hits.length} new slots "${dump.name}" under Root: not touching any of them`);
      const hit = hits[0];
      if (hit) itemId = hit.id;
      report.otherNewRootChildren = fresh.filter((c) => c !== hit).map((c) => ({ id: c.id, name: c.name?.value }));
    }
    // wait until the tree has every slot of the package (or stops growing)
    const want = index(fromPackage(dump)).slots.length;
    let last = -1, stable = 0, raw;
    for (;;) {
      raw = await link.slot(itemId, -1, true);
      const n = count(raw);
      if (n >= want) break;
      stable = n === last ? stable + 1 : 0; last = n;
      if (stable >= 5) break;
      await sleep(1000);
    }
    await sleep(2000); // let drivers and asset loads settle
    raw = await link.slot(itemId, -1, true);
    if (reportPath) writeFileSync(reportPath.replace(/\.json$/, '') + '.world.json', JSON.stringify(raw) + '\n');
    report.item = { id: itemId, name: dump.name };
    const pkg = fromPackage(dump);
    const cmp = compare(pkg, fromWorld(raw));
    report.summary = summary(cmp.P, cmp.W);
    report.expectedDiffs = cmp.expected;
    report.info = cmp.info;
    // Only an item with exactly the package's slots is treated as the dropped package: something else with the
    // same name (another tool rebuilding a slot of that name meanwhile) is neither written to nor removed.
    const missing = cmp.P.slots.filter((x) => !cmp.W.slotAt.has(x.loc)).length;
    const extra = cmp.W.slots.filter((x) => !cmp.P.slotAt.has(x.loc)).length;
    if (missing || extra) {
      report.failures = [...checks(cmp, null), { what: 'new slot does not match the package: not exercised, not removed', at: itemId, missingSlots: missing, extraSlots: extra }];
      itemId = null;
    } else {
      report.exercise = await exercise(link, itemId, cmp.P, states(cmp.W));
      report.failures = checks(cmp, report.exercise);
    }
  } catch (e) {
    report.failures = [...(report.failures ?? []), { what: 'run failed', error: String(e.message ?? e) }];
  } finally {
    if (itemId && !flag('--keep')) {
      try {
        await link.send('removeSlot', { slotId: itemId });
        await sleep(500);
        const after = (await link.slot('Root', 1, false)).children.map((c) => ({ id: c.id, name: c.name?.value ?? null, persistent: c.isPersistent?.value ?? null }));
        const before = report.rootChildrenBefore;
        const ids = (l) => new Set(l.map((c) => c.id));
        const a = ids(after), b = ids(before);
        // only the item was removed by this script; anything else that came or went did so on its own
        // (Resonite's import progress bar, dialogs): persistent ones count as a change of the world
        const added = after.filter((c) => !b.has(c.id));
        const gone = before.filter((c) => !a.has(c.id));
        report.cleanup = { removed: !a.has(itemId), addedMeanwhile: added, goneMeanwhile: gone };
        const changed = [...added, ...gone].filter((c) => c.persistent !== false);
        if (a.has(itemId) || changed.length) report.failures.push({ what: 'world not left as it was', cleanup: report.cleanup });
      } catch (e) {
        report.failures.push({ what: 'cleanup failed', error: String(e.message ?? e) });
      }
    } else if (itemId) report.cleanup = { kept: true };
    link.close();
  }
  report.finishedAt = new Date().toISOString();
  write(report);
}

function offline(worldPath) {
  const raw = JSON.parse(readFileSync(worldPath, 'utf8'));
  const cmp = compare(fromPackage(dump), fromWorld(raw));
  write({ package: dump.package, name: dump.name, world: worldPath, item: { name: dump.name }, summary: summary(cmp.P, cmp.W), expectedDiffs: cmp.expected, info: cmp.info, failures: checks(cmp, null) });
}

function selfTest() {
  const p = fromPackage(dump);
  const cmp = compare(p, fromPackage(dump));
  const st = states(cmp.P);
  const s = summary(cmp.P);
  const result = { failures: cmp.failures.length, slots: s.slots, components: s.components, meshes: s.meshes.length, materials: s.materials.length, textures: s.textures.length, dynamicBones: s.dynamicBones.length, menu: s.menu.length, states: st.map((x) => ({ label: x.label, type: x.type })) };
  console.log(JSON.stringify(result));
  process.exitCode = cmp.failures.length ? 1 : 0;
}

if (flag('--self-test')) selfTest();
else if (opt('--world')) offline(opt('--world'));
else if (opt('--url')) live(opt('--url')).catch((e) => { console.error(e); process.exit(2); });
else usage();
