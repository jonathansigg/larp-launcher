"use strict";

// The "Mods" card: a curated installer for the mods of the backend's fixed catalog (WorldSmith
// Trainer VI, MFG Unlocker). Install, update and delete run as jobs through the job panel of
// source.js (SRC.job, openLog, jobEnded); each mod's release list comes from its host through the
// launcher's release cache. Shown only while larp is installed (installed-only). Loaded after
// source.js and before app.js, which calls initMods(), loadMods() and modsRunState().

const MODS = {
  info: null, // ModsInfo of list_mods
  error: null,
  rel: {}, // id -> { list, loading, error } (mod_releases)
  pick: {}, // id -> the tag chosen under "Older version …", kept until its job starts
};

// At most this many names on the "other mod files" line; the rest as "+N more".
const MODS_OTHERS_SHOWN = 10;

// Says a result through the card's one live region (it stays in the page, so it is announced).
function modsAnnounce(key, params) {
  setI18n($("mods-live"), key, params);
}

const modRow = (id) => ((MODS.info && MODS.info.mods) || []).find((m) => m.id === id) || null;

/* ---------- loading ---------- */

async function loadMods() {
  loadLoadOrder(); // loadorder.js
  if (!app.installed) {
    MODS.info = null;
    renderMods();
    loadModsExtra();
    return;
  }
  try {
    MODS.info = await invoke("list_mods");
    MODS.error = null;
  } catch (e) {
    MODS.info = null;
    MODS.error = errText(e);
  }
  renderMods();
  loadModsExtra();
  for (const m of (MODS.info && MODS.info.mods) || []) {
    if (!MODS.rel[m.id] || (!MODS.rel[m.id].list && !MODS.rel[m.id].loading)) loadModReleases(m.id, false);
  }
}

// The release list of one mod; `refresh` asks its host again ("Nach Updates suchen", 30 s floor).
async function loadModReleases(id, refresh) {
  const r = (MODS.rel[id] = MODS.rel[id] || { list: null, loading: false, error: null });
  r.loading = true;
  r.error = null;
  renderMods();
  if (refresh) modsAnnounce("mods.checking");
  try {
    r.list = await invoke("mod_releases", { id, refresh });
  } catch (e) {
    r.error = errText(e);
  } finally {
    r.loading = false;
  }
  renderMods();
  if (refresh) {
    const l = modLatest(id);
    if (r.error) modsAnnounce("mods.check_failed", { e: r.error });
    else if (l) modsAnnounce(...latestText(l));
    else modsAnnounce("mods.reason_no_release");
  }
}

// The text of the newest release `r`: [key, params]. GitLab does not say how big a file is.
function latestText(r) {
  return r.size ? ["mods.latest", { tag: r.tag, size: megabytes(r.size) }] : ["mods.latest_nosize", { tag: r.tag }];
}

// The button that opens the project page of the mod `m`, named after its host.
function hostBtn(m, fid) {
  const b = el("button", "btn ghost");
  b.type = "button";
  b.dataset.fid = fid;
  b.title = m.url;
  setRaw(b, m.host);
  return b;
}

// A project's address with its host, as shown before anything is installed from it.
const withHost = (m) => m.url.replace(/^https:\/\//, "");

/* ---------- state ---------- */

// The newest release of a mod, or null while unknown.
function modLatest(id) {
  const r = MODS.rel[id];
  return r && r.list && r.list.length ? r.list[0] : null;
}

const sameTag = (a, b) => String(a).replace(/^v/i, "").toLowerCase() === String(b).replace(/^v/i, "").toLowerCase();

// "none" | "current" | "update" | "manual"
function modStatus(m) {
  if (!m.installed) return "none";
  if (m.manual) return "manual";
  const latest = modLatest(m.id);
  return latest && !sameTag(latest.tag, m.tag) ? "update" : "current";
}

// Why Install / Update of `m` cannot start now: [key, params] or null. A backend reason (an
// NVIDIA-only mod on another GPU) is shown as it came.
function modInstallBlock(m) {
  const run = runBlock();
  if (run) return run;
  if (m.gpu_block) return ["mods.reason_raw", { e: m.gpu_block }];
  const r = MODS.rel[m.id];
  if (!r || r.loading) return ["mods.reason_loading"];
  if (!modLatest(m.id)) return r.error ? ["mods.reason_check_failed"] : ["mods.reason_no_release"];
  // a changed install may always be installed again (Reinstall, after a confirmation)
  if (modStatus(m) === "current" && !modChanged(m)) return ["mods.reason_current"];
  return null;
}

const modChanged = (m) => !!(m.changed && m.changed.length);
// MFG Unlocker on an RTX 40/50: larp has its own unlocker there, which the DLL replaces
const replacesBuiltin = (m) => m.id === "mfg-unlocker" && !!app.hw && app.hw.gpu_gen >= 40;

// Why the chosen older version cannot be installed now: [key, params] or null.
function modOlderBlock(m) {
  const run = runBlock();
  if (run) return run;
  if (m.gpu_block) return ["mods.reason_raw", { e: m.gpu_block }];
  if (!MODS.pick[m.id]) return ["mods.reason_pick_version"];
  return null;
}

// Asks before installing `tag` of `m` and starts the job. A changed install, or a file put
// there by hand, is replaced only after a confirmation that names it (the backend's repair; the
// old file is kept as .bak); otherwise an older version gets its own question, and MFG Unlocker
// on an RTX 40/50 says that it replaces larp's built-in unlocker. The newest gets none.
async function confirmModInstall(m, tag, older) {
  if (SRC.confirm) return;
  const repair = modChanged(m) || !!m.manual;
  if (m.manual) {
    if (!(await confirmDialog("mods.replace_title", "mods.replace_text", "mods.repair_ok", { name: m.name, tag, file: m.file }))) return;
  } else if (repair) {
    const files = m.changed.map((f) => `${m.file.slice(0, m.file.length - m.target.length)}${f}`).join(", ");
    if (!(await confirmDialog("mods.repair_title", "mods.repair_text", "mods.repair_ok", { name: m.name, tag, files }))) return;
  } else if (!m.installed && replacesBuiltin(m)) {
    if (!(await confirmDialog("mods.builtin_title", "mods.builtin_text", "mods.builtin_ok", { name: m.name, tag }))) return;
  } else if (older) {
    if (!(await confirmDialog("mods.older_title", "mods.older_text", "mods.older_ok", { name: m.name, tag }))) return;
  }
  if (runBlock()) return; // something started while the dialog was open
  delete MODS.pick[m.id];
  startModJob("install", m, tag, repair);
}

/* ---------- rendering ---------- */

function el(tag, cls, key, params) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (key) setI18n(e, key, params);
  return e;
}

