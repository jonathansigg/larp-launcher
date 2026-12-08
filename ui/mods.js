"use strict";

// The "Mods" card: a curated installer for the mods of the backend's fixed catalog (WorldSmith
// Trainer VI, MFG Unlocker). Install, update and delete run as jobs through the job panel of
// source.js (SRC.job, openLog, jobEnded); each mod's release list comes from GitHub through the
// launcher's release cache. Shown only while larp is installed (installed-only). Loaded after
// source.js and before app.js, which calls initMods(), loadMods() and modsRunState().

const MODS = {
  info: null, // ModsInfo of list_mods
  error: null,
  rel: {}, // id -> { list, loading, error } (mod_releases)
};

const modRow = (id) => ((MODS.info && MODS.info.mods) || []).find((m) => m.id === id) || null;

/* ---------- loading ---------- */

async function loadMods() {
  if (!app.installed) {
    MODS.info = null;
    renderMods();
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
  for (const m of (MODS.info && MODS.info.mods) || []) {
    if (!MODS.rel[m.id] || (!MODS.rel[m.id].list && !MODS.rel[m.id].loading)) loadModReleases(m.id, false);
  }
}

// The release list of one mod; `refresh` asks GitHub again ("Nach Updates suchen", 30 s floor).
async function loadModReleases(id, refresh) {
  const r = (MODS.rel[id] = MODS.rel[id] || { list: null, loading: false, error: null });
  r.loading = true;
  r.error = null;
  renderMods();
  try {
    r.list = await invoke("mod_releases", { id, refresh });
  } catch (e) {
    r.error = errText(e);
  } finally {
    r.loading = false;
  }
  renderMods();
}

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
  if (!modLatest(m.id)) return ["mods.reason_no_release"];
  if (modStatus(m) === "current") return ["mods.reason_current"];
  return null;
}

/* ---------- rendering ---------- */

function el(tag, cls, key, params) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (key) setI18n(e, key, params);
  return e;
}

