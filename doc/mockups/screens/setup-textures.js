// Avatar setup tab: textures
tabs.textures = { name: "Textures", badge: 1, html: `
  <div class="card"><div class="head"><b>Materials</b>${tip("Which textures each material uses. Automatic picks them from names and the Unity project.")}</div>
  <table>
    <tr><th>Material</th><th>Textures</th><th>Source</th><th></th></tr>
    <tr class="sep"><td>Body</td><td><span class="row"><span class="thumb"></span><span class="thumb"></span><span class="thumb"></span><span class="thumb"></span></span></td><td>${seg([["Automatic", true], ["Chosen", false], ["None", false]])}</td><td class="ok">Example.spp · Body, exact name</td></tr>
    <tr class="sep"><td>Hair</td><td><span class="row"><span class="thumb"></span><span class="thumb"></span></span></td><td>${seg([["Automatic", true], ["Chosen", false], ["None", false]])}</td><td class="warn">Hair_1, guessed (70%) ${tip("Two texture sets matched equally well.")}</td></tr>
    <tr class="sep"><td>Jacket</td><td><span class="row"><span class="thumb"></span></span></td><td>${seg([["Automatic", false], ["Chosen", true], ["None", false]])}</td><td><span class="fld">${dd("Jacket_Leather", "wide")}<span class="add">Single maps…</span></span></td></tr>
    <tr class="sep"><td>Eyes</td><td></td><td>${seg([["Automatic", false], ["Chosen", false], ["None", true]])}</td><td></td></tr>
  </table></div>
  <div class="card"><div class="head"><b>Unused files</b></div>
    <div class="row"><span class="thumb"></span>Body_BaseMap.png <span class="warn">not used by any material</span> <span class="add">Use for…</span></div></div>
  <div class="cols2">
    <div class="card"><div class="ph">VRChat</div>
      <div class="grid"><span class="lbl">Max size</span>${seg([["512", false], ["1024", false], ["2048", true], ["4096", false]])}
        <span class="lbl">Per texture</span><span class="add">＋ Add a size for one file</span></div></div>
    <div class="card"><div class="ph">Output</div>${cb(false, "Also write the loose FBX and PNG files")}</div>
  </div>` };
