"use strict";

// "Sichern & Wiederherstellen" on the System page (main.rs backup_*, backup.rs): ticks for
// "Einstellungen" and "Spielstände", "Exportieren …" (save dialog, default
// Documents\larp-backup-YYYY-MM-DD.zip) and "Importieren …" (open dialog, then a preview
// dialog: date, launcher version, parts, file counts and which saves are added or replaced;
// the parts can be picked there). Before an import the current files are saved to
// <larp>\backups\pre-import-<stamp>.zip ("Ordner öffnen"). Refused while the game or a job
// runs. Below: the automatic backup after every run into a chosen folder (e.g. a OneDrive,
// Google Drive or Dropbox folder: their app uploads it, no login here). Last: "Google Drive",
// signed in with a Google account (gdrive.rs): upload now, restore from a list (downloaded to a
// temp file, then the same import dialog), and optionally after every run too.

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
  files: [], // gdrive.rs DriveFile, newest first
  lastFocus: null,
};

const bkParts = () => ({ settings: $("backup-settings").checked, saves: $("backup-saves").checked });

// Why export and import cannot run now: a key or null.
function bkBlock() {
  if (app.running) return "backup.blocked_running";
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
  const g = DRV.info || { available: false, connected: false, email: null, auto: false, signing_in: false };
  $("gdrive-unavailable").classList.toggle("hidden", !!g.available || !DRV.info);
  $("gdrive-out").classList.toggle("hidden", !g.available || g.connected);
  $("gdrive-in").classList.toggle("hidden", !g.connected);
  $("gdrive-wait").classList.toggle("hidden", !g.signing_in);
  $("gdrive-cancel").classList.toggle("hidden", !g.signing_in);
  $("gdrive-sign-in").disabled = !!g.signing_in;
  if (g.connected) setI18n($("gdrive-account"), "backup.gdrive_connected", { email: g.email || "" });
  $("gdrive-auto").checked = !!g.auto;
  renderDriveButtons();
}

function renderDriveButtons() {
  if (!$("gdrive-upload")) return;
  const why = bkBlock();
  const p = bkParts();
  const none = !p.settings && !p.saves;
  setBlocked($("gdrive-upload"), $("gdrive-why"), why ? [why] : none ? ["backup.none_chosen"] : null);
  setBlocked($("gdrive-restore"), null, why ? [why] : null);
  $("gdrive-sign-out").disabled = BK.busy;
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

async function driveUpload() {
  if (isBlocked($("gdrive-upload"))) return;
  const p = bkParts();
  BK.busy = true;
  renderBackupButtons();
  toast(t("backup.gdrive_uploading"));
  try {
    const done = await invoke("gdrive_backup_now", { settings: p.settings, saves: p.saves });
    toast(t("backup.gdrive_uploaded", { n: done.files, name: done.name || "" }));
  } catch (e) {
    toast(errText(e), true, aiCmdAction("gdrive_backup_now"));
    loadDrive();
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
}

// `larp-backup-2026-01-02_030405.zip` → "2026-01-02 03:04:05"; else Drive's createdTime.
function driveDate(f) {
  const m = /^larp-backup-(\d{4}-\d{2}-\d{2})_(\d{2})(\d{2})(\d{2})\.zip$/.exec(f.name);
  if (m) return `${m[1]} ${m[2]}:${m[3]}:${m[4]}`;
  return String(f.createdTime || "").replace("T", " ").replace(/\..*$/, "");
}

function renderDriveList() {
  const list = $("gdrive-m-list");
  list.replaceChildren(
    ...DRV.files.map((f) => {
      const li = document.createElement("li");
      li.className = "gdrive-item";
      const name = document.createElement("span");
      const date = document.createElement("strong");
      date.textContent = driveDate(f);
      const meta = document.createElement("span");
      meta.className = "gdrive-item-meta";
      meta.textContent = ` · ${uninSize(f.size || 0)}`;
      name.append(date, meta);
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn small-btn";
      setI18n(b, "backup.gdrive_pick");
      b.addEventListener("click", () => drivePick(f));
      li.append(name, b);
      return li;
    }),
  );
  list.classList.toggle("hidden", !DRV.files.length);
}

async function driveRestore() {
  if (isBlocked($("gdrive-restore")) || BK.phase !== "closed") return;
  DRV.lastFocus = document.activeElement;
  DRV.files = [];
  renderDriveList();
  const status = $("gdrive-m-status");
  status.classList.remove("err");
  setI18n(status, "backup.gdrive_loading");
  $("gdrive-modal").classList.remove("hidden");
  $("gdrive-m-cancel").focus();
  BK.busy = true;
  renderBackupButtons();
  try {
    DRV.files = await invoke("gdrive_list");
    setI18n(status, DRV.files.length ? "backup.gdrive_m_text" : "backup.gdrive_empty");
    renderDriveList();
  } catch (e) {
    status.classList.add("err");
    setRaw(status, errText(e));
    toast(errText(e), true, aiCmdAction("gdrive_list"));
    loadDrive();
  } finally {
    BK.busy = false;
    renderBackupButtons();
  }
}

function closeDriveModal() {
  if ($("gdrive-modal").classList.contains("hidden")) return;
  $("gdrive-modal").classList.add("hidden");
  const last = DRV.lastFocus;
  if (last && document.body.contains(last)) last.focus();
  else focusPage();
}

// The chosen backup: downloaded to a temp file, then the usual import dialog.
async function drivePick(f) {
  if (BK.busy) return;
  const status = $("gdrive-m-status");
  status.classList.remove("err");
  setI18n(status, "backup.gdrive_downloading");
  BK.busy = true;
  renderBackupButtons();
  $("gdrive-m-list").querySelectorAll("button").forEach((b) => (b.disabled = true));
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
    $("gdrive-m-list").querySelectorAll("button").forEach((b) => (b.disabled = false));
  }
  closeDriveModal();
  await openImportPreview(path);
}

function initDrive() {
  $("gdrive-sign-in").addEventListener("click", driveSignIn);
  $("gdrive-cancel").addEventListener("click", driveCancel);
  $("gdrive-sign-out").addEventListener("click", driveSignOut);
  $("gdrive-upload").addEventListener("click", driveUpload);
  $("gdrive-restore").addEventListener("click", driveRestore);
  $("gdrive-auto").addEventListener("change", () => driveSetAuto());
  $("gdrive-m-x").addEventListener("click", closeDriveModal);
  $("gdrive-m-cancel").addEventListener("click", closeDriveModal);
  $("gdrive-modal").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeDriveModal();
    } else if (e.key === "Tab") {
      const f = [...$("gdrive-modal").querySelectorAll("button")].filter((el) => !el.disabled && el.offsetParent !== null);
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
  // the Drive backup after a run (main.rs drive_backup_after_run)
  tauri.event.listen("gdrive-backup-done", (e) => {
    const p = e.payload || {};
    if (p.ok) toast(t("backup.gdrive_auto_done", { name: p.name || "" }));
    else toast(p.msg || t("backup.gdrive_auto_failed"), true, aiCmdAction("gdrive_backup_now"));
    if (!p.ok) loadDrive();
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
  });
  loadBackup();
  initDrive();
}

// A changed tick: the buttons, and the automatic backup takes the same parts.
function onPartsChange() {
  renderBackupButtons();
  const p = bkParts();
  const a = BK.info && BK.info.auto;
  if (a && a.enabled && a.dir && (p.settings || p.saves)) saveAuto(true, a.dir, true);
  if (DRV.info && DRV.info.auto && (p.settings || p.saves)) driveSetAuto(true);
}
