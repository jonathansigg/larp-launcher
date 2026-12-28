"use strict";

// Several larp installations side by side (main.rs/installs.rs): the list at the top of the
// Source page (switch, default ★, rename, open, remove), the "New installation" dialog and the
// "larp version" selector on the Start page. The current installation is the larp folder all
// pages show and act on; switching it reloads them (app.js reloadAll). Loaded after source.js
// (its job panel and helpers) and before app.js, which calls initInstalls(), instRunState()
// from renderRunState and instLoad() from reloadAll.

const INST = {
  list: null, // installs::List
  loadError: null,
  sizes: {}, // id -> bytes, per load
  updates: {}, // id -> an update was available at the last check while it was current
  renaming: null, // id whose name is being edited
  busy: false, // a switch, create or remove in flight
  rmTarget: null, // the installation the remove dialog is for
  newMode: "copy",
  nameEdited: false,
  dirEdited: false,
  suggestTimer: 0,
  suggestSeq: 0,
  cache: null, // cache_copy_check of the dialog's target
  cacheTimer: 0,
  cacheSeq: 0,
  lastFocus: null,
};

const instItems = () => (INST.list ? INST.list.items : []);
const instById = (id) => instItems().find((v) => v.id === id) || null;
const instCurrent = () => instItems().find((v) => v.is_current) || null;

async function instLoad() {
  try {
    INST.list = await invoke("list_installations");
    INST.loadError = null;
  } catch (e) {
    INST.loadError = errText(e);
  }
  instRender();
  instRenderPick();
  instLoadSizes();
}

// Folder sizes one after the other (the shader cache can be large).
async function instLoadSizes() {
  for (const v of instItems()) {
    if (!v.dir_exists || INST.sizes[v.id] !== undefined) continue;
    try {
      INST.sizes[v.id] = await invoke("installation_size", { id: v.id });
    } catch (_) {
      INST.sizes[v.id] = null;
    }
    const el = document.querySelector(`#inst-list [data-inst-size="${v.id}"]`);
    if (el) setRaw(el, instSizeText(v.id));
  }
}

function instSizeText(id) {
  const b = INST.sizes[id];
  if (b === undefined || b === null) return "";
  return instBytes(b);
}

function instBytes(b) {
  if (b >= 1e9) return `${new Intl.NumberFormat(currentLang, { maximumFractionDigits: 1 }).format(b / 1e9)} GB`;
  return megabytes(b);
}

// "github.com/larpcity/larp · Release" / "… · Branch main · + 2 extensions" (the installed
// version is shown beside the name)
function instSourceText(v) {
  const s = v.source;
  if (!s) return t("inst.src_unknown");
  const parts = [repoShort(s.repo)];
  if (s.mode === "release") parts.push(t("src.mode_release"));
  else parts.push(t("inst.src_branch", { branch: s.branch || "main" }));
  const n = (s.extras || []).length;
  if (s.mode === "branch" && n) parts.push(n === 1 ? t("inst.extras_one") : t("inst.extras", { n }));
  return parts.join(" · ");
}

function instVersionText(v) {
  if (v.installed) return v.installed_tag || v.version;
  return v.damaged ? t("inst.damaged") : t("inst.not_installed");
}

// Why the current installation cannot change now: a key, or null.
function instBlock() {
  if (INST.list && INST.list.locked) return "inst.reason_locked";
  if (app.running || Date.now() < app.startingUntil) return runningKey("inst.reason_running");
  if (app.updating || SRC.job || SRC.busy || INST.busy) return "inst.reason_job";
  return null;
}

function instButton(cls, key, act, id) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = cls;
  b.dataset.instAct = act;
  b.dataset.instId = id;
  setI18n(b, key);
  return b;
}

