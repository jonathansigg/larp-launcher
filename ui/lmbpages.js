"use strict";

// The Mods and Backup pages while larp-more-better is the selected engine (src/lmb_pages.rs,
// lmb_mods.rs, lmb_backup.rs); larp's cards are hidden then (style.css, body.engine-lmb). The
// Controls page keeps larp's editor (controls.js) and gets a card of lmbsettings.js.
// lmb.js calls lpagesSync() with every render. The Google account is the one of backup.js (DRV).

const LPAGES = {
  mods: null, // lmb_mods
  modsError: "",
  backups: null, // lmb_backups
  drive: null, // lmb_drive_list; null: not loaded
  driveNote: "", // the text key of its status
  loadedFor: {}, // page → the install its data is from
  busy: false, // a command of these pages runs
  ask: "", // the row that asks before it acts: "restore|<id>" or "delete|<id>"
  shown: "", // what the cards were last drawn from
};

// in backticks: the id of a setting, not of a text (src/i18n.rs looks for those)
const LMODS_CLEAN = `mods.clean_launch`;

const lpagesLocked = () => LPAGES.busy || !!runBlock();

// Loads a page's data when it is shown for this install, and draws it when something changed.
function lpagesSync(again) {
  if (engine() !== "lmb" || !lsetInstall()) return;
  const page = nav.page;
  if ((page === "mods" || page === "backup") && (again || LPAGES.loadedFor[page] !== lsetInstall())) {
    LPAGES.loadedFor[page] = lsetInstall();
    if (page === "mods") lmodsLoad();
    else lbackupLoad();
  }
  lpagesRender();
}

function lpagesRender() {
  const g = DRV.info || {};
  const clean = LSET.data && LSET.data.options.find((o) => o.id === LMODS_CLEAN);
  const { mods, modsError, backups, drive, driveNote, ask } = LPAGES;
  const state = JSON.stringify([currentLang, lpagesLocked(), LPAGES.busy, mods, modsError, backups, drive, driveNote, ask, g, clean]);
  if (state === LPAGES.shown) return;
  LPAGES.shown = state;
  // a redrawn row keeps the focus
  const focus = document.activeElement && document.activeElement.dataset.lp;
  lmodsRender(clean);
  lbackupRender(g);
  const target = focus && document.querySelector(`[data-lp="${CSS.escape(focus)}"]`);
  if (target && document.activeElement !== target) target.focus();
}

// Runs one command after the other of these pages; its error is told.
async function lpagesRun(action) {
  if (LPAGES.busy) return;
  if (runBlock()) return toast(t(runBlock()[0]), true);
  LPAGES.busy = true;
  lpagesRender();
  try {
    await action();
  } catch (e) {
    toast(errText(e), true);
  }
  LPAGES.busy = false;
  lpagesRender();
}

function lpagesButton(key, id, cls, action) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = cls;
  b.dataset.lp = id;
  setI18n(b, key);
  b.disabled = lpagesLocked();
  b.addEventListener("click", action);
  return b;
}

// A row: a title, a line below it and its buttons.
function lpagesRow(title, meta, ...acts) {
  const li = document.createElement("li");
  li.className = "gdrive-item";
  const text = document.createElement("div");
  text.className = "gdrive-item-text";
  const name = document.createElement("strong");
  name.textContent = title;
  const line = document.createElement("span");
  line.className = "gdrive-item-meta";
  line.textContent = meta;
  text.append(name, line);
  const box = document.createElement("div");
  box.className = "gdrive-item-acts";
  box.append(...acts);
  li.append(text, box);
  return li;
}

async function lpagesPick(options) {
  try {
    return await invoke("plugin:dialog|open", { options });
  } catch (e) {
    toast(errText(e), true);
    return null;
  }
}

/* ---------- mods ---------- */

async function lmodsLoad() {
  try {
    LPAGES.mods = await invoke("lmb_mods");
    LPAGES.modsError = "";
  } catch (e) {
    LPAGES.modsError = errText(e);
  }
  lpagesRender();
}

function lmodsRender(clean) {
  const locked = lpagesLocked();
  const box = $("lmods-clean");
  // its settings cannot be read yet: nothing to switch
  $("lmods-clean-row").classList.toggle("hidden", !clean);
  if (clean) {
    box.checked = clean.value === "on";
    box.disabled = locked || !!clean.fixed;
  }
  $("lmods-add").disabled = $("lmods-folder").disabled = locked;
  setRaw($("lmods-error"), LPAGES.modsError);
  $("lmods-error").classList.toggle("hidden", !LPAGES.modsError);
  const data = LPAGES.mods;
  if (!data) return;
  $("lmods-empty").classList.toggle("hidden", data.files.length > 0);
  $("lmods-list").classList.toggle("hidden", !data.files.length);
  $("lmods-list").replaceChildren(...data.files.map(lmodsRow));
  if (data.shared.length) setI18n($("lmods-shared"), "lmods.shared", { names: data.shared.join(", ") });
  else setRaw($("lmods-shared"), "");
}

