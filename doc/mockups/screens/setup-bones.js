// Avatar setup tab: Bones (planned, replaces PhysBones). The platforms picked under "Make for" decide the default
// system: VRChat picked (alone or with Resonite) -> chains and colliders are VRChat PhysBones; only Resonite ->
// Resonite dynamic bones. The default system's settings are on top; with both platforms picked, the other system is
// a closed section below, opened by the checkbox in its title: ticked, that chain (or collider) is overridden there
// instead of mapped. States: bones (both, override off), bonesOverride (both, override on), bonesCapsule (a capsule
// collider, its Resonite spheres overridden), bonesResOnly (only Resonite picked), bonesVrcOnly (only VRChat).

// Read-only look (not used while closed; kept for a mapped value shown greyed).
const state = (cur) => `<div class="row muted" style="margin:0 0 8px;font-size:11px">mockup state:
  ${[["bones", "both, not overridden"], ["bonesOverride", "both, overridden"], ["bonesCurves", "curves"], ["bonesCapsule", "capsule collider"], ["bonesVrcOnly", "only VRChat"], ["bonesResOnly", "only Resonite"]]
    .map(([k, t]) => `<span data-k="${k}" style="cursor:pointer;${k === cur ? "color:var(--accent)" : ""}">[${t}]</span>`).join(" ")}</div>`;

// The list: chains, then colliders. A grey mark after an entry overridden for the other platform.
const bonesList = (sel, marks = true) => {
  const row = (k, name, sub, over) => `<div class="it${k === sel ? " cur" : ""}" data-k="${k}">${name} <small style="margin-left:6px">${sub}</small>${marks && over ? `<small style="margin-left:6px;color:var(--accent)">override</small>` : ""}</div>`;
  return `<div class="list card" style="min-width:260px">
      ${row(sel === "bonesOverride" ? "bonesOverride" : "bones", "Hair_Root", "under Head", sel === "bonesOverride")}
      ${row("x1", "Ear_L", "under Head", false)}
      ${row("x2", "Ear_R", "under Head", false)}
      ${row("x3", "Breast_L", "under Chest", true)}
      ${row("x4", "Breast_R", "under Chest", true)}
      <span class="add" style="padding:6px 8px">+ Add chain</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      ${row("bonesCapsule", "Collider: Thigh_L", "capsule", true)}
      ${row("x5", "Collider: Head", "sphere", false)}
      <span class="add" style="padding:6px 8px">+ Add collider</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      <span class="move">[ ▴ ] [ ▾ ]</span>
    </div>`;
};

const chainHead = (res = true) => `<div class="card"><div class="head"><b>Hair_Root</b><span class="muted">guessed from the bone name</span><span class="spacer"></span><span class="x">Delete</span></div>
  <div class="grid">
    <span class="lbl">Root bone</span>${dd("Hair_Root", "wide")}
    <span class="lbl">Sits under</span><span class="bpath">Hips › Spine › <b>Head</b> › <span class="muted">Hair_Root</span></span>
    <span class="lbl">Type</span><span class="row">${seg([["Hair", true], ["Tail", false], ["Ears", false], ["Skirt", false], ["Breast", false], ["Other", false]])}<span class="btn">Detect</span>${tip("Picking a type sets the values above the override to that type's defaults.")}</span>
    <span class="lbl">Bones left out</span><span class="row">${cb(false, "Hair_1")}${cb(false, "Hair_2")}${tip("Used by both platforms.")}</span>
    <span class="lbl">Colliders</span><span class="row">${cb(true, "Head")}${cb(false, "Thigh_L")}${tip("The colliders this chain can't pass through, on both platforms.")}</span>
    ${res ? `<span class="lbl">Resonite</span><span class="row">${cb(false, "One chain per child")}${tip("Resonite only: a chain on each child of the root instead of one on the root.")}</span>` : ""}
  </div></div>`;

// VRChat's PhysBone, as the component has it (Simplified integration).
const physBone = `<div class="cols2">
    <div class="grid"><span class="lbl">Pull</span>${sl(0.35)}<span class="lbl">Spring</span>${sl(0.2)}<span class="lbl">Stiffness</span>${sl(0.2)}<span class="lbl">Gravity</span>${sl(0.1)}</div>
    <div class="grid"><span class="lbl">Radius (m)</span>${sl(0.02, "", 0.2, 3)}<span class="lbl">Max stretch</span>${sl(0)}
      <span class="lbl">Grabbing</span>${cb(true)}<span class="lbl">Self collision</span>${cb(false)}</div></div>`;
