// Screen: check (what each variant comes out as, per platform)
screens.check = () => frameTop("check") + `
  <div class="body"><div class="main">
    <div class="card"><div class="head"><b>Variants</b>${tip("Every variant is its own avatar: the base and each variant, with what it changes and what it costs on each platform.")}</div>
      <table class="check">
        <tr class="grp-h"><th></th><th></th><th colspan="5" class="pcol">VRChat (Unity)</th><th colspan="3" class="pcol">Resonite · XiexeToon</th></tr>
        <tr><th>Variant</th><th>Meshes</th><th class="pcol">Rank (PC)</th><th class="num">Triangles</th><th class="num">Materials</th><th class="num">PhysBones</th><th class="num">Toggles</th>
          <th class="pcol">Package</th><th class="num">Triangles</th><th class="num">Menu items</th></tr>
        <tr class="sep"><td><b>Base</b></td><td>all meshes</td><td class="pcol warn">Medium</td><td class="num">68 412</td><td class="num">5</td><td class="num">3</td><td class="num">6</td>
          <td class="pcol">Example</td><td class="num">68 412</td><td class="num">6</td></tr>
        <tr class="sep"><td><b>Light</b></td><td>Body_Light, Hair_Light <span class="muted">instead of</span> Body, Hair</td><td class="pcol ok">Good</td><td class="num">42 104</td><td class="num">5</td><td class="num">3</td><td class="num">6</td>
          <td class="pcol">Example Light</td><td class="num">42 104</td><td class="num">6</td></tr>
        <tr class="sep"><td><b>No hair</b></td><td><span class="muted">without</span> Hair</td><td class="pcol warn">Medium</td><td class="num">49 368</td><td class="num">4</td><td class="num">1</td><td class="num">5</td>
          <td class="pcol dash">not made</td><td class="num dash">—</td><td class="num dash">—</td></tr>
      </table></div>
    <div class="card"><div class="head"><b>Textures</b></div>
      <div class="file"><span class="thumb"></span>Body<span class="meta ok">✓ Example.spp · Body (6 maps)</span></div>
      <div class="file"><span class="thumb"></span>Hair<span class="meta warn">⚠ guessed (70%) · Hair_1</span></div></div>
  </div></div>` + drawer();
