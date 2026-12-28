"use strict";

// The larp-more-better card of the Installations page (src/lmb.rs; Windows only): lmb_info,
// start_lmb_install, lmb_open, lmb_backup, lmb_open_folder. Jobs use the job panel (source.js)
// through startExtraJob (mods.js).

const LMB = { info: null };

async function loadLmb(refresh) {
  try {
    LMB.info = await invoke("lmb_info", { refresh: !!refresh });
  } catch (e) {
    LMB.info = null;
    toast(errText(e), true);
  }
  renderLmb();
}

function renderLmb() {
  const info = LMB.info;
  if (!info) return;
  const has = !!info.installed;
  const dir = $("lmb-dir");
  dir.readOnly = has;
  if (document.activeElement !== dir) dir.value = info.dir;
  if (has) setI18n($("lmb-version"), "lmb.version", { tag: info.installed });
  else setRaw($("lmb-version"), "");
  setRaw($("lmb-error"), info.error || "");
  $("lmb-error").classList.toggle("hidden", !info.error);
  const install = $("lmb-install");
  setI18n(install, !has ? "lmb.install" : info.update ? "lmb.update" : "lmb.current", { tag: info.latest });
  install.disabled = has ? !info.update : !info.latest;
  $("lmb-play").classList.toggle("hidden", !info.ready);
  for (const id of ["lmb-settings", "lmb-backup", "lmb-folder"]) $(id).classList.toggle("hidden", !has);
}

function initLmb() {
  if (!window.__TAURI__ || !window.__TAURI__.core) return;
  const run = (cmd, args) => invoke(cmd, args).catch((e) => toast(errText(e), true));
  $("lmb-play").addEventListener("click", () => run("lmb_open", { play: true }));
  $("lmb-settings").addEventListener("click", () => run("lmb_open", { play: false }));
  $("lmb-folder").addEventListener("click", () => run("lmb_open_folder"));
  $("lmb-backup").addEventListener("click", async () => {
    try {
      const to = await invoke("lmb_backup");
      toast(to ? t("lmb.backed_up", { p: to }) : t("lmb.nothing"));
    } catch (e) {
      toast(errText(e), true);
    }
  });
  $("lmb-install").addEventListener("click", () => {
    if (runBlock()) return toast(t(runBlock()[0]), true);
    startExtraJob("start_lmb_install", { dir: $("lmb-dir").value }, ["job.mod_install", { name: "larp-more-better", tag: LMB.info.latest }]);
  });
  window.__TAURI__.event.listen("job-done", () => loadLmb(false));
  loadLmb(false);
}

// after app.js, which defines `invoke`
document.addEventListener("DOMContentLoaded", () => setTimeout(initLmb));
