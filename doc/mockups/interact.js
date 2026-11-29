// Makes the controls clickable: segmented buttons, checkboxes, chips, sliders (drag or click to type).
document.addEventListener("click", e => {
  const lk = e.target.closest("[data-look]"); if (lk) { look = lk.dataset.look; render(); return; }
  const k = e.target.closest("[data-k]"); if (k) { if (k.dataset.k !== "build") { cur = k.dataset.k; render(); } return; }
  const s = e.target.closest(".seg > span");
  if (s && !s.classList.contains("na")) {
    if (s.parentElement.classList.contains("multi")) s.classList.toggle("on");
    else { [...s.parentElement.children].forEach(x => x.classList.remove("on")); s.classList.add("on"); }
  }
  const c = e.target.closest(".cb, .pchip"); if (c) c.classList.toggle("on");
});
// slider: drag to change, click to type (Enter / leaving sets it, Esc cancels)
document.addEventListener("mousedown", e => {
  const s = e.target.closest(".slider"); if (!s || s.classList.contains("editing")) return;
  const max = +s.dataset.max, dec = +s.dataset.dec, span = s.querySelector(":scope > span");
  const label = span.querySelector("em")?.outerHTML || "";
  const val = () => parseFloat(span.textContent.replace(/^[^\d.-]*/, ""));
  const set = v => { v = Math.min(max, Math.max(0, v)); s.querySelector("b").style.width = v / max * 100 + "%"; span.innerHTML = label + v.toFixed(dec); };
  const x0 = e.clientX, w = s.getBoundingClientRect().width, v0 = val(); let moved = false;
  const mm = ev => { if (Math.abs(ev.clientX - x0) > 3) moved = true; if (moved) set(v0 + (ev.clientX - x0) / w * max); };
  const mu = () => { removeEventListener("mousemove", mm); removeEventListener("mouseup", mu); if (moved) return;
    s.classList.add("editing"); const inp = document.createElement("input"); inp.value = v0.toFixed(dec); span.style.visibility = "hidden"; s.appendChild(inp); inp.focus(); inp.select();
    const done = ok => { if (!s.classList.contains("editing")) return; s.classList.remove("editing"); inp.remove(); span.style.visibility = "";
      if (ok && !isNaN(parseFloat(inp.value))) set(parseFloat(inp.value)); };
    inp.onkeydown = k => { if (k.key === "Enter") done(true); if (k.key === "Escape") done(false); }; inp.onblur = () => done(true); };
  addEventListener("mousemove", mm); addEventListener("mouseup", mu);
});
