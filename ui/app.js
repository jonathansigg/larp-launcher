"use strict";

// The main view. Feature parts live in their own files (loaded before this one in
// index.html): langpicker.js, recommend.js, crash.js, syscheck.js. They only define
// functions; init() at the end of this file wires everything.

const tauri = window.__TAURI__;
const invoke = (cmd, args) => tauri.core.invoke(cmd, args);
const $ = (id) => document.getElementById(id);

// Text keys for raw values; the stored value stays the raw one.
const VALUE_KEYS = {
  default: "val.default",
  off: "val.off",
  on: "val.on",
  borderless: "val.borderless",
  windowed: "val.windowed",
  centered: "val.centered",
  "screen edges": "val.screen_edges",
  auto: "val.auto",
  pad: "val.pad",
  mnk: "val.mnk",
  keys: "val.keys",
  xbox: "val.xbox",
  playstation: "val.playstation",
};
const CONSOLE_NAMES = { "series-x": "Series X", "series-s": "Series S" };

// A raw value as the user reads it: ds_triggers' 1 / 0 as on / off (display only), the
// console by name, known words translated, anything else as it is.
function valueText(key, value) {
  if (key === "ds_triggers" && (value === "1" || value === "0")) return t(value === "1" ? "val.on" : "val.off");
  if (key === "console" && CONSOLE_NAMES[value]) return CONSOLE_NAMES[value];
  return VALUE_KEYS[value] ? t(VALUE_KEYS[value]) : value;
}

const PICTURE = "picture";
// The Display & HDR card, in order: ["s", start option] or ["g", settings.ini [picture] key].
const DISPLAY_FIELDS = [
  ["g", "resolution"],
  ["s", "display_mode"],
  ["g", "hud_placement"],
  ["g", "frame_rate"],
  ["s", "hdr"],
  ["s", "hdr_max_nits"],
  ["s", "hdr_paper_white"],
  ["s", "pipeline_wait"],
];
// The Graphics card's quick fields: settings.ini [picture] keys with their label keys, then
// start options. Start options shown nowhere else also land here.
const QUICK_GAME = [
  ["upscaler", "quick.upscaler"],
  ["upscaler_mode", "quick.upscaler_mode"],
  ["frame_generation", "quick.frame_generation"],
  ["reflex", "quick.reflex"],
];
const QUICK_START = ["stream_budget"];
// Start options set by the start card's own controls (saved at once), not shown as fields.
const HERO_KEYS = new Set(["console", "controls", "prompts", "ds_triggers", "intro"]);
const GAME_LABELS = { resolution: "opt.resolution", hud_placement: "opt.hud_placement", frame_rate: "opt.frame_rate" };
// Drawer fields with a translated label of their own (any section; the others show
// settings.ini's title). keep_graphics_pipelines' title there is a long English sentence.
const DRAWER_LABELS = { keep_graphics_pipelines: "rec.keep_graphics_pipelines" };
const HDR_ONLY = ["hdr_max_nits", "hdr_paper_white"];
const SECTION_KEYS = { picture: "section.picture", untested: "section.untested", "": "section.general" };
const NUM = "__num";

// Input modes → menu_style.ini values (spec, "Input mode UI"); the mode is read back from
// controls + prompts only. ds_triggers is on ("1") for PlayStation and back to auto otherwise.
const INPUT_MODES = {
  auto: { controls: "auto", prompts: "auto", ds_triggers: "auto" },
  xbox: { controls: "pad", prompts: "xbox", ds_triggers: "auto" },
  playstation: { controls: "pad", prompts: "playstation", ds_triggers: "1" },
  mnk: { controls: "mnk", prompts: "keys", ds_triggers: "auto" },
};

