"use strict";

// "Steuerung": larp's key mapping (controls.ini) for Automatisch, Maus & Tastatur and a custom
// input mode. Edits collect as ops (src/controls.rs ControlOp) behind the save bar; the card
// shows them applied locally the way controls::apply_ops + controls::load would, and after
// [Speichern] the view save_controls returns. With larp-more-better selected the same editor
// shows its mapping (lmb_load_controls, lmb_save_controls). Nothing is written from here; larp running or
// an update locks the card.

// The names larp writes for keys: controls::KEY_NAMES, same order (a Rust test compares them).
const KEY_NAMES = [
  "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
  "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
  "Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5", "Space", "Shift", "LShift", "RShift",
  "Ctrl", "LCtrl", "RCtrl", "Alt", "LAlt", "RAlt", "Tab", "Enter", "Esc", "Backspace", "Up",
  "Down", "Left", "Right", "CapsLock", "Insert", "Delete", "Home", "End", "PageUp", "PageDown",
  "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Num0", "Num1",
  "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9", "NumMultiply", "NumAdd",
  "NumSubtract", "NumDecimal", "NumDivide", "Minus", "Equals", "Comma", "Period", "Slash",
  "Semicolon", "LBracket", "RBracket", "Backslash", "Grave", "Quote",
];

// Browser KeyboardEvent.code → larp key name (US positions, as Windows' virtual keys sit on a
// US layout). Escape is missing on purpose: it cancels the capture (EXTRA_NAMES binds it).
const CODE_NAMES = {
  KeyA: "A", KeyB: "B", KeyC: "C", KeyD: "D", KeyE: "E", KeyF: "F", KeyG: "G", KeyH: "H",
  KeyI: "I", KeyJ: "J", KeyK: "K", KeyL: "L", KeyM: "M", KeyN: "N", KeyO: "O", KeyP: "P",
  KeyQ: "Q", KeyR: "R", KeyS: "S", KeyT: "T", KeyU: "U", KeyV: "V", KeyW: "W", KeyX: "X",
  KeyY: "Y", KeyZ: "Z",
  Digit0: "0", Digit1: "1", Digit2: "2", Digit3: "3", Digit4: "4",
  Digit5: "5", Digit6: "6", Digit7: "7", Digit8: "8", Digit9: "9",
  Space: "Space", ShiftLeft: "LShift", ShiftRight: "RShift", ControlLeft: "LCtrl",
  ControlRight: "RCtrl", AltLeft: "LAlt", AltRight: "RAlt",
  Tab: "Tab", Enter: "Enter", NumpadEnter: "Enter", Backspace: "Backspace",
  ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right", CapsLock: "CapsLock",
  Insert: "Insert", Delete: "Delete", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
  F1: "F1", F2: "F2", F3: "F3", F4: "F4", F5: "F5", F6: "F6",
  F7: "F7", F8: "F8", F9: "F9", F10: "F10", F11: "F11", F12: "F12",
  Numpad0: "Num0", Numpad1: "Num1", Numpad2: "Num2", Numpad3: "Num3", Numpad4: "Num4",
  Numpad5: "Num5", Numpad6: "Num6", Numpad7: "Num7", Numpad8: "Num8", Numpad9: "Num9",
  NumpadMultiply: "NumMultiply", NumpadAdd: "NumAdd", NumpadSubtract: "NumSubtract",
  NumpadDecimal: "NumDecimal", NumpadDivide: "NumDivide",
  Minus: "Minus", Equal: "Equals", Comma: "Comma", Period: "Period", Slash: "Slash",
  Semicolon: "Semicolon", BracketLeft: "LBracket", BracketRight: "RBracket",
  Backslash: "Backslash", Backquote: "Grave", Quote: "Quote",
};

// MouseEvent.button (0 left, 1 middle, 2 right, 3 back, 4 forward) → larp's Mouse1–Mouse5.
const MOUSE_NAMES = ["Mouse1", "Mouse3", "Mouse2", "Mouse4", "Mouse5"];

// Names the overlay binds by a button of its own (Esc cancels a capture).
const EXTRA_NAMES = ["Esc"];

