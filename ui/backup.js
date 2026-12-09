"use strict";

// "Sichern & Wiederherstellen" on the System page (main.rs backup_*, backup.rs): ticks for
// "Einstellungen" and "Spielstände", "Exportieren …" (save dialog, default
// Documents\larp-backup-YYYY-MM-DD.zip) and "Importieren …" (open dialog, then a preview
// dialog: date, launcher version, parts, file counts and which saves are added or replaced;
// the parts can be picked there). Before an import the current files are saved to
// <larp>\backups\pre-import-<stamp>.zip ("Ordner öffnen"). Refused while the game or a job
// runs. Below: the automatic backup after every run into a chosen folder (e.g. a OneDrive,
// Google Drive or Dropbox folder: their app uploads it, no login here).

const BK = {
  info: null, // main.rs BackupInfo
  busy: false, // an export, preview or import runs
  path: "", // the backup the import dialog shows
  preview: null, // backup.rs Preview
  phase: "closed", // closed | ready | running | done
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
}

// A changed tick: the buttons, and the automatic backup takes the same parts.
function onPartsChange() {
  renderBackupButtons();
  const p = bkParts();
  const a = BK.info && BK.info.auto;
  if (a && a.enabled && a.dir && (p.settings || p.saves)) saveAuto(true, a.dir, true);
}
