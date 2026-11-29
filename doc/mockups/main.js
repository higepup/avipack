// Start: ?tab=<screen> picks what is shown first.
const P = new URLSearchParams(location.search); const q = P.get("tab"); if (q && (tabs[q] || screens[q])) cur = q;
render();