// Whether a catalog mod or VISE is (or was, with files left) installed: it has its place on top.
const modHere = (m) => !!(m.installed || m.tag || (m.changed && m.changed.length));

function renderMods() {
  const card = $("mods-card");
  const errBox = $("mods-error");
  errBox.classList.toggle("hidden", !MODS.error);
  if (MODS.error) setI18n(errBox, "mods.load_failed", { e: MODS.error });
  const list = $("mods-list");
  const focusedId = list.contains(document.activeElement) ? document.activeElement.dataset.fid : null;
  list.replaceChildren();
  // one that is not installed is offered by catalog.js
  for (const m of (MODS.info && MODS.info.mods) || []) if (modHere(m)) list.append(modItem(m));
  const others = (MODS.info && MODS.info.others) || [];
  const o = $("mods-others");
  o.classList.toggle("hidden", !others.length);
  if (others.length) {
    let names = others.slice(0, MODS_OTHERS_SHOWN).join(", ");
    if (others.length > MODS_OTHERS_SHOWN) names += `, ${t("mods.others_more", { n: others.length - MODS_OTHERS_SHOWN })}`;
    setI18n(o, "mods.others", { count: others.length, names });
  }
  card.classList.toggle("loading", !MODS.info && !MODS.error);
  renderModsExtra();
  modsRunState();
  if (focusedId) {
    const again = list.querySelector(`[data-fid="${focusedId}"]`);
    (again || $("page-mods-title")).focus({ preventScroll: true });
  }
}

function modItem(m) {
  const li = el("li", "mod");
  li.dataset.mod = m.id;
  const status = modStatus(m);
  const latest = modLatest(m.id);
  const r = MODS.rel[m.id] || {};

  const head = el("div", "mod-head");
  const name = el("span", "mod-name");
  setRaw(name, m.name);
  head.append(name);
  if (m.experimental) {
    const b = el("span", "badge exp", "mods.badge_experimental");
    b.dataset.i18nTitle = "mods.experimental_help";
    b.title = t("mods.experimental_help");
    head.append(b);
  }
  if (m.nvidia_only) head.append(el("span", "badge nv", "mods.badge_nvidia"));
  head.append(el("span", "spacer"));
  const st = el("span", `mod-status ${status}`);
  const dot = el("span", `dot ${status === "update" ? "new" : status === "none" ? "" : "ok"}`);
  dot.setAttribute("aria-hidden", "true");
  const stText = el("span");
  if (status === "none") setI18n(stText, "mods.status_none");
  else if (status === "manual") setI18n(stText, "mods.status_manual");
  else if (status === "update") setI18n(stText, "mods.status_update", { tag: m.tag, latest: latest.tag });
  else setI18n(stText, "mods.status_installed", { tag: m.tag });
  st.append(dot, stText);
  head.append(st);
  li.append(head);

  li.append(el("div", "mod-desc", m.desc_key));
  const meta = el("div", "mod-meta muted small", "mods.meta", { file: m.file, license: m.license });
  li.append(meta);
  if (m.experimental) li.append(el("div", "mod-note warn small", "mods.experimental_note"));
  if (replacesBuiltin(m)) li.append(el("div", "mod-note warn small", "mods.builtin_note"));
  if (m.changed && m.changed.length) li.append(el("div", "mod-note warn small", "mods.changed", { files: m.changed.join(", ") }));
  // the result is announced through #mods-live (this line is rebuilt with every render)
  const check = el("div", "mod-check muted small");
  if (r.loading) setI18n(check, "mods.checking");
  else if (r.error) {
    setI18n(check, "mods.check_failed", { e: r.error });
    check.classList.add("err");
  } else if (latest) setI18n(check, ...latestText(latest));
  li.append(check);

  const actions = el("div", "mod-actions");
  const instKey =
    status === "none" ? "mods.install"
    : status === "manual" ? "mods.replace"
    : status === "update" || !modChanged(m) ? "mods.update"
    : "mods.reinstall";
  const inst = el("button", "btn primary", instKey);
  inst.type = "button";
  inst.dataset.fid = `${m.id}-install`;
  inst.dataset.act = "install";
  const why = el("span", "mod-why muted small");
  why.id = `mod-why-${m.id}`;
  inst.setAttribute("aria-describedby", why.id);
  inst.addEventListener("click", () => {
    if (isBlocked(inst)) return;
    const l = modLatest(m.id);
    if (l) confirmModInstall(m, l.tag, false);
  });
  const checkBtn = el("button", "btn", "mods.check");
  checkBtn.type = "button";
  checkBtn.dataset.fid = `${m.id}-check`;
  checkBtn.dataset.act = "check";
  checkBtn.addEventListener("click", () => {
    if (isBlocked(checkBtn)) return;
    loadModReleases(m.id, true);
  });
  const gh = hostBtn(m, `${m.id}-github`);
  gh.addEventListener("click", () => invoke("open_mod_link", { id: m.id }).catch((e) => toast(errText(e), true)));
  const del = el("button", "btn ghost danger", "mods.delete");
  del.type = "button";
  del.dataset.fid = `${m.id}-delete`;
  del.dataset.act = "delete";
  del.addEventListener("click", () => deleteMod(del, m));
  // Delete's reason, for screen readers (the visible line says Install's)
  const delWhy = el("span", "sr-only");
  delWhy.id = `mod-delwhy-${m.id}`;
  delWhy.dataset.why = "delete";
  del.setAttribute("aria-describedby", delWhy.id);
  actions.append(inst, checkBtn, gh, del, why, delWhy);
  li.append(actions);

  // older releases: every release with the asset but the newest, chosen in a plain select (no
  // side effect, so every entry can be reached with the arrow keys) and installed by its button
  const older = r.list ? r.list.slice(1) : [];
  if (MODS.pick[m.id] && !older.some((x) => x.tag === MODS.pick[m.id])) delete MODS.pick[m.id];
  if (older.length) {
    const row = el("div", "mod-older");
    const sel = el("select", "mod-older-sel");
    sel.dataset.fid = `${m.id}-older`;
    sel.dataset.act = "older";
    sel.dataset.i18nAriaLabel = "mods.older";
    sel.setAttribute("aria-label", t("mods.older"));
    sel.id = `mod-older-${m.id}`;
    const first = el("option", "", "mods.older");
    first.value = "";
    sel.append(first);
    for (const x of older) {
      const o = document.createElement("option");
      o.value = x.tag;
      const d = new Date(x.published);
      const date = isNaN(d) ? "" : d.toLocaleDateString(currentLang, { year: "numeric", month: "short", day: "numeric" });
      o.textContent = date ? `${x.tag} · ${date}` : x.tag;
      sel.append(o);
    }
    sel.value = MODS.pick[m.id] || "";
    sel.addEventListener("change", () => {
      if (sel.value) MODS.pick[m.id] = sel.value;
      else delete MODS.pick[m.id];
      modsRunState();
    });
    const go = el("button", "btn", "mods.older_install");
    go.type = "button";
    go.dataset.fid = `${m.id}-older-install`;
    go.dataset.act = "older-install";
    const goWhy = el("span", "sr-only");
    goWhy.id = `mod-older-why-${m.id}`;
    goWhy.dataset.why = "older";
    go.setAttribute("aria-describedby", `${sel.id} ${goWhy.id}`);
    go.addEventListener("click", () => {
      const tag = MODS.pick[m.id];
      if (isBlocked(go) || !tag) return;
      confirmModInstall(m, tag, true);
    });
    row.append(sel, go, goWhy);
    li.append(row);
  }
  return li;
}

