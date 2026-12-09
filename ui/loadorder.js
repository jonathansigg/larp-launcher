"use strict";

// The two load order sections of the Mods page (backend loadorder.rs), each with up/down
// buttons for the files the launcher installed and may rename:
// - "Ladereihenfolge" (#loadorder): the .dll/.asi files larp loads from mods\, by file name.
//   Files that keep their name (proxy DLLs, plugin host) and files put there by hand show a lock.
// - VISE plugins (#viseorder): the .asi files VISE loads from bin\plugins\, by file name. Own
//   VISE plugins move; VISE's own plugins and files put there by hand show a lock. Hidden while
//   bin\plugins\ is not there.
// Loaded after mods.js and before app.js; mods.js calls loadLoadOrder() after loading the mods
// and loadOrderRunState() from modsRunState().

// One section: its element id prefix, its commands and its texts, and its state.
function loSection(id, get, move, keys) {
  return {
    id,
    get, // command giving loadorder::View
    move, // command moving one file
    keys, // { inexact, empty, fixed_tip }
    view: null, // loadorder::View
    error: null,
    busy: false, // a move runs
    exact: true, // the last move gave the order asked for
    focus: null, // { base, act } to focus again after a move renamed the file
  };
}

const LO_SECTIONS = [
  loSection("loadorder", "get_load_order", "move_load_order", { inexact: "mods.order.inexact", empty: "mods.order.empty", fixed_tip: "mods.order.fixed_tip" }),
  loSection("viseorder", "get_vise_load_order", "move_vise_load_order", { inexact: "mods.viseorder.inexact", empty: "mods.viseorder.empty", fixed_tip: "mods.viseorder.fixed_tip" }),
];

const loBase = (name) => String(name).replace(/^\d\d-/, "");
const loEl = (S, part) => $(`${S.id}-${part}`);

async function loadLoadOrder() {
  await Promise.all(LO_SECTIONS.map(loadOrderSection));
}

async function loadOrderSection(S) {
  if (!$(S.id)) return;
  if (!app.installed) {
    S.view = null;
    S.error = null;
    renderLoadOrder(S);
    return;
  }
  try {
    S.view = await invoke(S.get);
    S.error = null;
  } catch (e) {
    S.view = null;
    S.error = errText(e);
  }
  renderLoadOrder(S);
}

// Why nothing can be moved now: [key] or null.
function loadOrderBlock() {
  if (LO_SECTIONS.some((S) => S.busy)) return ["src.reason_job"];
  return runBlock();
}

// A small lock (fixed name, or a file put there by hand).
function loLock() {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("width", "14");
  svg.setAttribute("height", "14");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("lo-lock");
  const body = document.createElementNS(ns, "rect");
  for (const [k, v] of [["x", "3"], ["y", "7"], ["width", "10"], ["height", "7"], ["rx", "1.5"]]) body.setAttribute(k, v);
  const shackle = document.createElementNS(ns, "path");
  shackle.setAttribute("d", "M5.5 7V5a2.5 2.5 0 0 1 5 0v2");
  shackle.setAttribute("fill", "none");
  shackle.setAttribute("stroke", "currentColor");
  shackle.setAttribute("stroke-width", "1.6");
  body.setAttribute("fill", "currentColor");
  svg.append(shackle, body);
  return svg;
}

function loItem(S, r, i) {
  const li = el("li", `lo-row lo-${r.kind}`);
  li.dataset.file = r.file;
  li.append(el("span", "lo-pos muted small", null));
  li.lastChild.textContent = String(i + 1);
  const text = el("span", "lo-text");
  const name = el("span", "lo-name", r.title ? null : "mods.order.by_hand");
  if (r.title) name.textContent = r.title;
  const file = el("span", "lo-file muted small");
  file.textContent = r.shown;
  text.append(name, file);
  li.append(text);
  const tags = el("span", "lo-tags");
  if (r.kind !== "movable") {
    const lock = el("span", "lo-locked");
    lock.dataset.i18nTitle = r.kind === "fixed" ? S.keys.fixed_tip : "mods.order.foreign_tip";
    lock.setAttribute("title", t(lock.dataset.i18nTitle));
    lock.tabIndex = 0;
    lock.setAttribute("role", "img");
    lock.dataset.i18nAriaLabel = lock.dataset.i18nTitle;
    lock.setAttribute("aria-label", t(lock.dataset.i18nTitle));
    lock.append(loLock(), el("span", "badge", r.kind === "fixed" ? "mods.order.fixed" : "mods.order.foreign"));
    tags.append(lock);
  }
  if (r.by_host) tags.append(el("span", "badge", "mods.order.by_host", { host: (S.view && S.view.host) || "" }));
  li.append(tags);
  if (r.kind === "movable") {
    const btns = el("span", "lo-btns");
    for (const up of [true, false]) {
      const b = el("button", "btn small-btn lo-move");
      b.type = "button";
      b.dataset.act = up ? "up" : "down";
      b.dataset.file = r.file;
      b.textContent = up ? "↑" : "↓";
      b.addEventListener("click", () => moveLoadOrder(S, r, up, b));
      btns.append(b);
    }
    li.append(btns);
  }
  return li;
}

