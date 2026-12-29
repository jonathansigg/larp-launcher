"use strict";

// The Settings page while larp-more-better is the selected engine (src/lmb_settings.rs):
// lmb_load_settings and lmb_save_settings change the settings in its lmb.toml. larp's cards are
// hidden then (style.css, body.engine-lmb) and nothing of theirs is loaded into or saved from here.
// The labels are larp's where both have the setting (larpText in app.js), else the launcher's own
// (lmb-texts.js); larp's explanation is shown only for the game's own fields, as its other ones
// describe larp.
// app.js calls lsetDirty() / lsetBad() in updateSaveState(), lsetSave() in save(), lsetRender() on
// Discard and a language switch; the controller options are a card of the Controls page, and
// lmbpages.js has the one of the Mods page. lmb.js calls lsetSync() with every render.

const LSET = {
  data: null, // lmb_load_settings
  cur: new Map(), // option id → pending value, only the changed ones
  bad: new Set(), // ids with a number out of range
  loadedFor: "", // the install the data is from; "": not loaded
  seq: 0,
  open: new Set(), // the folded cards the user opened
};
// larp-more-better's words for what larp has a text for
const LSET_WORDS = { perf: "performance", "ultra-perf": "ultra performance", "ultra-quality": "ultra quality" };
const LSET_KEYS = { match_monitor: "val.monitor", fullscreen: "val.fullscreen", default: "val.default_game" };
const LSET_NAMES = {
  xess: "XeSS",
  dlss_streamline: "DLSS (Streamline)",
  dlss_ngx: "DLSS (NGX)",
  reflex: "Reflex",
  reflex_boost: "Reflex + Boost",
  frame_warp: "Frame Warp",
  square_dpad_down: "□ / X + ↓",
  stick_clicks: "L3 + R3",
  steam_grip: "Steam Grip",
  steam: "Steam",
};
// what 0 means for a number, by the option's text name
const LSET_ZERO = {
  frame_rate: "val.no_limit",
  hdr_max_nits: "val.auto",
  stream_budget: "val.auto",
  card_budget: "val.auto",
  background_fps: "val.no_limit",
  first_person_fov: "val.default_game",
};
// what "default" means where it is not the game's value
const LSET_DEFAULT = { language: "val.auto" };
const LSET_OWN_DEFAULT = ["dlss_preset", "rr_mode", "rr_preset", "ui_half", "nvapi_cvv", "pipeline_wait", "panel_scale", "panel_opacity", "panel_color"];
const LSET_GROUPS = ["display", "graphics", "start", "overlay", "hdr", "experimental", "untested"];
// the cards that start closed
const LSET_CLOSED = ["hdr", "experimental", "untested"];

const lsetDirty = () => LSET.cur.size > 0;
const lsetBad = () => LSET.bad.size > 0;
const lsetInstall = () => (LMB.info && LMB.info.installed ? `${LMB.info.installed}|${LMB.info.dir}` : "");

// Loads the options when the page needs them; `again` also when it has them, unless edits are open.
function lsetSync(again) {
  if (engine() !== "lmb" || !["settings", "controls", "mods"].includes(nav.page) || !lsetInstall() || lsetDirty() || app.saving) return;
  if (again || LSET.loadedFor !== lsetInstall()) lsetLoad();
}

async function lsetLoad() {
  const seq = ++LSET.seq;
  LSET.loadedFor = lsetInstall();
  let data;
  try {
    data = await invoke("lmb_load_settings");
  } catch (e) {
    data = { file: "", options: [], error: errText(e) };
  }
  if (seq !== LSET.seq || lsetDirty()) return;
  // the same as shown: the fields, and a focus in them, stay
  if (JSON.stringify(data) === JSON.stringify(LSET.data)) return;
  LSET.data = data;
  lsetRender();
}

function lsetLabel(o) {
  const own = lsetOwn(o);
  const larp = larpText(o.text);
  // the start options have the launcher's own texts
  return own ? own[0] : larp ? larp.label : t(`opt.${o.text}`);
}

// [label, explanation] from lmb-texts.js, or null
const lsetOwn = (o) => (hasOwn(LMB_TEXT, o.text) ? LMB_TEXT[o.text][currentLang] || LMB_TEXT[o.text].en : null);

