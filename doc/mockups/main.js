// Start: ?tab=<screen>&look=<combined|compact> pick what is shown first.
const P = new URLSearchParams(location.search); const q = P.get("tab"); if (q && (tabs[q] || screens[q])) cur = q; if (P.get("look")) look = P.get("look");
render();
