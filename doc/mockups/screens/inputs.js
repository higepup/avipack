// Screen: inputs
screens.inputs = () => frameTop("inputs") + `
  <div class="body"><div class="main">
    <div class="card"><div class="head"><b>Model</b><span class="tag req">required</span>${tip("Pick files with the buttons, or drop files and folders anywhere on this window. Your files are only read, never changed.")}</div>
      <div class="file"><span class="ico">3D</span>Avatar.blend<span class="meta ok">✓ read · 4 meshes, 92 bones</span><span class="btn">Change…</span><span class="x">✕</span></div></div>
    <div class="cols2">
      <div class="card"><div class="head"><b>Textures</b><span class="tag">optional</span>${tip("Substance Painter projects (.spp), texture images, or folders with textures.")}</div>
        <div class="file"><span class="ico">SP</span>Example.spp<span class="meta ok">✓ 5 texture sets</span><span class="x">✕</span></div>
        <div class="file"><span class="thumb"></span>Body_BaseMap.png<span class="meta">texture image</span><span class="x">✕</span></div>
        <div class="row"><span class="btn">Add files…</span><span class="btn">Add folder…</span></div></div>
      <div class="card"><div class="head"><b>Unity project</b><span class="tag">optional</span>${tip("Reuses the project's existing asset IDs and settings. Nothing in it is changed.")}</div>
        <div class="empty-drop">No Unity project chosen</div><div class="row"><span class="btn">Choose folder…</span></div></div>
    </div>
    <div class="actions"><span class="btn primary">Read files again</span></div>
  </div></div>` + drawer();
