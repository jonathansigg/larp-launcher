"use strict";

const tauri = window.__TAURI__;
const invoke = (cmd, args) => tauri.core.invoke(cmd, args);
const $ = (id) => document.getElementById(id);

// Display text for raw values; the stored value stays the raw one.
const VALUE_TEXT = {
  default: "Standard",
  off: "aus",
  on: "an",
  borderless: "Randlos",
  windowed: "Fenster",
  centered: "Mitte",
  "screen edges": "Bildschirmrand",
};

const QUICK_GAME = [
  ["upscaler", "Upscaler"],
  ["upscaler_mode", "Upscaler-Modus"],
  ["frame_generation", "Frame Generation"],
  ["reflex", "Reflex"],
];
const QUICK_SECTION = "picture";
const HDR_ONLY = ["hdr_max_nits", "hdr_paper_white"];
const SECTION_TEXT = { picture: "Bild", untested: "Ungetestet", "": "Allgemein" };
const NUM = "__num";
const RUNNING_TEXT = "Spiel läuft – erst beenden";

const app = {
  running: false,
  updating: false,
  series: "x",
  larpDir: "",
  startingUntil: 0,
  options: [],
  game: [],
  orig: new Map(), // id -> value as loaded
  cur: new Map(), // id -> value as edited
  bad: new Set(), // ids with an invalid entry
  fields: new Map(), // id -> field element
  settings: new Map(), // id -> setting as loaded
  saving: false,
};

const optId = (key) => `o||${key}`;
const gameId = (s) => `g|${s.section}|${s.key}`;

/* ---------- toast ---------- */

let toastTimer = 0;
function toast(text, isErr = false) {
  const t = $("toast");
  t.textContent = text;
  t.classList.toggle("err", isErr);
  t.classList.add("show");
  clearTimeout(toastTimer);
  const ms = isErr ? (text.length > 120 ? 12000 : 6000) : 2600;
  toastTimer = setTimeout(() => t.classList.remove("show"), ms);
}

const errText = (e) => (typeof e === "string" ? e : (e && e.message) || String(e));

/* ---------- state poll ---------- */

let polling = false;
async function refreshState() {
  if (polling) return;
  polling = true;
  try {
    const st = await invoke("get_state");
    const ended = app.running && !st.running;
    app.running = st.running;
    app.updating = st.updating;
    app.larpDir = st.larp_dir;
    if (st.running) app.startingUntil = 0;
    $("build").textContent = st.build;
    $("build").title = st.build;
    if (!$("dir-view").classList.contains("hidden")) $("dir-view").textContent = st.larp_dir;
    $("dir-view").title = st.larp_dir;
    if (!seriesTouched) setSeries(st.series, false);
    renderRunState();
    // the F10 menu writes settings.ini during a session: reload it unless edits are pending
    if (ended && changedIds().length === 0 && !app.saving) loadSettings();
  } catch (e) {
    console.error(e);
  } finally {
    polling = false;
  }
}

function renderRunState() {
  const starting = Date.now() < app.startingUntil;
  const play = $("play");
  play.disabled = app.running || app.updating || starting;
  play.textContent = app.running ? "Läuft …" : starting ? "Startet …" : "SPIELEN";
  const rs = $("run-status");
  rs.classList.toggle("running", app.running);
  rs.textContent = app.running
    ? "Spiel läuft"
    : app.updating
      ? "Update läuft …"
      : starting
        ? "Spiel wird gestartet …"
        : "";
  $("update-btn").disabled = app.running || app.updating || starting;
  updateSaveState();
}

/* ---------- series ---------- */

let seriesTouched = false;
function setSeries(s, store) {
  app.series = s === "s" ? "s" : "x";
  document.querySelectorAll(".segmented button").forEach((b) => {
    const on = b.dataset.series === app.series;
    b.classList.toggle("active", on);
    b.setAttribute("aria-checked", String(on));
  });
  if (store) {
    seriesTouched = true;
    invoke("set_series", { s: app.series })
      .catch((e) => toast(errText(e), true))
      .finally(() => (seriesTouched = false));
  }
}

async function play() {
  app.startingUntil = Date.now() + 15000;
  renderRunState();
  try {
    await invoke("play", { series: app.series });
    setTimeout(refreshState, 1500);
    setTimeout(() => renderRunState(), 15100);
  } catch (e) {
    app.startingUntil = 0;
    renderRunState();
    toast(errText(e), true);
  }
}

// launch.ps1 exited non-zero: a failed start (its stderr) or the game's own exit code.
function playFailed(msg) {
  app.startingUntil = 0;
  renderRunState();
  toast(String(msg || "Start fehlgeschlagen"), true);
  refreshState();
}

/* ---------- updates ---------- */

function setBanner(kind, text) {
  $("banner-dot").className = `dot ${kind}`;
  $("banner-text").textContent = text;
}

