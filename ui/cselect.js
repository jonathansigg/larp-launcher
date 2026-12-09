"use strict";

// A dropdown in the launcher's style that stands in for a native <select> (an <option> holds no
// icon or colour). The native select stays in the DOM, hidden, as the source of truth: its value,
// options, disabled state and change events work as before. cselect(sel) adds a trigger button
// (role combobox) after it and a popup listbox; option, attribute and value changes of the
// select (also `.value = …` and `.selectedIndex = …` from code) re-render it.
// Lists with more than CSEL.searchFrom - 1 options get a search field at the top of the popup
// (typing on the trigger opens it): case- and accent-insensitive, it matches the shown text and
// the value; shorter lists have type-ahead. An option may carry data-rec="1" (recommended: the
// orange sparkle and data-rec-note, e.g. "empfohlen") and data-game="1" (the orange "Spiel" pill
// with data-game-note).

const CSEL = {
  seq: 0,
  open: null, // the state of the open dropdown
  searchFrom: 7,
  value: Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value"),
  index: Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "selectedIndex"),
  chevron:
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>',
  check:
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>',
};

// Lower case without accents ("Écran" -> "ecran").
function csFold(s) {
  return String(s).normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

// Text with the first match of the folded query q highlighted (<mark>).
function csHighlight(text, q) {
  const span = document.createElement("span");
  span.className = "cs-text";
  if (!q) {
    span.textContent = text;
    return span;
  }
  // the folded text with each folded char's index in the original
  let folded = "";
  const from = [];
  let i = 0;
  for (const ch of text) {
    const f = csFold(ch);
    for (let k = 0; k < f.length; k++) from.push(i);
    folded += f;
    i += ch.length;
  }
  const at = folded.indexOf(q);
  if (at < 0) {
    span.textContent = text;
    return span;
  }
  const start = from[at];
  const last = from[at + q.length - 1];
  const end = last + (text.codePointAt(last) > 0xffff ? 2 : 1);
  const mark = document.createElement("mark");
  mark.className = "cs-hit";
  mark.textContent = text.slice(start, end);
  span.append(text.slice(0, start), mark, text.slice(end));
  return span;
}

// An option's content: sparkle, text (highlighted), and in the list the "empfohlen" note and the
// "Spiel" pill.
function csContent(o, inList, q) {
  const frag = document.createDocumentFragment();
  if (!o) return frag;
  const rec = o.dataset.rec === "1";
  if (rec && typeof recStar === "function" && document.getElementById("rec-btn")) {
    // an adapted recommendation (recommend.js): the sparkle with a dot, its reason as tooltip
    if (o.dataset.recAdapted) {
      const m = document.createElement("span");
      m.className = "rec-adapted-mark";
      m.title = o.dataset.recAdapted;
      m.append(recStar());
      frag.append(m);
    } else frag.append(recStar());
  }
  frag.append(csHighlight(o.textContent, q));
  if (inList && rec && o.dataset.recNote) {
    const n = document.createElement("span");
    n.className = "cs-note";
    n.textContent = o.dataset.recNote;
    frag.append(n);
  }
  if (inList && o.dataset.game === "1") {
    const p = document.createElement("span");
    p.className = "game-pill cs-pill";
    if (typeof GAMEPAD_SVG === "string") p.innerHTML = GAMEPAD_SVG;
    const l = document.createElement("span");
    l.className = "game-pill-text";
    l.textContent = o.dataset.gameNote || "";
    p.append(l);
    frag.append(p);
  }
  return frag;
}

// The id of the select's label (given one when it has none), or null: <label for>, else the
// label of the settings field it sits in.
function csLabelId(sel) {
  let l = sel.id ? document.querySelector(`label[for="${CSS.escape(sel.id)}"]`) : null;
  if (!l) {
    const f = sel.closest(".field");
    l = f ? f.querySelector(":scope > label") : null;
  }
  if (!l) return null;
  if (!l.id) l.id = `cs-label-${++CSEL.seq}`;
  return l.id;
}

// Enhances a native <select> (once); returns it.
function cselect(sel) {
  if (!sel || sel.csel) return sel;
  const n = ++CSEL.seq;
  const btn = document.createElement("button");
  btn.type = "button";
  btn.setAttribute("role", "combobox");
  btn.setAttribute("aria-haspopup", "listbox");
  btn.setAttribute("aria-expanded", "false");
  btn.setAttribute("aria-controls", `cs-list-${n}`);
  const value = document.createElement("span");
  value.className = "cs-value";
  const chev = document.createElement("span");
  chev.className = "cs-chev";
  chev.innerHTML = CSEL.chevron;
  btn.append(value, chev);
  const st = { sel, btn, value, n, pop: null, list: null, input: null, items: [], active: -1, query: "", typed: "", typedAt: 0, queued: false };
  sel.csel = st;
  sel.classList.add("cs-native");
  sel.tabIndex = -1;
  sel.setAttribute("aria-hidden", "true");
  sel.after(btn);
  // code that sets the value re-renders the dropdown
  Object.defineProperty(sel, "value", {
    configurable: true,
    get() {
      return CSEL.value.get.call(this);
    },
    set(v) {
      CSEL.value.set.call(this, v);
      cselectSync(this);
    },
  });
  Object.defineProperty(sel, "selectedIndex", {
    configurable: true,
    get() {
      return CSEL.index.get.call(this);
    },
    set(v) {
      CSEL.index.set.call(this, v);
      cselectSync(this);
    },
  });
  new MutationObserver(() => cselectSync(sel)).observe(sel, { childList: true, subtree: true, characterData: true, attributes: true });
  sel.addEventListener("change", () => cselectSync(sel));
  // focus() on the select (a label click, code) goes to the trigger
  sel.addEventListener("focus", () => btn.focus());
  btn.addEventListener("click", (e) => {
    if (e.detail === 0) return; // keyboard: handled in keydown
    if (st.pop) csClose(st, true);
    else csOpen(st, "");
  });
  btn.addEventListener("keydown", (e) => csTriggerKey(st, e));
  btn.addEventListener("focusout", (e) => csFocusOut(st, e));
  csRender(st);
  return sel;
}

// Re-renders an enhanced select after code changed it (batched; harmless for others).
function cselectSync(sel) {
  const st = sel && sel.csel;
  if (!st || st.queued) return;
  st.queued = true;
  queueMicrotask(() => {
    st.queued = false;
    csRender(st);
  });
}

// Enhances every select[data-cselect] under root.
function cselectAll(root = document) {
  for (const s of root.querySelectorAll("select[data-cselect]")) cselect(s);
}

function csRender(st) {
  const { sel, btn, value } = st;
  btn.className = ["cs-trigger", ...[...sel.classList].filter((c) => c !== "cs-native")].join(" ");
  btn.disabled = sel.disabled;
  btn.hidden = sel.hidden;
  if (sel.title) btn.title = sel.title;
  else btn.removeAttribute("title");
  if (sel.dataset.fid) btn.dataset.fid = sel.dataset.fid;
  const desc = sel.getAttribute("aria-describedby");
  if (desc) btn.setAttribute("aria-describedby", desc);
  else btn.removeAttribute("aria-describedby");
  const lid = csLabelId(sel);
  if (lid) {
    btn.setAttribute("aria-labelledby", lid);
    btn.removeAttribute("aria-label");
  } else {
    btn.removeAttribute("aria-labelledby");
    if (sel.getAttribute("aria-label")) btn.setAttribute("aria-label", sel.getAttribute("aria-label"));
  }
  // the selected option; the others (short lists) as invisible copies, so the trigger is as wide
  // as the widest option, as a native select is
  const opts = [...sel.options];
  const cur = sel.selectedIndex;
  const parts = [];
  opts.forEach((o, i) => {
    if (i !== cur && opts.length > 40) return;
    const v = document.createElement("span");
    v.className = i === cur ? "cs-v" : "cs-v cs-ghost";
    if (i !== cur) v.setAttribute("aria-hidden", "true");
    v.append(csContent(o, false, ""));
    parts.push(v);
  });
  value.replaceChildren(...parts);
  if (st.pop) {
    if (!sel.isConnected || sel.disabled) csClose(st, false);
    else csBuild(st, false);
  }
}

// Whether the dropdown has a search field.
const csSearchable = (st) => st.sel.options.length >= CSEL.searchFrom;

function csOpen(st, query) {
  const { sel, btn } = st;
  if (sel.disabled || st.pop) return;
  if (CSEL.open) csClose(CSEL.open, false);
  const lid = csLabelId(sel);
  const pop = document.createElement("div");
  pop.className = "cs-pop";
  if (csSearchable(st)) {
    const wrap = document.createElement("div");
    wrap.className = "cs-search";
    const input = document.createElement("input");
    input.type = "text";
    input.autocomplete = "off";
    input.spellcheck = false;
    input.setAttribute("role", "combobox");
    input.setAttribute("aria-autocomplete", "list");
    input.setAttribute("aria-expanded", "true");
    input.setAttribute("aria-controls", `cs-list-${st.n}`);
    input.placeholder = t("cselect.search");
    input.setAttribute("aria-label", t("cselect.search"));
    if (lid) input.setAttribute("aria-describedby", lid);
    input.value = query;
    input.addEventListener("input", () => {
      st.query = input.value;
      csBuild(st, true);
    });
    input.addEventListener("keydown", (e) => csInputKey(st, e));
    input.addEventListener("focusout", (e) => csFocusOut(st, e));
    wrap.innerHTML =
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>';
    wrap.append(input);
    pop.append(wrap);
    st.input = input;
  }
  const list = document.createElement("div");
  list.className = "cs-list";
  list.id = `cs-list-${st.n}`;
  list.setAttribute("role", "listbox");
  if (lid) list.setAttribute("aria-labelledby", lid);
  else if (btn.getAttribute("aria-label")) list.setAttribute("aria-label", btn.getAttribute("aria-label"));
  pop.append(list);
  // clicks in the popup keep the focus where it is (trigger or search field)
  pop.addEventListener("mousedown", (e) => {
    if (e.target !== st.input) e.preventDefault();
  });
  st.pop = pop;
  st.list = list;
  st.query = st.input ? query : "";
  (sel.closest(".modal") || document.body).append(pop);
  btn.setAttribute("aria-expanded", "true");
  btn.classList.add("open");
  CSEL.open = st;
  csBuild(st, false);
  st.onDoc = (e) => {
    if (!pop.contains(e.target) && !btn.contains(e.target)) csClose(st, false);
  };
  st.onScroll = (e) => {
    if (e.target !== list) csPlace(st);
  };
  st.onResize = () => csPlace(st);
  document.addEventListener("mousedown", st.onDoc, true);
  document.addEventListener("scroll", st.onScroll, true);
  window.addEventListener("resize", st.onResize);
  csPlace(st);
  csScrollActive(st, "center");
  if (st.input) {
    st.input.focus();
    st.input.setSelectionRange(query.length, query.length);
  }
}

function csClose(st, refocus) {
  if (!st.pop) return;
  // the focus moves before the popup (and its search field) goes
  if (refocus) st.btn.focus();
  const pop = st.pop;
  st.pop = st.list = st.input = null;
  pop.remove();
  st.items = [];
  st.active = -1;
  st.query = "";
  st.btn.setAttribute("aria-expanded", "false");
  st.btn.classList.remove("open");
  st.btn.removeAttribute("aria-activedescendant");
  document.removeEventListener("mousedown", st.onDoc, true);
  document.removeEventListener("scroll", st.onScroll, true);
  window.removeEventListener("resize", st.onResize);
  if (CSEL.open === st) CSEL.open = null;
}

// (Re)builds the list for the current query; the active option is the selected one (or, after
// typing, the first match).
function csBuild(st, typed) {
  const { sel, list } = st;
  const q = csFold(st.query.trim());
  const keep = !typed && st.active >= 0 && st.items[st.active] ? st.items[st.active].o : null;
  st.items = [];
  const rows = [];
  const add = (o, groupDisabled) => {
    if (o.hidden) return;
    if (q && !csFold(o.textContent).includes(q) && !csFold(o.value).includes(q)) return;
    const d = document.createElement("div");
    d.className = "cs-opt";
    d.id = `cs-${st.n}-${o.index}`;
    d.setAttribute("role", "option");
    d.setAttribute("aria-selected", String(o.selected));
    const off = o.disabled || groupDisabled;
    if (off) d.setAttribute("aria-disabled", "true");
    if (o.title) d.title = o.title;
    const ck = document.createElement("span");
    ck.className = "cs-check";
    ck.innerHTML = o.selected ? CSEL.check : "";
    d.append(ck, csContent(o, true, q));
    const i = st.items.length;
    st.items.push({ el: d, o, off });
    d.addEventListener("mousemove", () => {
      if (st.active !== i && !off) csActivate(st, i, false);
    });
    d.addEventListener("click", () => {
      if (!off) csPick(st, o);
    });
    rows.push(d);
  };
  for (const c of sel.children) {
    if (c.tagName === "OPTGROUP") {
      const before = rows.length;
      const g = document.createElement("div");
      g.className = "cs-group";
      g.setAttribute("role", "group");
      const h = document.createElement("div");
      h.className = "cs-group-label";
      h.id = `cs-${st.n}-g${before}`;
      h.textContent = c.label;
      g.setAttribute("aria-labelledby", h.id);
      for (const o of c.children) if (o.tagName === "OPTION") add(o, c.disabled);
      if (rows.length > before) {
        g.append(h, ...rows.splice(before));
        rows.push(g);
      }
    } else if (c.tagName === "OPTION") add(c, false);
  }
  if (!st.items.length) {
    const e = document.createElement("div");
    e.className = "cs-empty";
    e.setAttribute("role", "option");
    e.setAttribute("aria-disabled", "true");
    e.setAttribute("aria-selected", "false");
    e.textContent = t("cselect.no_match");
    rows.push(e);
  }
  list.replaceChildren(...rows);
  let a = keep ? st.items.findIndex((x) => x.o === keep) : -1;
  if (a < 0 && !typed) a = st.items.findIndex((x) => x.o.selected && !x.off);
  if (a < 0) a = st.items.findIndex((x) => !x.off);
  st.active = -1;
  csActivate(st, a, true);
  if (st.pop) csPlace(st);
}

// The element that holds the focus while the dropdown is open.
const csFocusEl = (st) => st.input || st.btn;

function csActivate(st, i, scroll) {
  const prev = st.items[st.active];
  if (prev) prev.el.classList.remove("active");
  st.active = i;
  const cur = st.items[i];
  const f = csFocusEl(st);
  if (!cur) {
    f.removeAttribute("aria-activedescendant");
    return;
  }
  cur.el.classList.add("active");
  f.setAttribute("aria-activedescendant", cur.el.id);
  if (scroll) csScrollActive(st, "nearest");
}

function csScrollActive(st, block) {
  const cur = st.items[st.active];
  if (!cur || !st.list) return;
  const l = st.list;
  const top = cur.el.offsetTop - l.offsetTop;
  if (block === "center") l.scrollTop = top - (l.clientHeight - cur.el.offsetHeight) / 2;
  else if (top < l.scrollTop) l.scrollTop = top;
  else if (top + cur.el.offsetHeight > l.scrollTop + l.clientHeight) l.scrollTop = top + cur.el.offsetHeight - l.clientHeight;
}

// Moves the active option by step (skipping disabled ones), or to the first/last ("home"/"end").
function csMove(st, step) {
  const n = st.items.length;
  if (!n) return;
  let i;
  if (step === "home" || step === "end") {
    const order = st.items.map((_, k) => k);
    if (step === "end") order.reverse();
    i = order.find((k) => !st.items[k].off);
  } else {
    i = st.active < 0 ? (step > 0 ? -1 : n) : st.active;
    let left = Math.abs(step);
    const dir = Math.sign(step);
    let j = i;
    while (left > 0) {
      j += dir;
      if (j < 0 || j >= n) break;
      if (!st.items[j].off) {
        i = j;
        left--;
      }
    }
  }
  if (i !== undefined && i >= 0 && i < n) csActivate(st, i, true);
}

function csPick(st, o) {
  const { sel } = st;
  csClose(st, true);
  if (o.index === sel.selectedIndex) return;
  CSEL.index.set.call(sel, o.index);
  csRender(st);
  sel.dispatchEvent(new Event("input", { bubbles: true }));
  sel.dispatchEvent(new Event("change", { bubbles: true }));
}

// Type-ahead (short lists): the next option whose text starts with the typed letters.
function csTypeAhead(st, ch) {
  const now = Date.now();
  st.typed = now - st.typedAt > 700 ? ch : st.typed + ch;
  st.typedAt = now;
  const q = csFold(st.typed);
  const n = st.items.length;
  const same = q.length > 1 && [...q].every((c) => c === q[0]);
  const start = q.length === 1 || same ? st.active + 1 : Math.max(st.active, 0);
  for (let k = 0; k < n; k++) {
    const i = (start + k) % n;
    const it = st.items[i];
    if (!it.off && csFold(it.o.textContent.trim()).startsWith(same ? q[0] : q)) {
      csActivate(st, i, true);
      return;
    }
  }
}

const csPrintable = (e) => e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey;

function csTriggerKey(st, e) {
  if (st.btn.disabled) return;
  const k = e.key;
  if (!st.pop) {
    if (k === "Enter" || k === " " || k === "ArrowDown" || k === "ArrowUp" || k === "Home" || k === "End") {
      e.preventDefault();
      csOpen(st, "");
      if (k === "Home") csMove(st, "home");
      else if (k === "End") csMove(st, "end");
    } else if (csPrintable(e)) {
      e.preventDefault();
      if (csSearchable(st)) csOpen(st, k);
      else {
        csOpen(st, "");
        csTypeAhead(st, k);
      }
    }
    return;
  }
  // open without a search field: the focus stays on the trigger
  if (k === "ArrowDown" && e.altKey) e.preventDefault();
  else if (k === "ArrowUp" && e.altKey) {
    e.preventDefault();
    const it = st.items[st.active];
    if (it) csPick(st, it.o);
    else csClose(st, true);
  } else if (k === "ArrowDown" || k === "ArrowUp") {
    e.preventDefault();
    csMove(st, k === "ArrowDown" ? 1 : -1);
  } else if (k === "PageDown" || k === "PageUp") {
    e.preventDefault();
    csMove(st, k === "PageDown" ? 10 : -10);
  } else if (k === "Home" || k === "End") {
    e.preventDefault();
    csMove(st, k === "Home" ? "home" : "end");
  } else if (k === "Enter" || (k === " " && Date.now() - st.typedAt > 700)) {
    e.preventDefault();
    const it = st.items[st.active];
    if (it) csPick(st, it.o);
  } else if (k === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    csClose(st, true);
  } else if (k === "Tab") {
    csClose(st, false);
  } else if (csPrintable(e)) {
    e.preventDefault();
    csTypeAhead(st, k);
  }
}

function csInputKey(st, e) {
  const k = e.key;
  if (k === "ArrowDown" || k === "ArrowUp") {
    e.preventDefault();
    if (e.altKey && k === "ArrowUp") {
      const it = st.items[st.active];
      if (it) csPick(st, it.o);
      else csClose(st, true);
    } else csMove(st, k === "ArrowDown" ? 1 : -1);
  } else if (k === "PageDown" || k === "PageUp") {
    e.preventDefault();
    csMove(st, k === "PageDown" ? 10 : -10);
  } else if (k === "Enter") {
    e.preventDefault();
    const it = st.items[st.active];
    if (it) csPick(st, it.o);
  } else if (k === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    if (st.input.value) {
      st.input.value = "";
      st.query = "";
      csBuild(st, false);
      csScrollActive(st, "center");
    } else csClose(st, true);
  } else if (k === "Tab") {
    // back on the trigger, the Tab moves on from there
    csClose(st, false);
    st.btn.focus();
  }
}

// The focus left trigger and popup: closed.
function csFocusOut(st, e) {
  if (!st.pop) return;
  const to = e.relatedTarget;
  if (to && (to === st.btn || st.pop.contains(to))) return;
  csClose(st, false);
}

// Places the popup under the trigger (above when there is more room there), as wide as the
// trigger at least, within the window.
function csPlace(st) {
  const { pop, btn } = st;
  if (!pop) return;
  const r = btn.getBoundingClientRect();
  if (!btn.isConnected || (r.width === 0 && r.height === 0)) {
    csClose(st, false);
    return;
  }
  const vw = document.documentElement.clientWidth;
  const vh = document.documentElement.clientHeight;
  const gap = 4;
  const margin = 8;
  pop.style.minWidth = `${Math.round(r.width)}px`;
  pop.style.maxWidth = `${Math.max(r.width, Math.min(520, vw - 2 * margin))}px`;
  pop.style.maxHeight = "none";
  pop.style.left = "0px";
  pop.style.top = "0px";
  const want = Math.min(pop.scrollHeight, 340);
  const below = vh - r.bottom - gap - margin;
  const above = r.top - gap - margin;
  const down = below >= want || below >= above;
  const h = Math.max(80, Math.min(want, down ? below : above));
  pop.style.maxHeight = `${h}px`;
  const ph = pop.getBoundingClientRect().height;
  const pw = pop.getBoundingClientRect().width;
  pop.style.top = `${Math.round(down ? r.bottom + gap : r.top - gap - ph)}px`;
  pop.style.left = `${Math.round(Math.max(margin, Math.min(r.left, vw - pw - margin)))}px`;
  pop.classList.toggle("up", !down);
}

cselectAll();