function renderLoadOrder(S) {
  const box = $(S.id);
  if (!box) return;
  // the VISE plugins' section only while bin\plugins\ is there (or to show an error)
  if (S.id === "viseorder") box.classList.toggle("hidden", !S.error && !(S.view && S.view.exists));
  const list = loEl(S, "list");
  const active = document.activeElement;
  const keep = list.contains(active) && active.dataset.file ? { base: loBase(active.dataset.file), act: active.dataset.act } : S.focus;
  S.focus = null;
  list.replaceChildren();
  const rows = (S.view && S.view.rows) || [];
  rows.forEach((r, i) => list.append(loItem(S, r, i)));
  const err = loEl(S, "error");
  err.classList.toggle("hidden", !S.error);
  if (S.error) setRaw(err, S.error);
  loEl(S, "empty").classList.toggle("hidden", !S.view || rows.length > 0);
  const host = loEl(S, "host");
  if (host) {
    host.classList.toggle("hidden", !(S.view && S.view.host));
    if (S.view && S.view.host) setI18n(host, "mods.order.host_note", { host: S.view.host });
  }
  loEl(S, "inexact").classList.toggle("hidden", S.exact);
  loadOrderRunState();
  if (keep) {
    // the same button of the moved file (its name may have changed); at the edge its other one
    const mine = [...list.querySelectorAll(".lo-move")].filter((b) => loBase(b.dataset.file) === keep.base);
    const again = mine.find((b) => b.dataset.act === keep.act && !isBlocked(b)) || mine.find((b) => !isBlocked(b)) || mine[0];
    (again || loEl(S, "summary")).focus({ preventScroll: true });
  }
}

// Enables or blocks the buttons for the run state and each file's place; refreshes their labels.
function loadOrderRunState() {
  for (const S of LO_SECTIONS) loadOrderSectionState(S);
}

function loadOrderSectionState(S) {
  const list = loEl(S, "list");
  if (!list) return;
  const block = loadOrderBlock();
  const why = loEl(S, "why");
  if (block) setI18n(why, block[0], block[1]);
  else setRaw(why, "");
  const rows = (S.view && S.view.rows) || [];
  for (const b of list.querySelectorAll(".lo-move")) {
    const r = rows.find((x) => x.file === b.dataset.file);
    if (!r) continue;
    const up = b.dataset.act === "up";
    const name = r.title || r.shown;
    b.setAttribute("aria-label", t(up ? "mods.order.up" : "mods.order.down", { name }));
    b.setAttribute("title", t(up ? "mods.order.up" : "mods.order.down", { name }));
    const edge = up ? !r.can_up : !r.can_down;
    setBlocked(b, null, block || (edge ? [up ? "mods.order.first" : "mods.order.last"] : null));
    if (block) b.setAttribute("aria-describedby", `${S.id}-why`);
    else b.removeAttribute("aria-describedby");
  }
  for (const lock of list.querySelectorAll(".lo-locked")) {
    lock.setAttribute("title", t(lock.dataset.i18nTitle));
    lock.setAttribute("aria-label", t(lock.dataset.i18nTitle));
  }
}

async function moveLoadOrder(S, r, up, b) {
  if (isBlocked(b) || LO_SECTIONS.some((x) => x.busy)) return;
  S.busy = true;
  loadOrderRunState();
  try {
    const res = await invoke(S.move, { file: r.file, up });
    S.view = res.view;
    S.exact = res.exact;
    S.error = null;
    S.focus = { base: loBase(r.file), act: b.dataset.act };
    modsAnnounce("mods.order.moved", { name: r.title || r.shown });
  } catch (e) {
    S.error = errText(e);
    S.focus = { base: loBase(r.file), act: b.dataset.act };
  } finally {
    S.busy = false;
  }
  renderLoadOrder(S);
  loadMods(); // the mods' file names changed
}
