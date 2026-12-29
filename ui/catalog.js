"use strict";

// "Discover mods" on the Mods page: every mod that is not installed yet. The list joins
// PortWatch's mod directory (catalog.rs), asked when the page is opened, with the mods the
// launcher knows how to install itself (MODS.info, VISE), which are there without a connection
// too. Those install through mods.js as before; every other one through the address field, so
// all its checks and questions apply. Names and descriptions are other people's text: set as
// text only, never as HTML.

const CATALOG = {
  list: null, // Entry[] of mod_catalog
  loading: false,
  error: null,
  category: "",
  page: 0,
  shown: "", // what the grid shows now, to leave its pictures alone while nothing changed
};

// Entries per page: fills whole rows of two, three or four.
const CATALOG_PAGE = 12;
const CATALOG_CATEGORIES = ["menus", "fun", "graphics", "hooks", "multiplayer", "other"];
// The kinds of the launcher's own mods, for one the directory does not list.
const CATALOG_OWN_KIND = { worldsmith: "menus", "mfg-unlocker": "graphics", vise: "hooks" };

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

// The directory's entries and the launcher's own mods, without what is installed. An entry of
// one of the latter carries it as `own`.
function catalogAll() {
  const own = [...((MODS.info && MODS.info.mods) || [])];
  if (MODS.extra) own.push(MODS.extra.vise);
  const added = new Set(((MODS.extra && MODS.extra.custom) || []).map((c) => c.repo.toLowerCase()));
  const at = (m) => m.url.toLowerCase();
  const out = [];
  for (const m of CATALOG.list || []) {
    const mine = own.find((o) => at(o) === at(m));
    // known by its former address: the launcher's own entry stands for it
    if (m.curated && !mine) continue;
    if (mine ? !modHere(mine) : !added.has(m.repo.toLowerCase())) out.push({ ...m, own: mine });
  }
  for (const o of own) {
    if (modHere(o) || out.some((m) => m.own === o)) continue;
    const card = o.url.startsWith("https://github.com/") ? [o.url.replace("https://github.com/", "https://opengraph.githubassets.com/1/")] : [];
    out.push({ name: o.name, url: o.url, category: CATALOG_OWN_KIND[o.id] || "other", summary: t(o.desc_key || "mods.vise.desc"), images: card, installable: true, own: o });
  }
  return out;
}

