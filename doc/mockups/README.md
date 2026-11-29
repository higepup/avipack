# UI mockups
HTML mockups of the planned UI design (doc/ui.md, design). Not shipped; open `index.html` in a browser.
`?tab=<screen>&look=<compact|tui>` opens a given screen, e.g. `index.html?tab=toggles&look=compact`.

| File | Holds |
| --- | --- |
| `style.css` | colours (tokens on `.app`), the compact look (`.app.compact`, always on) and the TUI look on top of it (`.app.tui`), every control's style |
| `widgets.js` | builders for the controls: `dd` dropdown, `txt` text field, `cb` checkbox, `sl` slider, `seg` segmented buttons, `plat` VRChat / Resonite switch, `tip` info circle |
| `frame.js` | the window around a screen (top bar, tabs, setup list, messages drawer) and the mockup's control bar |
| `screens/*.js` | one file per screen; `setup-*.js` register an Avatar setup tab (`tabs.<id> = {name, badge, group, hidden, html}`; `hidden` keeps it out of the setup list, e.g. the Base entry of Meshes & variants), the others a screen (`screens.<id> = () => html`) |
| `interact.js` | clicks: segmented buttons, checkboxes, chips, sliders (drag, or click to type) |
| `main.js` | reads the URL and draws the first screen |

New screen: add `screens/<name>.js` and a `<script>` line in `index.html` (before `interact.js`); setup tabs show in
script order.
