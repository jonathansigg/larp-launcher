"use strict";

// "Empfohlene Einstellungen": a preview of what the backend recommends for this PC (label,
// current → new), each row with a checkbox (ticked at first); [Übernehmen] applies the ticked
// rows only (by key: the backend takes them from a fresh preview). Locked while larp runs.

const rec = {
  previews: [],
  selected: new Set(), // keys of the ticked rows
  busy: false,
  lastFocus: null,
  values: new Map(), // field id → the value recommended for this PC (recommended_values)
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
  for (const o of ctl.querySelectorAll("option[data-choice]")) {
    const hit = r !== null && (o.value === r || pendingValue(o.value, tc) === r);
    if (hit) found = true;
    recMark(o, hit ? t("rec.mark") : null);
  }
  const num = ctl.querySelector(`option[value="${NUM}"]`);
  if (!num || !s || !s.range) return;
  const [min, max] = s.range;
  setI18n(num, "field.number", { min, max });
  recMark(num, r !== null && !found && /^-?\d+$/.test(r) ? t("rec.mark_value", { value: r }) : null);
}

// Marks an <option> as recommended with the note the dropdown shows, or unmarks it (note null).
function recMark(o, note) {
  if (note === null) {
    delete o.dataset.rec;
    delete o.dataset.recNote;
  } else {
    o.dataset.rec = "1";
    o.dataset.recNote = note;
  }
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
  rec.values = new Map(list.map((r) => [r.store === "settings" ? `g|${r.section}|${r.key}` : `s|${r.store}|${r.key}`, r.value]));
  for (const [id, f] of app.fields) labelChoices(id, f.querySelector(".ctl"));
}

function recOpen() {
  return !$("rec-modal").classList.contains("hidden");
}

function renderRecButton() {
  const btn = $("rec-btn");
  const locked = app.running || app.updating;
  btn.disabled = locked;
  btn.title = t(locked ? "rec.running" : "rec.button");
  if (recOpen()) $("rec-apply").disabled = locked || rec.busy || rec.selected.size === 0;
}

function recRow(p) {
  const li = document.createElement("li");
  li.classList.toggle("off", !rec.selected.has(p.rec.key));
  // the checkbox's name is the setting, its description the change (read with it)
  const check = document.createElement("label");
  check.className = "check rec-check";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = rec.selected.has(p.rec.key);
  box.dataset.key = p.rec.key;
  box.setAttribute("aria-describedby", `rec-c-${p.rec.key}`);
  box.addEventListener("change", () => {
    if (box.checked) rec.selected.add(p.rec.key);
    else rec.selected.delete(p.rec.key);
    li.classList.toggle("off", !box.checked);
    renderRecButton();
  });
  const mark = document.createElement("span");
  mark.className = "box";
  mark.setAttribute("aria-hidden", "true");
  const label = document.createElement("span");
  label.className = "rec-label";
  label.textContent = t(p.label_key);
  label.title = p.rec.key;
  check.append(box, mark, label);
  const change = document.createElement("span");
  change.className = "rec-change";
  change.id = `rec-c-${p.rec.key}`;
  const from = document.createElement("span");
  from.className = "rec-from";
  from.textContent = valueText(p.rec.key, p.current);
  const arrow = document.createElement("span");
  arrow.className = "rec-arrow";
  arrow.textContent = "→";
  const to = document.createElement("span");
  to.className = "rec-to";
  to.append(recStar(), valueText(p.rec.key, p.rec.value));
  change.append(from, arrow, to);
  li.append(check, change);
  return li;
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
  const note = (key) => {
    const d = document.createElement("div");
    setI18n(d, key);
    notes.append(d);
  };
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
  const keys = rec.previews.map((p) => p.rec.key).filter((k) => rec.selected.has(k));
  if (rec.busy || app.running || !keys.length) return;
  rec.busy = true;
  renderRecButton();
  try {
    await invoke("apply_recommendations", { keys });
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
