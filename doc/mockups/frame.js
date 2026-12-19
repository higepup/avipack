// The app window around every screen: top bar, tabs, setup list, messages drawer, and the mockup's own controls.
const tabs = {};     // setup tabs, filled by screens/setup-*.js (list order = script order)
const screens = {};  // other screens, filled by screens/*.js

function frameTop(tab, targets) {
  const t = (k, n, b) => `<div class="tab${k === tab ? " cur" : ""}" data-k="${k === "setup" ? "variants" : k}">${n}${b ? ` <span class="tbadge">${b}</span>` : ""}</div>`;
  return `<div class="topbar"><span class="brand">Avipack</span><span class="proj">Example</span>
      <span class="targets"><span class="hint">Make for</span><span class="pchip${targets === "resonite" ? "" : " on"}">VRChat</span><span class="pchip${targets === "vrchat" ? "" : " on"}">Resonite</span>${tip("Untick a platform you don't use: nothing is made for it, and its inputs, settings and messages are hidden.")}</span>
      <span class="spacer"></span><span class="btn ghost" data-k="settings">Settings</span></div>
    <div class="tabs">${t("inputs", "Inputs")}${t("setup", "Avatar setup", 2)}${t("check", "Statistics")}${t("build", "Build")}</div>`;
}
const drawer = () => `<div class="drawer"><div class="bar"><b>Messages</b><span><span class="dot" style="background:var(--err)"></span>0</span>
      <span><span class="dot" style="background:var(--warn)"></span>2</span><span><span class="dot" style="background:var(--info)"></span>3</span><span class="spacer"></span><span class="btn ghost">Show ▴</span></div></div>`;

// ---------- frame ----------
let cur = "shapekeys";
function render() {
  const app = document.getElementById("app");
  app.className = "app compact tui";  // the TUI look, on top of compact's colours and spacing
  if (screens[cur]) app.innerHTML = screens[cur]();
  else {
    const t = tabs[cur];
    const nav = Object.entries(tabs).filter(([, v]) => !v.hidden).map(([k, v]) =>
      (v.group ? `<div class="hdr">${v.group}</div>` : "") +
      `<a data-k="${k}" class="${k === cur || (k === "variants" && cur === "variantsBase") ? "cur" : ""}">${v.name}${v.badge ? `<span class="badge">${v.badge}</span>` : ""}</a>`).join("");
    app.innerHTML = frameTop("setup", t.targets) + `
      <div class="body"><div class="subnav"><div class="hdr">Avatar</div>${nav}</div>
        <div class="main">${t.html}</div></div>` + drawer();
  }
  const b = (k, n) => `<button data-k="${k}" class="${k === cur ? "on" : ""}">${n}</button>`;
  document.getElementById("controls").innerHTML =
    `<label>Screen</label>${b("start", "Start")}${b("inputs", "Inputs")}<label>Setup</label>` +
    Object.entries(tabs).filter(([, v]) => !v.hidden).map(([k, v]) => b(k, v.name)).join("") + b("check", "Statistics") + b("build", "Build") +
    `<label>Windows</label>` + b("settings", "Settings") + b("dialogs", "Dialogs") + `<label>Controls</label>` + b("dropdowns", "Dropdowns");
}