let checking = false;
async function checkUpdates() {
  if (checking) return;
  checking = true;
  setBanner("busy", "Suche nach Updates …");
  $("banner-toggle").classList.add("hidden");
  $("update-btn").classList.add("hidden");
  $("commits").classList.add("hidden");
  try {
    const commits = await invoke("check_updates");
    const list = $("commits");
    list.replaceChildren();
    if (commits.length === 0) {
      setBanner("ok", "Aktuell");
    } else {
      setBanner(
        "new",
        commits.length === 1 ? "1 neue Änderung" : `${commits.length} neue Änderungen`,
      );
      for (const line of commits) {
        const i = line.indexOf(" ");
        const li = document.createElement("li");
        const code = document.createElement("code");
        code.textContent = i > 0 ? line.slice(0, i) : line;
        const span = document.createElement("span");
        span.textContent = i > 0 ? line.slice(i + 1) : "";
        li.append(code, span);
        list.append(li);
      }
      $("banner-toggle").textContent = "Details";
      $("banner-toggle").classList.remove("hidden");
      $("update-btn").classList.remove("hidden");
    }
  } catch (e) {
    setBanner("err", `Update-Check nicht möglich: ${errText(e)}`);
  } finally {
    checking = false;
    renderRunState();
  }
}

function toggleCommits() {
  const list = $("commits");
  const open = list.classList.toggle("hidden") === false;
  $("banner-toggle").textContent = open ? "Ausblenden" : "Details";
}

const MAX_LOG_LINES = 4000;
let logLines = 0;
function appendLog(line) {
  const log = $("log");
  log.append(document.createTextNode(line + "\n"));
  logLines++;
  if (logLines > MAX_LOG_LINES && log.firstChild) {
    log.removeChild(log.firstChild);
    logLines--;
  }
  log.scrollTop = log.scrollHeight;
}

const UPDATING_TEXT = "Update läuft – bitte warten";

async function startUpdate() {
  // kept to put back if an update is already running (its log stays as it was)
  const before = {
    nodes: [...$("log").childNodes],
    lines: logLines,
    head: $("log-head").className,
    status: $("log-status").textContent,
    closeHidden: $("log-close").classList.contains("hidden"),
    wrapHidden: $("log-wrap").classList.contains("hidden"),
  };
  $("log").replaceChildren();
  logLines = 0;
  $("log-head").className = "log-head";
  $("log-status").textContent = "Update läuft …";
  $("log-close").classList.add("hidden");
  $("log-wrap").classList.remove("hidden");
  app.updating = true;
  renderRunState();
  try {
    await invoke("start_update");
  } catch (e) {
    if (errText(e) === UPDATING_TEXT) {
      $("log").replaceChildren(...before.nodes);
      logLines = before.lines;
      $("log-head").className = before.head;
      $("log-status").textContent = before.status;
      $("log-close").classList.toggle("hidden", before.closeHidden);
      $("log-wrap").classList.toggle("hidden", before.wrapHidden);
      toast(UPDATING_TEXT, true);
      refreshState();
      return;
    }
    app.updating = false;
    renderRunState();
    $("log-head").className = "log-head err";
    $("log-status").textContent = errText(e);
    $("log-close").classList.remove("hidden");
  }
}

function updateDone(p) {
  app.updating = false;
  $("log-close").classList.remove("hidden");
  if (p.ok) {
    $("log-head").className = "log-head ok";
    $("log-status").textContent = "Fertig – larp ist aktuell";
    toast("Fertig – larp ist aktuell");
    refreshState();
    checkUpdates();
  } else {
    $("log-head").className = "log-head err";
    $("log-status").textContent = "Update fehlgeschlagen – alter Stand bleibt";
    if (p.msg) appendLog(p.msg);
    toast("Update fehlgeschlagen – alter Stand bleibt", true);
    refreshState();
  }
  renderRunState();
}

/* ---------- settings ---------- */

const valueText = (v) => VALUE_TEXT[v] || v;

function option(value, text) {
  const o = document.createElement("option");
  o.value = value;
  o.textContent = text;
  return o;
}