function instRender() {
  const ul = $("inst-list");
  if (!ul) return;
  const err = $("inst-error");
  err.classList.toggle("hidden", !INST.loadError);
  setRaw(err, INST.loadError || "");
  // keep the keyboard focus on the same action across the rebuild
  const a = document.activeElement;
  const keep = a && a.dataset && a.dataset.instAct ? [a.dataset.instId, a.dataset.instAct] : null;
  ul.replaceChildren();
  const many = instItems().length > 1;
  for (const v of instItems()) {
    const li = document.createElement("li");
    li.className = "inst-item";
    li.classList.toggle("current", v.is_current);
    li.dataset.instId = v.id;

    const head = document.createElement("div");
    head.className = "inst-head";
    const star = document.createElement("span");
    star.className = "inst-star";
    star.textContent = v.is_default ? "★" : "";
    if (v.is_default) {
      star.title = t("inst.default");
      star.setAttribute("aria-label", t("inst.default"));
    }
    head.append(star);
    if (INST.renaming === v.id) {
      const inp = document.createElement("input");
      inp.type = "text";
      inp.maxLength = 40;
      inp.className = "inst-name-input";
      inp.value = v.name;
      inp.setAttribute("aria-label", t("inst.name"));
      inp.addEventListener("keydown", (e) => {
        if (e.key === "Enter") instRenameSave(v.id, inp.value);
        if (e.key === "Escape") instRenameCancel(v.id);
      });
      inp.addEventListener("blur", () => {
        if (INST.renaming === v.id) instRenameSave(v.id, inp.value);
      });
      head.append(inp);
      setTimeout(() => {
        inp.focus();
        inp.select();
      });
    } else {
      const name = document.createElement("span");
      name.className = "inst-name";
      name.textContent = v.name;
      head.append(name);
      const pen = document.createElement("button");
      pen.type = "button";
      pen.className = "icon-btn inst-pen";
      pen.dataset.instAct = "rename";
      pen.dataset.instId = v.id;
      pen.title = t("inst.rename");
      pen.setAttribute("aria-label", `${t("inst.rename")}: ${v.name}`);
      pen.innerHTML =
        '<svg viewBox="0 0 20 20" width="14" height="14" aria-hidden="true"><path d="M13.6 3.2a1.8 1.8 0 0 1 2.6 0l.6.6a1.8 1.8 0 0 1 0 2.6l-8.9 8.9-3.6 1 1-3.6z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>';
      head.append(pen);
    }
    if (v.is_current) {
      const cur = document.createElement("span");
      cur.className = "badge inst-badge-current";
      setI18n(cur, "inst.current");
      head.append(cur);
    }
    const upd = document.createElement("span");
    upd.className = "badge inst-badge-update hidden";
    upd.dataset.instUpdate = v.id;
    setI18n(upd, "inst.update");
    head.append(upd);
    const sp = document.createElement("span");
    sp.className = "spacer";
    head.append(sp);
    const ver = document.createElement("span");
    ver.className = "inst-version";
    ver.classList.toggle("muted", !v.installed);
    ver.textContent = instVersionText(v);
    head.append(ver);
    li.append(head);

    const src = document.createElement("div");
    src.className = "inst-src muted small";
    src.textContent = instSourceText(v);
    li.append(src);

    const where = document.createElement("div");
    where.className = "inst-where small";
    const dir = document.createElement("span");
    dir.className = "dir";
    dir.textContent = v.dir;
    dir.title = v.dir;
    const size = document.createElement("span");
    size.className = "muted inst-size";
    size.dataset.instSize = v.id;
    size.textContent = instSizeText(v.id);
    where.append(dir, size);
    li.append(where);

    if (v.copy_pending) {
      const n = document.createElement("div");
      n.className = "muted small inst-note";
      setI18n(n, "inst.copy_pending");
      li.append(n);
    }
    if (v.cache_pending) {
      const n = document.createElement("div");
      n.className = "muted small inst-note";
      setI18n(n, "inst.cache_pending");
      li.append(n);
    }

    const acts = document.createElement("div");
    acts.className = "inst-actions";
    if (!v.is_current) acts.append(instButton("btn small-btn primary", "inst.use", "use", v.id));
    if (!v.is_default) acts.append(instButton("link", "inst.make_default", "default", v.id));
    if (v.dir_exists) acts.append(instButton("link", "src.open_folder", "open", v.id));
    if (many) acts.append(instButton("link inst-rm", "inst.remove", "remove", v.id));
    li.append(acts);
    ul.append(li);
  }
  if (keep) {
    const b = ul.querySelector(`[data-inst-id="${keep[0]}"][data-inst-act="${keep[1]}"]`);
    if (b) b.focus({ preventScroll: true });
  }
  instRunState();
}

