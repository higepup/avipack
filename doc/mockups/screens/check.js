// Screen: check (each variant in its own box: what it changes, and what it comes out as per platform)
// meshes: every mesh and copy; the ones not in this variant are greyed and struck through.
const ALL = ["Body", "Hair", "Jacket", "Body_Light", "Hair_Light"];
const meshList = gone => `<span class="mlist">${ALL.map(m => `<span class="${gone.includes(m) ? "gone" : ""}">${m}</span>`).join("")}</span>`;
const variantBox = (name, meshes, vrc, reso) => `
    <div class="card"><div class="head"><b>${name}</b></div>
      <div class="grid"><span class="lbl">Meshes</span><span>${meshes}</span></div>
      <div class="cols2 vbox">
        <div><div class="ph">VRChat</div>${vrc ? `<div class="grid">
          <span class="lbl">Rank (PC)</span>${vrc.rank}<span class="lbl">Triangles</span><span>${vrc.tris}</span>
          <span class="lbl">Materials</span><span>${vrc.mats}</span><span class="lbl">PhysBones</span><span>${vrc.pb}</span>
          <span class="lbl">Toggles</span><span>${vrc.toggles}</span></div>` : `<span class="dash">Not made for VRChat</span>`}</div>
        <div><div class="ph">Resonite</div>${reso ? `<div class="grid">
          <span class="lbl">Package</span><span>${reso.pkg}</span><span class="lbl">Triangles</span><span>${reso.tris}</span>
          <span class="lbl">Menu items</span><span>${reso.menu}</span></div>` : `<span class="dash">Not made for Resonite</span>`}</div>
      </div></div>`;

screens.check = () => frameTop("check") + `
  <div class="body"><div class="main">
    ${variantBox("Base", meshList(["Body_Light", "Hair_Light"]),
      {rank: `<span class="warn">Medium</span>`, tris: "68 412", mats: 5, pb: 3, toggles: 6},
      {pkg: "Example.resonitepackage", tris: "68 412", menu: 6})}
    ${variantBox("Light", meshList(["Body", "Hair"]),
      {rank: `<span class="ok">Good</span>`, tris: "42 104", mats: 5, pb: 3, toggles: 6},
      {pkg: "Example Light.resonitepackage", tris: "42 104", menu: 6})}
    ${variantBox("No hair", meshList(["Hair", "Body_Light", "Hair_Light"]),
      {rank: `<span class="warn">Medium</span>`, tris: "49 368", mats: 4, pb: 1, toggles: 5}, null)}
    <div class="card"><div class="head"><b>Textures</b></div>
      <div class="file"><span class="thumb"></span>Body<span class="meta ok">✓ Example.spp · Body (6 maps)</span></div>
      <div class="file"><span class="thumb"></span>Hair<span class="meta warn">⚠ guessed (70%) · Hair_1</span></div></div>
  </div></div>` + drawer();
