// Avatar setup tab: shapekeys
tabs.shapekeys = { name: "Shape keys", badge: 1, html: `
  <div class="row"><span class="f txt empty" style="min-width:260px">Filter shape keys…</span>${tip("Choose what each shape key does. Then pick the platforms it is made for; each platform's own settings appear in its column.")}</div>
  <div class="card" style="padding:4px 0">
  <table>
    <tr><th>Shape key</th><th>Purpose</th><th>Made for</th><th class="pcol">VRChat</th><th class="pcol">Resonite</th></tr>
    <tr><td class="grp" colspan="5">▾ Body · Mouth (17)</td></tr>
    <tr><td>vrc.v_aa</td><td>${dd("Viseme (lip sync)", "wide")}</td><td>${plat(true, false, "Lip sync is set up in Resonite itself.")}</td><td class="pcol">${dd("aa", "narrow")}</td><td class="pcol"></td></tr>
    <tr><td class="warn">vrc.v_oh ${tip("Viseme O is also used by Mouth_O. Only one key can be O.")}</td><td>${dd("Viseme (lip sync)", "wide")}</td><td>${plat(true, false, "Lip sync is set up in Resonite itself.")}</td><td class="pcol">${dd("O", "narrow warn-field")}</td><td class="pcol"></td></tr>
    <tr><td class="warn">Mouth_O ${tip("Viseme O is also used by vrc.v_oh. Only one key can be O.")}</td><td>${dd("Viseme (lip sync)", "wide")}</td><td>${plat(true, false, "Lip sync is set up in Resonite itself.")}</td><td class="pcol">${dd("O", "narrow warn-field")}</td><td class="pcol"></td></tr>
    <tr><td>Smile</td><td>${dd("Slider", "wide")}</td><td>${plat(true, true)}</td><td class="pcol">${cb(true, "Saved")}</td><td class="pcol"><span class="fld">${sl(0.1, "Step")}</span></td></tr>
    <tr><td class="grp" colspan="5">▸ Body · Eyes (5)</td></tr>
    <tr><td class="grp" colspan="5">▾ Body · Clothes (3)</td></tr>
    <tr><td>Jacket_off</td><td>${dd("Toggle", "wide")}</td><td>${plat(true, true)}</td><td class="pcol"><span class="row">${cb(true, "Saved")}${cb(true, "Hide faces")}${tip("Also hide the moved faces with Poiyomi UV tile discard.")}</span></td><td class="pcol"></td></tr>
    <tr><td>Socks_toggle</td><td>${dd("Toggle", "wide")}</td><td>${plat(true, false)}</td><td class="pcol"><span class="row">${cb(false, "Saved")}${cb(false, "Hide faces")}</span></td><td class="pcol"></td></tr>
    <tr><td>Wink_2</td><td>${dd("Not set", "wide")}</td><td></td><td class="pcol"></td><td class="pcol"></td></tr>
  </table></div>
  <div class="card"><div class="head"><b>Jacket_off</b><span class="muted">toggle · both platforms</span></div>
    <div class="grid">
      <span class="lbl">Label</span>${txt("", "Jacket")}
      <span class="lbl">Menu</span>${txt("", "Clothes")}
      <span class="lbl">Starts</span>${seg([["Off", false], ["On", true]])}
      <span class="lbl">Off / on value</span><span class="row">${sl(1, "Off")}${sl(0, "On")}</span>
    </div></div>` };
