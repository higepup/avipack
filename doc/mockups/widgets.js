// Builders for the Blender-like controls. Each returns an HTML string.
const dd = (t, cls = "") => `<span class="f dd ${cls}">${t}</span>`;
const txt = (t, ph) => t ? `<span class="f txt">${t}</span>` : `<span class="f txt empty">${ph}</span>`;
const cb = (on, t = "") => `<span class="cb${on ? " on" : ""}"><i></i>${t}</span>`;
const tip = t => `<span class="tip" title="${t}">ⓘ</span>`;
const sl = (v, label = "", max = 1, dec = 2) => `<span class="slider" data-max="${max}" data-dec="${dec}"><b style="width:${v / max * 100}%"></b><span><em>${label}</em>${v.toFixed(dec)}</span></span>`;
const seg = (items, multi) => `<span class="seg${multi ? " multi" : ""}">${items.map(([t, on, na]) => `<span class="${on ? "on" : ""}${na ? " na" : ""}"${na ? ` title="${na}"` : ""}>${t}</span>`).join("")}</span>`;
const plat = (v, r, rNa) => seg([["VRChat", v], ["Resonite", r, rNa]], true);
const D = `<span class="dash">—</span>`;
