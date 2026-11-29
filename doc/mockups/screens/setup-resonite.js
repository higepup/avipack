// Avatar setup tab: resonite
tabs.resonite = { name: "Resonite", group: "Platforms", html: `
  <div class="card"><div class="head"><b>Shader</b>${tip("XiexeToon is a toon shader; PBS looks realistic.")}</div>
    <div class="grid"><span class="lbl">All materials</span>${seg([["XiexeToon", true], ["PBS Metallic", false], ["PBS Specular", false]])}</div></div>
  <div class="card"><div class="head"><b>Per material</b></div>
    <table>
      <tr><td>Body</td><td>${seg([["Same as all", true], ["XiexeToon", false], ["PBS Metallic", false], ["PBS Specular", false]])}</td></tr>
      <tr><td>Hair</td><td>${seg([["Same as all", true], ["XiexeToon", false], ["PBS Metallic", false], ["PBS Specular", false]])}</td></tr>
      <tr><td>Jacket</td><td>${seg([["Same as all", false], ["XiexeToon", false], ["PBS Metallic", true], ["PBS Specular", false]])}</td></tr>
    </table></div>` };