// Enables or blocks each mod's buttons for the run state and its own state.
function modsRunState() {
  for (const m of (MODS.info && MODS.info.mods) || []) {
    const li = $("mods-list").querySelector(`[data-mod="${m.id}"]`);
    if (!li) continue;
    const why = li.querySelector(`#mod-why-${m.id}`);
    const inst = li.querySelector('[data-act="install"]');
    const instBlock = modInstallBlock(m);
    setBlocked(inst, null, instBlock);
    const del = li.querySelector('[data-act="delete"]');
    // a file the launcher did not write is never deleted (the backend refuses it too)
    const delBlock = runBlock() || (!m.installed ? ["mods.reason_not_installed"] : m.manual ? ["mods.reason_manual"] : null);
    setBlocked(del, li.querySelector('[data-why="delete"]'), delBlock);
    const r = MODS.rel[m.id];
    setBlocked(li.querySelector('[data-act="check"]'), null, r && r.loading ? ["mods.checking"] : null);
    // the select stays usable (choosing has no effect); its button carries the reason (for
    // screen readers; the visible line above already says why nothing can be installed)
    const go = li.querySelector('[data-act="older-install"]');
    if (go) setBlocked(go, li.querySelector('[data-why="older"]'), modOlderBlock(m));
    // one reason line: why Install cannot run (not while the list is still loading)
    const shown = instBlock && instBlock[0] !== "mods.reason_loading" ? instBlock : null;
    if (shown) setI18n(why, shown[0], shown[1]);
    else setRaw(why, "");
  }
  modsExtraRunState();
  loadOrderRunState(); // loadorder.js
}

/* ---------- jobs ---------- */

async function startModJob(kind, m, tag, repair) {
  const job = { kind: "mod", cancellable: false, cancelling: false, fresh: false };
  SRC.job = job;
  openLog(kind === "install" ? ["job.mod_install", { name: m.name, tag }] : ["job.mod_delete", { name: m.name }]);
  renderRunState();
  try {
    const ok =
      kind === "install"
        ? await invoke("start_mod_install", { id: m.id, tag, repair: !!repair })
        : await invoke("start_mod_delete", { id: m.id });
    if (!ok && SRC.job === job) jobEnded(false, t("job.not_started"), []);
  } catch (e) {
    if (SRC.job === job) jobEnded(false, errText(e), []);
  }
}

async function deleteMod(btn, m) {
  if (isBlocked(btn) || SRC.confirm) return;
  if (!(await confirmDialog("mods.delete_title", "mods.delete_text", "mods.delete_ok", { name: m.name, file: m.file }))) return;
  if (runBlock()) return; // something started while the dialog was open
  startModJob("delete", m);
}

function initMods() {
  $("mods-list").addEventListener("keydown", (e) => {
    if (e.key === "Escape" && e.target.tagName === "SELECT") e.target.blur();
  });
  initModsExtra();
}

/* ---------- VISE, own mods, "Nach Updates suchen" ---------- */

// VISE (bundle.rs) and the own mods (custom_mods.rs) live in #mods-extra-list; the add field
// below it. "Nach Updates suchen" in the page head checks every installed mod (curated, own,
// VISE) through check_mod_updates: once when the page is first opened per session, and on each
// click; window.larpCheckModUpdates runs the same check for the sidebar foot (Task 14a). The
// Mods menu item gets the update dot while any installed mod has a newer release.

