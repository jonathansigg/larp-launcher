"use strict";

// Shader preparation on the Start page (src/prepare.rs: prepare_start, prepare_status,
// prepare_cancel, events prepare-done and prepare-stop-failed): PLAY's menu ("play now", "prepare and play", "only
// prepare"), the card with percent, time left and Stop, and the row of dots that says what is
// ready (game folder, runtimes, shaders, recommended settings). Uses play() and the run state of
// app.js, which calls initPrepare() and renderPrepare().

const PREP = {
  active: false, // a preparation started here runs
  stopping: false,
  state: null, // prepare_status()
  timer: 0,
  recCount: null, // how many recommended settings are not set
};

async function prepPoll() {
  clearTimeout(PREP.timer);
  try {
    PREP.state = await invoke("prepare_status");
    PREP.active = !!PREP.state.progress;
  } catch (e) {
    console.error(e);
  }
  renderPrepare();
  if (PREP.active) PREP.timer = setTimeout(prepPoll, 1000);
}

// What the dots show besides the settings; after loading, a run, a job and an edit.
async function prepRefresh() {
  if (!app.installed) return;
  try {
    PREP.recCount = app.loaded ? (await invoke("preview_recommendations")).length : null;
  } catch {
    PREP.recCount = null;
  }
  if (!PREP.active) prepPoll();
}

async function prepStart(playAfter) {
  if (!(await shareBefore())) return; // share.js
  const noSafe = noSafeStart();
  app.startingUntil = Date.now() + 15000;
  PREP.active = true;
  PREP.stopping = false;
  PREP.state = null;
  $("prep-after").checked = playAfter;
  renderRunState();
  $("prep-heading").focus({ preventScroll: true });
  $("prep").scrollIntoView({ block: "nearest" });
  try {
    await invoke("prepare_start", { noMods: $("no-mods").checked, noSafe });
    setTimeout(refreshState, 1500);
    prepPoll();
  } catch (e) {
    PREP.active = false;
    app.startingUntil = 0;
    renderRunState();
    toast(errText(e), true);
  }
}

async function prepCancel() {
  if (PREP.stopping) return;
  PREP.stopping = true;
  renderPrepare();
  try {
    if (!(await invoke("prepare_cancel"))) PREP.stopping = false;
  } catch (e) {
    PREP.stopping = false;
    toast(errText(e), true);
  }
  renderPrepare();
}

// prepare-done { ok, stopped, stuck }: larp has ended. A failure shows as for PLAY (play-failed).
async function prepDone(p) {
  clearTimeout(PREP.timer);
  const playAfter = p.ok && $("prep-after").checked;
  PREP.active = false;
  PREP.stopping = false;
  app.startingUntil = 0;
  await refreshState();
  await prepPoll();
  if (playAfter && !app.running && !playBlock()) {
    play();
    return;
  }
  if (p.stuck) toast(t("prep.stuck"), true);
  else if (p.ok) toast(t("prep.done"));
  else if (p.stopped) toast(t("prep.stopped"));
}

