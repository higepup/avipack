# UI mockups
HTML mockups of the planned UI design (doc/ui/shell.md, design). Not shipped; open `index.html` in a browser.
`?tab=<screen>` opens a given screen, e.g. `index.html?tab=toggles`. Only the TUI look is drawn (the app's look,
doc/ui/shell.md, design); a browser opens the scripts only over HTTP (`python -m http.server` in this folder).

| File | Holds |
| --- | --- |
| `style.css` | colours (tokens on `.app`), the compact base (`.app.compact`) and the TUI look on top of it (`.app.tui`, both always on), every control's style, windows and dialogs (`.overlay`, `.dialog`) |
| `widgets.js` | builders for the controls: `dd` dropdown, `txt` text field, `cb` checkbox, `sl` slider, `seg` segmented buttons, `plat` VRChat / Resonite switch, `tip` info circle |
| `frame.js` | the window around a screen (top bar, tabs, setup list, messages drawer) and the mockup's control bar |
| `screens/*.js` | one file per screen; `setup-*.js` register an Avatar setup tab (`tabs.<id> = {name, badge, group, hidden, html}`; `hidden` keeps it out of the setup list, e.g. the Base entry of Meshes & variants or a selected collider), the others a screen (`screens.<id> = () => html`): start, inputs, check (Statistics), build, settings and dialogs (windows over the Inputs screen), dropdowns |
| `interact.js` | clicks: screens and list entries (`data-k`), segmented buttons, checkboxes, chips, sliders (drag, or click to type) |
| `main.js` | reads the URL and draws the first screen |

New screen: add `screens/<name>.js` and a `<script>` line in `index.html` (before `interact.js`); setup tabs show in
script order.