Object.assign(MODS, {
  extra: null, // ModsExtra of list_mods_extra: { custom: [...], vise: {...} }
  extraError: null,
  upd: {}, // id -> UpdateRow of the last check
  updChecking: null, // the running check's promise
  updOpened: false, // the page's own first check of this session ran
  vise: { rel: undefined, loading: false, error: null, scriptsOpen: false, hotkeysOpen: new Set() }, // vise_release; the Skripte section's open state
  lookup: null, // CustomLookup of the add field
  lookupBusy: false,
  lookupError: null,
  lookupPick: "",
});

const customRow = (id) => ((MODS.extra && MODS.extra.custom) || []).find((c) => c.id === id) || null;

async function loadModsExtra() {
  if (!app.installed) {
    MODS.extra = null;
    MODS.upd = {};
    renderModsExtra();
    return;
  }
  try {
    MODS.extra = await invoke("list_mods_extra");
    MODS.extraError = null;
    // an older install's unchanged demo trainer was switched off, once (bundle::trainer_off_once)
    if (MODS.extra && MODS.extra.vise && MODS.extra.vise.trainer_switched_off) toast(t("mods.vise.trainer_off_once"));
  } catch (e) {
    MODS.extra = null;
    MODS.extraError = errText(e);
  }
  renderModsExtra();
  if (MODS.vise.rel === undefined && !MODS.vise.loading) loadViseRelease(false);
}

async function loadViseRelease(refresh) {
  MODS.vise.loading = true;
  renderModsExtra();
  try {
    MODS.vise.rel = await invoke("vise_release", { refresh });
    MODS.vise.error = null;
  } catch (e) {
    MODS.vise.rel = null;
    MODS.vise.error = errText(e);
  } finally {
    MODS.vise.loading = false;
  }
  renderModsExtra();
}

// The newest release of an own mod or VISE from the last check (or VISE's own release list),
// null while unknown.
function extraLatest(id) {
  const u = MODS.upd[id];
  if (u && u.latest) return u.latest;
  if (id === "vise" && MODS.vise.rel) return MODS.vise.rel.tag;
  return null;
}

// "none" | "current" | "update" | "unknown" for an own mod or VISE row `m`. An update is what
// the backend's check said (a newer version, never an older fallback), while the tag it checked
// is still the installed one (so an update just installed clears it).
function extraStatus(m) {
  if (!m.installed) return "none";
  const u = MODS.upd[m.id];
  if (u && u.latest && u.installed && m.tag) return u.update && sameTag(u.installed, m.tag) ? "update" : "current";
  const latest = extraLatest(m.id);
  if (!latest) return "unknown";
  return m.tag && !sameTag(latest, m.tag) ? "update" : "current";
}

// Whether any installed mod has a newer release (the Mods menu item's dot). Compared with the
// installed tags as they are now, so an update just installed clears it.
function modsUpdateAvailable() {
  if (!app.installed) return false;
  const curated = ((MODS.info && MODS.info.mods) || []).some((m) => modStatus(m) === "update");
  const extra = MODS.extra ? [...MODS.extra.custom, MODS.extra.vise] : [];
  return curated || extra.some((m) => extraStatus(m) === "update");
}

/* ---------- the update check ---------- */

window.larpCheckModUpdates = async () => {
  if (MODS.updChecking) return MODS.updChecking;
  if (!app.installed) return [];
  MODS.updOpened = true; // the page's first-visit check would only repeat this one
  MODS.updChecking = (async () => {
    modsAnnounce("mods.update.checking");
    let rows = [];
    try {
      rows = await invoke("check_mod_updates");
      MODS.upd = {};
      for (const r of rows) MODS.upd[r.id] = r;
      // the catalog's release lists come from the same, now fresh, cache
      for (const r of rows) {
        if (!modRow(r.id)) continue;
        if (r.error) MODS.rel[r.id] = { list: (MODS.rel[r.id] && MODS.rel[r.id].list) || null, loading: false, error: r.error };
        else await loadModReleases(r.id, false);
      }
      if (rows.some((r) => r.id === "vise" && !r.error)) await loadViseRelease(false);
      if (!MODS.info) await loadMods();
      else if (!MODS.extra) await loadModsExtra();
      const failed = rows.filter((r) => r.error).length;
      const updates = rows.filter((r) => r.update).length;
      if (failed) modsAnnounce("mods.update.done_failed", { count: updates, failed });
      else if (updates) modsAnnounce("mods.update.done_some", { count: updates });
      else modsAnnounce("mods.update.done_none");
    } catch (e) {
      modsAnnounce("mods.update.failed", { e: errText(e) });
      toast(t("mods.update.failed", { e: errText(e) }), true, aiCmdAction("check_mod_updates"));
    }
    return rows;
  })();
  // the busy state is set before this render: the button shows it and blocks at once
  renderUpdHead();
  try {
    return await MODS.updChecking;
  } finally {
    MODS.updChecking = null;
    renderMods();
    renderNav();
  }
};

function renderUpdHead() {
  const b = $("mods-check-all");
  setI18n(b, MODS.updChecking ? "mods.update.checking" : "mods.update.check_all");
  setBlocked(b, null, MODS.updChecking ? ["mods.update.checking"] : !app.installed ? ["nav.needs_install"] : null);
}

/* ---------- rendering ---------- */

function renderModsExtra() {
  const list = $("mods-extra-list");
  const focusedId = list.contains(document.activeElement) ? document.activeElement.dataset.fid : null;
  list.replaceChildren();
  if (MODS.extraError) {
    const li = el("li", "error", "mods.load_failed", { e: MODS.extraError });
    li.setAttribute("role", "alert");
    list.append(li);
  }
  if (MODS.extra) {
    if (modHere(MODS.extra.vise)) list.append(viseItem(MODS.extra.vise));
    for (const c of MODS.extra.custom) list.append(customItem(c));
  }
  const none = MODS.info && MODS.extra && !$("mods-list").children.length && !list.children.length;
  $("mods-empty").classList.toggle("hidden", !none);
  renderAddField();
  renderUpdHead();
  catalogChanged(); // catalog.js
  modsExtraRunState();
  if (focusedId) {
    const again = list.querySelector(`[data-fid="${CSS.escape(focusedId)}"]`);
    (again || $("page-mods-title")).focus({ preventScroll: true });
  }
}