function lmodsRow(f) {
  const label = document.createElement("label");
  label.className = "check";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = f.on;
  box.disabled = lpagesLocked();
  box.dataset.lp = `mod|${f.folder}${f.name}`;
  box.setAttribute("aria-label", t("lmods.on_label", { name: f.name }));
  const mark = document.createElement("span");
  mark.className = "box";
  mark.setAttribute("aria-hidden", "true");
  const text = document.createElement("span");
  setI18n(text, f.on ? "lmods.on" : "lmods.off");
  label.append(box, mark, text);
  box.addEventListener("change", () =>
    lpagesRun(async () => {
      try {
        await invoke("lmb_mod_set", { id: f.id, on: box.checked });
      } finally {
        LPAGES.shown = ""; // a refused switch goes back
        await lmodsLoad();
      }
    }));
  const remove = lpagesButton("lmods.remove", `rm|${f.id}`, "link", () =>
    lpagesRun(async () => {
      const to = await invoke("lmb_mod_remove", { id: f.id });
      toast(t("lmods.removed", { name: f.name, p: to }));
      await lmodsLoad();
    }));
  remove.setAttribute("aria-label", t("lmods.remove_label", { name: f.name }));
  return lpagesRow(f.name, `${f.folder} · ${lgSize(f.size)}`, label, remove);
}

async function lmodsAdd() {
  const picked = await lpagesPick({
    multiple: true,
    title: t("lmods.pick_title"),
    filters: [{ name: t("lmods.filter"), extensions: ["dll", "asi", "zip"] }],
  });
  const paths = typeof picked === "string" ? [picked] : picked;
  if (!Array.isArray(paths) || !paths.length) return;
  await lpagesRun(async () => {
    const names = await invoke("lmb_mod_install", { paths });
    toast(t("lmods.added", { names: names.join(", ") }));
    await lmodsLoad();
  });
}

function lmodsClean() {
  const value = $("lmods-clean").checked ? "on" : "off";
  return lpagesRun(async () => {
    try {
      await invoke("lmb_save_settings", { changes: [{ id: LMODS_CLEAN, value }] });
    } finally {
      LPAGES.shown = "";
      await lsetLoad();
    }
  });
}

/* ---------- backup ---------- */

async function lbackupLoad() {
  try {
    LPAGES.backups = await invoke("lmb_backups");
  } catch (e) {
    toast(errText(e), true);
  }
  lpagesRender();
}

function lbackupRender(g) {
  const locked = lpagesLocked();
  for (const id of ["now", "export", "import", "folder"]) $(`lbackup-${id}`).disabled = locked;
  const list = LPAGES.backups ? LPAGES.backups.list : [];
  $("lbackup-empty").classList.toggle("hidden", !LPAGES.backups || list.length > 0);
  $("lbackup-list").classList.toggle("hidden", !list.length);
  $("lbackup-list").replaceChildren(
    ...list.map((b) =>
      lpagesRow(lgDate(b.created), t("lbackup.meta", { n: b.files, size: lgSize(b.size) }), ...lbackupAsk("restore", b.id, () => lbackupRestore(b.id)))));

  $("ldrive-none").classList.toggle("hidden", !DRV.info || !!g.available);
  $("ldrive-out").classList.toggle("hidden", !g.available || !!g.connected);
  $("ldrive-wait").classList.toggle("hidden", !g.signing_in);
  $("ldrive-cancel").classList.toggle("hidden", !g.signing_in);
  $("ldrive-sign-in").disabled = !!g.signing_in;
  $("ldrive-in").classList.toggle("hidden", !g.connected);
  if (!g.connected) {
    LPAGES.drive = null; // the list belonged to that account
    return;
  }
  setI18n($("ldrive-account"), "backup.gdrive_connected", { email: g.email || "" });
  $("ldrive-upload").disabled = locked;
  $("ldrive-refresh").disabled = LPAGES.driveNote === "backup.gdrive_loading";
  const files = LPAGES.drive || [];
  if (LPAGES.driveNote) setI18n($("ldrive-status"), LPAGES.driveNote);
  else setRaw($("ldrive-status"), "");
  $("ldrive-list").classList.toggle("hidden", !files.length);
  $("ldrive-list").replaceChildren(
    ...files.map((f) => {
      const get = lpagesButton("ldrive.get", `get|${f.id}`, "btn small-btn", () => ldriveGet(f.id));
      return lpagesRow(driveWhen(f), lgSize(f.size), get, ...lbackupAsk("delete", f.id, () => ldriveDelete(f.id)));
    }));
  if (!LPAGES.drive && !LPAGES.driveNote && nav.page === "backup") ldriveLoad();
}

