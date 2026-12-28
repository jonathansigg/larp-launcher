"use strict";

// The Backup page ("Sicherung", main.rs backup_*, backup.rs). "Export & Import": ticks for
// "Einstellungen" and "Spielstände", "Exportieren …" (save dialog, default
// Documents\larp-backup-YYYY-MM-DD.zip) and "Importieren …" (open dialog, then a preview
// dialog: date, launcher version, parts, file counts and which saves are added or replaced;
// the parts can be picked there). Before an import the current files are saved to
// <larp>\backups\pre-import-<stamp>.zip ("Ordner öffnen"). Refused while the game or a job
// runs. Below: the automatic backup after every run into a chosen folder (e.g. a OneDrive,
// Google Drive or Dropbox folder: their app uploads it, no login here). Last: "Google Drive",
// signed in with a Google account (gdrive.rs): upload now (with an optional label), the list of
// the backups in Drive (restore one: downloaded to a temp file, then the same import dialog;
// or move one to the Drive trash), how many to keep, and optionally after every run too. The
// Drive card comes first on the page; the newest backup (any kind) also shows as a chip on the
// Start page, as the menu item's dot after a week, and as a one-time tip after a session.

const BK = {
  info: null, // main.rs BackupInfo
  busy: false, // an export, preview or import runs
  path: "", // the backup the import dialog shows
  preview: null, // backup.rs Preview
  phase: "closed", // closed | ready | running | done
  lastFocus: null,
};

const DRV = {
  info: null, // main.rs DriveInfo
  files: [], // gdrive.rs DriveItem, newest first
  listed: false, // the list was loaded (or failed) for this account
  loading: false, // gdrive_list runs
  listing: 0, // the newest gdrive_list request
};

const bkParts = () => ({ settings: $("backup-settings").checked, saves: $("backup-saves").checked });

// Why export and import cannot run now: a key or null.
function bkBlock() {
  if (app.running) return runningKey("backup.blocked_running");
  if (app.updating) return "backup.blocked_job";
  if (BK.busy) return "backup.busy";
  return null;
}

function renderBackupButtons() {
  if (!$("backup-export")) return;
  const why = bkBlock();
  const p = bkParts();
  const none = !p.settings && !p.saves;
  setBlocked($("backup-export"), $("backup-why"), why ? [why] : none ? ["backup.none_chosen"] : null);
  setBlocked($("backup-import"), null, why ? [why] : null);
  if (BK.phase === "ready") renderBackupModalActions();
  renderDriveButtons();
}

function renderBackupAuto() {
  const a = (BK.info && BK.info.auto) || { enabled: false, dir: null };
  $("backup-auto-on").checked = !!a.enabled;
  const dir = $("backup-auto-dir");
  if (a.dir) setRaw(dir, a.dir);
  else setI18n(dir, "backup.auto_no_dir");
  dir.title = a.dir || "";
  $("backup-auto-open").classList.toggle("hidden", !a.dir);
}

async function loadBackup() {
  try {
    BK.info = await invoke("backup_info");
  } catch (e) {
    console.error(e);
    return;
  }
  const a = BK.info.auto;
  // the parts the automatic backup takes are the ticks of the card
  if (a && a.enabled && a.parts) {
    $("backup-settings").checked = !!a.parts.settings;
    $("backup-saves").checked = !!a.parts.saves;
  }
  renderBackupAuto();
  renderBackupButtons();
  renderPartsUsed();
  renderBackupStatus();
}

async function saveAuto(enabled, dir, quiet = false) {
  const p = bkParts();
  try {
    BK.info.auto = await invoke("set_auto_backup", { enabled, dir, settings: p.settings, saves: p.saves });
    if (!quiet) toast(t(enabled ? "backup.auto_on" : "backup.auto_off"));
  } catch (e) {
    toast(errText(e), true);
  }
  renderBackupAuto();
}

async function pickAutoDir() {
  let picked;
  try {
    picked = await invoke("plugin:dialog|open", {
      options: { directory: true, title: t("backup.auto_pick_title"), defaultPath: (BK.info && BK.info.auto.dir) || undefined },
    });
  } catch (e) {
    toast(errText(e), true);
    return null;
  }
  return typeof picked === "string" && picked ? picked : null;
}

