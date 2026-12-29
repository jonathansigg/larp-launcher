"use strict";

// The larp-more-better card of the Engine page (src/lmb.rs): lmb_info, lmb_set_dir,
// start_lmb_install, lmb_open, lmb_backup, lmb_open_folder. On Linux (lmb_info has `linux`) also
// lmb_set_game_dir and start_lmb_setup. Jobs use the job panel
// (source.js) through startExtraJob (mods.js). app.js calls renderLmb() from renderRunState()
// (nav.js when a page is shown), lmbRefresh() after a game run and lmbLanguage() after a language
// switch.
//
// It also owns the choice of the engine: the tiles on the Engine page and the switch beside PLAY
// (shown once larp-more-better is installed or selected) are the same one, kept in launcher.json
// (get_state `engine`, set_engine). With larp-more-better selected PLAY is lmb_open {play:true}, the
// pages hide what is larp's (style.css, body.engine-lmb), Settings shows lmbsettings.js, Mods and
// Backup lmbpages.js, and Controls has its keys (controls.js) and controller options.
// Until the Engine page is shown, lmb_info is asked with `local`: no release list.

const LMB = {
  info: null, // lmb_info
  dirError: null, // why the typed folder was refused; the text stays in the field
  gameError: null, // the same for the game folder (Linux)
  setting: null, // lmb_set_dir or lmb_set_game_dir in flight
  seq: 0, // the newest lmb_info call
  loading: false, // that call is in flight
  askedAt: 0, // when it was made; 0: never
  failed: false, // it could not read the release list, or failed
  storing: 0, // folder calls not yet answered
  opening: false, // their window was just started
  backingUp: false,
  picking: 0, // set_engine calls not yet answered
  picks: 0, // all of them; get_state's answer to an older question does not count (app.js)
  picked: null, // the version clicked in the release list; null: the one offered (lmbRelease)
  listed: "", // what the release list was made from: the focus in it stays
};
const LMB_OPEN_GAP = 3000; // ms in which a second click starts no second window
const LMB_RETRY_GAP = 60000; // ms between two tries after an error (GitHub's rate limit)

async function loadLmb(refresh) {
  const seq = ++LMB.seq;
  LMB.loading = true;
  LMB.askedAt = Date.now();
  // once the card was shown, the release list stays part of the answer
  LMB.full = LMB.full || nav.page === "source";
  try {
    const info = await invoke("lmb_info", { refresh: !!refresh, local: !LMB.full });
    if (seq !== LMB.seq) return;
    LMB.info = info;
    LMB.failed = !!info.error;
  } catch (e) {
    if (seq !== LMB.seq) return;
    LMB.failed = true;
    toast(errText(e), true);
  }
  LMB.loading = false;
  renderRunState(); // PLAY depends on it too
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
  // the first look once the system is known; again when the card is first shown
  if (app.os && (!LMB.askedAt || (nav.page === "source" && !LMB.full))) loadLmb(false);
  renderEngine();
  if (!info) return;
  // a refused folder: the buttons would still act on the stored one, so they wait
  const has = !!info.installed && !LMB.dirError;
  const blocked = !!runBlock();
  const dir = $("lmb-dir");
  if (document.activeElement !== dir && !LMB.dirError && !LMB.storing) dir.value = info.dir;
  dir.disabled = blocked;
  $("lmb-pick").disabled = blocked;
  if (has && info.built) setI18n($("lmb-version"), "lmb.version_built", { tag: info.installed, branch: info.built.branch });
  else if (has) setI18n($("lmb-version"), "lmb.version", { tag: info.installed });
  else setRaw($("lmb-version"), "");
  const error = LMB.dirError || info.error || "";
  setRaw($("lmb-error"), error);
  $("lmb-error").classList.toggle("hidden", !error);
  const install = $("lmb-install");
  const release = lmbRelease();
  const there = has && !!release && release.version === info.installed;
  const behind = info.update || info.kept; // there is a newer one
  let text = "lmb.install";
  if (there) text = behind ? "src.reason_installed" : "lmb.current";
  else if (has) text = behind && release && release.version === info.latest ? "lmb.update" : "lmb.back";
  setI18n(install, text, { tag: release ? release.version : "" });
  // installed, but the release list is unreadable: nothing is known to be up to date
  install.classList.toggle("hidden", (has && !release) || lmbBranchMode());
  install.disabled = blocked || !!LMB.dirError || !release || there;
  renderLmbReleases(release, blocked);
  const linux = info.linux;
  // Linux plays only after the setup step, and through umu-run
  const playable = !linux || (linux.set_up && !linux.missing.includes("umu-run"));
  $("lmb-play").classList.toggle("hidden", !has || !info.ready || !playable);
  for (const id of ["lmb-settings", "lmb-backup", "lmb-folder"]) $(id).classList.toggle("hidden", !has);
  for (const id of ["lmb-play", "lmb-settings"]) $(id).disabled = blocked || LMB.opening;
  $("lmb-backup").disabled = blocked || LMB.backingUp;
  renderLmbLinux(linux, has, blocked);
  renderLmbBuild(blocked); // lmbbuild.js
}

