// Avatar setup tab: variants
tabs.variants = { name: "Variants", html: `
  <div class="split">
    <div class="list card">
      <div class="it cur">Light<small>2 removed</small></div>
      <div class="it">No hair<small>1</small></div>
      <span class="add" style="padding:6px 8px">＋ Add variant</span>
    </div>
    <div class="detail">
      <div class="card"><div class="head"><b>Light</b>${tip("A variant is the same avatar with some meshes removed. VRChat: a prefab variant; Resonite: its own package.")}<span class="spacer"></span><span class="x">Delete</span></div>
        <div class="grid">
          <span class="lbl">Name</span>${txt("Light")}
          <span class="lbl">Made for</span>${plat(true, true)}
        </div></div>
      <div class="card"><div class="head"><b>Meshes</b></div>
        <table>
          <tr><th>Remove</th><th>Mesh</th><th></th></tr>
          <tr><td>${cb(true)}</td><td>Body</td><td></td></tr>
          <tr><td>${cb(false)}</td><td>Body_Light <span class="muted">copy</span></td><td class="ok">shown instead of Body</td></tr>
          <tr><td>${cb(true)}</td><td>Hair</td><td></td></tr>
          <tr><td>${cb(false)}</td><td>Hair_Light <span class="muted">copy</span></td><td class="ok">shown instead of Hair</td></tr>
          <tr><td>${cb(false)}</td><td>Jacket</td><td></td></tr>
        </table></div>
      <div class="card"><div class="head"><b>Toggle start states</b></div>
        <table>
          <tr><td>Jacket</td><td>${seg([["As base", true], ["Off", false], ["On", false]])}</td></tr>
          <tr><td>Hat</td><td>${seg([["As base", false], ["Off", true], ["On", false]])}</td></tr>
          <tr><td>Body/Smile</td><td>${seg([["As base", true], ["Off", false], ["On", false]])}</td></tr>
        </table></div>
    </div>
  </div>` };