// A control for one setting. Range is checked before choices: a ranged key has its
// words (as "default") in choices plus a number range.
function makeControl(s, id) {
  const ctl = document.createElement("div");
  ctl.className = "ctl";
  const set = (v, valid = true) => {
    app.cur.set(id, v);
    if (valid) app.bad.delete(id);
    else app.bad.add(id);
    markChanged(id);
  };

  if (s.range) {
    const [min, max] = s.range;
    const sel = document.createElement("select");
    for (const c of s.choices) sel.append(option(c, valueText(c)));
    sel.append(option(NUM, `Wert (${min}–${max})`));
    const num = document.createElement("input");
    num.type = "number";
    num.min = String(min);
    num.max = String(max);
    num.step = "1";
    num.placeholder = `${min}–${max}`;
    const isWord = s.choices.includes(s.value);
    sel.value = isWord ? s.value : NUM;
    num.value = isWord ? "" : s.value;
    num.classList.toggle("hidden", isWord);
    const checkNum = () => {
      const v = num.value.trim();
      const n = Number(v);
      // whole numbers without leading zeros, as larp's integer choices are written
      const ok = /^(0|-?[1-9]\d*)$/.test(v) && n >= min && n <= max;
      num.classList.toggle("bad", !ok);
      set(v, ok);
    };
    sel.addEventListener("change", () => {
      if (sel.value === NUM) {
        num.classList.remove("hidden");
        checkNum();
        num.focus();
      } else {
        num.classList.add("hidden");
        num.classList.remove("bad");
        set(sel.value);
      }
    });
    num.addEventListener("input", checkNum);
    ctl.append(sel, num);
  } else if (s.choices.length) {
    const sel = document.createElement("select");
    for (const c of s.choices) sel.append(option(c, valueText(c)));
    if (!s.choices.includes(s.value)) sel.append(option(s.value, `${s.value} (ungültig)`));
    sel.value = s.value;
    sel.addEventListener("change", () => set(sel.value));
    ctl.append(sel);
  } else {
    const inp = document.createElement("input");
    inp.type = "text";
    inp.value = s.value;
    inp.spellcheck = false;
    inp.addEventListener("input", () => {
      const ok = inp.value.trim() !== "" && !/[\r\n]/.test(inp.value);
      inp.classList.toggle("bad", !ok);
      set(inp.value.trim(), ok);
    });
    ctl.append(inp);
  }
  return ctl;
}

function makeField(s, id, label, showHelp) {
  app.orig.set(id, s.value);
  app.cur.set(id, s.value);
  app.settings.set(id, s);
  const f = document.createElement("div");
  f.className = "field";
  const l = document.createElement("label");
  l.textContent = label;
  l.title = s.help ? `${s.key}: ${s.help}` : s.key;
  f.append(l, makeControl(s, id));
  if (showHelp && s.help) {
    const h = document.createElement("div");
    h.className = "help";
    h.textContent = s.help;
    h.title = s.help;
    f.append(h);
  }
  f.dataset.search = `${label} ${s.title} ${s.key} ${s.help}`.toLowerCase();
  app.fields.set(id, f);
  return f;
}

function markChanged(id) {
  const f = app.fields.get(id);
  if (f) f.classList.toggle("changed", app.cur.get(id) !== app.orig.get(id));
  if (id === optId("hdr")) {
    // hidden fields keep no edits: back to the loaded value, so nothing hidden is saved
    if (app.cur.get(id) !== "on") HDR_ONLY.forEach((k) => resetField(optId(k)));
    applyHdrVisibility();
  }
  updateSaveState();
}

// Puts a field back to its loaded value (new control, no change, not invalid).
function resetField(id) {
  const s = app.settings.get(id);
  const f = app.fields.get(id);
  if (!s || !f) return;
  app.cur.set(id, app.orig.get(id));
  app.bad.delete(id);
  f.replaceChild(makeControl(s, id), f.querySelector(".ctl"));
  f.classList.remove("changed");
}

function applyHdrVisibility() {
  const on = app.cur.get(optId("hdr")) === "on";
  for (const k of HDR_ONLY) {
    const f = app.fields.get(optId(k));
    if (f) f.classList.toggle("hidden", !on);
  }
}

function changedIds() {
  return [...app.cur.keys()].filter((id) => app.cur.get(id) !== app.orig.get(id));
}

function updateSaveState() {
  const changed = changedIds().length > 0;
  const btn = $("save");
  const hint = $("save-hint");
  let msg = "";
  if (app.running && changed) msg = RUNNING_TEXT;
  else if (app.bad.size) msg = "Ungültiger Wert";
  else if (app.running) msg = "Spiel läuft – Speichern gesperrt";
  hint.textContent = msg;
  btn.disabled = !changed || app.running || app.bad.size > 0 || app.saving;
}

