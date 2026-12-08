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
    else if (l) modsAnnounce("mods.latest", { tag: l.tag, size: megabytes(l.size) });
    else modsAnnounce("mods.reason_no_release");
  }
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
  if (others.length) {
    let names = others.slice(0, MODS_OTHERS_SHOWN).join(", ");
    if (others.length > MODS_OTHERS_SHOWN) names += `, ${t("mods.others_more", { n: others.length - MODS_OTHERS_SHOWN })}`;
    setI18n(o, "mods.others", { count: others.length, names });
  }
  card.classList.toggle("loading", !MODS.info && !MODS.error);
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
  } else if (latest) setI18n(check, "mods.latest", { tag: latest.tag, size: megabytes(latest.size) });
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
}