// The status line of an own mod or VISE: dot and text.
function extraStatusEl(m, status) {
  const st = el("span", `mod-status ${status === "unknown" ? "current" : status}`);
  const dot = el("span", `dot ${status === "update" ? "new" : status === "none" ? "" : "ok"}`);
  dot.setAttribute("aria-hidden", "true");
  const text = el("span");
  if (status === "none") setI18n(text, "mods.status_none");
  else if (m.id === "vise" && !m.enabled) setI18n(text, "mods.vise.status_off", { tag: m.tag || "?" });
  else if (status === "update") setI18n(text, "mods.status_update", { tag: m.tag || "?", latest: extraLatest(m.id) });
  else if (status === "current") setI18n(text, "mods.update.current_tag", { tag: m.tag || "?" });
  else setI18n(text, "mods.status_installed", { tag: m.tag || "?" });
  st.append(dot, text);
  return st;
}

// The per-row result of the last check: an error, else nothing (the status says the rest).
function extraCheckEl(id) {
  const line = el("div", "mod-check muted small");
  const u = MODS.upd[id];
  if (u && u.error) {
    setI18n(line, "mods.check_failed", { e: u.error });
    line.classList.add("err");
  }
  return line;
}

function btn(cls, key, fid, act) {
  const b = el("button", cls, key);
  b.type = "button";
  b.dataset.fid = fid;
  if (act) b.dataset.act = act;
  return b;
}

function viseItem(v) {
  const li = el("li", "mod");
  li.dataset.extra = v.id;
  const status = extraStatus(v);
  const head = el("div", "mod-head");
  const name = el("span", "mod-name");
  setRaw(name, v.name);
  head.append(name, el("span", "spacer"), extraStatusEl(v, status));
  li.append(head);
  li.append(el("div", "mod-desc", "mods.vise.desc"));
  li.append(el("div", "mod-meta muted small", "mods.vise.meta", { license: v.license }));
  if (v.changed && v.changed.length) li.append(el("div", "mod-note warn small", "mods.vise.changed", { files: v.changed.join(", ") }));
  if (v.proxy_foreign && !v.disabled) li.append(el("div", "mod-note warn small", "mods.vise.proxy_note"));
  if (v.installed) li.append(viseScriptsEl(v.scripts || []));
  const check = extraCheckEl(v.id);
  if (!check.textContent && MODS.vise.error) {
    setI18n(check, "mods.check_failed", { e: MODS.vise.error });
    check.classList.add("err");
  } else if (!check.textContent && MODS.vise.rel) {
    setI18n(check, "mods.latest", { tag: MODS.vise.rel.tag, size: megabytes(MODS.vise.rel.size) });
  }
  li.append(check);

  const actions = el("div", "mod-actions");
  const inst = btn("btn primary", !v.installed ? "mods.install" : status === "update" ? "mods.update.update" : "mods.reinstall", "vise-install", "install");
  const why = el("span", "mod-why muted small");
  why.id = "mod-why-vise";
  inst.setAttribute("aria-describedby", why.id);
  inst.addEventListener("click", () => installVise(inst, v));
  const gh = btn("btn ghost", "mods.github", "vise-github");
  gh.title = v.url;
  gh.addEventListener("click", () => invoke("open_vise_link", { which: "github" }).catch((e) => toast(errText(e), true)));
  const del = btn("btn ghost danger", "mods.delete", "vise-delete", "delete");
  del.addEventListener("click", () => deleteVise(del, v));
  actions.append(inst, gh, del);
  if (v.installed) {
    // the switch: renames bin\xinput1_4.dll <-> .off ("Ohne Mods starten" does not reach it)
    const sw = el("label", "check mod-switch");
    sw.dataset.i18nTitle = "mods.vise.switch_help";
    sw.title = t("mods.vise.switch_help");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = !!v.enabled;
    box.dataset.fid = "vise-switch";
    box.dataset.act = "switch";
    const mark = el("span", "box");
    mark.setAttribute("aria-hidden", "true");
    box.addEventListener("change", () => switchVise(box));
    sw.append(box, mark, el("span", "", "mods.vise.switch"));
    actions.append(sw);
  }
  actions.append(why);
  li.append(actions);
  return li;
}

// VISE's scripts (vise_scripts.rs): bin\scripts\*.luau (on) and bin\scripts\.disabled\ (off),
// each with a switch, its comment's first line, its hotkey lines (expandable) and a badge for
// keys larp uses itself (F10 is larp's menu; keys of the PC mapping).
function viseScriptsEl(scripts) {
  const box = el("details", "vise-scripts");
  box.open = MODS.vise.scriptsOpen;
  box.addEventListener("toggle", () => (MODS.vise.scriptsOpen = box.open));
  const sum = el("summary", "", "mods.vise.scripts", { n: scripts.length, on: scripts.filter((s) => s.enabled).length });
  sum.dataset.fid = "vise-scripts";
  box.append(sum, el("p", "muted small", "mods.vise.scripts_note"));
  if (!scripts.length) {
    box.append(el("p", "muted small", "mods.vise.scripts_none"));
    return box;
  }
  const list = el("ul", "vise-script-list");
  for (const s of scripts) {
    const row = el("li", "vise-script");
    const head = el("div", "vise-script-head");
    const sw = el("label", "check");
    sw.dataset.i18nTitle = "mods.vise.script_switch_help";
    sw.title = t("mods.vise.script_switch_help");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = !!s.enabled;
    cb.dataset.fid = `vise-script-${s.enabled ? "on" : "off"}-${s.name}`;
    cb.dataset.act = "switch";
    const mark = el("span", "box");
    mark.setAttribute("aria-hidden", "true");
    const name = el("span", "vise-script-name");
    setRaw(name, s.name);
    cb.addEventListener("change", () => switchViseScript(cb, s));
    sw.append(cb, mark, name);
    head.append(sw);
    for (const c of s.conflicts || []) {
      const badge = c.action ? el("span", "badge conflict", "mods.vise.script_conflict_controls", { key: c.key }) : el("span", "badge conflict", "mods.vise.script_conflict_menu", { key: c.key });
      badge.dataset.i18nTitle = "mods.vise.script_conflict_help";
      badge.title = t("mods.vise.script_conflict_help");
      head.append(badge);
    }
    row.append(head);
    if (s.summary) {
      const d = el("div", "mod-desc small");
      setRaw(d, s.summary);
      row.append(d);
    }
    if (s.hotkeys && s.hotkeys.length) {
      const keys = el("details", "vise-script-keys small");
      const id = `${s.enabled ? "on" : "off"}/${s.name}`;
      keys.open = MODS.vise.hotkeysOpen.has(id);
      keys.addEventListener("toggle", () => (keys.open ? MODS.vise.hotkeysOpen.add(id) : MODS.vise.hotkeysOpen.delete(id)));
      const ks = el("summary", "muted", "mods.vise.script_hotkeys", { n: s.hotkeys.length });
      ks.dataset.fid = `vise-script-keys-${id}`;
      const text = el("div", "vise-script-keytext");
      setRaw(text, s.hotkeys.join("\n"));
      keys.append(ks, text);
      row.append(keys);
    }
    list.append(row);
  }
  box.append(list);
  return box;
}