// Resonite's DynamicBoneChain, as the component has it; `mapped`: the values worked out from the PhysBone above.
const dynBone = (mapped = false) => `<div class="cols2">
    <div class="grid"><span class="lbl">Elasticity</span>${sl(mapped ? 70 : 100, "", 200, 1)}<span class="lbl">Damping</span>${sl(mapped ? 8 : 5, "", 20, 1)}
      <span class="lbl">Inertia</span>${sl(mapped ? 0.08 : 0.2)}<span class="lbl">Inertia force</span>${sl(2, "", 10, 1)}<span class="lbl">Stiffness</span>${sl(0.2)}</div>
    <div class="grid"><span class="lbl">Gravity X (m/s²)</span>${sl(0, "", 20, 2)}<span class="lbl">Gravity Y</span>${sl(mapped ? -0.98 : 0, "", 20, 2)}<span class="lbl">Gravity Z</span>${sl(0, "", 20, 2)}
      <span class="lbl">User's gravity</span>${cb(!mapped)}
      <span class="lbl">Bone radius (m)</span>${sl(mapped ? 0.02 : 0.025, "", 0.2, 3)}<span class="lbl">Max stretch ratio</span>${sl(1, "", 5, 2)}
      <span class="lbl">Grabbable</span>${cb(mapped)}<span class="lbl">Own body</span>${cb(false)}</div></div>`;

// The other platform's section: closed while its checkbox is off (mapped), open and editable while on.
const other = (title, hint, on, body = "") => `<div class="card ovr"><div class="head">${cb(on)}<b>${title}</b>${tip(hint)}</div><div class="ovr-body" style="${on ? "" : "display:none"}">${body}</div></div>`;
// The override checkbox opens and closes its section (after interact.js has flipped the box).
document.addEventListener("click", e => {
  const box = e.target.closest(".ovr > .head .cb");
  if (!box) return;
  setTimeout(() => {
    const body = box.closest(".ovr").querySelector(".ovr-body");
    body.style.display = box.classList.contains("on") ? "" : "none";
  });
});
const dynHint = "Normally Resonite's dynamic bones are worked out from the PhysBone above. Tick to set them yourself for this chain; the values start from what was worked out.";

const page = (sel, list, detail) => `${state(sel)}<div class="split">${list}<div class="detail">${detail}</div></div>`;

tabs.bones = { name: "Bones", html: page("bones", bonesList("bones"), chainHead() + `
  <div class="card"><div class="head"><b>PhysBone</b>${tip("VRChat's PhysBone component, as it has it.")}</div>${physBone}</div>
  ${other("Dynamic Bone override", dynHint, false, dynBone(true))}`) };

tabs.bonesOverride = { name: "Bones (overridden)", hidden: true, html: page("bonesOverride", bonesList("bonesOverride"), chainHead() + `
  <div class="card"><div class="head"><b>PhysBone</b>${tip("VRChat's PhysBone component, as it has it.")}</div>${physBone}</div>
  ${other("Dynamic Bone override", dynHint, true, dynBone(true))}`) };

tabs.bonesVrcOnly = { name: "Bones (only VRChat)", hidden: true, targets: "vrchat", html: page("bonesVrcOnly", bonesList("bones", false), chainHead(false) + `
  <div class="card"><div class="head"><b>PhysBone</b>${tip("VRChat's PhysBone component, as it has it.")}</div>${physBone}</div>`) };

tabs.bonesResOnly = { name: "Bones (only Resonite)", hidden: true, targets: "resonite", html: page("bonesResOnly", bonesList("bones", false), chainHead() + `
  <div class="card"><div class="head"><b>Dynamic Bone</b>${tip("Resonite's DynamicBoneChain component, as it has it.")}</div>${dynBone()}</div>`) };

tabs.bonesCapsule = { name: "Bones (collider)", hidden: true, html: page("bonesCapsule", bonesList("bonesCapsule"), `
  <div class="card"><div class="head"><b>Collider: Thigh_L</b><span class="spacer"></span><span class="x">Delete</span></div>
    <div class="grid">
      <span class="lbl">Name</span>${txt("Thigh_L")}
      <span class="lbl">Bone</span>${dd("Thigh_L", "wide")}
      <span class="lbl">Shape</span>${seg([["Sphere", false], ["Capsule", true], ["Plane", false]])}
      <span class="lbl">Radius (m)</span>${sl(0.05, "", 0.5, 3)}
      <span class="lbl">Height (m)</span>${sl(0.3, "", 1, 3)}
      <span class="lbl">Offset (m)</span><span class="row">${sl(0, "X", 0.5, 3)}${sl(0.15, "Y", 0.5, 3)}${sl(0, "Z", 0.5, 3)}</span>
      <span class="lbl">Used by</span><span class="row">${cb(true, "Hair_Root")}${cb(false, "Ear_L")}${tip("The chains that can't pass through this collider, on both platforms.")}</span>
    </div></div>
  ${other("Dynamic Bone collider override", "Resonite has only sphere colliders, so a capsule becomes spheres along it. Tick to place the spheres yourself. Only shown when a collider can't be matched exactly: a sphere maps 1:1.", true, `
    <div class="grid" style="grid-template-columns:auto auto auto auto auto">
      <span class="muted">#</span><span class="muted">Radius (m)</span><span class="muted">Offset Y (m)</span><span class="muted">X / Z</span><span></span>
      ${[0.05, 0.1, 0.15, 0.2, 0.25].map((y, i) => `<span>${i + 1}</span>${sl(0.05, "", 0.5, 3)}${sl(y, "", 0.5, 3)}<span class="muted">0 / 0</span><span class="x">✕</span>`).join("")}
    </div><span class="add">+ Add sphere</span>`)}`) };