const app = {
  running: false,
  updating: false,
  larpDir: "",
  startingUntil: 0,
  start: [], // start options: { store, key, value, choices, range, ... }
  game: [],
  gameAvailable: true,
  loaded: false,
  hw: null, // hardware_info()
  migrated: [],
  migrationError: null,
  migrationNoteShown: false, // the moved-keys note is shown once per app run
  migrationErrorDismissed: null, // the error text the user closed
  orig: new Map(), // id -> value as loaded
  cur: new Map(), // id -> value as edited
  bad: new Set(), // ids with an invalid entry
  fields: new Map(), // id -> field element
  settings: new Map(), // id -> setting as loaded
  labelKeys: new Map(), // id -> label text key (game settings shown with own labels)
  saving: false,
};

// ids: "s|<store>|<key>" for start options, "g|<section>|<key>" for settings.ini keys
const startId = (s) => `s|${s.store}|${s.key}`;
const launcherId = (key) => `s|launcher|${key}`;
const gameId = (s) => `g|${s.section}|${s.key}`;

const startSetting = (key) => app.start.find((s) => s.key === key);
const startVal = (key) => (startSetting(key) || {}).value;

/* ---------- toast ---------- */

let toastTimer = 0;
function toast(text, isErr = false) {
  const el = $("toast");
  el.textContent = text;
  el.classList.toggle("err", isErr);
  el.classList.add("show");
  clearTimeout(toastTimer);
  const ms = isErr ? (text.length > 120 ? 12000 : 6000) : 2600;
  toastTimer = setTimeout(() => el.classList.remove("show"), ms);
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
    renderRunState();
    crashRunState(st.running, ended);
    // the F10 menu writes larp's files during a session: reload them unless edits are pending
    if (ended && changedIds().length === 0 && !app.saving) loadSettings();
    if (ended && !ctlDirty() && !app.saving) loadControls();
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
  play.classList.toggle("busy", app.running || starting);
  setI18n(play, app.running ? "play.running" : starting ? "play.starting" : "play.button");
  const rs = $("run-status");
  rs.classList.toggle("running", app.running);
  const status = app.running
    ? "run.running"
    : app.updating
      ? "update.running"
      : starting
        ? "run.starting"
        : "";
  if (status) setI18n(rs, status);
  else setRaw(rs, "");
  $("first-start").classList.toggle("hidden", !app.loaded || app.gameAvailable || app.running);
  $("update-btn").disabled = app.running || app.updating || starting;
  renderHero();
  renderRecButton();
  updateSaveState();
}

/* ---------- start card: console, input mode, intro ---------- */

// The console's recommendation from the VRAM tier; null while the GPU is unknown.
function recommendedConsole() {
  const hw = app.hw;
  if (!hw || !hw.gpu_name) return null;
  return hw.vram_tier === "x" ? "series-x" : "series-s";
}

function inputMode() {
  const c = startVal("controls");
  const p = startVal("prompts");
  for (const [mode, v] of Object.entries(INPUT_MODES)) {
    if (v.controls === c && v.prompts === p) return mode;
  }
  return "custom";
}

function setRadio(btn, on) {
  btn.classList.toggle("active", on);
  btn.setAttribute("aria-checked", String(on));
  btn.tabIndex = on ? 0 : -1;
}