// KeyboardEvent.key → name, for an event without a usable code (some remote or virtual
// keyboards); single letters and digits and KEY_NAMES spellings are matched as well.
const KEY_FALLBACK = {
  " ": "Space", Control: "Ctrl", ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left",
  ArrowRight: "Right", PageUp: "PageUp", PageDown: "PageDown",
};

// controls::fold_sides: the capture binds left and right Shift, Ctrl and Alt as the plain key.
const FOLD = { LShift: "Shift", RShift: "Shift", LCtrl: "Ctrl", RCtrl: "Ctrl", LAlt: "Alt", RAlt: "Alt" };

const PROFILES = ["modern", "classic", "custom"];
const CENTER_KEYS = { 1: "ctl.center.on", auto: "ctl.center.auto", 0: "ctl.center.off" };
// "enabled": controls.ini's master switch, which larp heeds with controls = auto only (there
// enabled = 0 leaves the controller alone); its field shows in that mode only.
const BOOL_OPTIONS = ["enabled", "invert_y", "wheel_invert", "keyboard_driving"];

const ctl = {
  source: "", // whose mapping this is: "larp", or larp-more-better's install (ctlSync)
  info: null, // load_controls(): actions, groups, key_names, sensitivity_range, ...
  saved: null, // the view as loaded or returned by save_controls
  view: null, // saved with ops applied
  ops: [], // pending ControlOps, in order
  fileExists: true,
  error: null, // load error text
  badSens: false, // the sensitivity field holds an invalid number
  sensText: "", // what the sensitivity field holds while it is invalid
  capture: null, // { action, add, lastFocus } while the capture overlay is open
  confirm: null, // { profile, lastFocus } while the profile dialog is open
};

/* ---------- names and the local model ---------- */

// controls::normalize_key for a name larp writes (any case): the KEY_NAMES spelling with the
// sides folded; null for anything else.
function ctlNormalize(name) {
  const n = KEY_NAMES.find((k) => k.toLowerCase() === String(name).trim().toLowerCase());
  return n ? FOLD[n] || n : null;
}

// A binding text as controls.ini has it ("Q, MOUSE3", "none") → normalized names.
function ctlKeysOf(text) {
  if (/^\s*(none|unbound)\s*$/i.test(text)) return [];
  return text.split(",").map(ctlNormalize).filter(Boolean);
}

// larp-more-better's mapping (src/lmb_controls.rs) is in its lmb.toml and has presets of its own
const ctlLmb = () => ctl.source.startsWith("lmb|");
const ctlProfiles = () => (ctl.info && ctl.info.presets ? [...ctl.info.presets.map((p) => p[0]), "custom"] : PROFILES);
// the keys a profile sets; the other actions get their default
const ctlPreset = (name) => new Map(ctl.info.presets ? (ctl.info.presets.find((p) => p[0] === name) || ["", []])[1] : name === "classic" ? ctl.info.classic : []);
const ctlAction = (key) => ctl.info.actions.find((a) => a.key === key);
const ctlBinding = (view, action) => view.bindings.find((b) => b.action === action);
const ctlLabel = (action) => t(`ctl.action.${action}`);
const ctlClone = (v) => JSON.parse(JSON.stringify(v));
const sameKeys = (a, b) => a.length === b.length && a.every((k, i) => k === b[i]);

// One op applied to a view as controls::apply_ops and controls::load would show it.
function ctlApplyOp(view, op) {
  switch (op.op) {
    case "set_binding":
    case "unbind": {
      const keys = [];
      for (const k of op.op === "unbind" ? [] : op.keys) {
        const n = ctlNormalize(k);
        if (n && !keys.includes(n)) keys.push(n);
      }
      ctlBinding(view, op.action).keys = keys;
      view.profile = "custom";
      break;
    }
    case "set_profile": {
      const preset = ctlPreset(op.profile);
      if (op.profile !== "custom") {
        for (const b of view.bindings) {
          const a = ctlAction(b.action);
          const text = preset.has(b.action) ? preset.get(b.action) : a.default;
          b.keys = ctlKeysOf(text);
        }
      }
      view.profile = op.profile;
      break;
    }
    case "set_option":
      if (BOOL_OPTIONS.includes(op.key)) view[op.key] = op.value === "1";
      else view[op.key] = op.value;
      break;
  }
}

