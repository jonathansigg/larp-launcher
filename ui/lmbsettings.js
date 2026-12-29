"use strict";

// The Settings page while larp-more-better is the selected engine (src/lmb_settings.rs):
// lmb_load_settings and lmb_save_settings change the settings it shares with larp in its lmb.toml.
// larp's cards are hidden then (style.css, body.engine-lmb) and nothing of theirs is loaded into
// or saved from here. The labels are larp's (larpText in app.js); an explanation is shown only for
// the game's own fields, as larp's other ones describe larp.
// app.js calls lsetDirty() / lsetBad() in updateSaveState(), lsetSave() in save(), lsetRender() on
// Discard and a language switch; the controller options are a card of the Controls page, and
// lmbpages.js has the one of the Mods page. lmb.js calls lsetSync() with every render.

const LSET = {
  data: null, // lmb_load_settings
  cur: new Map(), // option id → pending value, only the changed ones
  bad: new Set(), // ids with a number out of range
  loadedFor: "", // the install the data is from; "": not loaded
  seq: 0,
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
const LSET_ZERO = { frame_rate: "val.no_limit", hdr_max_nits: "val.auto", stream_budget: "val.auto" };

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
  const larp = larpText(o.text);
  // the start options have the launcher's own texts
  return larp ? larp.label : t(`opt.${o.text}`);
}

function lsetWord(o, value) {
  if (value === "0" && hasOwn(LSET_ZERO, o.text)) return t(LSET_ZERO[o.text]);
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
  if (o.kind !== "int") {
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
  num.step = "1";
  num.placeholder = `${o.min}–${o.max}`;
  num.setAttribute("aria-labelledby", labelId);
  num.disabled = locked;
  num.value = value === word ? "" : value;
  const check = () => {
    const v = num.value.trim();
    const ok = /^(0|-?[1-9]\d*)$/.test(v) && Number(v) >= o.min && Number(v) <= o.max;
    num.classList.toggle("bad", !ok);
    changed(v, ok);
  };
  num.addEventListener("input", check);
  if (word !== null) {
    const sel = select([[word, lsetWord(o, word)], ["#", t("field.number", { min: o.min, max: o.max })]]);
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
  label.id = `lset-${o.id.replace(".", "-")}`;
  label.textContent = lsetLabel(o);
  const larp = larpText(o.text);
  const help = larp && defaultMeaning(o.text).game ? larp.about : "";
  label.title = help ? `${o.id}: ${help}` : o.id;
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
  for (const group of ["display", "graphics", "untested", "controller"]) {
    const list = options.filter((o) => o.group === group);
    // an invalid number is not kept over a language switch
    for (const o of list) if (o.kind === "int" && LSET.cur.has(o.id) && !lsetNumberOk(o)) LSET.cur.delete(o.id);
    $(`lset-${group}`).replaceChildren(...list.map(lsetField));
    $(`lset-${group}-card`).classList.toggle("hidden", !list.length);
  }
  updateSaveState();
}

function lsetNumberOk(o) {
  const v = LSET.cur.get(o.id);
  return v === "default" ? o.default === "default" : /^-?\d+$/.test(v) && Number(v) >= o.min && Number(v) <= o.max;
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
  $("lset-more-toggle").addEventListener("click", () => {
    const open = $("lset-untested").classList.toggle("hidden") === false;
    $("lset-more-toggle").setAttribute("aria-expanded", String(open));
    $("lset-more-arrow").classList.toggle("open", open);
  });
  // its own window may have written meanwhile
  window.addEventListener("focus", () => {
    lsetSync(true);
    if (engine() === "lmb" && nav.page === "controls") ctlSync(true);
  });
});