function renderHero() {
  // not locked by app.saving: disabling the focused control would drop the keyboard focus
  // (saveNow ignores picks while a save runs)
  const locked = app.running || app.updating || !app.loaded;
  // console: a missing key reads as larp's default, series-x; nothing is written until a click
  const cons = startVal("console") || "series-x";
  const recd = recommendedConsole();
  for (const b of $("console-seg").querySelectorAll("button")) {
    setRadio(b, b.dataset.console === cons);
    b.disabled = locked;
    b.querySelector(".badge").classList.toggle("hidden", b.dataset.console !== recd);
  }
  const vram = app.hw ? gib(app.hw.vram_gib) : 0;
  const warn = $("console-warn");
  const showWarn = cons === "series-x" && app.hw && app.hw.gpu_name && vram < 12;
  warn.classList.toggle("hidden", !showWarn);
  if (showWarn) setI18n(warn, "console.warn_vram", { vram });

  const mode = inputMode();
  const seg = $("input-seg");
  for (const b of seg.querySelectorAll("button")) {
    setRadio(b, b.dataset.mode === mode);
    b.disabled = locked;
  }
  // custom: no button is selected, the first stays reachable by Tab
  if (mode === "custom") seg.querySelector("button").tabIndex = 0;
  const detail = $("input-detail");
  if (app.loaded) {
    const args = {
      controls: valueText("controls", startVal("controls")),
      prompts: valueText("prompts", startVal("prompts")),
      ds: valueText("ds_triggers", startVal("ds_triggers")),
    };
    setI18n(detail, mode === "custom" ? "input.custom" : "input.detail", args);
  } else setRaw(detail, "");
  // the key mapping (controls.js) is for Automatisch, Maus & Tastatur and a custom mode, not
  // for the controller modes
  $("controls-card").dataset.allowed = String(mode === "auto" || mode === "mnk" || mode === "custom");
  ctlRunState();

  const intro = $("intro");
  intro.checked = startVal("intro") === "on";
  intro.disabled = locked;
}

// Writes start options at once (the start card's controls); others' pending edits stay.
async function saveNow(values) {
  if (app.running || app.saving || !app.loaded) return;
  const changes = Object.entries(values)
    .filter(([key, value]) => startVal(key) !== value)
    .map(([key, value]) => ({ store: startSetting(key).store, section: "", key, value }));
  if (!changes.length) return;
  app.saving = true;
  renderRunState();
  try {
    await invoke("save_settings", { changes });
    for (const c of changes) startSetting(c.key).value = c.value;
  } catch (e) {
    toast(errText(e), true);
  } finally {
    app.saving = false;
    renderRunState();
  }
}

// Arrow keys move the focus inside a segmented control (roving tabindex); only a click,
// Enter or Space picks, so passing over a choice writes nothing.
function segmentedKeys(seg) {
  seg.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step) return;
    const btns = [...seg.querySelectorAll("button")];
    const i = btns.indexOf(document.activeElement);
    const next = btns[(i + step + btns.length) % btns.length];
    e.preventDefault();
    for (const b of btns) b.tabIndex = b === next ? 0 : -1;
    next.focus();
  });
}

function togglePopover(open) {
  const pop = $("console-pop");
  const on = open ?? pop.classList.contains("hidden");
  pop.classList.toggle("hidden", !on);
  $("console-info").setAttribute("aria-expanded", String(on));
}

/* ---------- play ---------- */

async function play() {
  app.startingUntil = Date.now() + 15000;
  renderRunState();
  try {
    await invoke("play");
    setTimeout(refreshState, 1500);
    setTimeout(() => renderRunState(), 15100);
  } catch (e) {
    app.startingUntil = 0;
    renderRunState();
    toast(errText(e), true);
  }
}

// larp exited non-zero: a failed start or the game's own exit code → the crash panel.
function playFailed(msg) {
  app.startingUntil = 0;
  renderRunState();
  crashFailed(msg);
  refreshState();
}

/* ---------- updates ---------- */

function setBanner(kind, key, params) {
  $("banner-dot").className = `dot ${kind}`;
  setI18n($("banner-text"), key, params);
}

let checking = false;
async function checkUpdates() {
  if (checking) return;
  checking = true;
  setBanner("busy", "banner.checking");
  $("banner-toggle").classList.add("hidden");
  $("update-btn").classList.add("hidden");
  $("commits").classList.add("hidden");
  try {
    const commits = await invoke("check_updates");
    const list = $("commits");
    list.replaceChildren();
    if (commits.length === 0) {
      setBanner("ok", "banner.up_to_date");
    } else {
      if (commits.length === 1) setBanner("new", "banner.new_one");
      else setBanner("new", "banner.new_many", { n: commits.length });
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
      setI18n($("banner-toggle"), "banner.details");
      $("banner-toggle").classList.remove("hidden");
      $("update-btn").classList.remove("hidden");
    }
  } catch (e) {
    setBanner("err", "banner.check_failed", { e: errText(e) });
  } finally {
    checking = false;
    renderRunState();
  }
}

