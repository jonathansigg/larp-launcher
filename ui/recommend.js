"use strict";

// "Empfohlene Einstellungen": a preview of what the backend recommends for this PC (label,
// current → new), each row with a checkbox (ticked at first); [Übernehmen] applies the ticked
// rows only (key and the value shown: the backend takes them from a fresh preview and refuses
// any other value). Locked while larp runs. A row with an adapted recommendation (src/adapted.rs)
// proposes the adapted value (the sparkle with the purple dot) with a source line, and can be
// switched back to the standard (hardware) recommendation.
// The marks of the recommended choices (the orange sparkle) take the adapted recommendations
// over the hardware ones (src/adapted.rs: learned from play.log or an AI answer): the sparkle
// with a dot, and a hint under the field with the reason, the hardware value and "Zurücksetzen".

const rec = {
  previews: [],
  selected: new Set(), // keys of the ticked rows
  standard: new Set(), // keys of adapted rows switched back to the standard recommendation
  busy: false,
  lastFocus: null,
  values: new Map(), // field id → the value recommended for this PC (recommended_values)
  adapted: new Map(), // field id → { adapted, hardware } of an adapted recommendation
};

// The sparkle of the "Empfohlene Einstellungen" button (one SVG in index.html), aria-hidden.
function recStar() {
  const svg = $("rec-btn").querySelector("svg").cloneNode(true);
  svg.setAttribute("class", "rec-star");
  svg.setAttribute("aria-hidden", "true");
  return svg;
}

// Marks the recommended choice of a field's <select> for the dropdown (cselect.js: the orange
// sparkle and "empfohlen"; the option text stays plain): data-rec and data-rec-note; a
// recommended number outside the words on the number choice ("empfohlen: 60"). Runs after
// labelChoices wrote the plain texts.
function markRecChoices(id, ctl) {
  const r = rec.values.has(id) ? rec.values.get(id) : null;
  const s = app.settings.get(id);
  const tc = titleChoiceOf(id);
  let found = false;
  const ad = rec.adapted.get(id) || null;
  const tip = ad ? recAdaptedWhy(ad.adapted) : null;
  for (const o of ctl.querySelectorAll("option[data-choice]")) {
    const hit = r !== null && (o.value === r || pendingValue(o.value, tc) === r);
    if (hit) found = true;
    recMark(o, hit ? t(ad ? "rec.mark_adapted" : "rec.mark") : null, tip);
  }
  recAdaptedHint(id, ad);
  const num = ctl.querySelector(`option[value="${NUM}"]`);
  if (!num || !s || !s.range) return;
  const [min, max] = s.range;
  setI18n(num, "field.number", { min, max });
  recMark(num, r !== null && !found && /^-?\d+$/.test(r) ? t(ad ? "rec.mark_adapted_value" : "rec.mark_value", { value: r }) : null, tip);
}

// Marks an <option> as recommended with the note the dropdown shows, or unmarks it (note null);
// `adapted`: the tooltip of an adapted recommendation's sparkle (cselect.js draws it with a dot).
function recMark(o, note, adapted) {
  if (note === null) {
    delete o.dataset.rec;
    delete o.dataset.recNote;
    delete o.dataset.recAdapted;
  } else {
    o.dataset.rec = "1";
    o.dataset.recNote = note;
    if (adapted) o.dataset.recAdapted = adapted;
    else delete o.dataset.recAdapted;
  }
}

// "9 Dec" in the UI language (the dialog's source lines).
function recDayShort(date) {
  const d = new Date(`${date}T12:00:00`);
  if (Number.isNaN(d.getTime())) return date;
  return d.toLocaleDateString(currentLang, { day: "numeric", month: "short" });
}

// "09.12." in the UI language.
function recDay(date) {
  const d = new Date(`${date}T12:00:00`);
  if (Number.isNaN(d.getTime())) return date;
  return d.toLocaleDateString(currentLang, { day: "2-digit", month: "2-digit" });
}

