"use strict";

// "Shader- & Pipeline-Cache (optional)", the third part of the backup card on the System page
// (main.rs cache_*, cachebackup.rs): the live size of <larp>\cache\pipelines, shaders, dstorage
// and images (read in the background), a tick per folder (shaders + pipelines first),
// "Cache sichern …" (save dialog; a zip of its own, never mixed with settings and saves) and
// "Cache wiederherstellen …" (open dialog, then a preview right here that compares the GPU,
// driver and larp version of the backup with this PC: "passt", or what differs and why a
// restore would not help; restoring anyway asks first). Both run as a job with MB/s and
// "Abbrechen". With a Google account connected (backup.js DRV): "Auch in Google Drive" when the
// backup is no larger than the chosen limit and Drive has room, and the list of the cache
// backups in Drive (restore, delete). Manual only: no automatic cache backups.

const CBK_PARTS = ["pipelines", "shaders", "dstorage", "images"];

const CBK = {
  info: null, // main.rs CacheInfo
  sizes: null, // cachebackup.rs SubSize per folder
  scanning: false,
  running: null, // "backup" | "restore" while a job runs
  cancelling: false, // "Abbrechen" was pressed
  path: "", // the backup the preview shows
  preview: null, // cachebackup.rs Preview
  previewing: false, // cache_preview or a Drive download runs
  gate: null, // gdrive.rs CacheGate for the current choice
  gateKey: "", // what `gate` was asked for
  gateGen: 0,
  drive: [], // gdrive.rs CacheItem, newest first
  driveListed: false,
  driveLoading: false,
  driveGen: 0,
};

const cbkChosen = () => CBK_PARTS.filter((p) => $(`cache-bk-${p}`).checked);
const cbkSize = (p) => (CBK.sizes ? (CBK.sizes.find((s) => s.name === p) || { bytes: 0 }).bytes : 0);
const cbkChosenBytes = () => cbkChosen().reduce((n, p) => n + cbkSize(p), 0);
const cbkConnected = () => !!(typeof DRV !== "undefined" && DRV.info && DRV.info.connected);

// Why "Cache sichern" and "Cache wiederherstellen" cannot run now: a key or null.
function cbkBlock() {
  if (CBK.running) return "cachebk.busy";
  if (app.running) return "backup.blocked_running";
  if (app.updating) return "backup.blocked_job";
  if (typeof BK !== "undefined" && BK.busy) return "backup.busy";
  if (CBK.previewing) return "cachebk.busy";
  return null;
}

// The card's buttons, the sizes and the Drive part; called by backup.js renderBackupButtons.
function renderCacheButtons() {
  if (!$("cache-bk-save")) return;
  const why = cbkBlock();
  const chosen = cbkChosen();
  let save = why ? [why] : null;
  if (!save && !chosen.length) save = ["cachebk.none_chosen"];
  else if (!save && CBK.sizes && cbkChosenBytes() === 0) save = ["cachebk.empty"];
  setBlocked($("cache-bk-save"), $("cache-bk-why"), save);
  setBlocked($("cache-bk-restore"), save ? null : $("cache-bk-why"), why ? [why] : null);
  renderCacheSizes();
  renderCacheDrive();
  if (CBK.preview) renderCachePreviewActions();
}

function renderCacheSizes() {
  for (const p of CBK_PARTS) {
    const el = $(`cache-bk-size-${p}`);
    const s = CBK.sizes && CBK.sizes.find((x) => x.name === p);
    if (!s) setI18n(el, CBK.scanning ? "cachebk.scanning" : "cachebk.missing");
    else if (!s.exists) setI18n(el, "cachebk.missing");
    else setI18n(el, "cachebk.size_files", { size: uninSize(s.bytes), n: s.files });
  }
  const total = $("cache-bk-total");
  if (!CBK.sizes) setRaw(total, "");
  else {
    const all = CBK.sizes.reduce((n, s) => n + s.bytes, 0);
    setI18n(total, "cachebk.total", { size: uninSize(cbkChosenBytes()), all: uninSize(all) });
  }
}

async function cbkScan() {
  if (CBK.scanning) return;
  CBK.scanning = true;
  renderCacheSizes();
  try {
    CBK.sizes = await invoke("cache_sizes");
  } catch (e) {
    console.error(e);
  } finally {
    CBK.scanning = false;
  }
  renderCacheButtons();
  cbkRefreshGate();
}