function customItem(c) {
  const li = el("li", "mod");
  li.dataset.extra = c.id;
  const status = extraStatus(c);
  const head = el("div", "mod-head");
  const name = el("span", "mod-name");
  setRaw(name, c.repo);
  // a VISE plugin (bin\plugins\, custom_mods.rs): its own badge, note and switch
  const plugin = c.kind === "vise_plugin";
  head.append(name);
  if (plugin) head.append(el("span", "badge own", "mods.custom.vise_badge"));
  head.append(el("span", "spacer"), extraStatusEl(c, status));
  li.append(head);
  if (plugin) li.append(el("div", "mod-desc", "mods.custom.vise_note"));
  if (c.files.length) li.append(el("div", "mod-meta muted small", "mods.custom.files", { files: c.files.join(", ") }));
  if (c.changed && c.changed.length) {
    const changed = plugin ? c.changed.map((f) => `bin\\plugins\\${f.replace(/\//g, "\\")}`).join(", ") : c.changed.join(", ");
    li.append(el("div", "mod-note warn small", plugin ? "mods.custom.vise_changed" : "mods.changed", { files: changed }));
  }
  li.append(extraCheckEl(c.id));

  const actions = el("div", "mod-actions");
  const inst = btn("btn primary", !c.installed ? "mods.install" : status === "update" ? "mods.update.update" : "mods.reinstall", `${c.id}-install`, "install");
  const why = el("span", "mod-why muted small");
  why.id = `mod-why-${c.id.replace(/[^a-z0-9-]/g, "-")}`;
  inst.setAttribute("aria-describedby", why.id);
  inst.addEventListener("click", () => installCustom(inst, c));
  const gh = hostBtn(c, `${c.id}-github`);
  gh.addEventListener("click", () => invoke("open_custom_mod_link", { repo: c.repo }).catch((e) => toast(errText(e), true)));
  const del = btn("btn ghost danger", "mods.delete", `${c.id}-delete`, "delete");
  del.addEventListener("click", () => deleteCustom(del, c, false));
  const rm = btn("btn ghost danger", "mods.custom.remove", `${c.id}-remove`, "remove");
  rm.addEventListener("click", () => deleteCustom(rm, c, true));
  actions.append(inst, gh, del, rm);
  if (plugin && c.installed) {
    // the switch: moves its .asi to bin\plugins\.disabled\ and back (VISE ignores that folder)
    const sw = el("label", "check mod-switch");
    sw.dataset.i18nTitle = "mods.custom.vise_switch_help";
    sw.title = t("mods.custom.vise_switch_help");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = !!c.enabled;
    box.dataset.fid = `${c.id}-switch`;
    box.dataset.act = "switch";
    const mark = el("span", "box");
    mark.setAttribute("aria-hidden", "true");
    box.addEventListener("change", () => switchCustomPlugin(box, c));
    sw.append(box, mark, el("span", "", "mods.custom.vise_switch"));
    actions.append(sw);
  }
  actions.append(why);
  li.append(actions);
  return li;
}

// Why Install / Update of an own mod or VISE cannot start now: [key, params] or null.
function extraInstallBlock(m) {
  const run = runBlock();
  if (run) return run;
  if (m.id === "vise") {
    if (MODS.vise.loading) return ["mods.reason_loading"];
    if (!MODS.vise.rel) return MODS.vise.error ? ["mods.reason_check_failed"] : ["mods.reason_no_release"];
  }
  return null;
}

function modsExtraRunState() {
  const list = $("mods-extra-list");
  for (const m of MODS.extra ? [MODS.extra.vise, ...MODS.extra.custom] : []) {
    const li = list.querySelector(`[data-extra="${CSS.escape(m.id)}"]`);
    if (!li) continue;
    const block = extraInstallBlock(m);
    setBlocked(li.querySelector('[data-act="install"]'), li.querySelector(".mod-why"), block);
    // VISE: anything recorded may be deleted, also when its proxy or core is gone
    const present = m.id === "vise" ? !!m.tag : m.installed;
    const delBlock = runBlock() || (!present ? ["mods.reason_not_installed"] : null);
    setBlocked(li.querySelector('[data-act="delete"]'), null, delBlock);
    const rm = li.querySelector('[data-act="remove"]');
    if (rm) setBlocked(rm, null, runBlock());
    for (const sw of li.querySelectorAll('[data-act="switch"]')) sw.disabled = !!runBlock();
  }
  renderAddField();
}

/* ---------- actions ---------- */