// The Start page's "larp version" selector: name and version, ★ for the default.
function instRenderPick() {
  const sel = $("inst-select");
  if (!sel) return;
  const items = instItems();
  $("inst-pick-block").classList.toggle("hidden", !items.length);
  const opts = items.map((v) => {
    const o = document.createElement("option");
    o.value = v.id;
    // the version only when the name does not say it already ("Release v1.2.4")
    const ver = instVersionText(v);
    const more = v.name.toLowerCase().includes(ver.toLowerCase()) ? "" : ` — ${ver}`;
    o.textContent = `${v.is_default ? "★ " : ""}${v.name}${more}`;
    return o;
  });
  sel.replaceChildren(...opts);
  const cur = instCurrent();
  if (cur) sel.value = cur.id;
  instRunState();
}

// Everything again (a language switch).
function renderInstalls() {
  if (!INST.list) return;
  instRender();
  instRenderPick();
}

// Enables or blocks what changes the current installation (larp, a job), and the update marks.
function instRunState() {
  if (!$("inst-list")) return;
  const why = instBlock();
  for (const b of document.querySelectorAll('#inst-list [data-inst-act="use"], #inst-list [data-inst-act="remove"]')) {
    b.disabled = !!why;
  }
  $("inst-new").disabled = !!why;
  const sel = $("inst-select");
  sel.disabled = !!why || instItems().length < 2;
  const pw = $("inst-pick-why");
  const pickWhy = why && instItems().length > 1 ? why : "";
  if (pickWhy) setI18n(pw, pickWhy);
  else setRaw(pw, "");
  if (why) setI18n($("inst-why"), why);
  else setRaw($("inst-why"), "");
  // "Check for updates" acts on the current installation; its last answer is kept per one
  const cur = instCurrent();
  if (cur && SRC.update) INST.updates[cur.id] = typeof updateAvailable === "function" && updateAvailable();
  for (const el of document.querySelectorAll("#inst-list [data-inst-update]")) {
    el.classList.toggle("hidden", !INST.updates[el.dataset.instUpdate]);
  }
}

/* ---------- actions ---------- */

async function instUse(id) {
  const v = instById(id);
  if (!v || v.is_current || instBlock()) return;
  INST.busy = true;
  instRunState();
  try {
    await invoke("use_installation", { id });
    await refreshState();
    reloadAll();
    toast(t("inst.switched", { name: v.name }));
  } catch (e) {
    toast(errText(e), true);
    instRenderPick();
  } finally {
    INST.busy = false;
    instRunState();
  }
}

async function instSetDefault(id) {
  try {
    await invoke("set_default_installation", { id });
    await instLoad();
  } catch (e) {
    toast(errText(e), true);
  }
}

function instRenameStart(id) {
  INST.renaming = id;
  instRender();
}

function instRenameCancel(id) {
  if (INST.renaming !== id) return;
  INST.renaming = null;
  instRender();
  const pen = document.querySelector(`#inst-list [data-inst-id="${id}"][data-inst-act="rename"]`);
  if (pen) pen.focus();
}

async function instRenameSave(id, name) {
  if (INST.renaming !== id) return;
  const v = instById(id);
  if (v && name.trim() === v.name) {
    instRenameCancel(id);
    return;
  }
  INST.renaming = null;
  try {
    const stored = await invoke("rename_installation", { id, name });
    toast(t("inst.renamed", { name: stored }));
  } catch (e) {
    toast(errText(e), true);
  }
  await instLoad();
  const pen = document.querySelector(`#inst-list [data-inst-id="${id}"][data-inst-act="rename"]`);
  if (pen) pen.focus();
}

function instOpen(id) {
  invoke("open_installation_folder", { id }).catch((e) => toast(errText(e), true));
}

function instListClick(e) {
  const b = e.target.closest("[data-inst-act]");
  if (!b || b.disabled) return;
  const id = b.dataset.instId;
  const act = b.dataset.instAct;
  if (act === "use") instUse(id);
  else if (act === "default") instSetDefault(id);
  else if (act === "rename") instRenameStart(id);
  else if (act === "open") instOpen(id);
  else if (act === "remove") instRemoveOpen(id);
}

/* ---------- remove ---------- */

function instRmMode(mode) {
  for (const b of $("inst-rm-mode").querySelectorAll("button")) setRadio(b, b.dataset.mode === mode);
  $("inst-rm-delete-opts").classList.toggle("hidden", mode !== "delete");
  $("inst-rm-list-note").classList.toggle("hidden", mode === "delete");
  setI18n($("inst-rm-ok"), mode === "delete" ? "inst.rm_ok_delete" : "inst.rm_ok");
}

const instRmDelete = () => $("inst-rm-mode").querySelector('[data-mode="delete"]').classList.contains("active");