function ctlRecompute() {
  const v = ctlClone(ctl.saved);
  for (const op of ctl.ops) ctlApplyOp(v, op);
  ctl.view = v;
}

function ctlDirty() {
  return ctl.ops.length > 0;
}

// Adds an op; an earlier op it makes pointless goes (same option, same action, or every
// binding op before a profile).
function ctlPush(op) {
  if (op.op === "set_option") {
    ctl.ops = ctl.ops.filter((o) => !(o.op === "set_option" && o.key === op.key));
    const saved = BOOL_OPTIONS.includes(op.key) ? (ctl.saved[op.key] ? "1" : "0") : ctl.saved[op.key];
    if (op.value !== saved) ctl.ops.push(op);
  } else if (op.op === "set_profile") {
    // Modern and Classic replace every binding; Custom keeps them (and what came before)
    if (op.profile !== "custom") ctl.ops = ctl.ops.filter((o) => o.op === "set_option");
    ctl.ops.push(op);
  } else {
    ctl.ops = ctl.ops.filter((o) => !((o.op === "set_binding" || o.op === "unbind") && o.action === op.action));
    ctl.ops.push(op);
  }
  ctlRecompute();
}

// controls::conflicts on the shown view: the other actions of the layer `key` is bound to.
function ctlConflicts(view, action, key) {
  const a = ctlAction(action);
  const k = ctlNormalize(key);
  if (!a || !k) return [];
  return view.bindings
    .filter((b) => b.action !== action && ctlAction(b.action).layer === a.layer)
    .filter((b) => b.keys.some((x) => ctlNormalize(x) === k))
    .map((b) => b.action);
}

/* ---------- loading and saving ---------- */

async function loadControls() {
  const source = ctlSource();
  if (source !== ctl.source) ctl.saved = null; // not the other engine's keys under this one's error
  ctl.source = source;
  try {
    const info = await (ctlLmb() ? invoke("lmb_load_controls") : invoke("load_controls"));
    if (source !== ctl.source) return; // the engine changed meanwhile
    ctl.info = info;
    ctl.saved = info.view;
    ctl.fileExists = info.file_exists;
    ctl.error = null;
  } catch (e) {
    if (source !== ctl.source) return;
    ctl.error = errText(e);
  }
  ctl.ops = [];
  ctl.badSens = false;
  if (ctl.saved) ctlRecompute();
  renderControls();
  updateSaveState();
}

const ctlSource = () => (engine() === "lmb" ? `lmb|${lsetInstall()}` : "larp");

// Loads the mapping of the selected engine when the shown one is not that; `again` also when it
// is. lmb.js calls it with every render.
function ctlSync(again) {
  if (ctlDirty() || app.saving || (engine() === "lmb" && !lsetInstall())) return;
  if (again || (ctl.source && ctl.source !== ctlSource())) loadControls();
}

// Called by save(): writes the pending ops; Err is thrown on (ops stay pending).
// Edits made while the save runs stay pending (on top of the returned view).
async function saveControls() {
  const sent = ctl.ops.slice();
  const view = await (ctlLmb() ? invoke("lmb_save_controls", { ops: sent }) : invoke("save_controls", { ops: sent }));
  ctl.saved = view;
  ctl.fileExists = true;
  ctl.ops = ctl.ops.filter((o) => !sent.includes(o));
  ctlRecompute();
  ctlRender();
}

function ctlDiscard() {
  if (!ctl.saved) return;
  ctl.ops = [];
  ctl.badSens = false;
  ctlRecompute();
  ctlRender();
}

/* ---------- the card ---------- */

function ctlLocked() {
  return app.running || app.updating;
}

// Shows the card for the input modes it is for; locks its controls while larp runs or
// updates (not while saving: disabling the focused control would drop the focus).
function ctlRunState() {
  const card = $("controls-card");
  card.classList.toggle("hidden", card.dataset.allowed !== "true" || (!ctl.saved && !ctl.error));
  $("controls-none").classList.toggle("hidden", card.dataset.allowed === "true");
  const locked = ctlLocked();
  for (const el of card.querySelectorAll("button, input, select")) el.disabled = locked;
  const note = card.querySelector(".ctl-running");
  if (note) {
    note.classList.toggle("hidden", !locked);
    setI18n(note, runningKey("ctl.running"));
  }
  ctlEnabledState();
  if (locked && ctl.capture) closeCapture(null);
  if (locked && ctl.confirm) closeConfirm(false);
}