// The button of `act`; once pressed, the question with its two answers in its place.
function lbackupAsk(act, id, run) {
  const key = `${act}|${id}`;
  const cls = act === "restore" ? "btn small-btn" : "link";
  const show = (ask) => {
    LPAGES.ask = ask;
    lpagesRender();
    const b = document.querySelector(`[data-lp="${CSS.escape(ask ? `no|${key}` : key)}"]`);
    if (b) b.focus();
  };
  if (LPAGES.ask !== key) return [lpagesButton(`lbackup.${act}`, key, cls, () => show(key))];
  const q = document.createElement("span");
  q.className = "small";
  q.setAttribute("role", "alert");
  setI18n(q, `lbackup.${act}_ask`);
  const yes = lpagesButton(`lbackup.${act}_ok`, `yes|${key}`, "btn small-btn", () => {
    LPAGES.ask = "";
    run();
  });
  return [q, yes, lpagesButton("backup.cancel", `no|${key}`, "link", () => show(""))];
}

const lbackupNow = () =>
  lpagesRun(async () => {
    const to = await invoke("lmb_backup");
    toast(to ? t("lmb.backed_up", { p: to }) : t("lmb.nothing"));
    await lbackupLoad();
  });

// Settings, keys and mods' switch come from the restored file too.
const lbackupRestore = (id) => {
  if (lsetDirty() || ctlDirty()) return toast(t("engine.unsaved"), true);
  return lpagesRun(async () => {
    const kept = await invoke("lmb_restore", { id });
    toast(kept ? t("lbackup.restored", { p: kept }) : t("lbackup.restored_new"));
    await lbackupLoad();
    await lsetLoad();
    await loadControls();
  });
};

async function lbackupExport() {
  let path;
  try {
    path = await invoke("plugin:dialog|save", {
      options: {
        title: t("backup.export_title"),
        defaultPath: LPAGES.backups ? LPAGES.backups.export_default : undefined,
        filters: [{ name: t("backup.filter"), extensions: ["zip"] }],
      },
    });
  } catch (e) {
    return toast(errText(e), true);
  }
  if (typeof path !== "string" || !path) return;
  if (!/\.zip$/i.test(path)) path += ".zip";
  await lpagesRun(async () => {
    const n = await invoke("lmb_export", { path });
    toast(n ? t("backup.exported", { n, p: path }) : t("lmb.nothing"));
  });
}

// Shows the imported backup in the list, with its question open.
async function lbackupImported(id) {
  toast(t("lbackup.imported"));
  LPAGES.ask = `restore|${id}`;
  await lbackupLoad();
}

async function lbackupImport() {
  const path = await lpagesPick({ title: t("backup.import_title"), filters: [{ name: t("backup.filter"), extensions: ["zip"] }] });
  if (typeof path !== "string" || !path) return;
  await lpagesRun(async () => lbackupImported(await invoke("lmb_import", { path })));
}

/* ---------- Google Drive ---------- */

async function ldriveLoad() {
  LPAGES.driveNote = "backup.gdrive_loading";
  lpagesRender();
  try {
    LPAGES.drive = await invoke("lmb_drive_list");
    LPAGES.driveNote = LPAGES.drive.length ? "" : "backup.gdrive_empty";
  } catch (e) {
    LPAGES.drive = [];
    LPAGES.driveNote = "ldrive.failed";
    toast(errText(e), true);
  }
  lpagesRender();
}

async function ldriveSignIn() {
  const p = driveSignIn();
  lpagesRender();
  await p;
  LPAGES.driveNote = "";
  lpagesRender();
}

const ldriveUpload = () =>
  lpagesRun(async () => {
    toast(t("backup.gdrive_uploading"));
    const name = await invoke("lmb_drive_upload");
    toast(name ? t("backup.gdrive_auto_done", { name }) : t("lmb.nothing"));
    if (name) await ldriveLoad();
  });

const ldriveGet = (id) =>
  lpagesRun(async () => {
    toast(t("backup.gdrive_downloading"));
    await lbackupImported(await invoke("lmb_drive_get", { id }));
  });

const ldriveDelete = (id) =>
  lpagesRun(async () => {
    await invoke("lmb_drive_delete", { id });
    toast(t("backup.gdrive_deleted"));
    await ldriveLoad();
  });

document.addEventListener("DOMContentLoaded", () => {
  const on = (id, f) => $(id).addEventListener("click", f);
  on("lmods-add", lmodsAdd);
  on("lmods-folder", () => lmbAct(() => invoke("lmb_open_folder")));
  on("lmods-window", () => lmbOpen(false));
  $("lmods-clean").addEventListener("change", lmodsClean);
  on("lbackup-now", lbackupNow);
  on("lbackup-export", lbackupExport);
  on("lbackup-import", lbackupImport);
  on("lbackup-folder", () => lmbAct(() => invoke("lmb_open_folder")));
  on("ldrive-sign-in", ldriveSignIn);
  on("ldrive-cancel", driveCancel);
  on("ldrive-upload", ldriveUpload);
  on("ldrive-refresh", ldriveLoad);
  // its own window or the file manager may have changed something
  window.addEventListener("focus", () => lpagesSync(true));
});