// The release Install takes: the one clicked, else the update, else the installed one, else the
// newest (a build of the user's own is not in the list and can always go back to a release).
function lmbRelease() {
  const { releases, update, installed, latest } = LMB.info;
  const find = (version) => releases.find((r) => r.version === version);
  return (LMB.picked && find(LMB.picked)) || (!update && installed && find(installed)) || find(latest) || releases[0] || null;
}

function renderLmbReleases(release, blocked) {
  const { info } = LMB;
  $("lmb-show-test").checked = info.source.show_test;
  $("lmb-show-test").disabled = blocked;
  const list = $("lmb-rel-list");
  const made = JSON.stringify([info.releases, info.installed, release && release.version, currentLang]);
  if (made !== LMB.listed) {
    LMB.listed = made;
    const had = list.contains(document.activeElement) ? document.activeElement.dataset.tag : null;
    const row = (r) => ({ ...r, tag: r.version, installed: r.version === info.installed, package: "full", size_full: r.size });
    const pick = (version) => {
      LMB.picked = version;
      renderLmb();
    };
    list.replaceChildren(...info.releases.map((r) => releaseButton(row(r), release && release.version, pick)));
    const again = had && [...list.children].find((b) => b.dataset.tag === had);
    if (again) again.focus();
  }
  const status = $("lmb-rel-status");
  const none = !info.releases.length && !info.error; // the error has its own line
  status.classList.toggle("hidden", !none);
  if (none) setI18n(status, LMB.loading ? "src.releases_loading" : "src.releases_none");
  $("lmb-kept").classList.toggle("hidden", !info.kept);
  if (info.kept) setI18n($("lmb-kept"), "lmb.kept", { tag: info.latest });
  $("lmb-first").classList.toggle("hidden", !info.first);
  if (info.first) setI18n($("lmb-first"), "lmb.first", { tag: info.first });
}

async function lmbInstall() {
  if (runBlock()) return toast(t(runBlock()[0]), true);
  if (dialogOpen()) return;
  await LMB.setting; // a folder just typed
  const release = lmbRelease();
  if (LMB.dirError || !release) return;
  if (release.older) {
    const texts = { from: LMB.info.installed, tag: release.version };
    if (!(await confirmDialog("lmb.older_title", "lmb.older_text", "src.install", texts))) return;
    if (runBlock()) return toast(t(runBlock()[0]), true);
  }
  const { version } = release;
  startExtraJob("start_lmb_install", { dir: $("lmb-dir").value, version }, ["job.mod_install", { name: "larp-more-better", tag: version }]);
}

// The extra step of Linux: the game folder, the missing programs and "Set up".
function renderLmbLinux(linux, has, blocked) {
  $("lmb-linux").classList.toggle("hidden", !linux);
  $("lmb-setup").classList.toggle("hidden", !linux);
  if (!linux) return;
  const dir = $("lmb-game-dir");
  if (document.activeElement !== dir && !LMB.gameError && !LMB.storing) dir.value = linux.game_dir;
  dir.disabled = blocked;
  $("lmb-game-pick").disabled = blocked;
  setRaw($("lmb-game-error"), LMB.gameError || "");
  $("lmb-game-error").classList.toggle("hidden", !LMB.gameError);
  const missing = $("lmb-missing");
  if (linux.missing.length) setI18n(missing, "lmb.missing", { programs: linux.missing.join(", ") });
  else setRaw(missing, "");
  missing.classList.toggle("hidden", !linux.missing.length);
  const tools = !["git", "cargo", "cc"].some((p) => linux.missing.includes(p));
  $("lmb-setup").disabled = blocked || !has || !linux.game_dir || !!LMB.gameError || !tools;
}