// Starts a job of the backend command `cmd` with `args`, in the job panel of source.js.
async function startExtraJob(cmd, args, log) {
  const job = { kind: "mod", cancellable: false, cancelling: false, fresh: false };
  SRC.job = job;
  openLog(log);
  aiHelpJobDetail(cmd, args);
  renderRunState();
  try {
    const ok = await invoke(cmd, args);
    if (!ok && SRC.job === job) jobEnded(false, t("job.not_started"), []);
  } catch (e) {
    if (SRC.job === job) jobEnded(false, errText(e), []);
  }
}

// Asks for the explicit trust tick of an asset without any checksum. Resolves true only when
// the box was ticked and Install pressed.
function trustDialog(params) {
  return new Promise((resolve) => {
    const dlg = $("mods-trust");
    const box = $("mods-trust-check");
    const ok = $("mods-trust-ok");
    const last = document.activeElement;
    setI18n($("mods-trust-text"), "mods.custom.trust_text", params);
    box.checked = false;
    const sync = () => setBlocked(ok, null, box.checked ? null : ["mods.custom.trust_check"]);
    sync();
    const close = (yes) => {
      dlg.classList.add("hidden");
      box.removeEventListener("change", sync);
      ok.removeEventListener("click", onOk);
      $("mods-trust-cancel").removeEventListener("click", onCancel);
      dlg.removeEventListener("keydown", onKey);
      MODS.trustOpen = false;
      if (last && document.body.contains(last)) last.focus();
      resolve(yes);
    };
    const onOk = () => {
      if (box.checked) close(true);
    };
    const onCancel = () => close(false);
    const onKey = (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close(false);
      } else if (e.key === "Tab") {
        const f = [box, $("mods-trust-cancel"), ok];
        const i = f.indexOf(document.activeElement);
        f[(i + (e.shiftKey ? f.length - 1 : 1)) % f.length].focus();
        e.preventDefault();
      }
    };
    box.addEventListener("change", sync);
    ok.addEventListener("click", onOk);
    $("mods-trust-cancel").addEventListener("click", onCancel);
    dlg.addEventListener("keydown", onKey);
    MODS.trustOpen = true;
    dlg.classList.remove("hidden");
    box.focus();
  });
}

const dialogOpen = () => !!SRC.confirm || !!MODS.trustOpen;

async function installVise(b, v) {
  if (isBlocked(b) || dialogOpen()) return;
  const tag = extraLatest("vise") || "";
  let confirmProxy = false;
  // switched off, an update goes to xinput1_4.dll.off and leaves a foreign proxy alone
  if (v.proxy_foreign && !v.disabled) {
    if (!(await confirmDialog("mods.vise.proxy_title"
, "mods.vise.proxy_text", "mods.vise.proxy_ok", {}))) return;
    confirmProxy = true;
  } else if (v.installed) {
    if (!(await confirmDialog("mods.update.confirm_title", "mods.update.confirm_text", "mods.update.confirm_ok", { name: v.name, tag }))) return;
  }
  if (runBlock()) return;
  startExtraJob("start_vise_install", { confirmProxy }, ["job.mod_install", { name: v.name, tag }]);
}

async function deleteVise(b, v) {
  if (isBlocked(b) || dialogOpen()) return;
  // own VISE plugins stay (they are the user's), but do not load without VISE: said here
  const text = v.plugins ? "mods.vise.delete_text_plugins" : "mods.vise.delete_text";
  if (!(await confirmDialog("mods.delete_title", text, "mods.delete_ok", { n: v.plugins || 0 }))) return;
  if (runBlock()) return;
  startExtraJob("start_vise_delete", {}, ["job.mod_delete", { name: "VISE" }]);
}

async function switchVise(box) {
  const on = box.checked;
  if (runBlock()) {
    box.checked = !on;
    return;
  }
  try {
    await invoke("set_vise_enabled", { on });
    modsAnnounce(on ? "mods.vise.switched_on" : "mods.vise.switched_off");
  } catch (e) {
    box.checked = !on;
    toast(errText(e), true, aiCmdAction("set_vise_enabled", { on }));
  }
  loadModsExtra();
}

async function switchViseScript(box, s) {
  const on = box.checked;
  if (runBlock()) {
    box.checked = !on;
    return;
  }
  try {
    await invoke("set_vise_script_enabled", { name: s.name, on });
    modsAnnounce(on ? "mods.vise.script_on" : "mods.vise.script_off", { name: s.name });
  } catch (e) {
    box.checked = !on;
    toast(errText(e), true);
  }
  loadModsExtra();
}

async function switchCustomPlugin(box, c) {
  const on = box.checked;
  if (runBlock()) {
    box.checked = !on;
    return;
  }
  try {
    await invoke("set_custom_plugin_enabled", { repo: c.repo, on });
    modsAnnounce(on ? "mods.custom.vise_switched_on" : "mods.custom.vise_switched_off", { repo: c.repo });
  } catch (e) {
    box.checked = !on;
    toast(errText(e), true);
  }
  loadModsExtra();
}

async function installCustom(b, c) {
  if (isBlocked(b) || dialogOpen()) return;
  // whether its asset can be checked comes from the update check (run it when it has not)
  if (!MODS.upd[c.id]) await window.larpCheckModUpdates();
  const u = MODS.upd[c.id];
  if (!u || !u.latest) {
    toast(u && u.error ? t("mods.check_failed", { e: u.error }) : t("mods.reason_no_release"), true, aiCmdAction("start_custom_mod_install", { repo: c.repo }));
    return;
  }
  const tag = u.latest;
  // a VISE plugin's changed files always stay (no repair)
  const repair = c.kind !== "vise_plugin" && !!(c.changed && c.changed.length);
  if (repair) {
    const files = c.changed.map((f) => `mods\\${f}`).join(", ");
    if (!(await confirmDialog("mods.repair_title", "mods.repair_text", "mods.repair_ok", { name: c.repo, tag, files }))) return;
  } else if (u.unchecked) {
    // no checksum: the explicit tick is the confirmation
  } else if (c.installed) {
    if (!(await confirmDialog("mods.update.confirm_title", "mods.update.confirm_text", "mods.update.confirm_ok", { name: c.repo, tag }))) return;
  }
  let trust = false;
  if (u.unchecked) {
    if (!(await trustDialog({ name: u.asset || c.repo, repo: withHost(c), tag }))) return;
    trust = true;
  }
  if (runBlock()) return;
  startExtraJob("start_custom_mod_install", { repo: c.repo, asset: null, trust, repair }, ["job.mod_install", { name: c.repo, tag }]);
}