function instRemoveOpen(id) {
  const v = instById(id);
  if (!v || instBlock()) return;
  INST.rmTarget = v;
  INST.lastFocus = document.activeElement;
  setI18n($("inst-rm-title"), "inst.rm_title", { name: v.name });
  setRaw($("inst-rm-dir"), v.dir);
  $("inst-rm-keep").checked = true;
  $("inst-rm-error").classList.add("hidden");
  const del = $("inst-rm-mode").querySelector('[data-mode="delete"]');
  del.disabled = !v.dir_exists;
  instRmMode("list");
  $("inst-rm-modal").classList.remove("hidden");
  $("inst-rm-cancel").focus();
}

function instRemoveClose() {
  INST.rmTarget = null;
  $("inst-rm-modal").classList.add("hidden");
  if (INST.lastFocus && document.body.contains(INST.lastFocus)) INST.lastFocus.focus();
  else $("inst-heading").focus();
}

async function instRemoveGo() {
  const v = INST.rmTarget;
  if (!v || INST.busy) return;
  const del = instRmDelete();
  INST.busy = true;
  $("inst-rm-ok").disabled = true;
  try {
    const done = await invoke("remove_installation", { id: v.id, deleteFolder: del, keepSaves: del && $("inst-rm-keep").checked });
    INST.rmTarget = null;
    $("inst-rm-modal").classList.add("hidden");
    delete INST.sizes[v.id];
    let msg = t(del ? "inst.removed_deleted" : "inst.removed", { name: v.name });
    if (done.saves_dir) msg += ` ${t("inst.saves_moved", { p: done.saves_dir })}`;
    if (done.failures.length) {
      const list = done.failures.map((f) => f.path).join(", ");
      toast(msg + " " + t("inst.rm_failures", { list }), true);
    }
    else toast(msg);
    if (done.switched) {
      await refreshState();
      reloadAll();
    } else {
      await instLoad();
    }
    $("inst-heading").focus();
  } catch (e) {
    const err = $("inst-rm-error");
    err.classList.remove("hidden");
    setRaw(err, errText(e));
  } finally {
    INST.busy = false;
    $("inst-rm-ok").disabled = false;
    instRunState();
  }
}

/* ---------- new installation ---------- */

function instNewSource() {
  const base = srcInfo() || { repo: DEFAULT_REPO, mode: "release", release_tag: null, show_test: false, line: null, branch: "main", extras: [], build_dir: null };
  if (INST.newMode === "copy") return null;
  if (INST.newMode === "release") return { ...base, mode: "release", release_tag: null };
  return { ...base, mode: "branch", branch: $("inst-new-branch-name").value.trim() || "main", extras: [] };
}

// What the dialog's source would install: a release tag ("release" or a copied release), else
// null (a branch build).
function instNewTag() {
  if (INST.newMode === "release") return $("inst-new-tag").value || null;
  if (INST.newMode === "copy") {
    const s = srcInfo();
    if (s && s.mode === "release") {
      const rows = (SRC.releases && SRC.releases.releases) || [];
      return (SRC.info && SRC.info.installed_tag) || (rows.find((r) => !r.prerelease) || rows[0] || {}).tag || null;
    }
  }
  return null;
}

function instNewModeSet(mode) {
  INST.newMode = mode;
  for (const b of $("inst-new-mode").querySelectorAll("button")) setRadio(b, b.dataset.mode === mode);
  $("inst-new-copy").classList.toggle("hidden", mode !== "copy");
  $("inst-new-release").classList.toggle("hidden", mode !== "release");
  $("inst-new-branch").classList.toggle("hidden", mode !== "branch");
  if (mode === "release") instNewFillTags();
  instNewSuggest();
}

async function instNewFillTags() {
  const sel = $("inst-new-tag");
  let rows = (SRC.releases && SRC.releases.releases) || [];
  if (!rows.length) {
    setI18n($("inst-new-tag-note"), "inst.loading_releases");
    try {
      rows = (await invoke("list_releases", { refresh: false })).releases || [];
    } catch (e) {
      setRaw($("inst-new-tag-note"), errText(e));
      return;
    }
  }
  const keep = sel.value;
  sel.replaceChildren(
    ...rows.map((r, i) => {
      const o = document.createElement("option");
      o.value = r.tag;
      o.textContent = `${r.tag}${r.prerelease ? ` (${t("src.badge_test")})` : ""}${i === 0 ? ` — ${t("inst.newest")}` : ""}`;
      return o;
    }),
  );
  if (keep && rows.some((r) => r.tag === keep)) sel.value = keep;
  else if (rows.length) sel.value = (rows.find((r) => !r.prerelease) || rows[0]).tag;
  setRaw($("inst-new-tag-note"), "");
  instNewSuggest();
}