async function cbkLoad() {
  try {
    CBK.info = await invoke("cache_info");
  } catch (e) {
    console.error(e);
    return;
  }
  // the defaults: shaders and pipelines
  for (const p of CBK_PARTS) $(`cache-bk-${p}`).checked = CBK.info.defaults.includes(p);
  $("cache-bk-limit").value = String(CBK.info.drive_limit_mb);
  renderCacheButtons();
  cbkScan();
}

/* ---------- Google Drive ---------- */

function renderCacheDrive() {
  const on = cbkConnected();
  $("cache-bk-drive-box").classList.toggle("hidden", !on);
  $("cache-bk-drive-files").classList.toggle("hidden", !on);
  if (!on) {
    if (CBK.driveListed || CBK.drive.length) {
      CBK.driveGen++;
      CBK.drive = [];
      CBK.driveListed = false;
      CBK.driveLoading = false;
      CBK.gate = null;
      CBK.gateKey = "";
      renderCacheDriveList();
    }
    return;
  }
  const box = $("cache-bk-drive");
  const why = $("cache-bk-drive-why");
  const g = CBK.gate;
  const ok = !!g && g.ok;
  box.disabled = !ok || !!CBK.running;
  if (!ok) box.checked = false;
  if (!CBK.sizes || !cbkChosen().length) setRaw(why, "");
  else if (!g) setI18n(why, "cachebk.drive_checking");
  else if (g.reason === "too_big") setI18n(why, "cachebk.drive_too_big", { size: uninSize(g.size), limit: uninSize(g.limit) });
  else if (g.reason === "no_space") {
    setI18n(why, "cachebk.drive_no_space", { size: uninSize(g.size), free: uninSize(g.free || 0), total: uninSize(g.total || 0) });
  } else setRaw(why, "");
  $("cache-bk-limit").disabled = !!CBK.running;
  $("cache-bk-drive-refresh").disabled = CBK.driveLoading;
  for (const b of $("cache-bk-drive-list").querySelectorAll("button[data-act]")) {
    const block = cbkBlock();
    setBlocked(b, null, block ? [block] : null);
  }
  if (!CBK.driveListed && !CBK.driveLoading) cbkDriveRefresh();
  cbkRefreshGate();
}

// Asks whether the chosen folders may go to Drive (size limit, Drive's free space); only when
// the choice, the limit or the account changed.
async function cbkRefreshGate() {
  if (!cbkConnected() || !CBK.sizes) return;
  const size = cbkChosenBytes();
  const key = `${size}:${$("cache-bk-limit").value}:${DRV.info.email || ""}`;
  if (key === CBK.gateKey) return;
  CBK.gateKey = key;
  CBK.gate = null;
  const gen = ++CBK.gateGen;
  renderCacheDrive();
  try {
    const g = await invoke("cache_drive_gate", { size });
    if (gen === CBK.gateGen) CBK.gate = g;
  } catch (e) {
    if (gen === CBK.gateGen) CBK.gate = { ok: false, reason: null, size, limit: 0 };
    console.error(e);
  }
  if (gen === CBK.gateGen) renderCacheDrive();
}

async function cbkSetLimit() {
  const mb = Number($("cache-bk-limit").value);
  try {
    const v = await invoke("gdrive_set_cache_limit", { mb });
    $("cache-bk-limit").value = String(v);
    if (CBK.info) CBK.info.drive_limit_mb = v;
  } catch (e) {
    toast(errText(e), true);
  }
  cbkRefreshGate();
}

function cbkWhen(f) {
  const d = new Date(f.createdTime || "");
  return f.createdTime && !isNaN(d) ? d.toLocaleString(currentLang, { dateStyle: "medium", timeStyle: "short" }) : f.name;
}