// "Angepasst aufgrund deiner Logs vom 09.12." / "… der KI-Analyse (Claude Code) vom 09.12."
function recAdaptedWhy(a) {
  return a.source === "ai"
    ? t("rec.adapted_ai", { date: recDay(a.date), agent: a.agent || "AI" })
    : t("rec.adapted_log", { date: recDay(a.date) });
}

// The reason of an adapted recommendation: the AI's own words, or the log finding's title.
function recAdaptedReason(a) {
  if (a.reason) return a.reason;
  if (a.finding) {
    const k = `perf.f.${a.finding}.title`;
    const text = t(k);
    if (text !== k) return text;
  }
  return "";
}

// The hint under a field with an adapted recommendation (`ad`; null removes it): why, the
// hardware recommendation, "Zurücksetzen".
function recAdaptedHint(id, ad) {
  const f = app.fields.get(id);
  if (!f) return;
  let hint = f.querySelector(".rec-adapted-hint");
  if (!ad) {
    if (hint) hint.remove();
    return;
  }
  if (!hint) {
    hint = document.createElement("div");
    hint.className = "rec-adapted-hint";
    f.append(hint);
  }
  const a = ad.adapted;
  const s = app.settings.get(id);
  const key = s ? s.key : "";
  const why = document.createElement("span");
  const reason = recAdaptedReason(a);
  why.textContent = `${recAdaptedWhy(a)}${reason ? ` – ${reason}` : ""}`;
  const hw = document.createElement("span");
  hw.className = "rec-adapted-hw";
  hw.textContent = ad.hardware != null ? t("rec.adapted_hw", { value: valueText(key, ad.hardware) }) : t("rec.adapted_no_hw");
  const reset = document.createElement("button");
  reset.type = "button";
  reset.className = "link small";
  reset.textContent = t("rec.adapted_reset");
  reset.addEventListener("click", async () => {
    try {
      await invoke("adapted_reset", { key });
    } catch (e) {
      toast(errText(e), true);
    }
    await loadRecommended();
  });
  const top = document.createElement("div");
  top.className = "rec-adapted-why";
  top.append(recStar(), why);
  const row = document.createElement("div");
  row.className = "rec-adapted-row";
  row.append(hw, reset);
  hint.replaceChildren(top, row);
  hint.title = why.textContent;
}

// The recommended value of every field for this PC (also those already set), after the
// settings (re)loaded; the choices are marked again.
async function loadRecommended() {
  let list = [];
  try {
    if (app.loaded) list = await invoke("recommended_values");
  } catch (e) {
    console.error(e);
  }
  const idOf = (r) => (r.store === "settings" ? `g|${r.section}|${r.key}` : `s|${r.store}|${r.key}`);
  rec.values = new Map(list.map((r) => [idOf(r), r.value]));
  rec.adapted = new Map(list.filter((r) => r.adapted).map((r) => [idOf(r), { adapted: r.adapted, hardware: r.hardware ?? null }]));
  for (const [id, f] of app.fields) labelChoices(id, f.querySelector(".ctl"));
  if (typeof afxAdaptedSync === "function") afxAdaptedSync();
  prepRefresh(); // prepare.js: the count on the Start page
}

function recOpen() {
  return !$("rec-modal").classList.contains("hidden");
}

function renderRecButton() {
  const btn = $("rec-btn");
  const locked = app.running || app.updating;
  btn.disabled = locked;
  btn.title = t(locked ? runningKey("rec.running") : "rec.button");
  if (recOpen()) $("rec-apply").disabled = locked || rec.busy || rec.selected.size === 0;
}

// The value a dialog row shows and applies: the standard recommendation when the user switched
// an adapted row back, else the proposed one (adapted over hardware).
function recRowValue(p) {
  return p.standard != null && rec.standard.has(p.rec.key) ? p.standard : p.rec.value;
}

