// Avatar setup tab: physbones
tabs.physbones = { name: "PhysBones", html: `
  <div class="split">
    <div class="list card">
      <div class="it cur" data-k="physbones">Hair_Front<small>under Head</small></div>
      <div class="it">Hair_Back<small>under Head</small></div>
      <div class="it">Tail_1<small>under Hips</small></div>
      <div class="it">Skirt_F<small>under Hips</small></div>
      <span class="add" style="padding:6px 8px">+ Add chain</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      <div class="it" data-k="physbonesCollider">Collider: Head<small>sphere</small></div>
      <div class="it">Collider: Thigh_L<small>capsule</small></div>
      <span class="add" style="padding:6px 8px">+ Add collider</span>
      <div style="border-top:1px solid var(--line);margin:6px 0"></div>
      <span class="move" title="Move up / down in this list (Alt+Up / Alt+Down); only the order shown here changes">[ ▴ ] [ ▾ ]</span>
    </div>
    <div class="detail">
      <div class="card"><div class="head"><b>Hair_Front</b><span class="muted">changed by you</span><span class="spacer"></span><span class="x">Delete</span></div>
        <div class="grid">
          <span class="lbl">Root bone</span>${dd("Hair_Front", "wide")}
          <span class="lbl">Sits under</span><span class="bpath">Hips › Spine › Chest › Neck › <b>Head</b> › <span class="muted">Hair_Front</span></span>
          <span class="lbl">Type</span><span class="row">${seg([["Hair", true], ["Tail", false], ["Ear", false], ["Skirt", false], ["Breast", false], ["Other", false]])}
            <span class="btn">Detect</span>${tip("Picking a type sets the movement values below to that type's defaults. The app guessed Hair from the bone name. Detect puts the type and every value back to what was guessed; it is greyed out while nothing differs from the guess.")}</span>
        </div></div>
      <div class="card"><div class="head"><b>Movement</b>${tip("Values for VRChat PhysBones; Resonite dynamic bones are worked out from them.")}</div>
        <div class="cols2">
          <div class="grid"><span class="lbl">Pull</span>${sl(0.35)}<span class="lbl">Spring</span>${sl(0.2)}<span class="lbl">Stiffness</span>${sl(0.2)}<span class="lbl">Gravity</span>${sl(0.1)}</div>
          <div class="grid"><span class="lbl">Radius (m)</span>${sl(0.02, "", 0.2, 3)}<span class="lbl">Max stretch</span>${sl(0)}
            <span class="lbl">Grabbing</span>${cb(true)}<span class="lbl">Self collision</span>${cb(false)}</div>
        </div></div>
      <div class="cols2">
        <div class="card"><div class="head"><b>Bones left out</b></div>
          <div class="row">${cb(false, "Hair_Front.001")}${cb(true, "Hair_Front_end")}</div><span class="muted">▸ 6 more</span></div>
        <div class="card"><div class="head"><b>Colliders</b></div>
          <div class="row">${cb(true, "Head")}${cb(false, "Thigh_L")}</div></div>
      </div>
    </div>
  </div>` };

// A collider selected: edited in the same list as the chains.
tabs.physbonesCollider = { name: "Collider", hidden: true, html: tabs.physbones.html
  .replace('<div class="it cur" data-k="physbones">', '<div class="it" data-k="physbones">')
  .replace('<div class="it" data-k="physbonesCollider">', '<div class="it cur" data-k="physbonesCollider">')
  .replace(/<div class="detail">[\s\S]*$/, `<div class="detail">
      <div class="card"><div class="head"><b>Collider: Head</b>${tip("Chains that list this collider can't pass through it.")}<span class="spacer"></span><span class="x">Delete</span></div>
        <div class="grid">
          <span class="lbl">Name</span>${txt("Head")}
          <span class="lbl">Bone</span>${dd("Head", "wide")}
          <span class="lbl">Shape</span>${seg([["Sphere", true], ["Capsule", false], ["Plane", false, "Resonite has no plane colliders: it is left out there."]])}
          <span class="lbl">Radius (m)</span>${sl(0.09, "", 0.5, 3)}
          <span class="lbl">Offset (m)</span>${sl(0, "X", 0.5, 3)}<span></span>${sl(0.06, "Y", 0.5, 3)}<span></span>${sl(0.01, "Z", 0.5, 3)}
        </div></div>
      <div class="card"><div class="head"><b>Used by</b></div>
        <div class="row">${cb(true, "Hair_Front")}${cb(true, "Hair_Back")}${cb(false, "Tail_1")}</div></div>
    </div>
  </div>`) };
