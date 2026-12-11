"use strict";

// "Discover mods" on the Mods page: PortWatch's mod directory (catalog.rs), asked the first time
// the section is opened. "Install" puts the project's address into the own-mod field (mods.js),
// so every check and question there applies. All names and descriptions are other people's text:
// set as text only, never as HTML.

const CATALOG = {
  list: null, // Entry[] of mod_catalog
  loading: false,
  error: null,
  category: "",
};

const CATALOG_CATEGORIES = ["menus", "fun", "graphics", "hooks", "multiplayer", "launchers", "other"];

async function loadCatalog(refresh) {
  if (CATALOG.loading) return;
  CATALOG.loading = true;
  CATALOG.error = null;
  renderCatalog();
  try {
    CATALOG.list = await invoke("mod_catalog", { refresh });
  } catch (e) {
    CATALOG.error = errText(e);
  } finally {
    CATALOG.loading = false;
  }
  renderCatalog();
}

// The entries that fit the category and the search words.
function catalogHits() {
  const words = $("catalog-search").value.toLowerCase().split(/\s+/).filter(Boolean);
  return (CATALOG.list || []).filter((m) => {
    if (CATALOG.category && m.category !== CATALOG.category) return false;
    const text = `${m.name} ${m.repo} ${m.summary}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

function renderCatalogCategories() {
  const box = $("catalog-cats");
  const have = CATALOG_CATEGORIES.filter((c) => (CATALOG.list || []).some((m) => m.category === c));
  if (CATALOG.category && !have.includes(CATALOG.category)) CATALOG.category = "";
  const focused = document.activeElement && box.contains(document.activeElement) ? document.activeElement.dataset.cat : null;
  box.replaceChildren();
  for (const c of have.length ? ["", ...have] : []) {
    const b = el("button", "btn small-btn catalog-cat", `mods.catalog.cat.${c || "all"}`);
    b.type = "button";
    b.dataset.cat = c;
    b.classList.toggle("on", CATALOG.category === c);
    b.setAttribute("aria-pressed", String(CATALOG.category === c));
    b.addEventListener("click", () => {
      CATALOG.category = c;
      renderCatalog();
    });
    box.append(b);
    if (c === focused) b.focus();
  }
}

function catalogItem(m) {
  const li = el("li", "mod");
  const head = el("div", "mod-head");
  const name = el("span", "mod-name");
  setRaw(name, m.name);
  head.append(name, el("span", "badge", `mods.catalog.cat.${m.category}`));
  li.append(head);
  if (m.summary) {
    const d = el("div", "mod-desc");
    setRaw(d, m.summary);
    li.append(d);
  }
  const meta = el("div", "mod-meta muted");
  setRaw(meta, withHost(m));
  li.append(meta);
  const actions = el("div", "mod-actions");
  const own = ((MODS.extra && MODS.extra.custom) || []).find((c) => c.repo.toLowerCase() === m.repo.toLowerCase());
  if (m.curated || own) {
    actions.append(el("span", "muted small", own && own.installed ? "mods.catalog.installed" : "mods.catalog.listed"));
  } else if (m.installable) {
    const add = el("button", "btn primary", "mods.catalog.install");
    add.type = "button";
    add.addEventListener("click", () => {
      $("mods-add-input").value = m.url;
      $("mods-add").scrollIntoView({ block: "center" });
      lookupCustom();
    });
    actions.append(add);
  } else {
    actions.append(el("span", "muted small", "mods.catalog.program"));
  }
  const page = el("button", "btn ghost", "mods.catalog.page");
  page.type = "button";
  page.addEventListener("click", () => invoke("open_catalog_link", { repo: m.repo }).catch((e) => toast(errText(e), true)));
  actions.append(page);
  li.append(actions);
  return li;
}

function renderCatalog() {
  const status = $("catalog-status");
  const hits = catalogHits();
  status.classList.toggle("err", !!CATALOG.error);
  if (CATALOG.loading) setI18n(status, "mods.catalog.loading");
  else if (CATALOG.error) setRaw(status, CATALOG.error);
  else if (CATALOG.list) setI18n(status, hits.length ? "mods.catalog.count" : "mods.catalog.none", { n: hits.length });
  else setRaw(status, "");
  $("catalog-retry").classList.toggle("hidden", CATALOG.loading || !CATALOG.error);
  $("catalog-search").classList.toggle("hidden", !CATALOG.list);
  renderCatalogCategories();
  $("catalog-list").replaceChildren(...hits.map(catalogItem));
}

function initCatalog() {
  const box = $("catalog");
  box.addEventListener("toggle", () => {
    if (!box.open) return;
    if (!CATALOG.list) loadCatalog(false);
    else renderCatalog();
  });
  $("catalog-search").addEventListener("input", renderCatalog);
  $("catalog-retry").addEventListener("click", () => loadCatalog(true));
  $("catalog-site").addEventListener("click", () => invoke("open_catalog_link", { repo: null }).catch((e) => toast(errText(e), true)));
  // a mod added, installed or removed changes what an entry offers
  new MutationObserver(() => {
    if (box.open && CATALOG.list) renderCatalog();
  }).observe($("mods-extra-list"), { childList: true });
}

document.addEventListener("DOMContentLoaded", initCatalog); // app.js, loaded later, defines $
