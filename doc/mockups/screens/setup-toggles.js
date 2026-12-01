// Avatar setup tab: toggles
tabs.toggles = { name: "Toggles", html: `
  <div class="row"><span class="lbl">Set up toggles myself</span>${plat(false, false)}${tip("Leaves every toggle and slider out for that platform, for setting them up yourself. Each one keeps its start state: a part that starts hidden stays hidden.")}</div>
  <div class="split">
    <div class="list card">
      <div class="it cur">Jacket<small>2 actions</small></div>
      <div class="it">Hat<small>1</small></div>
      <div class="it">Outfit: Casual<small>4</small></div>
      <div class="it">Outfit: Dress<small>4</small></div>
      <div class="it">Glasses<small>1</small></div>
      <span class="add" style="padding:6px 8px">+ Add toggle</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      <span class="move" title="Move up / down in this list (Alt+Up / Alt+Down); only the order shown here changes">[ ▴ ] [ ▾ ]</span>
    </div>
    <div class="detail">
      <div class="card"><div class="head"><b>Jacket</b>${tip("A menu item that turns things on and off together.")}<span class="spacer"></span><span class="x">Delete</span></div>
        <div class="grid">
          <span class="lbl">Label</span>${txt("Jacket")}
          <span class="lbl">Menu</span>${txt("Clothes")}
          <span class="lbl">Exclusive group</span><span class="row">${dd("None")}${tip("Toggles in the same group turn each other off (one outfit at a time).")}</span>
          <span class="lbl">Starts</span>${seg([["Off", false], ["On", true]])}
          <span class="lbl">Made for</span>${plat(true, true)}
        </div></div>
      <div class="cols2">
        <div class="card"><div class="ph">VRChat</div>${cb(true, "Saved between worlds")}</div>
        <div class="card"><div class="ph">Resonite</div><span class="dash">—</span></div>
      </div>
      <div class="card"><div class="head"><b>Actions</b></div>
        <table>
          <tr><td>${dd("Show / hide mesh")}</td><td>${dd("Jacket")}</td><td></td><td><span class="x">✕</span></td></tr>
          <tr><td>${dd("Set shape key")}</td><td>${dd("Body")}</td><td><span class="fld">${dd("Jacket_off", "wide")}${sl(1, "Value")}</span></td><td><span class="x">✕</span></td></tr>
        </table>
        <span class="add">+ Add action</span></div>
    </div>
  </div>` };