function renderCacheDriveList() {
  const list = $("cache-bk-drive-list");
  list.replaceChildren(
    ...CBK.drive.map((f, i) => {
      const li = document.createElement("li");
      li.className = "gdrive-item";
      const text = document.createElement("div");
      text.className = "gdrive-item-text";
      text.id = `cache-bk-drive-item-${i}`;
      const date = document.createElement("strong");
      date.textContent = cbkWhen(f);
      const meta = document.createElement("span");
      meta.className = "gdrive-item-meta";
      meta.textContent = [uninSize(f.size || 0), f.gpu, f.driver, f.larp].filter(Boolean).join(" · ");
      text.append(date, meta);
      const acts = document.createElement("div");
      acts.className = "gdrive-item-acts";
      const restore = document.createElement("button");
      restore.type = "button";
      restore.className = "btn small-btn";
      restore.dataset.act = "restore";
      restore.setAttribute("aria-describedby", text.id);
      setI18n(restore, "cachebk.drive_restore_one");
      restore.addEventListener("click", () => cbkDriveRestore(f, restore));
      const del = document.createElement("button");
      del.type = "button";
      del.className = "link";
      del.dataset.act = "delete";
      del.setAttribute("aria-describedby", text.id);
      setI18n(del, "cachebk.drive_delete");
      del.addEventListener("click", () => cbkDriveDelete(f, del));
      acts.append(restore, del);
      li.append(text, acts);
      return li;
    }),
  );
}

async function cbkDriveRefresh() {
  if (!cbkConnected()) return;
  const gen = ++CBK.driveGen;
  CBK.driveLoading = true;
  const status = $("cache-bk-drive-status");
  status.classList.remove("err");
  if (!CBK.drive.length) setI18n(status, "backup.gdrive_loading");
  try {
    const files = await invoke("gdrive_cache_list");
    if (gen !== CBK.driveGen) return;
    CBK.drive = files;
    if (files.length) setRaw(status, "");
    else setI18n(status, "cachebk.drive_empty");
    renderCacheDriveList();
  } catch (e) {
    if (gen !== CBK.driveGen) return;
    status.classList.add("err");
    setRaw(status, errText(e));
  } finally {
    if (gen === CBK.driveGen) {
      CBK.driveLoading = false;
      CBK.driveListed = true;
      renderCacheButtons();
    }
  }
}

async function cbkDriveRestore(f, btn) {
  if (isBlocked(btn) || cbkBlock()) return;
  const status = $("cache-bk-drive-status");
  status.classList.remove("err");
  setI18n(status, "cachebk.drive_downloading");
  CBK.previewing = true;
  renderCacheButtons();
  let path;
  try {
    path = await invoke("gdrive_cache_download", { id: f.id });
  } catch (e) {
    status.classList.add("err");
    setRaw(status, errText(e));
    toast(errText(e), true);
    return;
  } finally {
    CBK.previewing = false;
    renderCacheButtons();
  }
  setRaw(status, "");
  await cbkOpenPreview(path);
}

async function cbkDriveDelete(f, btn) {
  if (isBlocked(btn) || cbkBlock()) return;
  if (!(await confirmDialog("cachebk.drive_delete_title", "cachebk.drive_delete_text", "cachebk.drive_delete_ok", { name: f.name }))) return;
  try {
    await invoke("gdrive_cache_delete", { id: f.id });
    toast(t("cachebk.drive_deleted"));
  } catch (e) {
    toast(errText(e), true);
  }
  cbkDriveRefresh();
}

/* ---------- backup ---------- */

