"use strict";

// "Mit KI beheben" (src/aifix.rs): what follows an AI answer (aiagents.js aiaBlock) in the job
// console, the AI help dialog, the crash panel and the Logs page's analysis.
// - While it streams, the ```larp-changes block is hidden (afxHideBlock); every setting the
//   answer names (`key` in backticks, or the field's label) becomes a button "→ Zur Einstellung"
//   (afxLinks, used by console.js conMarkdown; escaped like the rest of the answer).
// - When it is done, ai_parse_answer takes the block out and checks it against the settings;
//   the card "Vorgeschlagene Änderungen" lists the valid changes (label, current → new, why,
//   link) and the dropped ones with their reason, and "✦ Mit KI beheben" opens a dialog with a
//   checkbox per change. Only the ticked ones are written, through save_settings (refused while
//   larp runs or with unsaved edits on the settings page); a line in the answer says what was
//   taken, with "Rückgängig" (the previous values, through the same path).
// - The KI-Assistenten card: the own instructions (Markdown, stored in launcher.json), "Anweisungen
//   ansehen" (the full generated instructions, read-only) and the reset of the adapted
//   recommendations (recommend.js).

const AFX = {
  dlg: null, // { changes, sel: Set of indexes, box, card } while the dialog is open
  lastFocus: null,
  user: "", // the stored own instructions
  max: 4000,
  busy: false,
};