async function toggleAuto() {
  if (!BK.info) return;
  const on = $("backup-auto-on").checked;
  let dir = BK.info.auto.dir;
  if (on && !dir) {
    dir = await pickAutoDir();
    if (!dir) {
      $("backup-auto-on").checked = false;
      return;
    }
  }
  await saveAuto(on, dir);
}

async function changeAutoDir() {
  if (!BK.info) return;
  const dir = await pickAutoDir();
  if (dir) await saveAuto(BK.info.auto.enabled, dir);
}

async function exportBackup() {
  if (isBlocked($("backup-export"))) return;
  const p = bkParts();
  let path;
  try {
    path = await invoke("plugin:dialog|save", {
      options: {
        title: t("backup.export_title"),
        defaultPath: BK.info ? BK.info.export_default : undefined,
        filters: [{ name: t("backup.filter"), extensions: ["zip"] }],
      },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  if (!/\.zip$/i.test(path)) path += ".zip";
  BK.busy = true;
  renderBackupButtons();
  toast(t("backup.exporting"));
  try {
    const done = await invoke("backup_export", { path, settings: p.settings, saves: p.saves });
    const msg = t("backup.exported", { n: done.files, p: done.path });
    toast(done.skipped && done.skipped.length ? `${msg} ${t("backup.skipped", { list: done.skipped.join(", ") })}` : msg);
    bkReloadLast();
  } catch (e) {
    toast(errText(e), true, aiCmdAction("backup_export"));
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
}

/* ---------- the import dialog ---------- */

function bkStatusText(s) {
  return t(`backup.unit_${s}`);
}

function renderBackupModal() {
  const pv = BK.preview;
  setRaw($("backup-m-file"), BK.path);
  setI18n($("backup-m-meta"), "backup.meta", { date: String(pv.created || "?").replace("T", " "), v: pv.launcher || "?" });
  const sBox = $("backup-m-settings");
  const vBox = $("backup-m-saves");
  sBox.checked = pv.parts.settings;
  vBox.checked = pv.parts.saves && pv.saves_files > 0;
  sBox.disabled = !pv.parts.settings;
  vBox.disabled = !pv.parts.saves || pv.saves_files === 0;
  setI18n(
    $("backup-m-settings-label"),
    pv.parts.settings ? (pv.has_prefs ? "backup.m_settings_prefs" : "backup.m_settings") : "backup.m_settings_none",
    { n: pv.settings_files.length },
  );
  setI18n($("backup-m-saves-label"), pv.parts.saves ? "backup.m_saves" : "backup.m_saves_none", { n: pv.saves_files });
  // the install source only on its own, unticked choice
  $("backup-m-source-row").classList.toggle("hidden", !pv.source_change);
  $("backup-m-source-take").checked = false;
  if (pv.source_change) setI18n($("backup-m-source"), "backup.m_source", { repo: pv.source_change });
  const list = $("backup-m-list");
  list.replaceChildren(
    ...pv.saves.map((u) => {
      const li = document.createElement("li");
      li.className = `backup-unit ${u.status}`;
      const name = document.createElement("code");
      name.textContent = u.name;
      const st = document.createElement("span");
      st.className = "backup-unit-status";
      st.dataset.i18n = `backup.unit_${u.status}`;
      st.textContent = bkStatusText(u.status);
      li.append(name, " ", st);
      return li;
    }),
  );
  list.classList.toggle("hidden", !pv.saves.length);
  $("backup-m-list-head").classList.toggle("hidden", !pv.saves.length);
  renderBackupModalActions();
}

function renderBackupModalActions() {
  const ready = BK.phase === "ready";
  const ok = $("backup-m-ok");
  ok.classList.toggle("hidden", !ready && BK.phase !== "running");
  const chosen = $("backup-m-settings").checked || $("backup-m-saves").checked;
  const why = bkBlock();
  ok.disabled = !ready || !chosen || (why !== null && why !== "backup.busy");
  $("backup-m-settings").disabled = !ready || !BK.preview.parts.settings;
  $("backup-m-saves").disabled = !ready || !BK.preview.parts.saves || BK.preview.saves_files === 0;
  $("backup-m-source-take").disabled = !ready || !$("backup-m-settings").checked;
  $("backup-m-cancel").classList.toggle("hidden", BK.phase === "running");
  setI18n($("backup-m-cancel"), BK.phase === "done" ? "backup.close" : "backup.cancel");
  $("backup-m-x").classList.toggle("hidden", BK.phase === "running");
  const hint = $("backup-m-why");
  if (ready && why && why !== "backup.busy") setI18n(hint, why);
  else setRaw(hint, "");
}

async function importBackup() {
  if (isBlocked($("backup-import")) || BK.phase !== "closed") return;
  let path;
  try {
    const auto = BK.info && BK.info.auto && BK.info.auto.dir;
    path = await invoke("plugin:dialog|open", {
      options: {
        title: t("backup.import_title"),
        defaultPath: auto || undefined,
        filters: [{ name: t("backup.filter"), extensions: ["zip"] }],
      },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  await openImportPreview(path);
}

// Checks the backup `path` (backup_preview) and opens the import dialog for it.
async function openImportPreview(path) {
  BK.busy = true;
  renderBackupButtons();
  let pv;
  try {
    pv = await invoke("backup_preview", { path });
  } catch (e) {
    toast(errText(e), true, aiCmdAction("backup_preview"));
    return;
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
  BK.path = path;
  BK.preview = pv;
  BK.phase = "ready";
  BK.lastFocus = document.activeElement;
  $("backup-m-done").classList.add("hidden");
  $("backup-m-form").classList.remove("hidden");
  $("backup-modal").classList.remove("hidden");
  renderBackupModal();
  $("backup-m-cancel").focus();
}

function closeBackupModal() {
  if (BK.phase === "running" || BK.phase === "closed") return;
  BK.phase = "closed";
  $("backup-modal").classList.add("hidden");
  const last = BK.lastFocus;
  if (last && document.body.contains(last)) last.focus();
  else focusPage();
}

async function runImport() {
  if (BK.phase !== "ready" || $("backup-m-ok").disabled) return;
  const settings = $("backup-m-settings").checked;
  const saves = $("backup-m-saves").checked;
  const source = settings && !!BK.preview.source_change && $("backup-m-source-take").checked;
  BK.phase = "running";
  BK.busy = true;
  renderBackupModalActions();
  renderBackupButtons();
  const status = $("backup-m-status");
  status.classList.remove("hidden", "err");
  setI18n(status, "backup.importing");
  try {
    const done = await invoke("backup_import", { path: BK.path, settings, saves, source });
    BK.phase = "done";
    status.classList.add("hidden");
    $("backup-m-form").classList.add("hidden");
    $("backup-m-done").classList.remove("hidden");
    setI18n($("backup-m-done-text"), "backup.imported", { n: done.files });
    setRaw($("backup-m-pre"), done.pre_backup);
    const warn = $("backup-m-warn");
    warn.classList.toggle("hidden", !done.warnings.length);
    setRaw(warn, done.warnings.join(" "));
    toast(t("backup.imported", { n: done.files }));
    // the imported files (and preferences) are what the pages show now
    if (done.prefs) {
      await initLang();
      loadSource();
    }
    if (settings) {
      loadSettings();
      loadControls();
    }
    $("backup-m-open").focus();
  } catch (e) {
    BK.phase = "ready";
    status.classList.add("err");
    setRaw(status, errText(e));
    toast(errText(e), true, aiCmdAction("backup_import"));
  } finally {
    BK.busy = false;
    renderBackupModalActions();
    renderBackupButtons();
  }
}

function openBackupFolder(which) {
  invoke("open_backup_folder", { which }).catch((e) => toast(errText(e), true));
}

/* ---------- Google Drive ---------- */

function renderDrive() {
  if (!$("gdrive")) return;
  const g = DRV.info || { available: false, connected: false, email: null, auto: false, signing_in: false, keep: 10 };
  $("gdrive-unavailable").classList.toggle("hidden", !!g.available || !DRV.info);
  $("gdrive-out").classList.toggle("hidden", !g.available || g.connected);
  $("gdrive-in").classList.toggle("hidden", !g.connected);
  $("gdrive-wait").classList.toggle("hidden", !g.signing_in);
  $("gdrive-cancel").classList.toggle("hidden", !g.signing_in);
  $("gdrive-sign-in").disabled = !!g.signing_in;
  if (g.connected) setI18n($("gdrive-account"), "backup.gdrive_connected", { email: g.email || "" });
  $("gdrive-auto").checked = !!g.auto;
  $("gdrive-keep").value = String(g.keep ?? 10);
  if (!g.connected && (DRV.listed || DRV.files.length)) {
    // signed out: the list belonged to that account
    DRV.listing++;
    DRV.loading = false;
    DRV.listed = false;
    DRV.files = [];
    setRaw($("gdrive-status"), "");
    renderDriveList();
  }
  renderDriveButtons();
  renderBackupStatus();
  if (g.connected && !DRV.listed && !DRV.loading) driveRefresh();
}

function renderDriveButtons() {
  if (!$("gdrive-upload")) return;
  const why = bkBlock();
  const p = bkParts();
  const none = !p.settings && !p.saves;
  setBlocked($("gdrive-upload"), $("gdrive-why"), why ? [why] : none ? ["backup.none_chosen"] : null);
  $("gdrive-sign-out").disabled = BK.busy;
  $("gdrive-refresh").disabled = DRV.loading;
  // the list's rows: restoring waits like an import, deleting only for another Drive action
  for (const b of $("gdrive-list").querySelectorAll("button[data-act]")) {
    if (b.dataset.act === "restore") setBlocked(b, null, why ? [why] : null);
    else setBlocked(b, null, BK.busy ? ["backup.busy"] : null);
  }
  if (typeof renderCacheButtons === "function") renderCacheButtons(); // cachebackup.js
}

async function loadDrive() {
  try {
    DRV.info = await invoke("gdrive_info");
  } catch (e) {
    console.error(e);
    return;
  }
  renderDrive();
}

async function driveSignIn() {
  if (!DRV.info || DRV.info.signing_in) return;
  DRV.info.signing_in = true;
  renderDrive();
  toast(t("backup.gdrive_browser"));
  try {
    DRV.info = await invoke("gdrive_sign_in");
    DRV.listed = false; // another account has other backups
    toast(t("backup.gdrive_signed_in", { email: DRV.info.email || "" }));
  } catch (e) {
    DRV.info.signing_in = false;
    toast(errText(e), true, aiCmdAction("gdrive_sign_in"));
  }
  renderDrive();
}

function driveCancel() {
  invoke("gdrive_cancel_sign_in").catch((e) => console.error(e));
}

async function driveSignOut() {
  if (BK.busy) return;
  try {
    DRV.info = await invoke("gdrive_sign_out");
    toast(t("backup.gdrive_signed_out"));
  } catch (e) {
    toast(errText(e), true, aiCmdAction("gdrive_sign_out"));
  }
  renderDrive();
}

async function driveSetAuto(quiet = false) {
  const p = bkParts();
  const on = $("gdrive-auto").checked;
  try {
    DRV.info = await invoke("gdrive_set_auto", { on, settings: p.settings, saves: p.saves });
    if (!quiet) toast(t(on ? "backup.gdrive_auto_on" : "backup.gdrive_auto_off"));
  } catch (e) {
    toast(errText(e), true);
  }
  renderDrive();
}

// "Behalten": 5, 10, 20, 50 or all (0).
async function driveSetKeep() {
  const keep = Number($("gdrive-keep").value);
  try {
    DRV.info = await invoke("gdrive_set_keep", { keep });
  } catch (e) {
    toast(errText(e), true);
  }
  renderDrive();
}

async function driveUpload() {
  if (isBlocked($("gdrive-upload"))) return;
  const p = bkParts();
  const label = $("gdrive-label").value.trim() || null;
  BK.busy = true;
  renderBackupButtons();
  toast(t("backup.gdrive_uploading"));
  try {
    const done = await invoke("gdrive_backup_now", { settings: p.settings, saves: p.saves, label });
    toast(t("backup.gdrive_uploaded", { n: done.files, name: done.name || "" }));
    $("gdrive-label").value = "";
    bkReloadLast();
  } catch (e) {
    toast(errText(e), true, aiCmdAction("gdrive_backup_now"));
    loadDrive();
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
  driveRefresh();
}

// When a backup was made: Drive's createdTime, else the local time in its name
// (`larp-backup-2026-01-02_030405.zip`); null when neither reads.
function driveDate(f) {
  const d = new Date(f.createdTime || "");
  if (f.createdTime && !isNaN(d)) return d;
  const m = /^larp-backup-(\d{4})-(\d{2})-(\d{2})_(\d{2})(\d{2})(\d{2})\.zip$/.exec(f.name);
  return m ? new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6]) : null;
}

// The date and time in the language's local format.
function driveWhen(f) {
  const d = driveDate(f);
  return d ? d.toLocaleString(currentLang, { dateStyle: "medium", timeStyle: "short" }) : f.name;
}

// The text key of a backup's parts, or null for an older backup that does not say.
function drivePartsKey(p) {
  if (!p) return null;
  if (p.settings && p.saves) return "backup.gdrive_parts_both";
  return p.settings ? "backup.gdrive_parts_settings" : "backup.gdrive_parts_saves";
}

// A span with the text `key`, or "–" when there is none.
function driveMetaSpan(key) {
  const s = document.createElement("span");
  if (key) setI18n(s, key);
  else setRaw(s, "–");
  return s;
}

// The card's one list of the backups in Drive (newest first): date and time, label, size,
// parts, automatic or manual; "Wiederherstellen …" and "Löschen" per row.
function renderDriveList() {
  const list = $("gdrive-list");
  if (!list) return;
  list.replaceChildren(
    ...DRV.files.map((f, i) => {
      const li = document.createElement("li");
      li.className = "gdrive-item";
      const text = document.createElement("div");
      text.className = "gdrive-item-text";
      text.id = `gdrive-item-${i}`;
      const head = document.createElement("span");
      const date = document.createElement("strong");
      date.textContent = driveWhen(f);
      head.append(date);
      if (f.label) {
        const label = document.createElement("span");
        label.className = "gdrive-item-label";
        label.textContent = ` · ${f.label}`;
        head.append(label);
      }
      const meta = document.createElement("span");
      meta.className = "gdrive-item-meta";
      const kind = f.kind === "auto" ? "backup.gdrive_kind_auto" : f.kind === "manual" ? "backup.gdrive_kind_manual" : null;
      meta.append(`${uninSize(f.size || 0)} · `, driveMetaSpan(drivePartsKey(f.parts)), " · ", driveMetaSpan(kind));
      text.append(head, meta);
      const acts = document.createElement("div");
      acts.className = "gdrive-item-acts";
      const restore = document.createElement("button");
      restore.type = "button";
      restore.className = "btn small-btn";
      restore.dataset.act = "restore";
      restore.setAttribute("aria-describedby", text.id);
      setI18n(restore, "backup.gdrive_restore_one");
      restore.addEventListener("click", () => driveRestoreItem(f, restore));
      const del = document.createElement("button");
      del.type = "button";
      del.className = "link";
      del.dataset.act = "delete";
      del.setAttribute("aria-describedby", text.id);
      setI18n(del, "backup.gdrive_delete");
      del.addEventListener("click", () => driveDelete(f, del));
      acts.append(restore, del);
      li.append(text, acts);
      return li;
    }),
  );
  renderDriveButtons();
}

// Loads the list (gdrive_list); a newer request wins over an older one still on its way.
async function driveRefresh() {
  if (!DRV.info || !DRV.info.connected) return;
  const gen = ++DRV.listing;
  DRV.loading = true;
  const status = $("gdrive-status");
  status.classList.remove("err");
  if (!DRV.files.length) setI18n(status, "backup.gdrive_loading");
  renderDriveButtons();
  try {
    const files = await invoke("gdrive_list");
    if (gen !== DRV.listing) return;
    DRV.files = files;
    if (files.length) setRaw(status, "");
    else setI18n(status, "backup.gdrive_empty");
    renderDriveList();
  } catch (e) {
    if (gen !== DRV.listing) return;
    status.classList.add("err");
    setRaw(status, errText(e));
  } finally {
    if (gen === DRV.listing) {
      DRV.loading = false;
      DRV.listed = true;
      renderDriveButtons();
      renderBackupStatus();
    }
  }
  // a sign-in Google no longer takes signs the account out
  if (gen === DRV.listing && status.classList.contains("err")) loadDrive();
}

// "Wiederherstellen …": downloaded to a temp file, then the usual import dialog.
async function driveRestoreItem(f, btn) {
  if (isBlocked(btn) || BK.busy || BK.phase !== "closed") return;
  const status = $("gdrive-status");
  status.classList.remove("err");
  setI18n(status, "backup.gdrive_downloading");
  BK.busy = true;
  renderBackupButtons();
  let path;
  try {
    path = await invoke("gdrive_download", { id: f.id });
  } catch (e) {
    status.classList.add("err");
    setRaw(status, errText(e));
    toast(errText(e), true, aiCmdAction("gdrive_download"));
    return;
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
  setRaw(status, "");
  await openImportPreview(path);
}

// "Löschen": after a confirmation the backup goes to the Drive trash.
async function driveDelete(f, btn) {
  if (isBlocked(btn) || BK.busy) return;
  const name = f.label ? `${driveWhen(f)} · ${f.label}` : driveWhen(f);
  if (!(await confirmDialog("backup.gdrive_delete_title", "backup.gdrive_delete_text", "backup.gdrive_delete_ok", { name }))) return;
  if (BK.busy) return; // something started while the dialog was open
  BK.busy = true;
  renderBackupButtons();
  try {
    await invoke("gdrive_delete", { id: f.id });
    toast(t("backup.gdrive_deleted"));
  } catch (e) {
    toast(errText(e), true, aiCmdAction("gdrive_delete"));
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
  driveRefresh();
}

function initDrive() {
  $("gdrive-sign-in").addEventListener("click", driveSignIn);
  $("gdrive-cancel").addEventListener("click", driveCancel);
  $("gdrive-sign-out").addEventListener("click", driveSignOut);
  $("gdrive-upload").addEventListener("click", driveUpload);
  $("gdrive-label").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      driveUpload();
    }
  });
  $("gdrive-auto").addEventListener("change", () => driveSetAuto());
  $("gdrive-keep").addEventListener("change", driveSetKeep);
  $("gdrive-refresh").addEventListener("click", driveRefresh);
  // the Drive backup after a run (main.rs drive_backup_after_run)
  tauri.event.listen("gdrive-backup-done", (e) => {
    const p = e.payload || {};
    if (p.ok) toast(t("backup.gdrive_auto_done", { name: p.name || "" }));
    else toast(p.msg || t("backup.gdrive_auto_failed"), true, aiCmdAction("gdrive_backup_now"));
    if (p.ok) {
      driveRefresh();
      bkReloadLast();
    } else loadDrive();
  });
  loadDrive();
}

function initBackup() {
  $("backup-settings").addEventListener("change", onPartsChange);
  $("backup-saves").addEventListener("change", onPartsChange);
  $("backup-export").addEventListener("click", exportBackup);
  $("backup-import").addEventListener("click", importBackup);
  $("backup-open").addEventListener("click", () => openBackupFolder("pre"));
  $("backup-auto-on").addEventListener("change", toggleAuto);
  $("backup-auto-pick").addEventListener("click", changeAutoDir);
  $("backup-auto-open").addEventListener("click", () => openBackupFolder("auto"));
  $("backup-m-ok").addEventListener("click", runImport);
  $("backup-m-cancel").addEventListener("click", closeBackupModal);
  $("backup-m-x").addEventListener("click", closeBackupModal);
  $("backup-m-open").addEventListener("click", () => openBackupFolder("pre"));
  $("backup-m-settings").addEventListener("change", renderBackupModalActions);
  $("backup-m-saves").addEventListener("change", renderBackupModalActions);
  $("backup-modal").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeBackupModal();
    } else if (e.key === "Tab") {
      // keep the focus inside the dialog
      const f = [...$("backup-modal").querySelectorAll("button, input")].filter((el) => !el.disabled && el.offsetParent !== null);
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
  // the automatic backup after a run
  tauri.event.listen("auto-backup-done", (e) => {
    const p = e.payload || {};
    if (p.ok) toast(t("backup.auto_done", { p: p.path || "" }));
    else toast(p.msg || t("backup.auto_failed"), true);
    if (p.ok) bkReloadLast();
  });
  initBackupStatus();
  loadBackup();
  initDrive();
  if (typeof initCacheBackup === "function") initCacheBackup(); // cachebackup.js
}

// A changed tick: the buttons, and the automatic backup takes the same parts.
function onPartsChange() {
  renderBackupButtons();
  renderPartsUsed();
  const p = bkParts();
  const a = BK.info && BK.info.auto;
  if (a && a.enabled && a.dir && (p.settings || p.saves)) saveAuto(true, a.dir, true);
  if (DRV.info && DRV.info.auto && (p.settings || p.saves)) driveSetAuto(true);
}

/* ---------- the backup status: Start page chip, "Letzte Sicherung", menu dot, tip ---------- */

// After this long without a backup the chip turns amber and the menu item gets its dot.
const BK_STALE_SEC = 7 * 24 * 3600;
// Where the newest backup went (backup.rs LastBackup kind) → its text key.
const BK_WHERE = { file: "backup.where_file", folder: "backup.where_folder", drive: "backup.where_drive" };
// localStorage: the tip after a session without any backup was closed (or followed).
const BK_HINT_KEY = "larp.backupHintDone";

// The newest backup known: the remembered one (main.rs BackupInfo.last) or the newest in the
// Drive list (also one made on another PC); { at: unix seconds, kind } or null.
function bkNewest(last, files) {
  let best = last && last.at > 0 ? { at: last.at, kind: last.kind } : null;
  for (const f of files || []) {
    const d = driveDate(f);
    const at = d ? Math.floor(d.getTime() / 1000) : 0;
    if (at > 0 && (!best || at > best.at)) best = { at, kind: "drive" };
  }
  return best;
}

// How long ago `sec` seconds is, for Intl.RelativeTimeFormat: [n, unit], unit "now" under a minute.
function bkAge(sec) {
  const s = Math.max(0, Math.floor(sec));
  if (s < 60) return [0, "now"];
  if (s < 3600) return [Math.floor(s / 60), "minute"];
  if (s < 86400) return [Math.floor(s / 3600), "hour"];
  return [Math.floor(s / 86400), "day"];
}

// "vor 2 Stunden", "2 hours ago", … in the UI language.
function bkAgeText([n, unit]) {
  const f = new Intl.RelativeTimeFormat(currentLang, { numeric: "auto" });
  return unit === "now" ? f.format(0, "second") : f.format(-n, unit);
}

// No backup known, or the newest is older than BK_STALE_SEC.
function bkStale(newest, now) {
  return !newest || now - newest.at > BK_STALE_SEC;
}

// The chip on the Start page: { level: "ok" | "warn", key, age: [n, unit] | null, kind }.
// A recent backup is green; an old one, none at all, or none and Drive not connected is amber.
function bkStatus(newest, now, drive) {
  if (newest) {
    const age = bkAge(now - newest.at);
    return { level: bkStale(newest, now) ? "warn" : "ok", key: bkStale(newest, now) ? "backup.chip_old" : "backup.chip_ok", age, kind: newest.kind };
  }
  const noDrive = !!drive && !!drive.available && !drive.connected;
  return { level: "warn", key: noDrive ? "backup.chip_no_drive" : "backup.chip_none", age: null, kind: null };
}

const bkNow = () => Math.floor(Date.now() / 1000);

// The backup info and the Drive state have answered (and the Drive list, when signed in).
function backupKnown() {
  return !!BK.info && !!DRV.info && (!DRV.info.connected || DRV.listed);
}

// The menu dot on "Sicherung": larp installed, and no backup yet or the newest is a week old.
function backupDue() {
  return app.installed && backupKnown() && bkStale(bkNewest(BK.info.last, DRV.files), bkNow());
}

// The Start page chip and "Letzte Sicherung …" in the Drive card.
function renderBackupStatus() {
  const chip = $("bk-chip");
  if (!chip) return;
  if (!backupKnown()) {
    chip.classList.add("hidden");
    return;
  }
  const newest = bkNewest(BK.info.last, DRV.files);
  const st = bkStatus(newest, bkNow(), DRV.info);
  const params = st.age ? { age: bkAgeText(st.age), where: t(BK_WHERE[st.kind] || "backup.where_file") } : undefined;
  chip.classList.remove("hidden");
  chip.classList.toggle("ok", st.level === "ok");
  chip.classList.toggle("warn", st.level === "warn");
  setI18n($("bk-chip-text"), st.key, params);
  const last = $("bk-last");
  if (newest) setI18n(last, "backup.last_at", params);
  else setI18n(last, "backup.last_none");
  last.classList.toggle("warn", st.level === "warn");
  renderNav();
}

// "Gesichert werden: Einstellungen + Spielstände." under the Drive button (the ticks of Export & Import).
function renderPartsUsed() {
  const el = $("bk-parts-used");
  if (!el) return;
  const p = bkParts();
  const key = p.settings && p.saves ? "backup.gdrive_parts_both" : p.settings ? "backup.gdrive_parts_settings" : p.saves ? "backup.gdrive_parts_saves" : "backup.parts_none";
  setI18n(el, "backup.parts_used", { parts: t(key) });
}

// After a backup worked: the remembered one is new (main.rs note_backup).
async function bkReloadLast() {
  try {
    const info = await invoke("backup_info");
    if (BK.info) BK.info.last = info.last;
    else BK.info = info;
  } catch (e) {
    console.error(e);
  }
  renderBackupStatus();
}

// Shows a control of the Backup page (scrolled to, focused).
function bkGoto(el) {
  showPage("backup", { focus: el });
}

/* the one-time tip after a game session while no backup exists */

function backupSessionEnded() {
  if (localStorage.getItem(BK_HINT_KEY)) return;
  // after the automatic backups had their chance, and not on top of the crash panel's first look
  setTimeout(() => {
    if (!app.installed || app.running || !backupKnown() || bkNewest(BK.info.last, DRV.files)) return;
    if ((BK.info.auto && BK.info.auto.enabled) || DRV.info.auto) return;
    $("bk-hint").classList.remove("hidden");
  }, 5000);
}

function closeBackupHint(go) {
  localStorage.setItem(BK_HINT_KEY, "1");
  $("bk-hint").classList.add("hidden");
  if (go) bkGoto($("gdrive-sign-in").offsetParent ? $("gdrive-sign-in") : $("gdrive-upload").offsetParent ? $("gdrive-upload") : null);
}

// "☕ Unterstützen": the fixed Buy Me a Coffee page (main.rs open_support_link, no URL from here).
function openSupport() {
  invoke("open_support_link").catch((e) => toast(errText(e), true));
}

function initBackupStatus() {
  $("bk-chip").addEventListener("click", () => {
    const g = DRV.info || {};
    const target = g.connected ? $("gdrive-upload") : g.available ? $("gdrive-sign-in") : $("backup-export");
    bkGoto(target);
  });
  $("bk-parts-goto").addEventListener("click", () => bkGoto($("backup-settings")));
  $("bk-cache-goto").addEventListener("click", () => bkGoto($("cache-bk-save")));
  $("bk-hint-go").addEventListener("click", () => closeBackupHint(true));
  $("bk-hint-x").addEventListener("click", () => closeBackupHint(false));
  $("side-support").addEventListener("click", openSupport);
  $("bk-support").addEventListener("click", openSupport);
  // the age in the texts moves on
  setInterval(renderBackupStatus, 60 * 1000);
  renderPartsUsed();
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { bkNewest, bkAge, bkStale, bkStatus, BK_STALE_SEC };
}
