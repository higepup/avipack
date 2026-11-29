// Screen: open dropdowns (examples of every kind of list the editors use)
screens.dropdowns = () => frameTop("setup") + `
  <div class="body"><div class="main">
    <div class="cols4">
      <div class="card"><div class="head"><b>Short list</b>${tip("A few fixed choices. The current one is marked.")}</div>
        ${menu("Toggle", [["Not set"], ["Not used"], ["Viseme (lip sync)"], ["Eyelid"], ["Toggle", {sel: 1}], ["Slider"]])}</div>
      <div class="card"><div class="head"><b>Taken choices</b>${tip("A choice another row already uses stays pickable but says who has it.")}</div>
        ${menu("O", ["--Silence", ["sil"], "--Lips", ["PP"], ["FF"], ["TH"], ["DD"], "--Vowels", ["aa", {note: "vrc.v_aa"}], ["E"], ["I"], ["O", {sel: 1, note: "Mouth_O"}], ["U"]], {more: 6, w: 150})}</div>
      <div class="card"><div class="head"><b>Long list, search</b>${tip("Bones, meshes, shape keys: typing filters the list.")}</div>
        ${menu("Hair_Front", [["Hair_Front", {sel: 1}], ["Hair_Front.001"], ["Hair_Front_end"], ["Hair_Back"], ["Hair_Side_L"], ["Hair_Side_R"]], {search: "hair", more: 12, w: 190})}</div>
      <div class="card"><div class="head"><b>Not available</b>${tip("Choices that can't be used are greyed out; hover says why.")}</div>
        ${menu("Show / hide mesh", [["Show / hide mesh", {sel: 1}], ["Set shape key"], ["Swap material"], ["Show / hide copy", {dis: 1, hint: "This avatar has no mesh copies yet."}]], {w: 190})}</div>
    </div>
    <div class="cols4">
    <div class="card"><div class="head"><b>Project menu</b>${tip("The project name at the top left. Reset avatar setup puts every setting back to what the app guessed from your files.")}</div>
      ${menu("Example", [["Rename…"], ["Reset avatar setup…"], ["Close project"], ["Delete project…"]], {w: 190})}</div>
    </div>
    <div class="card"><div class="head"><b>In a table</b>${tip("The menu opens over the rows below it.")}</div>
      <table>
        <tr><th>Material</th><th>Texture set</th></tr>
        <tr><td>Jacket</td><td>${menu("Jacket_Leather", ["--Example.spp", ["Body", {note: "6 maps"}], ["Hair_1", {note: "4 maps"}], ["Jacket_Leather", {sel: 1, note: "5 maps"}], "--Texture files", ["Body_BaseMap", {note: "1 map"}]], {w: 220})}</td></tr>
        <tr><td>Eyes</td><td>${dd("Automatic")}</td></tr>
        <tr><td>Hat</td><td>${dd("Automatic")}</td></tr>
      </table></div>
  </div></div>` + drawer();