// A row's label: the UI text of its key, else the settings field's label, else the backend's.
function recRowLabel(p) {
  if (p.label_key) return t(p.label_key);
  const id = p.rec.store === "settings" ? `g|${p.rec.section}|${p.rec.key}` : `s|${p.rec.store}|${p.rec.key}`;
  if (app.settings && app.settings.has(id)) return fieldText(id).label || p.label || p.rec.key;
  return p.label || p.rec.key;
}

// "From your last session's performance analysis, 9 Dec" / "Suggested by Claude Code, 9 Dec".
function recSourceLine(a) {
  return a.source === "ai"
    ? t("rec.src_ai", { agent: a.agent || "AI", date: recDayShort(a.date) })
    : t("rec.src_log", { date: recDayShort(a.date) });
}

function recRow(p) {
  const li = document.createElement("li");
  li.classList.toggle("off", !rec.selected.has(p.rec.key));
  const key = p.rec.key;
  const useAdapted = p.adapted && !(p.standard != null && rec.standard.has(key));
  li.classList.toggle("adapted", !!useAdapted);
  // the checkbox's name is the setting, its description the change (read with it)
  const check = document.createElement("label");
  check.className = "check rec-check";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = rec.selected.has(key);
  box.dataset.key = key;
  box.setAttribute("aria-describedby", p.adapted ? `rec-c-${key} rec-s-${key}` : `rec-c-${key}`);
  box.addEventListener("change", () => {
    if (box.checked) rec.selected.add(key);
    else rec.selected.delete(key);
    li.classList.toggle("off", !box.checked);
    renderRecButton();
  });
  const mark = document.createElement("span");
  mark.className = "box";
  mark.setAttribute("aria-hidden", "true");
  const label = document.createElement("span");
  label.className = "rec-label";
  label.textContent = recRowLabel(p);
  label.title = key;
  check.append(box, mark, label);
  const change = document.createElement("span");
  change.className = "rec-change";
  change.id = `rec-c-${key}`;
  const from = document.createElement("span");
  from.className = "rec-from";
  from.textContent = valueText(key, p.current);
  const arrow = document.createElement("span");
  arrow.className = "rec-arrow";
  arrow.textContent = "→";
  const to = document.createElement("span");
  to.className = "rec-to";
  if (useAdapted) {
    // the sparkle with the purple dot, as on the settings fields
    const m = document.createElement("span");
    m.className = "rec-adapted-mark";
    m.title = recAdaptedWhy(p.adapted);
    m.append(recStar());
    to.append(m, valueText(key, recRowValue(p)));
  } else to.append(recStar(), valueText(key, recRowValue(p)));
  change.append(from, arrow, to);
  li.append(check, change);
  if (p.adapted) li.append(recSourceRow(p, useAdapted));
  return li;
}

// The line under an adapted row: where the value comes from (or, switched back, that the
// standard recommendation is used) and the switch between the two.
function recSourceRow(p, useAdapted) {
  const key = p.rec.key;
  const row = document.createElement("div");
  row.className = "rec-src";
  row.id = `rec-s-${key}`;
  const text = document.createElement("span");
  text.className = "rec-src-text";
  const reason = recAdaptedReason(p.adapted);
  text.textContent = useAdapted ? `${recSourceLine(p.adapted)}${reason ? ` – ${reason}` : ""}` : t("rec.src_standard");
  text.title = text.textContent;
  row.append(text);
  if (p.standard != null) {
    const sw = document.createElement("button");
    sw.type = "button";
    sw.className = "link small rec-src-switch";
    sw.textContent = useAdapted
      ? t("rec.use_standard", { value: valueText(key, p.standard) })
      : t("rec.use_adapted", { value: valueText(key, p.rec.value) });
    sw.addEventListener("click", () => {
      if (rec.standard.has(key)) rec.standard.delete(key);
      else rec.standard.add(key);
      renderRecDialog();
      const again = document.querySelector(`#rec-s-${CSS.escape(key)} .rec-src-switch`);
      if (again) again.focus();
    });
    row.append(sw);
  }
  return row;
}

