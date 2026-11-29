// Builders for the Blender-like controls. Each returns an HTML string.
const dd = (t, cls = "") => `<span class="f dd ${cls}">${t}</span>`;
const txt = (t, ph) => t ? `<span class="f txt">${t}</span>` : `<span class="f txt empty">${ph}</span>`;
const cb = (on, t = "") => `<span class="cb${on ? " on" : ""}"><i></i>${t}</span>`;
const tip = t => `<span class="tip" title="${t}">ⓘ</span>`;
const sl = (v, label = "", max = 1, dec = 2) => `<span class="slider" data-max="${max}" data-dec="${dec}"><b style="width:${v / max * 100}%"></b><span><em>${label}</em>${v.toFixed(dec)}</span></span>`;
const seg = (items, multi) => `<span class="seg${multi ? " multi" : ""}">${items.map(([t, on, na]) => `<span class="${on ? "on" : ""}${na ? " na" : ""}"${na ? ` title="${na}"` : ""}>${t}</span>`).join("")}</span>`;
const plat = (v, r, rNa) => seg([["VRChat", v], ["Resonite", r, rNa]], true);
const D = `<span class="dash">—</span>`;

// An open dropdown: the field and its menu under it. items: [text, {sel, dis, hint, note}] or "--Group" for a group heading.
// opts: {search: "placeholder", more: n (items below the fold), w: min width}.
const menu = (field, items, opts = {}) => `<span class="ddwrap">${dd(field, "open")}<span class="menu" style="min-width:${opts.w || 170}px">` +
  (opts.search ? `<span class="msearch">${opts.search}</span>` : "") +
  items.map(it => typeof it === "string" && it.startsWith("--") ? `<span class="mgroup">${it.slice(2)}</span>`
    : (([t, o = {}]) => `<span class="mi${o.sel ? " sel" : ""}${o.dis ? " dis" : ""}"${o.hint ? ` title="${o.hint}"` : ""}>${t}${o.note ? `<em>${o.note}</em>` : ""}</span>`)(Array.isArray(it) ? it : [it])).join("") +
  (opts.more ? `<span class="mmore">▾ ${opts.more} more</span>` : "") + `</span></span>`;
