// Avatar setup tab: meshes
tabs.meshes = { name: "Meshes", html: `
  <div class="card"><div class="head"><b>Meshes</b>${tip("Untick a mesh to leave it out of the avatar. Decimation keeps fewer triangles; shape keys are kept.")}</div>
  <table>
    <tr><th></th><th>Mesh</th><th class="num">Vertices</th><th class="num">Triangles</th><th>Keep triangles</th><th class="num">After</th></tr>
    <tr><td>${cb(true)}</td><td>Body</td><td class="num">18 402</td><td class="num">34 120</td><td>${sl(1, "", 1, 2)}</td><td class="num">34 120</td></tr>
    <tr><td>${cb(true)}</td><td>Hair</td><td class="num">9 870</td><td class="num">19 044</td><td>${sl(0.6)}</td><td class="num">11 426</td></tr>
    <tr><td>${cb(true)}</td><td>Jacket</td><td class="num">6 210</td><td class="num">11 380</td><td>${sl(1)}</td><td class="num">11 380</td></tr>
    <tr><td>${cb(false)}</td><td class="muted">Ref_Cube</td><td class="num muted">8</td><td class="num muted">12</td><td>${D}</td><td class="num">${D}</td></tr>
  </table></div>
  <div class="card"><div class="head"><b>Mesh copies</b>${tip("A copy is an extra mesh, usually with fewer triangles. It is off in the base avatar; a variant that removes the original shows the copy instead.")}</div>
  <table>
    <tr><th>Name</th><th>Copy of</th><th>Keep triangles</th><th class="num">Triangles</th><th>On in base</th><th></th></tr>
    <tr><td>${txt("Body_Light")}</td><td>${dd("Body")}</td><td>${sl(0.35)}</td><td class="num">11 942</td><td>${cb(false)}</td><td><span class="x">✕</span></td></tr>
    <tr><td>${txt("Hair_Light")}</td><td>${dd("Hair")}</td><td>${sl(0.3)}</td><td class="num">5 713</td><td>${cb(false)}</td><td><span class="x">✕</span></td></tr>
  </table>
  <span class="add">＋ Add copy</span></div>` };