// The entries that fit the category and the search words.
function catalogHits(all) {
  const words = $("catalog-search").value.toLowerCase().split(/\s+/).filter(Boolean);
  return all.filter((m) => {
    if (CATALOG.category && m.category !== CATALOG.category) return false;
    const text = `${m.name} ${m.url} ${m.summary}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

function renderCatalogCategories(all) {
  const box = $("catalog-cats");
  const have = CATALOG_CATEGORIES.filter((c) => all.some((m) => m.category === c));
  if (CATALOG.category && !have.includes(CATALOG.category)) CATALOG.category = "";
  const focused = box.contains(document.activeElement) ? document.activeElement.dataset.cat : null;
  box.replaceChildren();
  for (const c of have.length ? ["", ...have] : []) {
    const b = el("button", "btn small-btn catalog-cat", `mods.catalog.cat.${c || "all"}`);
    b.type = "button";
    b.dataset.cat = c;
    b.classList.toggle("on", CATALOG.category === c);
    b.setAttribute("aria-pressed", String(CATALOG.category === c));
    b.addEventListener("click", () => {
      CATALOG.category = c;
      CATALOG.page = 0;
      renderCatalog();
    });
    box.append(b);
    if (c === focused) b.focus();
  }
}

// The entry's picture: the first of its addresses that loads, else its first letter.
function catalogPicture(m) {
  const box = el("div", "catalog-pic");
  box.setAttribute("aria-hidden", "true");
  const letter = el("span");
  setRaw(letter, [...m.name][0].toUpperCase());
  box.append(letter);
  const left = [...(m.images || [])];
  if (!left.length) return box;
  const img = document.createElement("img");
  img.alt = "";
  img.loading = "lazy";
  img.decoding = "async";
  img.referrerPolicy = "no-referrer";
  img.addEventListener("error", () => {
    if (left.length) img.src = left.shift();
    else img.remove();
  });
  img.src = left.shift();
  box.append(img);
  return box;
}

function installFromCatalog(m) {
  const own = m.own && m.own.id === "vise" ? MODS.extra && MODS.extra.vise : m.own && modRow(m.own.id);
  if (!own) {
    $("mods-add-input").value = m.url;
    $("catalog").scrollIntoView({ block: "start" });
    lookupCustom();
    return;
  }
  const vise = own.id === "vise";
  const block = vise ? extraInstallBlock(own) : modInstallBlock(own);
  if (block) toast(t(block[0], block[1]), true);
  else if (vise) installVise($("catalog-site"), own);
  else confirmModInstall(own, modLatest(own.id).tag, false);
}

function catalogItem(m) {
  const li = el("li", "mod");
  const body = el("div", "catalog-body");
  const head = el("div", "mod-head");
  const name = el("span", "mod-name");
  setRaw(name, m.name);
  head.append(name, el("span", "badge", `mods.catalog.cat.${m.category}`));
  if (m.own && m.own.nvidia_only) head.append(el("span", "badge nv", "mods.badge_nvidia"));
  body.append(head);
  if (m.summary) {
    const d = el("div", "mod-desc");
    setRaw(d, m.summary);
    d.title = m.summary;
    body.append(d);
  }
  const meta = el("div", "mod-meta muted");
  setRaw(meta, withHost(m));
  body.append(meta);
  const actions = el("div", "mod-actions");
  if (m.installable) {
    const add = el("button", "btn primary", "mods.catalog.install");
    add.type = "button";
    add.addEventListener("click", () => installFromCatalog(m));
    actions.append(add);
  }
  const page = el("button", "btn ghost", "mods.catalog.page");
  page.type = "button";
  const open = () => (!m.own ? invoke("open_catalog_link", { repo: m.repo }) : m.own.id === "vise" ? invoke("open_vise_link", { which: "github" }) : invoke("open_mod_link", { id: m.own.id }));
  page.addEventListener("click", () => open().catch((e) => toast(errText(e), true)));
  actions.append(page);
  if (!m.installable) actions.append(el("span", "muted small", "mods.catalog.program"));
  body.append(actions);
  li.append(catalogPicture(m), body);
  return li;
}

// The page numbers below the grid, with an arrow on either side; none for a single page.
function renderCatalogPages(count) {
  const box = $("catalog-pages");
  const focused = box.contains(document.activeElement) ? document.activeElement.dataset.to : null;
  box.replaceChildren();
  box.classList.toggle("hidden", count < 2);
  if (count < 2) return;
  const add = (to, text, key, params) => {
    const b = el("button", "btn small-btn catalog-cat");
    b.type = "button";
    b.dataset.to = text;
    setRaw(b, text);
    b.setAttribute("aria-label", t(key, params));
    b.disabled = to < 0 || to >= count;
    b.addEventListener("click", () => {
      CATALOG.page = to;
      renderCatalog();
      $("catalog-cats").scrollIntoView({ block: "start" });
    });
    box.append(b);
    if (text === focused && !b.disabled) b.focus({ preventScroll: true });
    return b;
  };
  add(CATALOG.page - 1, "‹", "mods.catalog.prev");
  for (let i = 0; i < count; i++) {
    const b = add(i, String(i + 1), "mods.catalog.page_n", { n: i + 1 });
    if (i === CATALOG.page) {
      b.classList.add("on");
      b.setAttribute("aria-current", "page");
    }
  }
  add(CATALOG.page + 1, "›", "mods.catalog.next");
}

function renderCatalog() {
  const status = $("catalog-status");
  const all = catalogAll();
  renderCatalogCategories(all);
  const hits = catalogHits(all);
  status.classList.toggle("err", !!CATALOG.error && !CATALOG.loading);
  if (CATALOG.loading) setI18n(status, "mods.catalog.loading");
  else if (CATALOG.error) setRaw(status, CATALOG.error);
  else setI18n(status, hits.length ? "mods.catalog.count" : "mods.catalog.none", { n: hits.length });
  $("catalog-retry").classList.toggle("hidden", CATALOG.loading || !CATALOG.error);
  const pages = Math.ceil(hits.length / CATALOG_PAGE);
  CATALOG.page = Math.max(0, Math.min(CATALOG.page, pages - 1));
  renderCatalogPages(pages);
  const onPage = hits.slice(CATALOG.page * CATALOG_PAGE, (CATALOG.page + 1) * CATALOG_PAGE);
  const shown = JSON.stringify(onPage.map((m) => [m.url, m.summary, m.images, !!m.own]));
  if (shown === CATALOG.shown) return;
  CATALOG.shown = shown;
  $("catalog-list").replaceChildren(...onPage.map(catalogItem));
}

// The installed mods changed (mods.js), or the page was opened.
function catalogChanged() {
  if (engine() === "lmb" || !app.installed || $("page-mods").classList.contains("hidden")) return;
  if (!CATALOG.list && !CATALOG.loading && !CATALOG.error) loadCatalog(false);
  else renderCatalog();
}

function initCatalog() {
  $("catalog-search").addEventListener("input", () => {
    CATALOG.page = 0;
    renderCatalog();
  });
  $("catalog-retry").addEventListener("click", () => loadCatalog(true));
  $("catalog-site").addEventListener("click", () => invoke("open_catalog_link", { repo: null }).catch((e) => toast(errText(e), true)));
  new MutationObserver(catalogChanged).observe($("page-mods"), { attributes: true, attributeFilter: ["class"] });
}

document.addEventListener("DOMContentLoaded", initCatalog); // app.js, loaded later, defines $