function renderRecDialog() {
  const list = $("rec-list");
  list.replaceChildren(...rec.previews.map(recRow));
  list.classList.toggle("hidden", rec.previews.length === 0);
  $("rec-empty").classList.toggle("hidden", rec.previews.length !== 0 || rec.busy);
  const hw = app.hw;
  const intro = $("rec-intro");
  if (rec.busy) setI18n(intro, "rec.loading");
  else if (hw && hw.gpu_name) setI18n(intro, "rec.intro", { gpu: hw.gpu_name, vram: gib(hw.vram_gib) });
  else setRaw(intro, "");
  const notes = $("rec-notes");
  notes.replaceChildren();
  const note = (key, params) => {
    const d = document.createElement("div");
    setI18n(d, key, params);
    notes.append(d);
  };
  const fit = !rec.busy && screenFitNote();
  if (fit) note(fit.key, fit.params);
  if (!rec.busy && rec.previews.length && changedIds().length) note("rec.discard");
  $("rec-apply").classList.toggle("hidden", !rec.busy && rec.previews.length === 0);
  setI18n($("rec-cancel"), !rec.busy && rec.previews.length === 0 ? "rec.close" : "rec.cancel");
  renderRecButton();
}

async function openRecommend() {
  if (app.running || app.updating || recOpen()) return;
  rec.lastFocus = document.activeElement;
  rec.previews = [];
  rec.selected = new Set();
  rec.standard = new Set();
  rec.busy = true;
  $("rec-modal").classList.remove("hidden");
  renderRecDialog();
  $("rec-cancel").focus();
  try {
    rec.previews = await invoke("preview_recommendations");
    rec.selected = new Set(rec.previews.map((p) => p.rec.key));
  } catch (e) {
    closeRecommend();
    toast(t("rec.failed", { e: errText(e) }), true);
    return;
  } finally {
    rec.busy = false;
  }
  renderRecDialog();
  (rec.previews.length ? $("rec-apply") : $("rec-cancel")).focus();
}

function closeRecommend() {
  if (!recOpen()) return;
  $("rec-modal").classList.add("hidden");
  if (rec.lastFocus && rec.lastFocus.focus) rec.lastFocus.focus();
}

async function applyRecommend() {
  // exactly what the dialog shows for the ticked rows
  const picks = rec.previews.filter((p) => rec.selected.has(p.rec.key)).map((p) => ({ key: p.rec.key, value: recRowValue(p) }));
  if (rec.busy || app.running || !picks.length) return;
  rec.busy = true;
  renderRecButton();
  try {
    await invoke("apply_recommendations", { picks });
    closeRecommend();
    toast(t("rec.applied"));
    await loadSettings();
  } catch (e) {
    toast(errText(e), true);
  } finally {
    rec.busy = false;
    renderRecButton();
  }
}

function initRecommend() {
  // the console's "Empfohlen" badge gets the sparkle, inside it before the text
  for (const b of document.querySelectorAll("#console-seg .badge")) b.prepend(recStar());
  $("rec-btn").addEventListener("click", openRecommend);
  $("rec-cancel").addEventListener("click", closeRecommend);
  $("rec-x").addEventListener("click", closeRecommend);
  $("rec-apply").addEventListener("click", applyRecommend);
  $("rec-modal").addEventListener("mousedown", (e) => {
    if (e.target === $("rec-modal")) closeRecommend();
  });
  $("rec-modal").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      closeRecommend();
    } else if (e.key === "Tab") {
      // keep the focus inside the dialog
      const f = [...$("rec-modal").querySelectorAll("button:not(:disabled):not(.hidden), input:not(:disabled)")];
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
}