// A name from the source (unless typed) and a folder from the name (unless typed).
function instNewSuggest(delay = 0) {
  clearTimeout(INST.suggestTimer);
  INST.suggestTimer = setTimeout(async () => {
    const seq = ++INST.suggestSeq;
    const args = INST.nameEdited
      ? { name: $("inst-new-name").value, source: null, tag: null }
      : { name: null, source: instNewSource(), tag: instNewTag() };
    try {
      const sug = await invoke("suggest_installation", args);
      if (seq !== INST.suggestSeq) return;
      if (!INST.nameEdited) $("inst-new-name").value = sug.name;
      if (!INST.dirEdited && $("inst-new-dir").value !== sug.dir) {
        $("inst-new-dir").value = sug.dir;
        instNewCacheCheck();
      }
    } catch (e) {
      console.error(e);
    }
  }, delay);
}

// "Also copy the shader & pipeline cache": offered when the current installation has one (its
// size, the free space at the target); blocked with the reason when its pipeline blobs are for
// another driver than this PC's or the target lacks the space. Whether the new larp version
// shares the cache is only known after the install: the backend checks it then (main.rs
// pending_cache) and copies nothing otherwise.
function instNewCacheCheck(delay = 0) {
  clearTimeout(INST.cacheTimer);
  INST.cacheTimer = setTimeout(async () => {
    const seq = ++INST.cacheSeq;
    let c = null;
    try {
      c = await invoke("cache_copy_check", { target: $("inst-new-dir").value });
    } catch (e) {
      console.error(e);
    }
    if (seq !== INST.cacheSeq) return;
    INST.cache = c;
    instNewCacheRender();
  }, delay);
}

function instNewCacheRender() {
  const c = INST.cache;
  const cur = instCurrent();
  const box = $("inst-new-copy-cache");
  const note = $("inst-new-cache-note");
  const offered = !!(c && c.available && cur && cur.installed);
  $("inst-new-cache").classList.toggle("hidden", !offered);
  if (!offered) {
    box.checked = false;
    setRaw(note, "");
    return;
  }
  const free = c.free === null || c.free === undefined ? t("inst.cache_free_unknown") : instBytes(c.free);
  let why = null;
  if (!c.driver.fits) why = ["inst.cache_no_driver", { from: c.driver.recorded.join(", "), to: c.driver.current }];
  else if (!c.space_ok) why = ["inst.cache_no_space", { need: instBytes(c.need), free }];
  box.disabled = !!why;
  if (why) {
    box.checked = false;
    setI18n(note, why[0], why[1]);
    return;
  }
  const ver = (c.larp && (c.larp.version || (c.larp.commit || "").slice(0, 7))) || t("inst.cache_ver_unknown");
  setI18n(note, "inst.cache_hint", { size: instBytes(c.bytes), name: cur.name, ver, free });
}

function instNewOpen() {
  if (instBlock()) return;
  const cur = instCurrent();
  INST.lastFocus = document.activeElement;
  INST.nameEdited = false;
  INST.dirEdited = false;
  $("inst-new-error").classList.add("hidden");
  $("inst-new-name").value = "";
  $("inst-new-dir").value = "";
  $("inst-new-branch-name").value = (srcInfo() && srcInfo().branch) || "main";
  $("inst-new-copy-data").checked = false;
  const curName = cur ? cur.name : "larp";
  setI18n($("inst-new-copy-label"), "inst.copy_data", { name: curName });
  setRaw($("inst-new-copy"), cur ? t("inst.src_copy_detail", { name: cur.name, src: instSourceText(cur) }) : "");
  $("inst-new-copy-data").disabled = !(cur && cur.installed);
  $("inst-new-copy-cache").checked = false;
  INST.cache = null;
  instNewCacheRender();
  instNewModeSet("copy");
  instNewCacheCheck();
  $("inst-new-modal").classList.remove("hidden");
  $("inst-new-name").focus();
}

function instNewClose() {
  $("inst-new-modal").classList.add("hidden");
  if (INST.lastFocus && document.body.contains(INST.lastFocus)) INST.lastFocus.focus();
}