function prepTime(s) {
  const m = Math.floor(s / 60);
  return `${String(m).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

function prepDot(text, level, page) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = `ready ${level}`;
  b.dataset.page = page;
  setRaw(b, text);
  return b;
}

function renderReadyRow() {
  const row = $("ready-row");
  const focused = row.contains(document.activeElement) ? [...row.children].indexOf(document.activeElement) : -1;
  const dots = [];
  if (sys.game) dots.push(prepDot(t(sys.game.ok ? "ready.game" : "ready.game_missing"), sys.game.ok ? "ok" : "warn", "start"));
  if (RT.info) {
    const bad = RT.info.runtimes.some((r) => r.included && r.state === "missing");
    dots.push(prepDot(t(bad ? "ready.runtimes_missing" : "ready.runtimes"), bad ? "warn" : "ok", "system"));
  }
  if (PREP.active) dots.push(prepDot(t("ready.shaders_running"), "warn", "start"));
  else if (PREP.state) dots.push(prepDot(t(PREP.state.ready ? "ready.shaders" : "ready.shaders_open"), PREP.state.ready ? "ok" : "", "start"));
  if (PREP.recCount != null) dots.push(prepDot(t("ready.recommended", { n: PREP.recCount }), PREP.recCount ? "" : "ok", "settings"));
  const key = dots.map((d) => d.className + d.textContent).join("|");
  if (row.dataset.key === key) return;
  row.dataset.key = key;
  row.replaceChildren(...dots);
  if (focused >= 0 && dots[focused]) dots[focused].focus({ preventScroll: true });
}

function renderPrepare() {
  renderReadyRow();
  $("play-more").disabled = $("play").disabled;
  if ($("play").disabled) prepMenu(false);
  $("prep").classList.toggle("hidden", !PREP.active);
  if (!PREP.active) return;
  setI18n($("play-label"), "prep.button_busy");
  const p = (PREP.state && PREP.state.progress) || { phase: "starting", percent: 0, eta_s: null, can_cancel: false };
  const key = PREP.stopping ? "prep.stopping" : `prep.phase_${p.phase}`;
  setI18n($("prep-phase"), key, p.phase === "making" ? { done: fmtCount(p.done), total: fmtCount(p.total) } : undefined);
  setRaw($("prep-percent"), p.phase === "starting" ? "…" : `${p.percent}%`);
  if (p.eta_s != null) setI18n($("prep-eta"), "prep.eta", { time: prepTime(p.eta_s) });
  else if (PREP.state) setI18n($("prep-eta"), "prep.elapsed", { time: prepTime(PREP.state.elapsed_s) });
  else setRaw($("prep-eta"), "");
  setI18n($("prep-note"), PREP.state && PREP.state.hidden ? "prep.note_hidden" : "prep.note");
  $("prep-fill").style.width = `${p.percent}%`;
  $("prep-bar").setAttribute("aria-valuenow", String(p.percent));
  const cancel = $("prep-cancel");
  cancel.disabled = PREP.stopping || !p.can_cancel;
  cancel.title = p.can_cancel ? "" : t("prep.cancel_wait");
}

const fmtCount = (n) => new Intl.NumberFormat(document.documentElement.lang).format(n);

function prepMenu(open) {
  $("play-menu").classList.toggle("hidden", !open);
  $("play-more").setAttribute("aria-expanded", String(open));
}

function initPrepare() {
  const menu = $("play-menu");
  $("play-more").addEventListener("click", () => {
    const open = menu.classList.contains("hidden");
    prepMenu(open);
    if (open) menu.querySelector("button").focus();
  });
  document.addEventListener("click", (e) => {
    if (!e.target.closest(".play-row")) prepMenu(false);
  });
  menu.addEventListener("keydown", (e) => {
    const items = [...menu.querySelectorAll("button")];
    const i = items.indexOf(document.activeElement);
    if (e.key === "Escape") {
      prepMenu(false);
      $("play-more").focus();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(i + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length].focus();
    }
  });
  menu.addEventListener("click", (e) => {
    const b = e.target.closest("[data-play]");
    if (!b) return;
    prepMenu(false);
    if ($("play").disabled) return;
    if (b.dataset.play === "now") play();
    else prepStart(b.dataset.play === "prepare-play");
  });
  $("prep-cancel").addEventListener("click", prepCancel);
  $("ready-row").addEventListener("click", (e) => {
    const b = e.target.closest("[data-page]");
    if (b) showPage(b.dataset.page, { focus: true });
  });
  window.__TAURI__.event.listen("prepare-done", (e) => prepDone(e.payload || {}));
  // larp hung at the end of a preparation and could not be ended
  window.__TAURI__.event.listen("prepare-stop-failed", (e) => toast(errText(e.payload), true));
  prepPoll();
}