function renderMods() {
  const card = $("mods-card");
  const errBox = $("mods-error");
  errBox.classList.toggle("hidden", !MODS.error);
  if (MODS.error) setI18n(errBox, "mods.load_failed", { e: MODS.error });
  const list = $("mods-list");
  const focusedId = list.contains(document.activeElement) ? document.activeElement.dataset.fid : null;
  list.replaceChildren();
  for (const m of (MODS.info && MODS.info.mods) || []) list.append(modItem(m));
  const others = (MODS.info && MODS.info.others) || [];
  const o = $("mods-others");
  o.classList.toggle("hidden", !others.length);
  if (others.length) setI18n(o, "mods.others", { count: others.length, names: others.join(", ") });
  card.classList.toggle("loading", !MODS.info && !MODS.error);
  modsRunState();
  if (focusedId) {
    const again = list.querySelector(`[data-fid="${focusedId}"]`);
    (again || $("mods-heading")).focus({ preventScroll: true });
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
  const meta = el("div", "mod-meta muted small", "mods.meta", { file: `mods\\${m.target}`, license: m.license });
  li.append(meta);
  if (m.experimental) li.append(el("div", "mod-note warn small", "mods.experimental_note"));
  if (m.changed && m.changed.length) li.append(el("div", "mod-note warn small", "mods.changed", { files: m.changed.join(", ") }));
  const check = el("div", "mod-check muted small");
  check.setAttribute("aria-live", "polite");
  if (r.loading) setI18n(check, "mods.checking");
  else if (r.error) {
    setI18n(check, "mods.check_failed", { e: r.error });
    check.classList.add("err");
  } else if (latest) setI18n(check, "mods.latest", { tag: latest.tag, size: megabytes(latest.size) });
  li.append(check);

  const actions = el("div", "mod-actions");
  const inst = el("button", "btn primary", status === "none" ? "mods.install" : "mods.update");
  inst.type = "button";
  inst.dataset.fid = `${m.id}-install`;
  inst.dataset.act = "install";
  const why = el("span", "mod-why muted small");
  why.id = `mod-why-${m.id}`;
  inst.setAttribute("aria-describedby", why.id);
  inst.addEventListener("click", () => {
    if (isBlocked(inst)) return;
    const l = modLatest(m.id);
    if (l) startModJob("install", m, l.tag);
  });
  const checkBtn = el("button", "btn", "mods.check");
  checkBtn.type = "button";
  checkBtn.dataset.fid = `${m.id}-check`;
  checkBtn.dataset.act = "check";
  checkBtn.addEventListener("click", () => {
    if (isBlocked(checkBtn)) return;
    loadModReleases(m.id, true);
  });
  const gh = el("button", "btn ghost", "mods.github");
  gh.type = "button";
  gh.dataset.fid = `${m.id}-github`;
  gh.title = m.url;
  gh.addEventListener("click", () => invoke("open_mod_link", { id: m.id }).catch((e) => toast(errText(e), true)));
  const del = el("button", "btn ghost danger", "mods.delete");
  del.type = "button";
  del.dataset.fid = `${m.id}-delete`;
  del.dataset.act = "delete";
  del.addEventListener("click", () => deleteMod(del, m));
  actions.append(inst, checkBtn, gh, del, why);
  li.append(actions);

  // older releases: every release with the asset but the newest, picked from a select
  const older = r.list ? r.list.slice(1) : [];
  if (older.length) {
    const row = el("div", "mod-older");
    const sel = el("select", "mod-older-sel");
    sel.dataset.fid = `${m.id}-older`;
    sel.dataset.act = "older";
    sel.dataset.i18nAriaLabel = "mods.older";
    sel.setAttribute("aria-label", t("mods.older"));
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
    sel.addEventListener("change", async () => {
      const tag = sel.value;
      sel.value = "";
      if (!tag || isBlocked(sel)) return;
      if (!(await confirmDialog("mods.older_title", "mods.older_text", "mods.older_ok", { name: m.name, tag }))) return;
      startModJob("install", m, tag);
    });
    row.append(sel);
    li.append(row);
  }
  return li;
}

// Enables or blocks each mod's buttons for the run state and its own state.
function modsRunState() {
  for (const m of (MODS.info && MODS.info.mods) || []) {
    const li = $("mods-list").querySelector(`[data-mod="${m.id}"]`);
    if (!li) continue;
    const why = li.querySelector(".mod-why");
    const inst = li.querySelector('[data-act="install"]');
    const instBlock = modInstallBlock(m);
    setBlocked(inst, null, instBlock);
    const del = li.querySelector('[data-act="delete"]');
    const delBlock = runBlock() || (!m.installed ? ["mods.reason_not_installed"] : null);
    setBlocked(del, null, delBlock);
    const r = MODS.rel[m.id];
    setBlocked(li.querySelector('[data-act="check"]'), null, r && r.loading ? ["mods.checking"] : null);
    const sel = li.querySelector('[data-act="older"]');
    if (sel) {
      const off = !!(runBlock() || m.gpu_block);
      sel.disabled = off;
      sel.setAttribute("aria-disabled", String(off));
    }
    // one reason line: why Install cannot run (not while the list is still loading)
    const shown = instBlock && instBlock[0] !== "mods.reason_loading" ? instBlock : null;
    if (shown) setI18n(why, shown[0], shown[1]);
    else setRaw(why, "");
  }
}

/* ---------- jobs ---------- */

async function startModJob(kind, m, tag) {
  const job = { kind: "mod", cancellable: false, cancelling: false, fresh: false };
  SRC.job = job;
  openLog(kind === "install" ? ["job.mod_install", { name: m.name, tag }] : ["job.mod_delete", { name: m.name }]);
  renderRunState();
  try {
    const ok =
      kind === "install" ? await invoke("start_mod_install", { id: m.id, tag }) : await invoke("start_mod_delete", { id: m.id });
    if (!ok && SRC.job === job) jobEnded(false, t("job.not_started"), []);
  } catch (e) {
    if (SRC.job === job) jobEnded(false, errText(e), []);
  }
}

async function deleteMod(btn, m) {
  if (isBlocked(btn) || SRC.confirm) return;
  const text = m.manual ? "mods.delete_manual_text" : "mods.delete_text";
  if (!(await confirmDialog("mods.delete_title", text, "mods.delete_ok", { name: m.name, file: `mods\\${m.target}` }))) return;
  if (runBlock()) return; // something started while the dialog was open
  startModJob("delete", m);
}

function initMods() {
  $("mods-list").addEventListener("keydown", (e) => {
    if (e.key === "Escape" && e.target.tagName === "SELECT") e.target.blur();
  });
}