function renderSettings() {
  app.orig.clear();
  app.cur.clear();
  app.bad.clear();
  app.fields.clear();
  app.settings.clear();

  const quick = $("quick");
  quick.replaceChildren();
  for (const s of app.options) quick.append(makeField(s, optId(s.key), s.title, false));
  const quickKeys = new Set();
  for (const [key, label] of QUICK_GAME) {
    const s = app.game.find((g) => g.section === QUICK_SECTION && g.key === key);
    if (!s) continue;
    quickKeys.add(gameId(s));
    quick.append(makeField(s, gameId(s), label, false));
  }
  applyHdrVisibility();

  const groups = $("groups");
  groups.replaceChildren();
  const bySection = new Map();
  for (const s of app.game) {
    if (quickKeys.has(gameId(s))) continue;
    if (!bySection.has(s.section)) bySection.set(s.section, []);
    bySection.get(s.section).push(s);
  }
  for (const [section, list] of bySection) {
    const g = document.createElement("div");
    g.className = "group";
    const h = document.createElement("h3");
    h.textContent = SECTION_TEXT[section] ?? section;
    const grid = document.createElement("div");
    grid.className = "grid";
    for (const s of list) grid.append(makeField(s, gameId(s), s.title || s.key, true));
    g.append(h, grid);
    groups.append(g);
  }
  if (!bySection.size) {
    const e = document.createElement("div");
    e.className = "empty";
    e.textContent = "Keine Spiel-Einstellungen gefunden (settings.ini fehlt?).";
    groups.append(e);
  }
  applySearch();
  updateSaveState();
}

function applySearch() {
  const q = $("search").value.trim().toLowerCase();
  for (const g of $("groups").querySelectorAll(".group")) {
    let any = false;
    for (const f of g.querySelectorAll(".field")) {
      const hit = !q || f.dataset.search.includes(q);
      f.classList.toggle("hidden", !hit);
      any = any || hit;
    }
    g.classList.toggle("hidden", !any);
  }
}

async function loadSettings() {
  try {
    const all = await invoke("load_settings");
    app.options = all.options;
    app.game = all.game;
    $("settings-error").classList.add("hidden");
  } catch (e) {
    app.options = [];
    app.game = [];
    $("settings-error").textContent = `Einstellungen konnten nicht geladen werden: ${errText(e)}`;
    $("settings-error").classList.remove("hidden");
  }
  renderSettings();
}

async function save() {
  const optionsChanges = [];
  const gameChanges = [];
  for (const id of changedIds()) {
    const [kind, section, ...rest] = id.split("|");
    const change = { section, key: rest.join("|"), value: app.cur.get(id) };
    (kind === "o" ? optionsChanges : gameChanges).push(change);
  }
  app.saving = true;
  updateSaveState();
  try {
    await invoke("save_settings", { optionsChanges, gameChanges });
    toast("Gespeichert");
    await loadSettings();
  } catch (e) {
    toast(errText(e), true);
  } finally {
    app.saving = false;
    updateSaveState();
  }
}

/* ---------- larp folder ---------- */

function editDir(on) {
  $("dir-view").classList.toggle("hidden", on);
  $("dir-input").classList.toggle("hidden", !on);
  $("dir-edit").classList.toggle("hidden", on);
  $("dir-save").classList.toggle("hidden", !on);
  $("dir-cancel").classList.toggle("hidden", !on);
  if (on) {
    $("dir-input").value = app.larpDir;
    $("dir-input").focus();
    $("dir-input").select();
  } else {
    $("dir-view").textContent = app.larpDir;
  }
}

async function saveDir() {
  try {
    await invoke("set_larp_dir", { p: $("dir-input").value });
    await refreshState();
    editDir(false);
    toast("Ordner gespeichert");
    loadSettings();
    checkUpdates();
  } catch (e) {
    toast(errText(e), true);
  }
}

/* ---------- start ---------- */

function init() {
  if (!tauri || !tauri.core) {
    document.body.insertAdjacentHTML(
      "afterbegin",
      '<div class="error">Tauri-API fehlt – bitte über den Launcher öffnen.</div>',
    );
    return;
  }
  document.querySelectorAll(".segmented button").forEach((b) =>
    b.addEventListener("click", () => setSeries(b.dataset.series, true)),
  );
  $("play").addEventListener("click", play);
  $("update-btn").addEventListener("click", startUpdate);
  $("banner-toggle").addEventListener("click", toggleCommits);
  $("log-close").addEventListener("click", () => $("log-wrap").classList.add("hidden"));
  $("save").addEventListener("click", save);
  $("search").addEventListener("input", applySearch);
  $("drawer-toggle").addEventListener("click", () => {
    const open = $("drawer").classList.toggle("hidden") === false;
    $("drawer-arrow").classList.toggle("open", open);
    if (open) $("search").focus();
  });
  $("dir-edit").addEventListener("click", () => editDir(true));
  $("dir-cancel").addEventListener("click", () => editDir(false));
  $("dir-save").addEventListener("click", saveDir);
  $("dir-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") saveDir();
    if (e.key === "Escape") editDir(false);
  });

  tauri.event.listen("update-line", (e) => appendLog(String(e.payload)));
  tauri.event.listen("update-done", (e) => updateDone(e.payload || {}));
  tauri.event.listen("play-failed", (e) => playFailed(e.payload));

  refreshState().then(() => editDir(false));
  loadSettings();
  checkUpdates();
  setInterval(refreshState, 2000);
}

init();