// "Make for" decides the default system: on a Bones state, ticking VRChat or Resonite shows that state's page for
// the platforms now picked (after interact.js has flipped the chip). Both off is not allowed: the chip turns back on.
document.addEventListener("click", e => {
  const chip = e.target.closest(".pchip");
  if (!chip || !cur.startsWith("bones")) return;
  setTimeout(() => {
    const chips = [...document.querySelectorAll(".pchip")];
    const on = n => chips.find(c => c.textContent.trim() === n)?.classList.contains("on");
    const v = on("VRChat"), r = on("Resonite");
    if (!v && !r) { chip.classList.add("on"); return; }
    cur = v && r ? (cur === "bonesVrcOnly" || cur === "bonesResOnly" ? "bones" : cur) : v ? "bonesVrcOnly" : "bonesResOnly";
    render();
  });
});

// Curves (planned): VRChat's PhysBone fields that take a curve along the chain (Pull, Spring / Momentum, Stiffness,
// Gravity, Immobile, Radius, Max angle X / Z, Limit rotation, Max stretch, Max squish) get a ∿ button after their
// value. On, the value is a multiplier and a curve under the row says how much of it each part of the chain gets
// (0 = root, 1 = end): drag the points, double-click to add one, right-click to remove; presets on the right.
// Resonite has no curves: its chain gets the curve's value at the chain start, and the Radius curve becomes the
// per-bone radius modifiers (shown in Resonite's per-bone table).
const curveBtn = (on) => `<span class="btn${on ? " on" : ""}" style="padding:0 5px;${on ? "background:var(--accent);color:#fff" : ""}" title="A curve along the chain">∿</span>`;
const curve = (pts) => {
  const w = 260, h = 70, P = pts.map(([x, y]) => [8 + x * (w - 16), h - 8 - y * (h - 16)]);
  const d = P.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  return `<span class="row" style="gap:10px;align-items:flex-start"><svg width="${w}" height="${h}" style="background:var(--field);border:1px solid var(--line)">
    <line x1="8" y1="${h - 8}" x2="${w - 8}" y2="${h - 8}" stroke="#444"/><line x1="8" y1="8" x2="8" y2="${h - 8}" stroke="#444"/>
    <path d="${d}" fill="none" stroke="var(--accent)" stroke-width="1.5"/>
    ${P.map(([x, y]) => `<rect x="${x - 3}" y="${y - 3}" width="6" height="6" fill="#fff"/>`).join("")}
    <text x="10" y="${h - 1}" fill="#777" font-size="9">root</text><text x="${w - 26}" y="${h - 1}" fill="#777" font-size="9">end</text></svg>
    <span style="display:flex;flex-direction:column;gap:4px">${seg([["Flat", false], ["Ramp up", false], ["Ramp down", true], ["Ease", false]])}<span class="muted">double-click: add point · right-click: remove</span><span class="x">Remove curve</span></span></span>`;
};
const pbCurves = `<div class="cols2">
    <div class="grid">
      <span class="lbl">Integration</span>${seg([["Simplified", true], ["Advanced", false]])}
      <span class="lbl">Pull</span><span class="row">${sl(0.35)}${curveBtn(true)}</span>
      <span></span>${curve([[0, 1], [0.6, 0.7], [1, 0.3]])}
      <span class="lbl">Spring</span><span class="row">${sl(0.2)}${curveBtn(false)}</span>
      <span class="lbl">Gravity</span><span class="row">${sl(0.1)}${curveBtn(false)}</span>
    </div>
    <div class="grid">
      <span class="lbl">Radius (m)</span><span class="row">${sl(0.02, "", 0.2, 3)}${curveBtn(true)}</span>
      <span></span>${curve([[0, 0.4], [1, 1]])}
      <span class="lbl">Max stretch</span><span class="row">${sl(0)}${curveBtn(false)}</span>
    </div></div>`;
const perBone = `<div class="card"><div class="head"><b>Per bone</b><span class="muted">Resonite</span>${tip("Resonite's settings per bone of the chain. The radius modifier multiplies Bone radius; worked out from the PhysBone's Radius curve unless changed here.")}</div>
  <div class="grid" style="grid-template-columns:auto auto auto">
    <span class="muted">Bone</span><span class="muted">Radius modifier</span><span class="muted">Collide</span>
    ${[["Hair_1", 0.4], ["Hair_2", 0.7], ["Hair_3", 1.0]].map(([b, r]) => `<span>${b}</span>${sl(r, "", 2, 2)}${cb(true)}`).join("")}
  </div></div>`;
tabs.bonesCurves = { name: "Bones (curves)", hidden: true, html: page("bonesCurves", bonesList("bones"), chainHead() + `
  <div class="card"><div class="head"><b>PhysBone</b>${tip("VRChat's PhysBone component, as it has it.")}</div>${pbCurves}</div>
  ${other("Dynamic Bone override", dynHint, true, perBone)}`) };