function afxEscape(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

function afxReEscape(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

// The answer without its ```larp-changes blocks (an unclosed one, still streaming, to the end).
function afxHideBlock(md) {
  const out = [];
  let inBlock = false;
  for (const line of String(md ?? "").split("\n")) {
    if (inBlock) {
      if (/^\s*```/.test(line)) inBlock = false;
      continue;
    }
    if (/^\s*```\s*larp-changes\s*$/i.test(line)) {
      inBlock = true;
      continue;
    }
    out.push(line);
  }
  return out.join("\n").replace(/\s+$/, "");
}

// The link maker for conMarkdown: `list` of { key, id, label } (the settings fields). A key in
// backticks and a label of 4 and more characters in the text (whole words, any case) become a
// button with data-jump = the field id; the first backticked mention per key also says `go`
// ("→ Zur Einstellung"), a label stays a quiet link (it may be a plain word in the text).
// Everything put in is escaped; the text it gets is escaped already.
function afxLinks(list, go) {
  const byKey = new Map();
  const labels = [];
  for (const it of list || []) {
    if (!it || !it.key || !it.id) continue;
    if (!byKey.has(it.key)) byKey.set(it.key, it);
    const l = String(it.label || "").trim();
    if (l.length >= 4 && l !== it.key && !labels.some((x) => x.esc.toLowerCase() === afxEscape(l).toLowerCase())) labels.push({ esc: afxEscape(l), it });
  }
  labels.sort((a, b) => b.esc.length - a.esc.length);
  const re = labels.length
    ? new RegExp(`(?<![\\p{L}\\p{N}_&])(?:${labels.map((l) => afxReEscape(l.esc)).join("|")})(?![\\p{L}\\p{N}_;])`, "giu")
    : null;
  const seen = new Set();
  const button = (it, inner, loud) => {
    const first = loud && !seen.has(it.key);
    if (loud) seen.add(it.key);
    const title = afxEscape(`${go}: ${it.label || it.key}`);
    const tail = first ? `<span class="ai-key-go">${afxEscape(go)}</span>` : "";
    return `<button type="button" class="ai-key" data-jump="${afxEscape(it.id)}" title="${title}">${inner}${tail}</button>`;
  };
  return {
    reset() {
      seen.clear();
    },
    // a `code` span: raw its text, html its markup
    code(raw, html) {
      const it = byKey.get(String(raw).trim());
      return it ? button(it, html, true) : html;
    },
    // labels in escaped text: placeholders now, the buttons in reading order (`held` closures)
    text(s, held) {
      if (!re) return s;
      return s.replace(re, (m) => {
        const hit = labels.find((l) => l.esc.toLowerCase() === m.toLowerCase());
        held.push(() => button(hit.it, m, false));
        return `\u0001${held.length - 1}\u0001`;
      });
    },
  };
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { afxHideBlock, afxLinks, afxEscape };
}

/* ---------- the answer ---------- */

// The settings fields as link targets (empty before the settings loaded).
function afxTargets() {
  if (typeof app === "undefined" || !app.settings) return [];
  const out = [];
  for (const [id, s] of app.settings) {
    let label = s.key;
    try {
      label = fieldText(id).label || s.key;
    } catch (e) {
      // a field without texts: its key
    }
    out.push({ key: s.key, id, label });
  }
  return out;
}

function afxMarkdown(md) {
  return conMarkdown(md, afxLinks(afxTargets(), t("aifix.jump"))); // escaped by conMarkdown and afxLinks
}

// The answer's Markdown while it streams (the block hidden).
function afxRender(body, md) {
  body.innerHTML = afxMarkdown(afxHideBlock(md));
}

// The answer's "→ Zur Einstellung" buttons (once per answer box).
function afxWire(body) {
  body.addEventListener("click", (e) => {
    const b = e.target.closest("[data-jump]");
    if (b && body.contains(b)) afxJump(b.dataset.jump);
  });
}

// Settings → the field `id`: the drawer opened, the search cleared when it hides the field,
// the field focused and flashed.
function afxJump(id) {
  const f = (app.fields && app.fields.get(id)) || [...document.querySelectorAll(".field[data-id]")].find((x) => x.dataset.id === id);
  if (!f) {
    toast(t("logs.jump_missing"), true);
    return;
  }
  showPage("settings");
  const drawer = $("drawer");
  if (drawer && drawer.contains(f) && drawer.classList.contains("hidden")) {
    drawer.classList.remove("hidden");
    $("drawer-arrow").classList.add("open");
    $("drawer-toggle").setAttribute("aria-expanded", "true");
  }
  if (f.classList.contains("hidden") || (f.closest(".group") && f.closest(".group").classList.contains("hidden"))) {
    $("search").value = "";
    applySearch();
  }
  const ctl = f.querySelector("select, input, .cs-trigger, button") || f;
  showPage("settings", { focus: ctl });
  f.classList.remove("lg-flash");
  void f.offsetWidth;
  f.classList.add("lg-flash");
  setTimeout(() => f.classList.remove("lg-flash"), 2400);
}

function afxLabel(c) {
  try {
    if (app.settings && app.settings.has(c.id)) return fieldText(c.id).label || c.label;
  } catch (e) {
    console.error(e);
  }
  return c.label || c.key;
}

function afxValue(key, v) {
  try {
    return valueText(key, v);
  } catch (e) {
    return v;
  }
}

function afxEl(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

// current → new, as the recommendation dialog shows it.
function afxChange(c) {
  const ch = afxEl("span", "rec-change");
  const to = afxEl("span", "rec-to", afxValue(c.key, c.value));
  ch.append(afxEl("span", "rec-from", afxValue(c.key, c.current)), afxEl("span", "rec-arrow", "→"), to);
  return ch;
}

// After a finished answer: the block out, the changes checked, the card below the answer.
async function afxFinish(box, body, md, agent) {
  if (!window.__TAURI__ || !md.trim()) return;
  let p;
  try {
    p = await invoke("ai_parse_answer", { text: md, agent: agent ? agent.id : null });
  } catch (e) {
    console.error(e);
    return;
  }
  body.innerHTML = afxMarkdown(p.markdown);
  if (p.changes.length || p.dropped.length || p.error) body.after(afxCard(p, box));
  // the valid changes are adapted recommendations now (the sparkles)
  if (p.changes.length && typeof loadRecommended === "function") loadRecommended();
}

// "Vorgeschlagene Änderungen": the valid changes, the dropped ones, "✦ Mit KI beheben".
function afxCard(p, box) {
  const card = afxEl("div", "afx-card");
  card.setAttribute("role", "group");
  const head = afxEl("div", "afx-head");
  const star = afxEl("span", "ai-badge", "✦");
  star.setAttribute("aria-hidden", "true");
  const title = afxEl("span", "afx-title");
  setI18n(title, "aifix.card_title", { n: p.changes.length });
  head.append(star, title);
  card.setAttribute("aria-label", title.textContent);
  card.append(head);
  if (p.changes.length) {
    const ul = afxEl("ul", "afx-list");
    p.changes.forEach((c, i) => {
      const li = afxEl("li");
      li.dataset.i = String(i);
      const main = afxEl("div", "afx-main");
      const top = afxEl("div", "afx-top");
      const label = afxEl("strong", "afx-label", afxLabel(c));
      label.title = c.key;
      top.append(label, afxChange(c));
      main.append(top);
      if (c.why) main.append(afxEl("div", "afx-why", c.why));
      const jump = afxEl("button", "link small afx-jump");
      jump.type = "button";
      setI18n(jump, "aifix.jump");
      jump.addEventListener("click", () => afxJump(c.id));
      li.append(main, jump);
      ul.append(li);
    });
    card.append(ul);
  }
  if (p.error) card.append(afxEl("div", "afx-error", p.error));
  if (p.dropped.length) {
    const d = afxEl("div", "afx-dropped");
    for (const x of p.dropped) {
      const line = afxEl("div");
      setI18n(line, "aifix.dropped", { key: x.key, value: x.value, reason: x.reason });
      d.append(line);
    }
    card.append(d);
  }
  if (p.changes.length) {
    const acts = afxEl("div", "afx-acts");
    const b = afxEl("button", "btn primary small-btn aia-go afx-fix");
    b.type = "button";
    const s = afxEl("span", "aia-star", "✦");
    s.setAttribute("aria-hidden", "true");
    const l = afxEl("span");
    setI18n(l, "aifix.fix");
    b.append(s, l);
    b.addEventListener("click", () => afxOpen(p.changes, box, card));
    const hint = afxEl("span", "muted small");
    setI18n(hint, "aifix.fix_hint");
    acts.append(b, hint);
    card.append(acts);
  }
  return card;
}

/* ---------- the dialog ---------- */

// Why nothing may be written now (an i18n key), or null.
function afxBlocked() {
  if (app.running) return runningKey("aifix.refused_running");
  if (changedIds().length || (typeof ctlDirty === "function" && ctlDirty())) return "aifix.refused_unsaved";
  return null;
}

// The changes still open (not applied since) of a card.
function afxOpenChanges(changes, card) {
  return changes.map((c, i) => ({ c, i })).filter(({ i }) => !card.querySelector(`li[data-i="${i}"].done`));
}

function afxOpen(changes, box, card) {
  const open = afxOpenChanges(changes, card);
  if (!open.length || AFX.busy) return;
  AFX.dlg = { changes, open, sel: new Set(open.map((x) => x.i)), box, card };
  AFX.lastFocus = document.activeElement;
  $("afx-modal").classList.remove("hidden");
  afxDlgRender();
  $("afx-apply").focus();
}

function afxClose() {
  if (!AFX.dlg) return;
  AFX.dlg = null;
  $("afx-modal").classList.add("hidden");
  if (AFX.lastFocus && document.body.contains(AFX.lastFocus)) AFX.lastFocus.focus();
}

function afxDlgRender() {
  const d = AFX.dlg;
  if (!d) return;
  const list = $("afx-dlg-list");
  list.replaceChildren(
    ...d.open.map(({ c, i }) => {
      const li = afxEl("li");
      li.classList.toggle("off", !d.sel.has(i));
      const check = afxEl("label", "check rec-check");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = d.sel.has(i);
      box.setAttribute("aria-describedby", `afx-c-${i}`);
      box.addEventListener("change", () => {
        if (box.checked) d.sel.add(i);
        else d.sel.delete(i);
        li.classList.toggle("off", !box.checked);
        afxDlgState();
      });
      const mark = afxEl("span", "box");
      mark.setAttribute("aria-hidden", "true");
      const text = afxEl("span", "rec-label");
      text.append(afxEl("span", "afx-dlg-label", afxLabel(c)));
      if (c.why) text.append(afxEl("span", "afx-dlg-why", c.why));
      text.title = c.key;
      check.append(box, mark, text);
      const ch = afxChange(c);
      ch.id = `afx-c-${i}`;
      li.append(check, ch);
      return li;
    }),
  );
  afxDlgState();
}

// The dialog's note (why nothing may be written now) and its apply button.
function afxDlgState() {
  const d = AFX.dlg;
  if (!d) return;
  const why = afxBlocked();
  const notes = $("afx-notes");
  notes.replaceChildren();
  if (why) {
    const n = afxEl("div");
    setI18n(n, why);
    notes.append(n);
  }
  const btn = $("afx-apply");
  setI18n(btn, "aifix.apply_selected", { n: d.sel.size });
  btn.disabled = !!why || !d.sel.size || AFX.busy;
}

// The ticked changes through save_settings; then the line in the answer with "Rückgängig".
async function afxApply() {
  const d = AFX.dlg;
  if (!d || AFX.busy) return;
  const pick = d.open.filter(({ i }) => d.sel.has(i));
  if (!pick.length) return;
  const why = afxBlocked();
  if (why) {
    toast(t(why), true);
    afxDlgState();
    return;
  }
  const to = pick.map(({ c }) => ({ store: c.store, section: c.section, key: c.key, value: c.value }));
  const from = pick.map(({ c }) => ({ store: c.store, section: c.section, key: c.key, value: c.current }));
  AFX.busy = true;
  afxDlgState();
  try {
    await invoke("save_settings", { changes: to });
  } catch (e) {
    toast(errText(e), true);
    return;
  } finally {
    AFX.busy = false;
    afxDlgState();
  }
  const { box, card } = d;
  afxClose();
  for (const { i } of pick) {
    const li = card.querySelector(`li[data-i="${i}"]`);
    if (li) li.classList.add("done");
  }
  afxSyncFix(d.changes, card);
  afxResult(box, card, d.changes, pick, from);
  await afxReload();
}

async function afxReload() {
  if (typeof loadSettings === "function") await loadSettings();
  if (typeof LOGS !== "undefined" && LOGS.perf && typeof perfRun === "function") perfRun();
}

// "✦ Mit KI beheben" while a change is still open.
function afxSyncFix(changes, card) {
  const b = card.querySelector(".afx-fix");
  if (b) b.disabled = !afxOpenChanges(changes, card).length;
}

function afxSummary(pick) {
  return pick.map(({ c }) => `${afxLabel(c)}: ${afxValue(c.key, c.current)} → ${afxValue(c.key, c.value)}`).join(", ");
}

// "✓ 2 Änderungen übernommen: …" in the answer, with "Rückgängig" (remembered in memory).
function afxResult(box, card, changes, pick, from) {
  const line = afxEl("div", "afx-result ok");
  line.setAttribute("role", "status");
  const text = afxEl("span");
  setI18n(text, "aifix.applied", { n: pick.length, list: afxSummary(pick) });
  const undo = afxEl("button", "link small afx-undo");
  undo.type = "button";
  setI18n(undo, "aifix.undo");
  undo.addEventListener("click", async () => {
    const why = afxBlocked();
    if (why) {
      toast(t(why), true);
      return;
    }
    undo.disabled = true;
    try {
      await invoke("save_settings", { changes: from });
    } catch (e) {
      undo.disabled = false;
      toast(errText(e), true);
      return;
    }
    undo.remove();
    line.classList.replace("ok", "undone");
    setI18n(text, "aifix.undone", { n: pick.length, list: afxSummary(pick.map(({ c, i }) => ({ c: { ...c, current: c.value, value: c.current }, i }))) });
    for (const { i } of pick) {
      const li = card.querySelector(`li[data-i="${i}"]`);
      if (li) li.classList.remove("done");
    }
    afxSyncFix(changes, card);
    toast(t("aifix.undone_toast"));
    await afxReload();
  });
  line.append(text, undo);
  box.append(line);
  toast(t("aifix.applied_toast", { n: pick.length }));
  const host = box.parentElement;
  if (host && box.classList.contains("in-log")) host.scrollTop = host.scrollHeight;
}

/* ---------- the KI-Assistenten card: own instructions ---------- */

function afxUserCount() {
  const ta = $("aia-user");
  setI18n($("aia-user-count"), "aifix.user_count", { n: ta.value.length, max: AFX.max });
  $("aia-user-save").disabled = ta.value.trim() === AFX.user.trim();
  $("aia-privacy-user").classList.toggle("hidden", !AFX.user.trim());
}

async function afxUserLoad() {
  try {
    const v = await invoke("ai_instructions");
    AFX.user = v.user || "";
    AFX.max = v.max || AFX.max;
    $("aia-user").maxLength = AFX.max;
    $("aia-user").value = AFX.user;
  } catch (e) {
    console.error(e);
  }
  afxUserCount();
}

async function afxUserSave() {
  try {
    AFX.user = await invoke("ai_user_instructions_set", { text: $("aia-user").value });
    $("aia-user").value = AFX.user;
    toast(t("aifix.user_saved"));
  } catch (e) {
    toast(errText(e), true);
  }
  afxUserCount();
}

// "Anweisungen ansehen": the instructions a run gets now, read-only, copyable.
async function afxShowInstructions() {
  AFX.lastFocus = document.activeElement;
  const pre = $("afx-instr-text");
  setRaw(pre, t("aia.loading"));
  $("afx-instr-modal").classList.remove("hidden");
  $("afx-instr-close").focus();
  try {
    const v = await invoke("ai_instructions");
    setRaw(pre, v.markdown);
  } catch (e) {
    setRaw(pre, errText(e));
  }
}

function afxCloseInstructions() {
  $("afx-instr-modal").classList.add("hidden");
  if (AFX.lastFocus && document.body.contains(AFX.lastFocus)) AFX.lastFocus.focus();
}

// The adapted recommendations' count and "Alle angepassten Empfehlungen zurücksetzen".
function afxAdaptedSync() {
  const row = $("aia-adapted");
  if (!row) return;
  const n = typeof rec !== "undefined" && rec.adapted ? rec.adapted.size : 0;
  row.classList.toggle("hidden", !n);
  setI18n($("aia-adapted-text"), "aifix.adapted_count", { n });
}

function afxModalKeys(modal, close) {
  modal.addEventListener("mousedown", (e) => {
    if (e.target === modal) close();
  });
  modal.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "Tab") {
      const f = [...modal.querySelectorAll("button:not(:disabled):not(.hidden), input:not(:disabled), [tabindex='0']")];
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
}

function initAiFix() {
  if (!window.__TAURI__ || !$("afx-modal")) return;
  $("afx-apply").addEventListener("click", afxApply);
  $("afx-cancel").addEventListener("click", afxClose);
  $("afx-x").addEventListener("click", afxClose);
  afxModalKeys($("afx-modal"), afxClose);
  $("afx-instr-close").addEventListener("click", afxCloseInstructions);
  $("afx-instr-x").addEventListener("click", afxCloseInstructions);
  $("afx-instr-copy").addEventListener("click", () => aiaCopyText($("afx-instr-text").textContent));
  afxModalKeys($("afx-instr-modal"), afxCloseInstructions);
  $("aia-user").addEventListener("input", afxUserCount);
  $("aia-user-save").addEventListener("click", afxUserSave);
  $("aia-instr-show").addEventListener("click", afxShowInstructions);
  $("aia-adapted-reset").addEventListener("click", async () => {
    try {
      const n = await invoke("adapted_reset", { key: null });
      toast(t("aifix.adapted_reset_done", { n }));
    } catch (e) {
      toast(errText(e), true);
    }
    if (typeof loadRecommended === "function") await loadRecommended();
  });
  // a session's end analysed play.log: the adapted recommendations may have changed
  window.__TAURI__.event.listen("perf-analysis", () => {
    if (typeof loadRecommended === "function") loadRecommended();
  });
  afxUserLoad();
}
