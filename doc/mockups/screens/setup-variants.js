// Avatar setup tab: meshes and variants in one place. Base is the first entry: there a mesh can be left out of the
// avatar completely, or made lighter. Each variant picks per mesh: as in Base, a lighter copy, or removed.
// (Data model unchanged: "Decimated" in a variant is a mesh copy with decimation that the variant shows instead of
// the original; "Decimated" in Base is the mesh's own decimation; "Off" in Base is an excluded mesh.)
const meshRow = (mesh, tris, mode, ratio, after, modes) => `<tr>
  <td>${mesh}</td><td class="num muted">${tris}</td>
  <td>${seg(modes.map(m => [m, m === mode]))}</td>
  <td>${mode === "Decimated" ? sl(ratio, "Keep") : ""}</td>
  <td class="num">${mode === "Removed" || mode === "Off" ? D : after}</td></tr>`;

tabs.variants = { name: "Meshes & variants", html: `
  <div class="split">
    <div class="list card">
      <div class="it" data-k="variantsBase">Base<small>68 412 ▵</small></div>
      <div class="it cur" data-k="variants">Light<small>29 035 ▵</small></div>
      <div class="it">No hair<small>49 368 ▵</small></div>
      <span class="add" style="padding:6px 8px">+ Add variant</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      <span class="move" title="Move up / down in this list (Alt+Up / Alt+Down); only the order shown here changes">[ ▴ ] [ ▾ ]</span>
    </div>
    <div class="detail">
      <div class="card"><div class="head"><b>Light</b>${tip("A variant is the avatar with some meshes decimated or removed. VRChat: a prefab variant of Base; Resonite: its own package. Base is the avatar itself.")}<span class="spacer"></span><span class="x">Delete</span></div>
        <div class="grid">
          <span class="lbl">Name</span>${txt("Light")}
          <span class="lbl">Made for</span>${plat(true, true)}
        </div></div>
      <div class="card"><div class="head"><b>Meshes</b>${tip("Unchanged: the mesh as Base has it. Decimated: a copy with fewer triangles, shown instead of the mesh in this variant. Removed: not in this variant.")}</div>
        <table>
          <tr><th>Mesh</th><th class="num">Triangles</th><th>In this variant</th><th></th><th class="num">After</th></tr>
          ${meshRow("Body", "34 120", "Decimated", 0.35, "11 942", ["Unchanged", "Decimated", "Removed"])}
          ${meshRow("Hair", "19 044", "Decimated", 0.30, "5 713", ["Unchanged", "Decimated", "Removed"])}
          ${meshRow("Jacket", "11 380", "Unchanged", 1, "11 380", ["Unchanged", "Decimated", "Removed"])}
          <tr class="sep"><td><b>Total</b></td><td class="num muted">64 544</td><td></td><td></td><td class="num"><b>29 035</b></td></tr>
        </table></div>
      <div class="card"><div class="head"><b>Toggle start states</b></div>
        <table>
          <tr><td>Jacket</td><td>${seg([["Unchanged", true], ["Off", false], ["On", false]])}</td></tr>
          <tr><td>Hat</td><td>${seg([["Unchanged", false], ["Off", true], ["On", false]])}</td></tr>
          <tr><td>Body/Smile</td><td>${seg([["Unchanged", true], ["Off", false], ["On", false]])}</td></tr>
        </table></div>
    </div>
  </div>` };

// Base selected: Off instead of Removed (Off = not part of the avatar at all, in every variant).
tabs.variantsBase = { name: "Base variant", hidden: true, html: `
  <div class="split">
    <div class="list card">
      <div class="it cur" data-k="variantsBase">Base<small>68 412 ▵</small></div>
      <div class="it" data-k="variants">Light<small>29 035 ▵</small></div>
      <div class="it">No hair<small>49 368 ▵</small></div>
      <span class="add" style="padding:6px 8px">+ Add variant</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      <span class="move" title="Move up / down in this list (Alt+Up / Alt+Down); only the order shown here changes">[ ▴ ] [ ▾ ]</span>
    </div>
    <div class="detail">
      <div class="card"><div class="head"><b>Base</b>${tip("The avatar itself. Every variant starts from it.")}</div>
        <div class="grid"><span class="lbl">Made for</span>${plat(true, true)}</div></div>
      <div class="card"><div class="head"><b>Meshes</b>${tip("Off: the mesh is not part of the avatar at all. Decimated: fewer triangles everywhere.")}</div>
        <table>
          <tr><th>Mesh</th><th class="num">Triangles</th><th>In the avatar</th><th></th><th class="num">After</th></tr>
          ${meshRow("Body", "34 120", "Full", 1, "34 120", ["Full", "Decimated", "Off"])}
          ${meshRow("Hair", "19 044", "Full", 1, "19 044", ["Full", "Decimated", "Off"])}
          ${meshRow("Jacket", "11 380", "Full", 1, "11 380", ["Full", "Decimated", "Off"])}
          ${meshRow("Glasses", "3 868", "Decimated", 0.5, "1 934", ["Full", "Decimated", "Off"])}
          ${meshRow("Ref_Cube", "12", "Off", 1, "", ["Full", "Decimated", "Off"])}
          <tr class="sep"><td><b>Total</b></td><td class="num muted">68 424</td><td></td><td></td><td class="num"><b>66 478</b></td></tr>
        </table></div>
    </div>
  </div>` };