async function deleteCustom(b, c, forget) {
  if (isBlocked(b) || dialogOpen()) return;
  const files = c.files.join(", ") || "–";
  const ok = forget
    ? await confirmDialog("mods.custom.remove_title", "mods.custom.remove_text", "mods.custom.remove_ok", { repo: c.repo, files })
    : await confirmDialog("mods.delete_title", "mods.custom.delete_text", "mods.delete_ok", { repo: c.repo, files });
  if (!ok || runBlock()) return;
  startExtraJob("start_custom_mod_delete", { repo: c.repo, forget }, ["job.mod_delete", { name: c.repo }]);
}

/* ---------- the add field ---------- */

async function lookupCustom() {
  const input = $("mods-add-input").value.trim();
  if (!input || MODS.lookupBusy || !app.installed) return;
  MODS.lookupBusy = true;
  MODS.lookup = null;
  MODS.lookupError = null;
  MODS.lookupPick = "";
  renderAddField();
  try {
    MODS.lookup = await invoke("custom_mod_lookup", { input });
    // one fitting file: chosen already
    if (MODS.lookup.assets.length === 1) MODS.lookupPick = MODS.lookup.assets[0].name;
    // the lookup stored the repo as a not installed entry: its row shows now
    loadModsExtra();

  } catch (e) {
    MODS.lookupError = errText(e);
  } finally {
    MODS.lookupBusy = false;
  }
  renderAddField();
  if (MODS.lookup) $("mods-add-sel").focus();
}

function addBlock() {
  const run = runBlock();
  if (run) return run;
  if (!MODS.lookup) return ["mods.custom.reason_empty"];
  if (!MODS.lookupPick) return ["mods.custom.reason_pick"];
  return null;
}

function renderAddField() {
  const status = $("mods-add-status");
  status.classList.toggle("err", !!MODS.lookupError);
  if (MODS.lookupBusy) setI18n(status, "mods.custom.looking");
  else if (MODS.lookupError) setRaw(status, MODS.lookupError);
  else if (MODS.lookup) setI18n(status, "mods.custom.found", { repo: withHost(MODS.lookup), tag: MODS.lookup.tag });
  else setRaw(status, "");
  $("mods-add-ai").classList.toggle("hidden", !MODS.lookupError || MODS.lookupBusy);
  setBlocked($("mods-add-btn"), null, MODS.lookupBusy ? ["mods.custom.looking"] : !app.installed ? ["nav.needs_install"] : null);
  const pick = $("mods-add-pick");
  pick.classList.toggle("hidden", !MODS.lookup);
  if (!MODS.lookup) return;
  const sel = $("mods-add-sel");
  const want = MODS.lookup.assets.map((a) => a.name).join("\n");
  if (sel.dataset.for !== `${MODS.lookup.repo}\n${MODS.lookup.tag}\n${want}`) {
    sel.dataset.for = `${MODS.lookup.repo}\n${MODS.lookup.tag}\n${want}`;
    sel.replaceChildren();
    if (MODS.lookup.assets.length > 1) {
      const first = el("option", "", "mods.custom.pick_label");
      first.value = "";
      sel.append(first);
    }
    for (const a of MODS.lookup.assets) {
      const o = document.createElement("option");
      o.value = a.name;
      const size = a.size ? ` (${megabytes(a.size)})` : "";
      o.textContent = `${a.name}${size}${a.checked ? "" : ` · ${t("mods.custom.unchecked")}`}`;
      sel.append(o);
    }
  }
  sel.value = MODS.lookupPick;
  setBlocked($("mods-add-install"), $("mods-add-why"), addBlock());
}

async function installPicked() {
  const b = $("mods-add-install");
  if (isBlocked(b) || dialogOpen()) return;
  const l = MODS.lookup;
  const a = l && l.assets.find((x) => x.name === MODS.lookupPick);
  if (!a) return;
  let trust = false;
  if (!a.checked) {
    if (!(await trustDialog({ name: a.name, repo: withHost(l), tag: l.tag }))) return;
    trust = true;
  }
  if (runBlock()) return;
  MODS.lookup = null;
  MODS.lookupPick = "";
  $("mods-add-input").value = "";
  renderAddField();
  startExtraJob("start_custom_mod_install", { repo: l.repo, asset: a.name, trust, repair: false }, ["job.mod_install", { name: l.repo, tag: l.tag }]);
}

function initModsExtra() {
  $("mods-check-all").addEventListener("click", () => {
    if (isBlocked($("mods-check-all"))) return;
    window.larpCheckModUpdates();
  });
  $("mods-add-btn").addEventListener("click", () => {
    if (!isBlocked($("mods-add-btn"))) lookupCustom();
  });
  $("mods-add-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      lookupCustom();
    }
  });
  $("mods-add-sel").addEventListener("change", () => {
    MODS.lookupPick = $("mods-add-sel").value;
    renderAddField();
  });
  $("mods-add-install").addEventListener("click", installPicked);
  // the page's own check: once per session, when the page is first opened
  const opened = () => {
    if (MODS.updOpened || !app.installed) return;
    MODS.updOpened = true;
    window.larpCheckModUpdates();
  };
  new MutationObserver(() => {
    if (!$("page-mods").classList.contains("hidden")) opened();
  }).observe($("page-mods"), { attributes: true, attributeFilter: ["class"] });
}
