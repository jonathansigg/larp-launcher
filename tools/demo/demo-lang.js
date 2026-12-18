"use strict";

// The web demo's language, before the fake backend (tools/shots/stub.js) reads it from the
// address: ?lang=, else the browser's, else English.
(function () {
  const q = new URLSearchParams(location.search);
  const known = ["de", "de-CH", "en", "es", "fr", "pt-BR"];
  if (known.includes(q.get("lang"))) return;
  const wanted = (navigator.languages || [navigator.language || "en"]).map((l) => l.toLowerCase());
  const hit = wanted.map((w) => known.find((k) => w === k.toLowerCase() || w.split("-")[0] === k.toLowerCase().split("-")[0])).find(Boolean);
  q.set("lang", hit || "en");
  history.replaceState(null, "", `?${q}${location.hash}`);
})();