async function instNewPick() {
  let picked;
  try {
    picked = await invoke("plugin:dialog|open", {
      options: { directory: true, title: t("dir.pick_title"), defaultPath: $("inst-new-dir").value || undefined },
    });
  } catch (e) {
    console.error(e);
    $("inst-new-dir").focus();
    return;
  }
  if (typeof picked !== "string" || !picked) return;
  // a folder with other files in it: larp goes into a "Larp" folder inside it (as the folder row)
  let used = picked;
  try {
    const sub = await invoke("suggest_target", { p: picked });
    if (sub) used = sub;
  } catch (_) {
    /* the create call checks the folder again */
  }
  $("inst-new-dir").value = used;
  INST.dirEdited = true;
  instNewCacheCheck();
}

async function instNewGo() {
  if (INST.busy || instBlock()) return;
  const err = $("inst-new-error");
  err.classList.add("hidden");
  const name = $("inst-new-name").value;
  const dir = $("inst-new-dir").value;
  const source = instNewSource();
  const mode = source ? source.mode : (srcInfo() || { mode: "release" }).mode;
  const tag = instNewTag();
  const cacheBox = $("inst-new-copy-cache");
  const copyCache = !$("inst-new-cache").classList.contains("hidden") && !cacheBox.disabled && cacheBox.checked;
  INST.busy = true;
  $("inst-new-ok").disabled = true;
  try {
    await invoke("create_installation", { name, dir, source, copyData: $("inst-new-copy-data").checked, copyCache });
    $("inst-new-modal").classList.add("hidden");
    await refreshState();
    INST.sizes = {};
    reloadAll();
    INST.busy = false;
    // larp is installed into the new folder with the usual job (an existing larp folder is used
    // as it is)
    if (!app.installed && !app.damaged) {
      showPage("source");
      await loadSource();
      if (mode === "release") {
        const rows = (SRC.releases && SRC.releases.releases) || [];
        const use = tag || (rows.find((r) => !r.prerelease) || rows[0] || {}).tag;
        if (use) startJob("install", use);
        else toast(t("inst.pick_release"), true);
      } else {
        startJob("build");
      }
    } else {
      toast(t("inst.created", { name: name.trim() }));
    }
  } catch (e) {
    err.classList.remove("hidden");
    setRaw(err, errText(e));
  } finally {
    INST.busy = false;
    $("inst-new-ok").disabled = false;
    instRunState();
  }
}

function initInstalls() {
  $("inst-list").addEventListener("click", instListClick);
  $("inst-new").addEventListener("click", instNewOpen);
  $("inst-manage").addEventListener("click", () => showPage("source"));
  const sel = $("inst-select");
  cselect(sel);
  sel.addEventListener("change", () => {
    const cur = instCurrent();
    if (cur && sel.value !== cur.id) instUse(sel.value);
  });
  // the new-installation dialog
  const seg = $("inst-new-mode");
  seg.querySelectorAll("button").forEach((b) => b.addEventListener("click", () => instNewModeSet(b.dataset.mode)));
  segmentedKeys(seg);
  cselect($("inst-new-tag"));
  $("inst-new-tag").addEventListener("change", () => instNewSuggest());
  $("inst-new-branch-name").addEventListener("input", () => instNewSuggest(300));
  $("inst-new-name").addEventListener("input", () => {
    INST.nameEdited = $("inst-new-name").value.trim() !== "";
    instNewSuggest(300);
  });
  $("inst-new-dir").addEventListener("input", () => {
    INST.dirEdited = $("inst-new-dir").value.trim() !== "";
    instNewCacheCheck(400);
  });
  $("inst-new-pick").addEventListener("click", instNewPick);
  $("inst-new-ok").addEventListener("click", instNewGo);
  $("inst-new-cancel").addEventListener("click", instNewClose);
  $("inst-new-x").addEventListener("click", instNewClose);
  // the remove dialog
  const rm = $("inst-rm-mode");
  rm.querySelectorAll("button").forEach((b) => b.addEventListener("click", () => instRmMode(b.dataset.mode)));
  segmentedKeys(rm);
  $("inst-rm-ok").addEventListener("click", instRemoveGo);
  $("inst-rm-cancel").addEventListener("click", instRemoveClose);
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    if (!$("inst-new-modal").classList.contains("hidden")) instNewClose();
    else if (!$("inst-rm-modal").classList.contains("hidden")) instRemoveClose();
  });
}
