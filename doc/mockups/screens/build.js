// Screen: build (what is written, and where)
screens.build = () => frameTop("build") + `
  <div class="body"><div class="main">
    <div class="card"><div class="head"><b>Output folder</b>${tip("The packages are written here. Files already there are only replaced after asking.")}</div>
      <div class="row"><span class="f txt">Documents/Avipack/Example</span><span class="btn">Choose folder…</span></div></div>
    <div class="card"><div class="head"><b>Files</b>${tip("One Unity package holds the avatar and every variant made for VRChat. Resonite gets one package per variant.")}</div>
      <table>
        <tr><th>File</th><th>Platform</th><th>Holds</th></tr>
        <tr><td>Example.unitypackage</td><td>VRChat</td><td class="muted">Base, Light, No hair</td></tr>
        <tr><td>Example.resonitepackage</td><td>Resonite</td><td class="muted">Base</td></tr>
        <tr><td>Example Light.resonitepackage</td><td>Resonite</td><td class="muted">Light</td></tr>
      </table></div>
    <div class="card"><div class="head"><b>Needed in Unity</b>${tip("Install these in your Unity project before importing the package. The package is made for these versions.")}</div>
      <div class="grid"><span class="lbl">VRChat Avatars SDK</span><span>3.10.6</span><span class="lbl">VRCFury</span><span>1.1526.0</span>
        <span class="lbl">Poiyomi Toon</span><span>10.0.31 <span class="warn">· your project has 10.0.28</span></span></div></div>
    <div class="actions center"><span class="btn primary">Build packages</span></div>
  </div></div>` + drawer();
