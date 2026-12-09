"use strict";

// The "Ladereihenfolge" section of the Mods page: the .dll/.asi files larp loads from mods\, in
// its order (by file name), with up/down buttons for the files the launcher installed and may
// rename (backend loadorder.rs). Files that keep their name (proxy DLLs, plugin host) and files
// put there by hand show a lock. Loaded after mods.js and before app.js; mods.js calls
// loadLoadOrder() after loading the mods and loadOrderRunState() from modsRunState().

const LO = {
  view: null, // loadorder::View of get_load_order
  error: null,
  busy: false, // a move runs
  exact: true, // the last move gave the order asked for
  focus: null, // { base, act } to focus again after a move renamed the file
};

const loBase = (name) => String(name).replace(/^\d\d-/, "");

async function loadLoadOrder() {
  if (!$("loadorder")) return;
  if (!app.installed) {
    LO.view = null;
    LO.error = null;
    renderLoadOrder();
    return;
  }
  try {
    LO.view = await invoke("get_load_order");
    LO.error = null;
  } catch (e) {
    LO.view = null;
    LO.error = errText(e);
  }
  renderLoadOrder();
}

// Why nothing can be moved now: [key] or null.
function loadOrderBlock() {
  if (LO.busy) return ["src.reason_job"];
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

function loItem(r, i) {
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
    lock.dataset.i18nTitle = r.kind === "fixed" ? "mods.order.fixed_tip" : "mods.order.foreign_tip";
    lock.setAttribute("title", t(lock.dataset.i18nTitle));
    lock.tabIndex = 0;
    lock.setAttribute("role", "img");
    lock.dataset.i18nAriaLabel = lock.dataset.i18nTitle;
    lock.setAttribute("aria-label", t(lock.dataset.i18nTitle));
    lock.append(loLock(), el("span", "badge", r.kind === "fixed" ? "mods.order.fixed" : "mods.order.foreign"));
    tags.append(lock);
  }
  if (r.by_host) tags.append(el("span", "badge", "mods.order.by_host", { host: (LO.view && LO.view.host) || "" }));
  li.append(tags);
  if (r.kind === "movable") {
    const btns = el("span", "lo-btns");
    for (const up of [true, false]) {
      const b = el("button", "btn small-btn lo-move");
      b.type = "button";
      b.dataset.act = up ? "up" : "down";
      b.dataset.file = r.file;
      b.textContent = up ? "↑" : "↓";
      b.addEventListener("click", () => moveLoadOrder(r, up, b));
      btns.append(b);
    }
    li.append(btns);
  }
  return li;
}

function renderLoadOrder() {
  const box = $("loadorder");
  if (!box) return;
  const list = $("loadorder-list");
  const active = document.activeElement;
  const keep = list.contains(active) && active.dataset.file ? { base: loBase(active.dataset.file), act: active.dataset.act } : LO.focus;
  LO.focus = null;
  list.replaceChildren();
  const rows = (LO.view && LO.view.rows) || [];
  rows.forEach((r, i) => list.append(loItem(r, i)));
  const err = $("loadorder-error");
  err.classList.toggle("hidden", !LO.error);
  if (LO.error) setRaw(err, LO.error);
  $("loadorder-empty").classList.toggle("hidden", !LO.view || rows.length > 0);
  const host = $("loadorder-host");
  host.classList.toggle("hidden", !(LO.view && LO.view.host));
  if (LO.view && LO.view.host) setI18n(host, "mods.order.host_note", { host: LO.view.host });
  const inexact = $("loadorder-inexact");
  inexact.classList.toggle("hidden", LO.exact);
  loadOrderRunState();
  if (keep) {
    // the same button of the moved file (its name may have changed); at the edge its other one
    const mine = [...list.querySelectorAll(".lo-move")].filter((b) => loBase(b.dataset.file) === keep.base);
    const again = mine.find((b) => b.dataset.act === keep.act && !isBlocked(b)) || mine.find((b) => !isBlocked(b)) || mine[0];
    (again || $("loadorder-summary")).focus({ preventScroll: true });
  }
}

// Enables or blocks the buttons for the run state and each file's place; refreshes their labels.
function loadOrderRunState() {
  const list = $("loadorder-list");
  if (!list) return;
  const block = loadOrderBlock();
  const why = $("loadorder-why");
  if (block) setI18n(why, block[0], block[1]);
  else setRaw(why, "");
  const rows = (LO.view && LO.view.rows) || [];
  for (const b of list.querySelectorAll(".lo-move")) {
    const r = rows.find((x) => x.file === b.dataset.file);
    if (!r) continue;
    const up = b.dataset.act === "up";
    const name = r.title || r.shown;
    b.setAttribute("aria-label", t(up ? "mods.order.up" : "mods.order.down", { name }));
    b.setAttribute("title", t(up ? "mods.order.up" : "mods.order.down", { name }));
    const edge = up ? !r.can_up : !r.can_down;
    setBlocked(b, null, block || (edge ? [up ? "mods.order.first" : "mods.order.last"] : null));
    if (block) b.setAttribute("aria-describedby", "loadorder-why");
    else b.removeAttribute("aria-describedby");
  }
  for (const lock of list.querySelectorAll(".lo-locked")) {
    lock.setAttribute("title", t(lock.dataset.i18nTitle));
    lock.setAttribute("aria-label", t(lock.dataset.i18nTitle));
  }
}

async function moveLoadOrder(r, up, b) {
  if (isBlocked(b) || LO.busy) return;
  LO.busy = true;
  loadOrderRunState();
  try {
    const res = await invoke("move_load_order", { file: r.file, up });
    LO.view = res.view;
    LO.exact = res.exact;
    LO.error = null;
    LO.focus = { base: loBase(r.file), act: b.dataset.act };
    modsAnnounce("mods.order.moved", { name: r.title || r.shown });
  } catch (e) {
    LO.error = errText(e);
    LO.focus = { base: loBase(r.file), act: b.dataset.act };
  } finally {
    LO.busy = false;
  }
  renderLoadOrder();
  loadMods(); // the mods' file names changed
}
