// Window: settings (over the open project)
screens.settings = () => screens.inputs() + `
  <div class="overlay"><div class="dialog"><div class="head"><b>Settings</b><span class="spacer"></span><span class="x">✕</span></div>
    <div class="grid">
      <span class="lbl">Blender</span><span class="row">${dd("5.1.2 · Steam", "wide")}<span class="btn">Choose…</span></span>
      <span class="lbl">Substance 3D Painter</span><span class="row">${dd("11.0.2", "wide")}<span class="btn">Choose…</span></span>
      <span class="lbl"></span>${cb(true, "Tell me before Substance 3D Painter opens")}
      <span class="lbl"></span>${cb(false, "Never open Substance 3D Painter")}
      <span class="lbl">Language</span>${dd("English")}
      <span class="lbl">Updates</span><span class="row">${cb(true, "Check on start")}<span class="btn">Check now</span></span>
      <span class="lbl">Cache</span><span class="row"><span class="muted">1.2 GB</span><span class="btn">Clear</span></span>
    </div></div></div>`;