// Stores a typed folder and reads the state again; a refusal is kept in LMB[errorKey].
function lmbStore(command, field, errorKey) {
  LMB.storing++;
  const run = async () => {
    try {
      await invoke(command, { dir: $(field).value });
      LMB[errorKey] = null;
    } catch (e) {
      LMB[errorKey] = errText(e);
      LMB.storing--;
      renderRunState();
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

// lmb's setup can move an install to the typed folder.
// Unsaved edits of the Settings page are for the lmb.toml of the folder shown so far.
function lmbSetDir() {
  if ((lsetDirty() || ctlDirty()) && $("lmb-dir").value !== LMB.info.dir) {
    $("lmb-dir").value = LMB.info.dir;
    LMB.dirError = null;
    renderRunState();
    return toast(t("engine.unsaved"), true);
  }
  return lmbStore("lmb_set_dir", "lmb-dir", "dirError");
}
const lmbSetGameDir = () => lmbStore("lmb_set_game_dir", "lmb-game-dir", "gameError");

async function lmbPick(field, title, store) {
  let picked;
  try {
    picked = await invoke("plugin:dialog|open", {
      options: { directory: true, title: t(title), defaultPath: $(field).value || undefined },
    });
  } catch (e) {
    console.error(e);
    $(field).focus(); // the path can be typed instead
    return;
  }
  if (typeof picked !== "string" || !picked) return;
  $(field).value = picked;
  await store();
}

// Builds what Linux needs besides the release (a job; it takes long).
async function lmbSetup() {
  if (runBlock()) return toast(t(runBlock()[0]), true);
  await LMB.setting;
  if (LMB.dirError || LMB.gameError || runBlock()) return;
  startExtraJob("start_lmb_setup", {}, ["job.lmb_setup"]);
}

// Backend texts (the errors) come in the new language only when asked again.
function lmbLanguage() {
  if (!LMB.info) return;
  if (LSET.data && LSET.data.error) LSET.loadedFor = "";
  if (ctlLmb() && ctl.error) ctlSync(true);
  if (LMB.dirError) lmbSetDir();
  if (LMB.gameError) lmbSetGameDir();
  if (!LMB.dirError && !LMB.gameError) loadLmb(false);
}

// A button of the installed card: a folder just typed is stored first.
// Returns whether it worked.
async function lmbAct(action) {
  await LMB.setting;
  if (LMB.dirError) return false;
  try {
    await action();
    return true;
  } catch (e) {
    toast(errText(e), true);
    return false;
  }
}

async function lmbOpen(play) {
  if (LMB.opening) return;
  await LMB.setting; // the saves are those of the folder just typed
  if (!LMB.dirError && !(await shareBefore())) {
    app.startingUntil = 0;
    return renderRunState();
  }
  LMB.opening = true;
  renderRunState();
  const ok = await lmbAct(() => invoke("lmb_open", { play }));
  if (ok) lmbCrashOver();
  else app.startingUntil = 0; // PLAY does not stay at "starting"
  setTimeout(() => {
    LMB.opening = false;
    renderRunState();
  }, LMB_OPEN_GAP);
}

/* ---------- the engine ---------- */

// "larp" or "lmb". larp's running preparation keeps its page.
const engine = () => (app.engine === "lmb" && !PREP.active ? "lmb" : "larp");

// Why PLAY cannot start larp-more-better: a key or "".
function lmbPlayBlock() {
  if (LMB.dirError) return "engine.dir_error";
  if (!LMB.info) return LMB.failed ? "engine.not_installed" : "engine.checking";
  if (!LMB.info.installed) return "engine.not_installed";
  const { linux, ready } = LMB.info;
  if (linux && linux.missing.includes("umu-run")) return "engine.need_umu";
  if (linux && !linux.set_up) return "engine.need_setup";
  if (!ready) return linux ? "engine.need_setup" : "engine.need_own_setup";
  return "";
}

const engineButtons = () => document.querySelectorAll("#engine-seg button, #engine-tiles button");

function renderEngine() {
  const chosen = engine();
  const lmb = chosen === "lmb";
  const info = LMB.info;
  const installed = info && info.installed;
  $("engine-seg").classList.toggle("hidden", !installed && !lmb);
  const locked = !!runBlock() || PREP.active || LMB.opening;
  for (const b of engineButtons()) {
    setRadio(b, b.dataset.engine === chosen);
    b.disabled = locked;
  }
  const source = srcInfo();
  if (source && !["", DEFAULT_REPO].includes(source.repo)) setI18n($("engine-larp-name"), "engine.fork");
  else setRaw($("engine-larp-name"), "larp (larp City)");
  setRaw($("engine-larp-repo"), source ? repoShort(source.repo) : "");
  if (app.installed) setRaw($("engine-larp-version"), $("build").textContent);
  else setI18n($("engine-larp-version"), "engine.none");
  setRaw($("engine-larp-dir"), $("dir-view").title);
  if (installed) setRaw($("engine-lmb-version"), installed);
  else if (info) setI18n($("engine-lmb-version"), "engine.none");
  setRaw($("engine-lmb-dir"), info ? info.dir : "");
  document.body.classList.toggle("engine-lmb", lmb);
  // what belongs to larp is hidden on the Start page only
  document.body.classList.toggle("lmb-start", lmb && nav.page === "start");
  $("engine-panel").classList.toggle("hidden", !lmb);
  ctlSync();
  renderShare(); // share.js
  $("engine-settings").disabled = $("lmods-window").disabled = $("lset-open").disabled = locked || !installed || !!LMB.dirError;
  if (!lmb) return;
  if (installed) setI18n($("engine-version"), "lmb.version", { tag: installed });
  else setRaw($("engine-version"), "");
  $("engine-linux").classList.toggle("hidden", !(info && info.linux));
  lsetSync();
  lpagesSync();
}

// Unsaved edits belong to the engine they were made for, so they are settled first.
async function pickEngine(chosen) {
  if (chosen === app.engine || runBlock() || PREP.active) return;
  if (app.saving || changedIds().length || ctlDirty() || lsetDirty()) return toast(t("engine.unsaved"), true);
  const before = app.engine;
  LMB.picking++;
  LMB.picks++;
  app.engine = chosen;
  renderRunState();
  try {
    await invoke("set_engine", { engine: chosen });
  } catch (e) {
    app.engine = before;
    toast(errText(e), true);
  }
  LMB.picking--;
  renderRunState();
  // larp's own steps of loading were left out meanwhile (main.rs migrate)
  if (app.engine === "larp" && !changedIds().length) loadSettings();
}

// PLAY, whichever engine is selected. app.js's play() is larp's.
function playChosen() {
  if (engine() !== "lmb") return play();
  if ($("play").disabled) return;
  app.startingUntil = Date.now() + 15000;
  setTimeout(() => renderRunState(), 15100);
  setTimeout(refreshState, 1500);
  lmbOpen(true);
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
  engineButtons().forEach((b) => b.addEventListener("click", () => pickEngine(b.dataset.engine)));
  segmentedKeys($("engine-seg"));
  segmentedKeys($("engine-tiles"));
  $("engine-settings").addEventListener("click", () => lmbOpen(false));
  $("engine-manage").addEventListener("click", () => showPage("source", { focus: $("lmb-heading") }));
  $("lmb-play").addEventListener("click", () => lmbOpen(true));
  $("lmb-settings").addEventListener("click", () => lmbOpen(false));
  $("lmb-folder").addEventListener("click", () => lmbAct(() => invoke("lmb_open_folder")));
  $("lmb-backup").addEventListener("click", lmbBackup);
  $("lmb-dir").addEventListener("change", lmbSetDir);
  $("lmb-pick").addEventListener("click", () => lmbPick("lmb-dir", "lmb.pick_title", lmbSetDir));
  $("lmb-game-dir").addEventListener("change", lmbSetGameDir);
  $("lmb-game-pick").addEventListener("click", () => lmbPick("lmb-game-dir", "lmb.game_pick_title", lmbSetGameDir));
  $("lmb-setup").addEventListener("click", lmbSetup);
  $("lmb-install").addEventListener("click", lmbInstall);
  segmentedKeys($("lmb-rel-list"));
  $("lmb-show-test").addEventListener("change", (e) => lmbSaveSource({ showTest: e.target.checked }));
  window.__TAURI__.event.listen("lmb-failed", (e) => {
    app.startingUntil = 0;
    renderRunState();
    lmbFailed(e.payload);
  });
  window.__TAURI__.event.listen("job-done", () => {
    LMB.picked = null;
    if (LMB.askedAt) loadLmb(false);
  });
  window.addEventListener("focus", lmbRefresh);
}

// after app.js, which defines `invoke`
document.addEventListener("DOMContentLoaded", () => setTimeout(initLmb));