async function cbkSave() {
  if (isBlocked($("cache-bk-save"))) return;
  const parts = cbkChosen();
  let path;
  try {
    path = await invoke("plugin:dialog|save", {
      options: {
        title: t("cachebk.save_title"),
        defaultPath: CBK.info ? CBK.info.default_path : undefined,
        filters: [{ name: t("cachebk.filter"), extensions: ["zip"] }],
      },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  if (!/\.zip$/i.test(path)) path += ".zip";
  const drive = cbkConnected() && !$("cache-bk-drive").disabled && $("cache-bk-drive").checked;
  await cbkStart("backup", "cache_backup_start", { path, parts, drive });
}

// Starts the job `op` (`cmd` with `args`); the progress and the end come as events.
async function cbkStart(op, cmd, args) {
  CBK.running = op;
  CBK.cancelling = false;
  cbkShowProgress(op, 0, 0, 0);
  renderBackupButtons();
  try {
    await invoke(cmd, args);
  } catch (e) {
    CBK.running = null;
    $("cache-bk-progress").classList.add("hidden");
    toast(errText(e), true, aiCmdAction(cmd));
    renderBackupButtons();
  }
}

function cbkShowProgress(phase, done, total, rate) {
  $("cache-bk-progress").classList.remove("hidden");
  setI18n($("cache-bk-phase"), `cachebk.phase_${phase}`);
  const pct = total > 0 ? Math.min(100, Math.round((done / total) * 100)) : 0;
  $("cache-bk-bar-fill").style.width = `${pct}%`;
  $("cache-bk-bar").setAttribute("aria-valuenow", String(pct));
  if (total > 0) setI18n($("cache-bk-bytes"), "cachebk.progress", { done: uninSize(done), total: uninSize(total), rate: uninSize(rate) });
  else setRaw($("cache-bk-bytes"), "");
  $("cache-bk-cancel").disabled = CBK.cancelling;
}

function cbkDone(p) {
  CBK.running = null;
  $("cache-bk-progress").classList.add("hidden");
  if (!p.ok) {
    toast(p.msg || "", true, aiCmdAction(p.op === "restore" ? "cache_restore_start" : "cache_backup_start"));
  } else if (p.op === "backup") {
    const msg = t("cachebk.saved", { n: p.files, size: uninSize(p.bytes), p: p.path || "" });
    const extra = p.drive ? ` ${t("cachebk.uploaded", { name: p.drive })}` : p.drive_error ? ` ${t("cachebk.upload_failed", { e: p.drive_error })}` : "";
    toast(msg + extra, !!p.drive_error);
    if (p.drive) {
      CBK.gateKey = "";
      cbkDriveRefresh();
    }
  } else {
    toast(t("cachebk.restored", { n: p.files, size: uninSize(p.bytes) }));
    cbkClosePreview();
    cbkScan();
  }
  renderBackupButtons();
}

/* ---------- restore and its preview ---------- */

async function cbkRestore() {
  if (isBlocked($("cache-bk-restore"))) return;
  let path;
  try {
    path = await invoke("plugin:dialog|open", {
      options: { title: t("cachebk.restore_title"), filters: [{ name: t("cachebk.filter"), extensions: ["zip"] }] },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  await cbkOpenPreview(path);
}

async function cbkOpenPreview(path) {
  CBK.previewing = true;
  renderBackupButtons();
  let pv;
  try {
    pv = await invoke("cache_preview", { path });
  } catch (e) {
    toast(errText(e), true, aiCmdAction("cache_preview"));
    return;
  } finally {
    CBK.previewing = false;
    renderBackupButtons();
  }
  CBK.path = path;
  CBK.preview = pv;
  renderCachePreview();
  $("cache-bk-preview").classList.remove("hidden");
  $("cache-bk-p-cancel").focus();
}

function cbkClosePreview() {
  CBK.preview = null;
  $("cache-bk-preview").classList.add("hidden");
}

// "GeForce RTX 5080 · Treiber 576.80 · larp v1.2.6" of a GPU and larp.
function cbkIdent(key, gpu, larp) {
  const unknown = t("cachebk.unknown");
  const version = larp.version || (larp.commit ? larp.commit.slice(0, 7) : "") || unknown;
  return [key, { gpu: gpu.name || unknown, driver: gpu.driver || gpu.driver_raw || unknown, larp: version }];
}

function renderCachePreview() {
  const pv = CBK.preview;
  setRaw($("cache-bk-p-file"), CBK.path);
  setI18n($("cache-bk-p-meta"), "cachebk.p_meta", { date: String(pv.created || "?").replace("T", " "), v: pv.launcher || "?" });
  setI18n($("cache-bk-p-from"), ...cbkIdent("cachebk.p_from", pv.gpu, pv.larp));
  setI18n($("cache-bk-p-here"), ...cbkIdent("cachebk.p_here", pv.current_gpu, pv.current_larp));
  const verdict = $("cache-bk-p-verdict");
  verdict.classList.toggle("ok", pv.compat.fits);
  verdict.classList.toggle("warn", !pv.compat.fits);
  setI18n(verdict, pv.compat.fits ? "cachebk.p_fits" : "cachebk.p_differs");
  const unknown = t("cachebk.unknown");
  $("cache-bk-p-diffs").replaceChildren(
    ...pv.compat.diffs.map((d) => {
      const li = document.createElement("li");
      li.className = d.what === "larp_same_cache" ? "ok" : "warn";
      setI18n(li, `cachebk.d_${d.what}`, { from: d.from || unknown, to: d.to || unknown });
      return li;
    }),
  );
  $("cache-bk-p-parts").replaceChildren(
    ...pv.parts.map((p) => {
      const label = document.createElement("label");
      label.className = "check";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.dataset.part = p.name;
      box.checked = true;
      box.addEventListener("change", renderCachePreviewActions);
      const mark = document.createElement("span");
      mark.className = "box";
      mark.setAttribute("aria-hidden", "true");
      const name = document.createElement("span");
      setI18n(name, `cachebk.part_${p.name}`);
      const size = document.createElement("span");
      size.className = "muted small";
      setI18n(size, "cachebk.size_files", { size: uninSize(p.bytes), n: p.files });
      label.append(box, mark, name, " ", size);
      return label;
    }),
  );
  renderCachePreviewActions();
}

const cbkPreviewParts = () => [...$("cache-bk-p-parts").querySelectorAll("input[data-part]")].filter((b) => b.checked).map((b) => b.dataset.part);

function renderCachePreviewActions() {
  const pv = CBK.preview;
  if (!pv) return;
  const parts = cbkPreviewParts();
  const bytes = pv.parts.filter((p) => parts.includes(p.name)).reduce((n, p) => n + p.bytes, 0);
  const need = bytes + Math.floor(bytes / 10);
  const low = pv.free !== null && pv.free !== undefined && pv.free < need;
  const space = $("cache-bk-p-space");
  space.classList.toggle("err", low);
  if (pv.free === null || pv.free === undefined) setRaw(space, "");
  else setI18n(space, low ? "cachebk.p_space_low" : "cachebk.p_space", { need: uninSize(need), free: uninSize(pv.free) });
  const why = cbkBlock();
  let block = why ? [why] : null;
  if (!block && !parts.length) block = ["cachebk.none_chosen"];
  else if (!block && low) block = ["cachebk.p_space_short"];
  const ok = $("cache-bk-p-ok");
  setBlocked(ok, $("cache-bk-p-why"), block);
  setI18n(ok, pv.compat.fits ? "cachebk.p_ok" : "cachebk.p_ok_anyway");
  $("cache-bk-p-cancel").disabled = !!CBK.running;
  for (const b of $("cache-bk-p-parts").querySelectorAll("input")) b.disabled = !!CBK.running;
}

async function cbkRunRestore() {
  const pv = CBK.preview;
  if (!pv || isBlocked($("cache-bk-p-ok"))) return;
  if (!pv.compat.fits && !(await confirmDialog("cachebk.confirm_title", "cachebk.confirm_text", "cachebk.confirm_ok"))) return;
  if (!CBK.preview || cbkBlock()) return; // something changed while the dialog was open
  await cbkStart("restore", "cache_restore_start", { path: CBK.path, parts: cbkPreviewParts() });
}

function initCacheBackup() {
  if (!$("cache-bk")) return;
  for (const p of CBK_PARTS) {
    $(`cache-bk-${p}`).addEventListener("change", () => {
      renderCacheButtons();
      cbkRefreshGate();
    });
  }
  $("cache-bk-save").addEventListener("click", cbkSave);
  $("cache-bk-restore").addEventListener("click", cbkRestore);
  $("cache-bk-cancel").addEventListener("click", () => {
    CBK.cancelling = true;
    $("cache-bk-cancel").disabled = true;
    invoke("cache_cancel").catch((e) => console.error(e));
  });
  $("cache-bk-limit").addEventListener("change", cbkSetLimit);
  $("cache-bk-drive-refresh").addEventListener("click", cbkDriveRefresh);
  $("cache-bk-p-ok").addEventListener("click", cbkRunRestore);
  $("cache-bk-p-cancel").addEventListener("click", () => {
    cbkClosePreview();
    $("cache-bk-restore").focus();
  });
  tauri.event.listen("cache-progress", (e) => {
    const p = e.payload || {};
    if (CBK.running) cbkShowProgress(p.phase, p.done || 0, p.total || 0, p.rate || 0);
  });
  tauri.event.listen("cache-done", (e) => cbkDone(e.payload || {}));
  cbkLoad();
}