// In controls = auto, larp turns mouse and keyboard off when controls.ini says enabled = 0:
// the card says so (and offers the switch, which matters in that mode only).
function ctlEnabledState() {
  const card = $("controls-card");
  // larp-more-better has no input mode here, so its switch always counts
  const auto = ctlLmb() || startVal("controls") === "auto";
  const field = card.querySelector(".ctl-enabled");
  if (field) field.classList.toggle("hidden", !auto);
  const note = card.querySelector(".ctl-disabled");
  if (note) note.classList.toggle("hidden", !auto || !ctl.view || ctl.view.enabled);
}

function ctlEl(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function ctlField(labelKey, control, id, changed) {
  const f = ctlEl("div", "field");
  const l = ctlEl("label");
  setI18n(l, labelKey);
  l.htmlFor = id;
  control.id = id;
  f.append(l, control);
  f.classList.toggle("changed", changed);
  return f;
}

function ctlCheckbox(key) {
  const wrap = ctlEl("label", "check");
  const box = ctlEl("input");
  box.type = "checkbox";
  box.checked = ctl.view[key];
  box.dataset.fid = `opt-${key}`;
  box.addEventListener("change", () => {
    ctlPush({ op: "set_option", key, value: box.checked ? "1" : "0" });
    wrap.closest(".field").classList.toggle("changed", ctl.view[key] !== ctl.saved[key]);
    ctlEnabledState();
    updateSaveState();
  });
  const mark = ctlEl("span", "box");
  mark.setAttribute("aria-hidden", "true");
  const text = ctlEl("span");
  setI18n(text, ctlLmb() && key === "enabled" ? "ctl.lmb_enabled" : `ctl.${key}`);
  wrap.append(box, mark, text);
  return { wrap, box };
}

function ctlOptions() {
  const grid = ctlEl("div", "grid ctl-options");
  const v = ctl.view;
  const s = ctl.saved;

  // profile: a segmented control as the start card's (arrows move, click/Enter/Space picks)
  const seg = ctlEl("div", "segmented");
  seg.setAttribute("role", "radiogroup");
  seg.dataset.i18nAriaLabel = "ctl.profile";
  seg.setAttribute("aria-label", t("ctl.profile"));
  for (const p of ctlProfiles()) {
    const b = ctlEl("button");
    b.type = "button";
    b.setAttribute("role", "radio");
    b.dataset.fid = `profile-${p}`;
    setI18n(b, `ctl.profile.${p}`);
    setRadio(b, v.profile === p);
    b.addEventListener("click", () => {
      if (v.profile !== p) askProfile(p, b);
    });
    seg.append(b);
  }
  segmentedKeys(seg);
  const pf = ctlEl("div", "field ctl-profile");
  const pl = ctlEl("span", "ctl-flabel");
  setI18n(pl, "ctl.profile");
  pf.append(pl, seg);
  pf.classList.toggle("changed", v.profile !== s.profile);
  grid.append(pf);

  const [min, max] = ctl.info.sensitivity_range;
  const sens = ctlEl("input");
  sens.type = "number";
  sens.min = String(min);
  sens.max = String(max);
  sens.step = "0.05";
  // an invalid entry stays as typed (and red) across re-renders
  sens.value = ctl.badSens ? ctl.sensText : v.sensitivity;
  sens.dataset.fid = "opt-sensitivity";
  sens.classList.toggle("bad", ctl.badSens);
  sens.title = `${min}–${max}`;
  const sensField = ctlField("ctl.sensitivity", sens, "ctl-sens", v.sensitivity !== s.sensitivity);
  sens.addEventListener("input", () => {
    const val = sens.value.trim();
    const ok = /^\d+(\.\d+)?$/.test(val) && Number(val) >= min && Number(val) <= max;
    ctl.badSens = !ok;
    ctl.sensText = sens.value;
    sens.classList.toggle("bad", !ok);
    if (ok) ctlPush({ op: "set_option", key: "sensitivity", value: val });
    sensField.classList.toggle("changed", !ok || ctl.view.sensitivity !== s.sensitivity);
    updateSaveState();
  });
  grid.append(sensField);

  const center = ctlEl("select");
  for (const c of ctl.info.auto_center_values) center.append(textOption(c, CENTER_KEYS[c]));
  center.value = v.vehicle_auto_center;
  center.dataset.fid = "opt-center";
  const centerField = ctlField("ctl.vehicle_auto_center", center, "ctl-center", v.vehicle_auto_center !== s.vehicle_auto_center);
  center.addEventListener("change", () => {
    ctlPush({ op: "set_option", key: "vehicle_auto_center", value: center.value });
    centerField.classList.toggle("changed", ctl.view.vehicle_auto_center !== s.vehicle_auto_center);
    updateSaveState();
  });
  cselect(center);
  grid.append(centerField);

  for (const key of BOOL_OPTIONS) {
    const f = ctlEl("div", key === "enabled" ? "field ctl-check ctl-enabled" : "field ctl-check");
    f.append(ctlCheckbox(key).wrap);
    f.classList.toggle("changed", v[key] !== s[key]);
    grid.append(f);
  }
  return grid;
}

function ctlRow(a) {
  const keys = ctlBinding(ctl.view, a.key).keys;
  const savedKeys = ctlBinding(ctl.saved, a.key).keys;
  const label = ctlLabel(a.key);
  const row = ctlEl("li", "ctl-row");
  row.classList.toggle("changed", !sameKeys(keys, savedKeys));

  const name = ctlEl("span", "ctl-label", label);
  name.title = `${label} (${a.key})`;
  name.id = `ctl-l-${a.key}`;

  const cell = ctlEl("button", "keycell");
  cell.type = "button";
  cell.dataset.fid = `cell-${a.key}`;
  if (keys.length) {
    for (const k of keys) cell.append(ctlEl("span", "kchip", k));
  } else {
    const none = ctlEl("span", "kchip none");
    setI18n(none, "ctl.unbound");
    cell.append(none);
  }
  const keysText = keys.length ? keys.join(", ") : t("ctl.unbound");
  cell.setAttribute("aria-label", t("ctl.change", { action: label, keys: keysText }));
  cell.title = a.first_key_only ? t("ctl.single_key") : t("ctl.change", { action: label, keys: keysText });
  cell.addEventListener("click", () => openCapture(a.key, false, cell));

  const add = ctlEl("button", "icon-btn ctl-add", "+");
  add.type = "button";
  add.dataset.fid = `add-${a.key}`;
  add.setAttribute("aria-label", t("ctl.add", { action: label }));
  add.title = t("ctl.add", { action: label });
  add.addEventListener("click", () => openCapture(a.key, true, add));
  // larp reads only the first key of these: no second one can be added
  const addSlot = a.first_key_only || !keys.length ? ctlEl("span", "ctl-add-slot") : add;

  const rm = ctlEl("button", "link ctl-remove");
  rm.type = "button";
  rm.dataset.fid = `rm-${a.key}`;
  setI18n(rm, "ctl.remove");
  rm.setAttribute("aria-label", t("ctl.remove_label", { action: label }));
  rm.classList.toggle("invisible", !keys.length);
  rm.addEventListener("click", () => {
    ctlPush({ op: "unbind", action: a.key });
    ctlRender(`cell-${a.key}`);
  });

  row.append(name, cell, addSlot, rm);
  for (const k of keys) {
    const other = ctlConflicts(ctl.view, a.key, k);
    if (!other.length) continue;
    const w = ctlEl("div", "ctl-conflict");
    w.setAttribute("role", "status");
    setI18n(w, "ctl.conflict", { key: k, actions: other.map(ctlLabel).join(", ") });
    row.append(w);
  }
  return row;
}

function ctlBindings() {
  const wrap = ctlEl("div", "ctl-groups");
  for (const g of ctl.info.groups) {
    const box = ctlEl("div", "group ctl-group");
    const h = ctlEl("h3");
    setI18n(h, `ctl.group.${g}`);
    h.id = `ctl-g-${g}`;
    const list = ctlEl("ul", "ctl-rows");
    list.setAttribute("aria-labelledby", h.id);
    for (const a of ctl.info.actions.filter((x) => x.group === g)) list.append(ctlRow(a));
    box.append(h, list);
    wrap.append(box);
  }
  return wrap;
}

function renderControls() {
  const card = $("controls-card");
  const head = ctlEl("div", "card-head");
  const h = ctlEl("h2");
  setI18n(h, "ctl.heading");
  head.append(h);
  const parts = [head];
  if (ctl.error) {
    const e = ctlEl("div", "error");
    setI18n(e, "ctl.load_failed", { e: ctl.error });
    parts.push(e);
  } else if (ctl.saved) {
    const intro = ctlEl("div", "muted small ctl-intro");
    setI18n(intro, ctlLmb() ? "ctl.lmb_intro" : ctl.fileExists ? "ctl.intro" : "ctl.new_file");
    const running = ctlEl("div", "soft-warn ctl-running hidden");
    setI18n(running, "ctl.running");
    const disabled = ctlEl("div", "soft-warn ctl-disabled hidden");
    disabled.setAttribute("role", "note");
    setI18n(disabled, ctlLmb() ? "ctl.lmb_disabled_note" : "ctl.disabled_note");
    parts.push(intro, running, disabled, ctlOptions(), ctlBindings());
  }
  card.replaceChildren(...parts);
  ctlRunState();
}

// Re-renders and puts the focus back on the element with data-fid `fid` (or the one focused
// before, by its fid).
function ctlRender(fid) {
  const active = document.activeElement;
  const keep = fid || (active && $("controls-card").contains(active) ? active.dataset.fid : null);
  renderControls();
  updateSaveState();
  if (keep) {
    const target = $("controls-card").querySelector(`[data-fid="${keep}"]`);
    if (target && !target.disabled) target.focus();
  }
}

/* ---------- capture overlay ---------- */

// The larp name of a key event; null when larp has none for it.
function ctlKeyName(e) {
  const code = e.code;
  if (code && code !== "Unidentified") {
    // letters: Windows' virtual key follows the layout's letter (QWERTZ's Z key is VK_Z,
    // which larp reads), so a Latin letter in e.key wins over the US position
    if (/^Key[A-Z]$/.test(code) && /^[a-z]$/i.test(e.key)) return e.key.toUpperCase();
    return CODE_NAMES[code] || null;
  }
  const k = e.key || "";
  if (/^[a-z0-9]$/i.test(k)) return k.toUpperCase();
  if (KEY_FALLBACK[k]) return KEY_FALLBACK[k];
  return KEY_NAMES.find((n) => n.toLowerCase() === k.toLowerCase()) || null;
}

function captureOpen() {
  return !$("ctl-capture").classList.contains("hidden");
}

function openCapture(action, add, from) {
  if (ctlLocked() || ctl.capture) return;
  ctl.capture = { action, add, lastFocus: from };
  const label = ctlLabel(action);
  setI18n($("ctl-cap-title"), add ? "ctl.capture.title_add" : "ctl.capture.title", { action: label });
  setRaw($("ctl-cap-hint"), "");
  $("ctl-capture").classList.remove("hidden");
  $("ctl-cap-zone").focus();
  document.addEventListener("keydown", captureKey, true);
}

// Ends the capture with a larp name (null: cancelled).
function closeCapture(name) {
  const c = ctl.capture;
  if (!c) return;
  ctl.capture = null;
  document.removeEventListener("keydown", captureKey, true);
  $("ctl-capture").classList.add("hidden");
  if (name) {
    const n = ctlNormalize(name);
    const keys = c.add ? [...ctlBinding(ctl.view, c.action).keys] : [];
    if (!keys.includes(n)) keys.push(n);
    ctlPush({ op: "set_binding", action: c.action, keys });
    ctlRender(`cell-${c.action}`);
  } else if (c.lastFocus && document.body.contains(c.lastFocus)) {
    c.lastFocus.focus();
  } else {
    ctlRender(`cell-${c.action}`);
  }
}

// Every key goes to the capture while it is open: nothing acts on the page (Tab does not
// move the focus, F-keys do nothing), Esc cancels.
function captureKey(e) {
  e.preventDefault();
  e.stopPropagation();
  if (e.repeat) return;
  if (e.key === "Escape" || e.code === "Escape") {
    closeCapture(null);
    return;
  }
  const name = ctlKeyName(e);
  if (name) closeCapture(name);
  else setI18n($("ctl-cap-hint"), "ctl.capture.unknown", { key: e.code || e.key || "?" });
}

/* ---------- profile dialog ---------- */

function askProfile(profile, from) {
  if (ctlLocked()) return;
  ctl.confirm = { profile, lastFocus: from };
  const name = t(`ctl.profile.${profile}`);
  // the text of Modern names larp's default
  const text = ctlLmb() && profile !== "custom" ? "classic" : profile;
  setI18n($("ctl-confirm-text"), `ctl.confirm.${text}`, { profile: name });
  $("ctl-confirm").classList.remove("hidden");
  $("ctl-confirm-cancel").focus();
}

function closeConfirm(ok) {
  const c = ctl.confirm;
  if (!c) return;
  ctl.confirm = null;
  $("ctl-confirm").classList.add("hidden");
  if (ok) {
    ctlPush({ op: "set_profile", profile: c.profile });
    ctlRender(`profile-${c.profile}`);
  } else if (c.lastFocus && document.body.contains(c.lastFocus)) {
    c.lastFocus.focus();
  }
}

// The overlay closes on a mouse button's press: its release, auxclick and context menu then
// land on the page, so they are swallowed once (Mouse2's WebView2 menu offers Refresh, which
// would drop pending edits).
function swallowRelease() {
  const types = ["mouseup", "auxclick", "click", "contextmenu"];
  const stop = (e) => {
    e.preventDefault();
    e.stopPropagation();
  };
  const remove = () => types.forEach((t) => document.removeEventListener(t, stop, true));
  types.forEach((t) => document.addEventListener(t, stop, true));
  // contextmenu and auxclick follow the mouseup at once; a later click is the user's own
  const done = () => {
    document.removeEventListener("mouseup", done, true);
    setTimeout(remove, 300);
  };
  document.addEventListener("mouseup", done, true);
  setTimeout(remove, 5000); // a release that never comes (button held off-window)
}

// The mouse's back and forward buttons never navigate the launcher's page.
function blockMouseNavigation() {
  for (const type of ["mousedown", "mouseup", "auxclick"]) {
    document.addEventListener(type, (e) => {
      if (e.button === 3 || e.button === 4) e.preventDefault();
    }, true);
  }
}

function initControls() {
  blockMouseNavigation();
  const zone = $("ctl-cap-zone");
  zone.addEventListener("mousedown", (e) => {
    e.preventDefault();
    const name = MOUSE_NAMES[e.button];
    if (!name) return;
    swallowRelease();
    closeCapture(name);
  });
  zone.addEventListener("contextmenu", (e) => e.preventDefault());
  $("ctl-cap-esc").addEventListener("click", () => closeCapture("Esc"));
  $("ctl-cap-cancel").addEventListener("click", () => closeCapture(null));
  // the focus stays in the overlay
  $("ctl-capture").addEventListener("focusout", () => {
    setTimeout(() => {
      if (ctl.capture && !$("ctl-capture").contains(document.activeElement)) zone.focus();
    }, 0);
  });

  $("ctl-confirm-ok").addEventListener("click", () => closeConfirm(true));
  $("ctl-confirm-cancel").addEventListener("click", () => closeConfirm(false));
  $("ctl-confirm").addEventListener("mousedown", (e) => {
    if (e.target === $("ctl-confirm")) closeConfirm(false);
  });
  $("ctl-confirm").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeConfirm(false);
    } else if (e.key === "Tab") {
      const f = [$("ctl-confirm-cancel"), $("ctl-confirm-ok")];
      const i = f.indexOf(document.activeElement);
      f[(i + (e.shiftKey ? f.length - 1 : 1)) % f.length].focus();
      e.preventDefault();
    }
  });
}