function lsetHelp(o) {
  const own = lsetOwn(o);
  if (own) return own[1];
  if (["console", "stream_budget"].includes(o.text)) return t(`opt.${o.text}.help`);
  const larp = larpText(o.text);
  return larp && defaultMeaning(o.text).game ? larp.about : "";
}

// "2" as "2: name (2560x1440)"; the numbers are larp-more-better's (screen.rs numbered())
function lsetScreen(value) {
  const n = value === "primary" ? 1 : Number(value);
  const list = LSET.data.screens;
  const s = list[n - 1];
  const main = t("screen.main");
  const label = value === "primary" ? main.charAt(0).toUpperCase() + main.slice(1) : t("lset.screen_n", { n: value });
  if (s) return `${label}: ${s.name || t("screen.unnamed")} (${s.width}x${s.height})`;
  return n !== 1 && list.length ? t("lset.screen_gone", { n: value }) : label;
}

function lsetWord(o, value) {
  if (o.text === "monitor") return lsetScreen(value);
  if (value === "0" && hasOwn(LSET_ZERO, o.text)) return t(LSET_ZERO[o.text]);
  if (value === "default" && hasOwn(LSET_DEFAULT, o.text)) return t(LSET_DEFAULT[o.text]);
  if (value === "default" && (o.group === "hdr" || LSET_OWN_DEFAULT.includes(o.text))) return t("val.default");
  const key = [`${o.text}:${value}`, value].find((k) => hasOwn(LMB_WORD, k));
  // a letter or "small" may also be a word of larp's options
  if (key && (key !== value || lsetOwn(o) || ["language", "console"].includes(o.text))) {
    const word = LMB_WORD[key];
    return typeof word === "string" ? word : word[currentLang] || word.en;
  }
  if (hasOwn(LSET_KEYS, value)) return t(LSET_KEYS[value]);
  if (hasOwn(LSET_NAMES, value)) return LSET_NAMES[value];
  return localNumber(choiceText(hasOwn(LSET_WORDS, value) ? LSET_WORDS[value] : value));
}

const lsetValue = (o) => (LSET.cur.has(o.id) ? LSET.cur.get(o.id) : o.value);

function lsetOption(value, text) {
  const e = document.createElement("option");
  e.value = value;
  e.textContent = text;
  return e;
}

function lsetControl(o, labelId, changed) {
  const box = document.createElement("div");
  box.className = "ctl";
  const value = lsetValue(o);
  const locked = !!o.fixed;
  const select = (list) => {
    const sel = document.createElement("select");
    for (const [v, text] of list) sel.append(lsetOption(v, text));
    sel.setAttribute("aria-labelledby", labelId);
    sel.disabled = locked;
    box.append(sel);
    return sel;
  };
  if (o.kind !== "int" && o.kind !== "number") {
    const sel = select(o.choices.map((c) => [c, lsetWord(o, c)]));
    sel.value = value;
    sel.addEventListener("change", () => changed(sel.value, true));
    cselect(sel);
    return box;
  }
  // a number, beside the word it has for "nothing set"
  const word = o.default === "default" ? "default" : hasOwn(LSET_ZERO, o.text) ? "0" : null;
  const num = document.createElement("input");
  num.type = "number";
  num.min = String(o.min);
  num.max = String(o.max);
  num.step = String(o.step);
  num.placeholder = localNumber(`${o.min}–${o.max}`);
  num.setAttribute("aria-labelledby", labelId);
  num.disabled = locked;
  num.value = value === word ? "" : value;
  const check = () => {
    const v = num.value.trim();
    const ok = lsetNumber(o, v);
    num.classList.toggle("bad", !ok);
    changed(v, ok);
  };
  num.addEventListener("input", check);
  if (word !== null) {
    const sel = select([[word, lsetWord(o, word)], ["#", localNumber(t("field.number", { min: o.min, max: o.max }))]]);
    sel.value = value === word ? word : "#";
    num.classList.toggle("hidden", value === word);
    sel.addEventListener("change", () => {
      const own = sel.value === "#";
      num.classList.toggle("hidden", !own);
      num.classList.remove("bad");
      if (own) {
        check();
        num.focus();
      } else changed(word, true);
    });
    cselect(sel);
  }
  box.append(num);
  return box;
}

