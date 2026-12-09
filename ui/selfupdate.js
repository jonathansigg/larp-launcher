"use strict";

// The launcher's own update and the sidebar foot's "Nach Updates suchen" (main.rs
// check_launcher_update / install_launcher_update). The button checks everything at once: larp
// (the banner's check, source.js), the launcher, and the installed mods (mods.js defines
// window.larpCheckModUpdates). At start only the launcher check runs, once, without a timer.

const SELF = {
  offer: null, // { version, tag, release_url } of a newer launcher, or null
  checking: null, // the running check's promise
  all: false, // the button's whole check runs
  updating: false,
  notesTag: "", // the release the open confirm dialog links to
};

function renderSelfUpdate() {
  const box = $("launcher-update");
  box.classList.toggle("hidden", !SELF.offer);
  if (SELF.offer) setI18n($("launcher-update-text"), "selfupdate.available", { tag: SELF.offer.tag });
  $("launcher-update-btn").disabled = SELF.updating;
  $("side-check").disabled = SELF.all || SELF.updating;
}

function setCheckStatus(key, params) {
  const el = $("side-check-status");
  el.removeAttribute("title");
  if (key) setI18n(el, key, params);
  else setRaw(el, "");
}

// The launcher check. manual: from the button, which also says that nothing is new or why no
// update is offered (the backend's translated reason); at start a failure stays silent.
async function launcherCheck(manual) {
  // a check already runs (the one at start): wait for it, then a button click checks afresh
  if (SELF.checking) {
    await SELF.checking.catch(() => {});
    if (!manual) return;
  }
  const run = launcherCheckNow(manual);
  SELF.checking = run;
  try {
    await run;
  } finally {
    if (SELF.checking === run) SELF.checking = null;
  }
}

async function launcherCheckNow(manual) {
  try {
    const r = await invoke("check_launcher_update", { refresh: manual });
    SELF.offer = r.offer || null;
    if (SELF.offer) setCheckStatus(null);
    else if (r.note && manual) setRaw($("side-check-status"), r.note);
    else if (manual) setCheckStatus("selfupdate.current");
    else setCheckStatus(null);
  } catch (e) {
    // a known offer stays when the network fails
    if (manual) setCheckStatus("selfupdate.check_failed", { e: errText(e) });
  } finally {
    renderSelfUpdate();
  }
}

async function checkEverything() {
  if (SELF.all || SELF.updating) return;
  SELF.all = true;
  setI18n($("side-check"), "selfupdate.checking");
  setCheckStatus(null);
  renderSelfUpdate();
  try {
    // each part on its own: one failing check must not stop the others
    await Promise.resolve(checkUpdates()).catch(() => {});
    await launcherCheck(true);
    if (typeof window.larpCheckModUpdates === "function") await window.larpCheckModUpdates();
  } catch (e) {
    toast(errText(e), true);
  } finally {
    SELF.all = false;
    setI18n($("side-check"), "selfupdate.check");
    renderSelfUpdate();
  }
}

async function applySelfUpdate() {
  const offer = SELF.offer;
  if (!offer || SELF.updating || SRC.confirm) return;
  SELF.notesTag = offer.tag;
  $("src-confirm-link").classList.remove("hidden");
  const ok = await confirmDialog("selfupdate.confirm_title", "selfupdate.confirm_text", "selfupdate.confirm_ok", { tag: offer.tag });
  $("src-confirm-link").classList.add("hidden");
  if (!ok) return;
  SELF.updating = true;
  setI18n($("launcher-update-btn"), "selfupdate.downloading", { pct: 0 });
  renderSelfUpdate();
  let started = false;
  try {
    const r = await invoke("install_launcher_update", { tag: offer.tag });
    if (r === "started") started = true; // this window closes now
    else toast(t("selfupdate.page_opened"));
  } catch (e) {
    toast(errText(e), true);
  } finally {
    if (!started) {
      SELF.updating = false;
      setI18n($("launcher-update-btn"), "selfupdate.apply");
      renderSelfUpdate();
    }
  }
}

// Wired by init() in app.js (the shared helpers are defined there).
function initSelfUpdate() {
  $("side-check").addEventListener("click", checkEverything);
  $("launcher-update-btn").addEventListener("click", applySelfUpdate);
  $("src-confirm-link").addEventListener("click", () => {
    if (SELF.notesTag) invoke("open_launcher_release", { tag: SELF.notesTag }).catch((e) => toast(errText(e), true));
  });
  tauri.event.listen("selfupdate-progress", (e) => {
    const { done, total } = e.payload;
    const pct = total ? Math.min(100, Math.floor((done / total) * 100)) : 0;
    if (SELF.updating) setI18n($("launcher-update-btn"), "selfupdate.downloading", { pct });
  });
}