function toggleCommits() {
  const list = $("commits");
  const open = list.classList.toggle("hidden") === false;
  setI18n($("banner-toggle"), open ? "banner.hide" : "banner.details");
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

async function startUpdate() {
  // kept to put back if an update is already running (its log stays as it was)
  const before = {
    nodes: [...$("log").childNodes],
    lines: logLines,
    head: $("log-head").className,
    status: $("log-status").textContent,
    statusKey: $("log-status").dataset.i18n,
    statusArgs: $("log-status").dataset.i18nArgs,
    closeHidden: $("log-close").classList.contains("hidden"),
    wrapHidden: $("log-wrap").classList.contains("hidden"),
  };
  $("log").replaceChildren();
  logLines = 0;
  $("log-head").className = "log-head";
  setI18n($("log-status"), "update.running");
  $("log-close").classList.add("hidden");
  $("log-wrap").classList.remove("hidden");
  app.updating = true;
  renderRunState();
  try {
    // false: an update already runs, nothing was started
    const started = await invoke("start_update");
    if (started === false) {
      $("log").replaceChildren(...before.nodes);
      logLines = before.lines;
      $("log-head").className = before.head;
      const st = $("log-status");
      if (before.statusKey) {
        setI18n(st, before.statusKey, before.statusArgs ? JSON.parse(before.statusArgs) : undefined);
      } else {
        setRaw(st, before.status);
      }
      $("log-close").classList.toggle("hidden", before.closeHidden);
      $("log-wrap").classList.toggle("hidden", before.wrapHidden);
      toast(t("update.busy"), true);
      refreshState();
    }
  } catch (e) {
    app.updating = false;
    renderRunState();
    $("log-head").className = "log-head err";
    setRaw($("log-status"), errText(e));
    $("log-close").classList.remove("hidden");
  }
}

function updateDone(p) {
  app.updating = false;
  $("log-close").classList.remove("hidden");
  if (p.ok) {
    $("log-head").className = "log-head ok";
    setI18n($("log-status"), "update.done");
    toast(t("update.done"));
    refreshState();
    checkUpdates();
    refreshSysCheck();
  } else {
    $("log-head").className = "log-head err";
    setI18n($("log-status"), "update.failed");
    if (p.msg) appendLog(p.msg);
    toast(t("update.failed"), true);
    refreshState();
  }
  renderRunState();
}

/* ---------- notes (options.ini migration) ---------- */

function makeNote(kind, key, params, onClose) {
  const n = document.createElement("div");
  n.className = `note ${kind}`;
  const icon = document.createElement("span");
  icon.className = "note-icon";
  icon.textContent = kind === "err" ? "!" : "i";
  const text = document.createElement("span");
  text.className = "note-text";
  setI18n(text, key, params);
  const close = document.createElement("button");
  close.type = "button";
  close.className = "icon-btn";
  close.textContent = "✕";
  close.dataset.i18nTitle = "log.close";
  close.dataset.i18nAriaLabel = "log.close";
  close.title = t("log.close");
  close.setAttribute("aria-label", t("log.close"));
  close.addEventListener("click", () => {
    n.remove();
    if (onClose) onClose();
  });
  n.append(icon, text, close);
  return n;
}

function renderNotes() {
  const box = $("notes");
  const err = app.migrationError;
  const errNote = box.querySelector(".note.err");
  if (errNote && errNote.dataset.text !== err) errNote.remove();
  if (err && err !== app.migrationErrorDismissed && !box.querySelector(".note.err")) {
    const n = makeNote("err", "migrate.failed", { e: err }, () => (app.migrationErrorDismissed = err));
    n.dataset.text = err;
    box.prepend(n);
  }
  if (app.migrated.length && !app.migrationNoteShown) {
    app.migrationNoteShown = true;
    box.append(makeNote("info", "migrate.done", { keys: app.migrated.join(", ") }));
  }
}

/* ---------- settings ---------- */

// An <option> for a raw value: a translated text for known words, else the value itself.
function valueOption(value) {
  const o = document.createElement("option");
  o.value = value;
  if (VALUE_KEYS[value]) setI18n(o, VALUE_KEYS[value]);
  else o.textContent = value;
  return o;
}

// An <option> with a translated text.
function textOption(value, key, params) {
  const o = document.createElement("option");
  o.value = value;
  setI18n(o, key, params);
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
    for (const c of s.choices) sel.append(valueOption(c));
    sel.append(textOption(NUM, "field.number", { min, max }));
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
    for (const c of s.choices) sel.append(valueOption(c));
    if (!s.choices.includes(s.value)) sel.append(textOption(s.value, "field.invalid", { value: s.value }));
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

// Label and help of a field in the current language: start options by key from i18n.js, game
// settings with an own label by that key, other game settings as settings.ini has them.
function fieldText(id) {
  const s = app.settings.get(id);
  if (id.startsWith("s|")) return { label: t(`opt.${s.key}`), help: t(`opt.${s.key}.help`) };
  const key = app.labelKeys.get(id);
  return { label: key ? t(key) : s.title || s.key, help: s.help };
}

// (Re)writes a field's label, tooltip and search text.
function labelField(id) {
  const s = app.settings.get(id);
  const f = app.fields.get(id);
  const { label, help } = fieldText(id);
  const l = f.querySelector("label");
  l.textContent = label;
  l.title = help ? `${s.key}: ${help}` : s.key;
  f.dataset.search = `${label} ${s.title} ${s.key} ${help}`.toLowerCase();
}

// labelKey: text key of the label (game settings with an own label), else null.
function makeField(s, id, labelKey, showHelp) {
  app.orig.set(id, s.value);
  app.cur.set(id, s.value);
  app.settings.set(id, s);
  if (labelKey) app.labelKeys.set(id, labelKey);
  const f = document.createElement("div");
  f.className = "field";
  f.append(document.createElement("label"), makeControl(s, id));
  if (showHelp && s.help) {
    const h = document.createElement("div");
    h.className = "help";
    h.textContent = s.help;
    h.title = s.help;
    f.append(h);
  }
  app.fields.set(id, f);
  labelField(id);
  return f;
}

function markChanged(id) {
  const f = app.fields.get(id);
  if (f) f.classList.toggle("changed", app.cur.get(id) !== app.orig.get(id));
  if (id === launcherId("hdr")) {
    // hidden fields keep no edits: back to the loaded value, so nothing hidden is saved
    if (app.cur.get(id) !== "on") HDR_ONLY.forEach((k) => resetField(launcherId(k)));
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
  const on = app.cur.get(launcherId("hdr")) === "on";
  for (const k of HDR_ONLY) {
    const f = app.fields.get(launcherId(k));
    if (f) f.classList.toggle("hidden", !on);
  }
}

function changedIds() {
  return [...app.cur.keys()].filter((id) => app.cur.get(id) !== app.orig.get(id));
}

// The floating save bar: shown while edits are pending.
// Pending edits of the settings cards and the controls card (controls.js) count alike.
function updateSaveState() {
  const changed = changedIds().length > 0 || ctlDirty();
  const bad = app.bad.size > 0 || ctl.badSens;
  const hint = $("save-hint");
  let key = "";
  if (app.running && changed) key = "settings.running";
  else if (app.updating && changed) key = "update.busy";
  else if (bad) key = "settings.invalid";
  if (key) setI18n(hint, key);
  else setRaw(hint, "");
  $("savebar").classList.toggle("show", changed || bad);
  $("save").disabled = !changed || app.running || app.updating || bad || app.saving;
  $("discard").disabled = app.saving;
}

function gameSetting(key) {
  return app.game.find((g) => g.section === PICTURE && g.key === key);
}

function renderSettings() {
  app.orig.clear();
  app.cur.clear();
  app.bad.clear();
  app.fields.clear();
  app.settings.clear();
  app.labelKeys.clear();
  const placed = new Set(); // ids shown in a card, left out of the drawer

  const display = $("display-grid");
  display.replaceChildren();
  let gameMissing = false;
  for (const [kind, key] of DISPLAY_FIELDS) {
    if (kind === "s") {
      const s = startSetting(key);
      if (s) display.append(makeField(s, startId(s), null, false));
    } else {
      const s = gameSetting(key);
      if (!s) {
        gameMissing = true;
        continue;
      }
      placed.add(gameId(s));
      display.append(makeField(s, gameId(s), GAME_LABELS[key], false));
    }
  }
  $("display-later").classList.toggle("hidden", !gameMissing || app.gameAvailable || !app.loaded);

  const quick = $("quick");
  quick.replaceChildren();
  for (const [key, labelKey] of QUICK_GAME) {
    const s = gameSetting(key);
    if (!s) continue;
    placed.add(gameId(s));
    quick.append(makeField(s, gameId(s), labelKey, false));
  }
  const shown = new Set([...HERO_KEYS, ...DISPLAY_FIELDS.filter(([k]) => k === "s").map(([, key]) => key)]);
  for (const s of app.start) {
    if (QUICK_START.includes(s.key) || !shown.has(s.key)) quick.append(makeField(s, startId(s), null, false));
  }
  applyHdrVisibility();

  const groups = $("groups");
  groups.replaceChildren();
  const bySection = new Map();
  for (const s of app.game) {
    if (placed.has(gameId(s))) continue;
    if (!bySection.has(s.section)) bySection.set(s.section, []);
    bySection.get(s.section).push(s);
  }
  for (const [section, list] of bySection) {
    const g = document.createElement("div");
    g.className = "group";
    const h = document.createElement("h3");
    if (SECTION_KEYS[section]) setI18n(h, SECTION_KEYS[section]);
    else h.textContent = section;
    const grid = document.createElement("div");
    grid.className = "grid";
    for (const s of list) grid.append(makeField(s, gameId(s), DRAWER_LABELS[s.key] || null, true));
    g.append(h, grid);
    groups.append(g);
  }
  if (!bySection.size) {
    const e = document.createElement("div");
    e.className = app.gameAvailable ? "empty" : "later";
    setI18n(e, app.gameAvailable ? "settings.none" : "settings.unavailable");
    groups.append(e);
  }
  applySearch();
  renderRunState();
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
    app.start = all.start;
    app.game = all.game;
    app.gameAvailable = all.game_available;
    app.migrated = all.migrated || [];
    app.migrationError = all.migration_error || null;
    app.loaded = true;
    $("settings-error").classList.add("hidden");
  } catch (e) {
    app.start = [];
    app.game = [];
    app.gameAvailable = true;
    app.loaded = false;
    setI18n($("settings-error"), "settings.load_failed", { e: errText(e) });
    $("settings-error").classList.remove("hidden");
  }
  renderNotes();
  renderSettings();
}

async function save() {
  const changes = [];
  for (const id of changedIds()) {
    const [kind, where, ...rest] = id.split("|");
    const key = rest.join("|");
    const value = app.cur.get(id);
    if (kind === "s") changes.push({ store: where, section: "", key, value });
    else changes.push({ store: "settings", section: where, key, value });
  }
  app.saving = true;
  updateSaveState();
  let settingsSaved = false;
  try {
    if (changes.length) {
      await invoke("save_settings", { changes });
      settingsSaved = true;
    }
    if (ctlDirty()) await saveControls();
    toast(t("settings.saved"));
  } catch (e) {
    toast(errText(e), true);
  }
  try {
    if (settingsSaved) await loadSettings();
  } finally {
    app.saving = false;
    renderRunState();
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
    toast(t("dir.saved"));
    loadSettings();
    loadControls();
    checkUpdates();
    refreshSysCheck();
  } catch (e) {
    toast(errText(e), true);
  }
}

/* ---------- language ---------- */

// Switches all text to `code` at once; fields are re-labelled, so edits stay.
function setLang(code, store) {
  setCurrentLang(code);
  applyI18n();
  renderLangButton();
  for (const id of app.fields.keys()) labelField(id);
  applySearch();
  if (ctl.saved || ctl.error) ctlRender();
  renderRunState();
  renderSysCheck();
  renderCrash();
  if (recOpen()) renderRecDialog();
  if (store) invoke("set_lang", { lang: currentLang }).catch((e) => toast(errText(e), true));
}

// The stored language, or on first start one picked from the system language (then stored,
// so backend messages follow it).
async function initLang() {
  let lang = null;
  try {
    lang = (await invoke("get_state")).lang;
  } catch (e) {
    console.error(e);
    return; // keep the system language for now, store nothing
  }
  if (isLang(lang)) {
    setLang(lang, false);
    return;
  }
  setLang(pickLang(navigator.language), false);
  try {
    await invoke("set_lang", { lang: currentLang });
  } catch (e) {
    toast(errText(e), true);
  }
}

/* ---------- start ---------- */

async function loadHardware() {
  try {
    app.hw = await invoke("hardware_info");
  } catch (e) {
    console.error(e);
    app.hw = null;
  }
  renderRunState();
  renderSysCheck();
}

async function init() {
  initLangPicker((code) => setLang(code, true));
  setLang(pickLang(navigator.language), false);
  if (!tauri || !tauri.core) {
    const div = document.createElement("div");
    div.className = "error";
    setI18n(div, "start.no_tauri");
    document.body.prepend(div);
    return;
  }
  initRecommend();
  initCrash();
  initSysCheck();
  initControls();

  const consoleSeg = $("console-seg");
  const pickConsole = (b) => saveNow({ console: b.dataset.console });
  consoleSeg.querySelectorAll("button").forEach((b) => b.addEventListener("click", () => pickConsole(b)));
  segmentedKeys(consoleSeg);
  const inputSeg = $("input-seg");
  const pickMode = (b) => saveNow(INPUT_MODES[b.dataset.mode]);
  inputSeg.querySelectorAll("button").forEach((b) => b.addEventListener("click", () => pickMode(b)));
  segmentedKeys(inputSeg);
  $("intro").addEventListener("change", (e) => saveNow({ intro: e.target.checked ? "on" : "off" }));
  $("console-info").addEventListener("click", () => togglePopover());
  document.addEventListener("mousedown", (e) => {
    if (!e.target.closest(".info-wrap")) togglePopover(false);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !$("console-pop").classList.contains("hidden")) {
      togglePopover(false);
      $("console-info").focus();
    }
  });

  $("play").addEventListener("click", play);
  $("update-btn").addEventListener("click", startUpdate);
  $("banner-toggle").addEventListener("click", toggleCommits);
  $("log-close").addEventListener("click", () => $("log-wrap").classList.add("hidden"));
  $("save").addEventListener("click", save);
  $("discard").addEventListener("click", () => {
    ctlDiscard();
    renderSettings();
  });
  $("search").addEventListener("input", applySearch);
  $("drawer-toggle").addEventListener("click", () => {
    const open = $("drawer").classList.toggle("hidden") === false;
    $("drawer-arrow").classList.toggle("open", open);
    $("drawer-toggle").setAttribute("aria-expanded", String(open));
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

  // the language first, so backend messages already use it
  await initLang();
  refreshState().then(() => editDir(false));
  loadSettings();
  loadControls();
  loadHardware();
  refreshSysCheck();
  checkUpdates();
  setInterval(refreshState, 2000);
}

init();