function lsetField(o) {
  const f = document.createElement("div");
  f.className = "field resettable";
  const label = document.createElement("label");
  label.id = `lset-${o.id.replaceAll(".", "-")}`;
  label.textContent = lsetLabel(o);
  const help = lsetHelp(o);
  label.title = help ? `${o.id}: ${help}` : o.id;
  f.dataset.id = o.id;
  f.dataset.search = `${label.textContent} ${o.id} ${help}`.toLowerCase();
  const reset = document.createElement("button");
  reset.type = "button";
  reset.className = "icon-btn reset-btn";
  reset.textContent = "↺";
  reset.title = t("field.reset");
  reset.setAttribute("aria-label", t("field.reset_named", { label: label.textContent }));
  const mark = () => {
    f.classList.toggle("changed", LSET.cur.has(o.id));
    reset.classList.toggle("invisible", lsetValue(o) === o.default || !!o.fixed);
  };
  const changed = (value, ok) => {
    if (value === o.value) LSET.cur.delete(o.id);
    else LSET.cur.set(o.id, value);
    if (ok) LSET.bad.delete(o.id);
    else LSET.bad.add(o.id);
    mark();
    updateSaveState();
    lsetHint();
  };
  let ctl = lsetControl(o, label.id, changed);
  reset.addEventListener("click", () => {
    changed(o.default, true);
    const fresh = lsetControl(o, label.id, changed);
    ctl.replaceWith(fresh);
    ctl = fresh;
    const c = fresh.querySelector(".cs-trigger, input");
    if (c) c.focus();
  });
  f.append(label, ctl, reset);
  if (help) {
    const line = document.createElement("div");
    line.className = "help";
    line.textContent = help;
    f.append(line);
  }
  if (o.fixed) {
    f.classList.add("locked");
    const hint = document.createElement("div");
    hint.className = "lock-hint";
    hint.textContent = t("lset.fixed", { env: o.fixed });
    f.append(hint);
  }
  mark();
  return f;
}

// Shows the loaded values; open edits are dropped unless `keep` (a language switch).
function lsetRender(keep) {
  if (!keep) LSET.cur.clear();
  LSET.bad.clear();
  const data = LSET.data;
  const options = data ? data.options : [];
  setRaw($("lset-error"), (data && data.error) || "");
  $("lset-error").classList.toggle("hidden", !(data && data.error));
  setRaw($("lset-file"), data ? data.file : "");
  for (const group of [...LSET_GROUPS, "controller"]) {
    const list = options.filter((o) => o.group === group);
    // an invalid number is not kept over a language switch
    for (const o of list) {
      if ((o.kind === "int" || o.kind === "number") && LSET.cur.has(o.id) && !lsetNumberOk(o)) LSET.cur.delete(o.id);
    }
    $(`lset-${group}`).replaceChildren(...list.map(lsetField));
  }
  // on the Controls page, so the search leaves it alone
  $("lset-controller-card").classList.toggle("hidden", !options.some((o) => o.group === "controller"));
  $("lset-search").classList.toggle("hidden", !options.length);
  lsetPresets();
  lsetHint();
  lsetFilter();
  updateSaveState();
}

const lsetNumberOk = (o) => LSET.cur.get(o.id) === o.default || lsetNumber(o, LSET.cur.get(o.id));

function lsetNumber(o, text) {
  if (!/^-?\d+(\.\d+)?$/.test(text) || (o.step === 1 && !/^(0|-?[1-9]\d*)$/.test(text))) return false;
  const steps = Number(text) / o.step;
  return Number(text) >= o.min && Number(text) <= o.max && Math.abs(steps - Math.round(steps)) < 1e-6;
}

// larp-more-better's own presets: choosing one fills the fields, nothing is written before Save.
function lsetPresets() {
  const sel = document.createElement("select");
  const presets = (LSET.data && LSET.data.presets) || [];
  sel.append(lsetOption("", t("lset.preset_pick")), ...presets.map((p) => lsetOption(p.name, p.name)));
  sel.setAttribute("aria-labelledby", "lset-preset-label");
  sel.addEventListener("change", () => {
    const preset = presets.find((p) => p.name === sel.value);
    if (!preset) return;
    for (const [id, value] of preset.values) {
      const o = LSET.data.options.find((x) => x.id === id);
      if (!o || o.fixed) continue;
      if (value === o.value) LSET.cur.delete(id);
      else LSET.cur.set(id, value);
    }
    lsetRender(true);
    toast(t("lset.preset_done", { name: preset.name }));
  });
  $("lset-preset").replaceChildren(sel);
  cselect(sel);
}

