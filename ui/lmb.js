"use strict";

// The larp-more-better card of the Installations page (src/lmb.rs; Windows only): lmb_info,
// lmb_set_dir, start_lmb_install, lmb_open, lmb_backup, lmb_open_folder. Jobs use the job panel
// (source.js) through startExtraJob (mods.js). app.js calls renderLmb() from renderRunState()
// (nav.js when a page is shown), lmbRefresh() after a game run and lmbLanguage() after a language
// switch. Nothing is asked before the page is first shown, and nothing on Linux.

const LMB = {
  info: null, // lmb_info
  dirError: null, // why the typed folder was refused; the text stays in the field
  setting: null, // lmb_set_dir in flight
  seq: 0, // the newest lmb_info call
  loading: false, // that call is in flight
  askedAt: 0, // when it was made; 0: never
  failed: false, // it could not read the release list, or failed
  storing: 0, // lmb_set_dir calls not yet answered
  opening: false, // their window was just started
  backingUp: false,
};
const LMB_OPEN_GAP = 3000; // ms in which a second click starts no second window
const LMB_RETRY_GAP = 60000; // ms between two tries after an error (GitHub's rate limit)

async function loadLmb(refresh) {
  const seq = ++LMB.seq;
  LMB.loading = true;
  LMB.askedAt = Date.now();
  try {
    const info = await invoke("lmb_info", { refresh: !!refresh });
    if (seq !== LMB.seq) return;
    LMB.info = info;
    LMB.failed = !!info.error;
  } catch (e) {
    if (seq !== LMB.seq) return;
    LMB.failed = true;
    toast(errText(e), true);
  }
  LMB.loading = false;
  renderLmb();
}

// Something outside may have changed (lmb's setup or self-update, the network is back). After an
// error the release list is asked again only every LMB_RETRY_GAP, as a failure is not cached.
function lmbRefresh() {
  if (!LMB.askedAt || LMB.loading || LMB.storing) return;
  if (LMB.failed && Date.now() - LMB.askedAt < LMB_RETRY_GAP) return;
  loadLmb(LMB.failed);
}

function renderLmb() {
  const info = LMB.info;
  // the first look: the Installations page is shown, and the system is known to be Windows
  if (!LMB.askedAt && nav.page === "source" && app.os === "windows") loadLmb(false);
  if (!info) return;
  // a refused folder: the buttons would still act on the stored one, so they wait
  const has = !!info.installed && !LMB.dirError;
  const blocked = !!runBlock();
  const dir = $("lmb-dir");
  if (document.activeElement !== dir && !LMB.dirError && !LMB.storing) dir.value = info.dir;
  dir.disabled = blocked;
  $("lmb-pick").disabled = blocked;
  if (has) setI18n($("lmb-version"), "lmb.version", { tag: info.installed });
  else setRaw($("lmb-version"), "");
  const error = LMB.dirError || info.error || "";
  setRaw($("lmb-error"), error);
  $("lmb-error").classList.toggle("hidden", !error);
  const install = $("lmb-install");
  setI18n(install, !has ? "lmb.install" : info.update ? "lmb.update" : "lmb.current", { tag: info.latest });
  // installed, but the release list is unreadable: nothing is known to be up to date
  install.classList.toggle("hidden", has && !info.latest);
  install.disabled = blocked || !!LMB.dirError || (has ? !info.update : !info.latest);
  $("lmb-play").classList.toggle("hidden", !has || !info.ready);
  for (const id of ["lmb-settings", "lmb-backup", "lmb-folder"]) $(id).classList.toggle("hidden", !has);
  for (const id of ["lmb-play", "lmb-settings"]) $(id).disabled = blocked || LMB.opening;
  $("lmb-backup").disabled = blocked || LMB.backingUp;
}

// Stores the folder in the field (lmb's setup can move an install there) and reads it.
function lmbSetDir() {
  LMB.storing++;
  const run = async () => {
    try {
      await invoke("lmb_set_dir", { dir: $("lmb-dir").value });
      LMB.dirError = null;
    } catch (e) {
      LMB.dirError = errText(e);
      LMB.storing--;
      renderLmb();
      return;
    }
    LMB.storing--;
    await loadLmb(false);
  };
  // one after the other, so the last typed folder wins
  const p = (LMB.setting || Promise.resolve()).then(run, run);
  LMB.setting = p;
  return p;
}

async function lmbPick() {
  let picked;
  try {
    picked = await invoke("plugin:dialog|open", {
      options: { directory: true, title: t("lmb.pick_title"), defaultPath: $("lmb-dir").value || undefined },
    });
  } catch (e) {
    console.error(e);
    $("lmb-dir").focus(); // the path can be typed instead
    return;
  }
  if (typeof picked !== "string" || !picked) return;
  $("lmb-dir").value = picked;
  await lmbSetDir();
}

// Backend texts (the errors) come in the new language only when asked again.
function lmbLanguage() {
  if (!LMB.info) return;
  if (LMB.dirError) lmbSetDir();
  else loadLmb(false);
}

// A button of the installed card: a folder just typed is stored first.
async function lmbAct(action) {
  await LMB.setting;
  if (LMB.dirError) return;
  try {
    await action();
  } catch (e) {
    toast(errText(e), true);
  }
}

async function lmbOpen(play) {
  if (LMB.opening) return;
  LMB.opening = true;
  renderLmb();
  await lmbAct(() => invoke("lmb_open", { play }));
  setTimeout(() => {
    LMB.opening = false;
    renderLmb();
  }, LMB_OPEN_GAP);
}

async function lmbBackup() {
  if (LMB.backingUp) return;
  LMB.backingUp = true;
  renderLmb();
  await lmbAct(async () => {
    const to = await invoke("lmb_backup");
    toast(to ? t("lmb.backed_up", { p: to }) : t("lmb.nothing"));
  });
  LMB.backingUp = false;
  renderLmb();
}

function initLmb() {
  if (!window.__TAURI__ || !window.__TAURI__.core) return;
  $("lmb-play").addEventListener("click", () => lmbOpen(true));
  $("lmb-settings").addEventListener("click", () => lmbOpen(false));
  $("lmb-folder").addEventListener("click", () => lmbAct(() => invoke("lmb_open_folder")));
  $("lmb-backup").addEventListener("click", lmbBackup);
  $("lmb-dir").addEventListener("change", lmbSetDir);
  $("lmb-pick").addEventListener("click", lmbPick);
  $("lmb-install").addEventListener("click", () => {
    if (runBlock()) return toast(t(runBlock()[0]), true);
    startExtraJob("start_lmb_install", { dir: $("lmb-dir").value }, ["job.mod_install", { name: "larp-more-better", tag: LMB.info.latest }]);
  });
  window.__TAURI__.event.listen("job-done", () => {
    if (LMB.askedAt) loadLmb(false);
  });
  window.addEventListener("focus", lmbRefresh);
}

// after app.js, which defines `invoke`
document.addEventListener("DOMContentLoaded", () => setTimeout(initLmb));
