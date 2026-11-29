// Dialogs that ask before something happens.
screens.dialogs = () => screens.inputs() + `
  <div class="overlay"><div class="dialogs">
    <div class="dialog"><div class="head"><b>Substance 3D Painter opens next</b></div>
      <span>Painter opens in its own window to export the textures of Example.spp. It works on a copy, never on your file, and closes by itself.</span>
      <div class="actions"><span class="btn">Skip the .spp files this time</span><span class="btn primary">Open Painter and continue</span></div></div>
    <div class="dialog"><div class="head"><b>Reset avatar setup?</b></div>
      <span>Every setting goes back to what the app guessed from your files. Your files are not changed.</span>
      <div class="actions"><span class="btn">Cancel</span><span class="btn primary">Reset</span></div></div>
  </div></div>`;