// The screen's size as larp-more-better's launcher takes it for "like the monitor"
// (clamp_match_monitor in its frontier.rs).
function lsetMonitorSize([w, h], seriesS) {
  if (!seriesS && ["1920x1200", "2560x1600"].includes(`${w}x${h}`)) return [w, h];
  const wide = w * 9;
  const tall = h * 16;
  const near = wide !== tall && Math.abs(wide - tall) * 100 < tall;
  if (w * 10 !== h * 16 && !near && !(seriesS && wide > tall)) return [w, h];
  const cap = seriesS && wide > tall ? [Math.min(w, 2560), Math.min(h, 1440)] : [w, h];
  return [[3840, 2160], [2560, 1440], [1920, 1080], [1664, 936]].find((m) => m[0] <= cap[0] && m[1] <= cap[1]) || [1280, 720];
}

// The render size under the upscaler mode, where the output size is known.
function lsetHint() {
  const f = document.querySelector('#lset [data-id$="upscaler_mode"]');
  if (!f) return;
  const now = (section, key) => lsetValue(LSET.data.options.find((o) => o.id === `${section}.${key}`));
  let out = parseResolution(now("display", "resolution"));
  if (!out) {
    const n = now("display", "monitor") === "primary" ? 1 : Number(now("display", "monitor"));
    const s = LSET.data.screens[n - 1] || (n === 1 && app.hw && app.hw.monitor);
    if (s && s.width && s.height) out = lsetMonitorSize([s.width, s.height], now("meta", "console") === "series-s");
  }
  const mode = now("graphics", "upscaler_mode");
  const scale = UPSCALER_SCALE[hasOwn(LSET_WORDS, mode) ? LSET_WORDS[mode] : mode];
  let hint = f.querySelector(".render-hint");
  if (!hint) {
    hint = document.createElement("div");
    hint.className = "render-hint";
    f.append(hint);
  }
  const show = out && scale && now("graphics", "upscaler") !== "off";
  hint.textContent = show ? t("render.hint", { size: renderSize(out[0], out[1], scale).join("x"), out: out.join("x") }) : "";
}

// Shows the fields that match the search; a match opens its card.
function lsetFilter() {
  const words = $("lset-search").value.toLowerCase().split(/\s+/).filter(Boolean);
  let any = false;
  for (const group of LSET_GROUPS) {
    const box = $(`lset-${group}`);
    let found = 0;
    for (const f of box.children) {
      const hit = words.every((w) => f.dataset.search.includes(w));
      f.classList.toggle("hidden", !hit);
      if (hit) found++;
    }
    any = any || found > 0;
    $(`lset-${group}-card`).classList.toggle("hidden", !found);
    if (LSET_CLOSED.includes(group)) lsetFold(group, words.length > 0 || LSET.open.has(group));
  }
  $("lset-none").classList.toggle("hidden", any || !words.length);
  document.querySelector("#lset .lset-preset").classList.toggle("hidden", words.length > 0);
}

function lsetFold(group, open) {
  const toggle = document.querySelector(`#lset-${group}-card .lset-toggle`);
  $(`lset-${group}`).classList.toggle("hidden", !open);
  toggle.setAttribute("aria-expanded", String(open));
  toggle.querySelector(".arrow").classList.toggle("open", open);
}

async function lsetSave() {
  const changes = [...LSET.cur].map(([id, value]) => ({ id, value }));
  if (!changes.length) return;
  await invoke("lmb_save_settings", { changes });
  LSET.cur.clear();
  LSET.data = null;
  await lsetLoad();
}

document.addEventListener("DOMContentLoaded", () => {
  $("lset-open").addEventListener("click", () => lmbOpen(false));
  $("lset-search").addEventListener("input", lsetFilter);
  for (const group of LSET_CLOSED) {
    document.querySelector(`#lset-${group}-card .lset-toggle`).addEventListener("click", () => {
      const open = $(`lset-${group}`).classList.contains("hidden");
      if (open) LSET.open.add(group);
      else LSET.open.delete(group);
      lsetFold(group, open);
    });
  }
  // its own window may have written meanwhile
  window.addEventListener("focus", () => {
    lsetSync(true);
    if (engine() === "lmb" && nav.page === "controls") ctlSync(true);
  });
});
