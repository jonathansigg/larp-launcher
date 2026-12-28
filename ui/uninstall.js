"use strict";

// "Deinstallieren" at the bottom of the System page: one dialog that lists what the launcher and
// larp left on this PC (main.rs uninstall_inventory), each with its path, size and a checkbox
// (all ticked), plus "Spielstände behalten" and "Launcher selbst auch löschen" (both ticked).
// "Endgültig löschen" runs the uninstall as a job (uninstall-line, uninstall-done). Afterwards the
// launcher closes itself; when something could not be removed it waits for "Schließen".
// Focus-trapped like the other dialogs; Esc cancels before the start.

const unin = {
  phase: "closed", // closed | loading | ready | running | done | aborted
  items: [], // inventory items (uninstall::Item)
  sizes: {}, // path -> { bytes, refused } once computed
  chosen: new Set(), // paths ticked in the list
  savesRoot: null,
  started: false, // an uninstall ran: the launcher is going away
  lastFocus: null,
  closeTimer: 0,
  gen: 0, // one per opening, so a late size of an earlier one is dropped
};

function uninOpen() {
  return unin.phase !== "closed";
}

// Why the dialog cannot start now: larp runs or a job runs. A key or null.
function uninBlock() {
  if (app.running) return runningKey("uninst.blocked_running");
  if (app.updating) return "uninst.blocked_job";
  return null;
}

function renderUninstButton() {
  const why = uninBlock();
  setBlocked($("uninst-btn"), $("uninst-why"), why ? [why] : null);
  if (unin.phase === "ready") renderUninstActions();
}

// `1,2 GB`, `350 MB`, `12 KB`, in the UI language.
function uninSize(bytes) {
  const n = (v, digits) => new Intl.NumberFormat(currentLang, { maximumFractionDigits: digits }).format(v);
  if (bytes >= 1e9) return `${n(bytes / 1e9, 1)} GB`;
  if (bytes >= 1e6) return `${n(bytes / 1e6, 0)} MB`;
  return `${n(Math.max(bytes / 1e3, bytes > 0 ? 1 : 0), 0)} KB`;
}

const uninSelf = () => unin.items.find((i) => i.kind === "exe");
const uninListed = () => unin.items.filter((i) => i.kind !== "exe");
// refused by the inventory or by the deep check of its size
const uninRefused = (it) => it.refused || (unin.sizes[it.path] && unin.sizes[it.path].refused) || null;

function uninRow(it) {
  const li = document.createElement("li");
  li.className = "uninst-row";
  const refused = uninRefused(it);
  li.classList.toggle("off", !!refused || !unin.chosen.has(it.path));
  const check = document.createElement("label");
  check.className = "check uninst-check";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = !refused && unin.chosen.has(it.path);
  box.disabled = !!refused || unin.phase !== "ready";
  box.addEventListener("change", () => {
    if (box.checked) unin.chosen.add(it.path);
    else unin.chosen.delete(it.path);
    li.classList.toggle("off", !box.checked);
    renderUninstOpts();
    renderUninstActions();
  });
  const mark = document.createElement("span");
  mark.className = "box";
  mark.setAttribute("aria-hidden", "true");
  const label = document.createElement("span");
  label.className = "uninst-label";
  setI18n(label, `uninst.item.${it.kind}`);
  check.append(box, mark, label);
  const size = document.createElement("span");
  size.className = "uninst-size";
  const s = unin.sizes[it.path];
  if (s) setRaw(size, uninSize(s.bytes));
  else setI18n(size, "uninst.size_busy");
  const n = unin.items.indexOf(it);
  const path = document.createElement("div");
  path.id = `uninst-p-${n}`;
  path.className = "uninst-path";
  path.textContent = it.path;
  li.append(check, size, path);
  // what is special about it: refused (why), only larp's own files go, holds saves, holds the
  // launcher, git working copies, removed after the launcher closed
  const parts = refused
    ? [refused]
    : [
        it.only_own && t("uninst.only_own"),
        it.saves && t("uninst.has_saves"),
        it.holds_exe && t("uninst.holds_exe"),
        it.kind === "build" && t("uninst.build_note"),
        it.after_exit && t("uninst.after_exit"),
      ].filter(Boolean);
  const described = [path.id];
  if (parts.length) {
    const note = document.createElement("div");
    note.id = `uninst-n-${n}`;
    note.className = refused ? "uninst-note err" : "uninst-note";
    setRaw(note, parts.join(" · "));
    li.append(note);
    described.push(note.id);
  }
  box.setAttribute("aria-describedby", described.join(" "));
  return li;
}

// The saves hint and the launcher's own checkbox.
function renderUninstOpts() {
  const savesItems = uninListed().filter((i) => i.saves && !uninRefused(i));
  const keepRow = $("uninst-keep-row");
  keepRow.classList.toggle("hidden", savesItems.length === 0);
  const anySaves = savesItems.some((i) => unin.chosen.has(i.path));
  const keep = $("uninst-keep");
  keep.disabled = !anySaves || unin.phase !== "ready";
  const hint = $("uninst-keep-hint");
  if (!anySaves) setI18n(hint, "uninst.keep_none");
  else if (keep.checked && unin.savesRoot) setI18n(hint, "uninst.keep_hint", { p: unin.savesRoot });
  else if (keep.checked) setI18n(hint, "uninst.keep_hint", { p: "" });
  else setI18n(hint, "uninst.keep_off");
  hint.classList.toggle("warn", anySaves && !keep.checked);
  const self = uninSelf();
  $("uninst-self-row").classList.toggle("hidden", !self);
  $("uninst-self").disabled = unin.phase !== "ready";
  if (self) setRaw($("uninst-self-hint"), self.path);
}

// The paths that would be deleted now.
function uninChosenPaths() {
  const paths = uninListed()
    .filter((i) => !uninRefused(i) && unin.chosen.has(i.path))
    .map((i) => i.path);
  const self = uninSelf();
  if (self && $("uninst-self").checked) paths.push(self.path);
  return paths;
}

function renderUninstTotal() {
  const el = $("uninst-total");
  const chosen = uninChosenPaths();
  if (unin.phase === "loading" || !unin.items.length) return setRaw(el, "");
  if (!chosen.length) return setI18n(el, "uninst.total_none");
  if (chosen.some((p) => !unin.sizes[p])) return setI18n(el, "uninst.total_busy");
  const total = chosen.reduce((a, p) => a + unin.sizes[p].bytes, 0);
  setI18n(el, "uninst.total", { size: uninSize(total) });
}

function renderUninstActions() {
  const ok = $("uninst-ok");
  const cancel = $("uninst-cancel");
  const form = unin.phase === "loading" || unin.phase === "ready";
  ok.classList.toggle("hidden", !form);
  ok.disabled = unin.phase !== "ready" || !uninChosenPaths().length || !!uninBlock();
  cancel.classList.toggle("hidden", unin.phase === "running");
  setI18n(cancel, form ? "uninst.cancel" : "uninst.close");
  $("uninst-x").classList.toggle("hidden", !form);
  renderUninstTotal();
}

function renderUninstForm() {
  const listed = uninListed();
  $("uninst-loading").classList.toggle("hidden", unin.phase !== "loading");
  const list = $("uninst-list");
  list.replaceChildren(...listed.map(uninRow));
  list.classList.toggle("hidden", listed.length === 0);
  $("uninst-none").classList.toggle("hidden", unin.phase === "loading" || unin.items.length !== 0);
  renderUninstOpts();
  renderUninstActions();
}

async function openUninstall() {
  if (uninOpen() || isBlocked($("uninst-btn"))) return;
  unin.lastFocus = document.activeElement;
  unin.phase = "loading";
  unin.gen += 1;
  unin.items = [];
  unin.sizes = {};
  unin.chosen = new Set();
  $("uninst-keep").checked = true;
  $("uninst-self").checked = true;
  $("uninst-form").classList.remove("hidden");
  $("uninst-progress").classList.add("hidden");
  $("uninst-warn").classList.remove("hidden");
  $("uninst-modal").classList.remove("hidden");
  renderUninstForm();
  $("uninst-cancel").focus();
  let inv;
  try {
    inv = await invoke("uninstall_inventory");
  } catch (e) {
    closeUninstall();
    toast(errText(e), true);
    return;
  }
  if (unin.phase !== "loading") return; // closed meanwhile
  unin.items = inv.items || [];
  unin.savesRoot = inv.saves_root || null;
  unin.chosen = new Set(unin.items.filter((i) => !i.refused && i.kind !== "exe").map((i) => i.path));
  unin.phase = "ready";
  renderUninstForm();
  ($("uninst-list").querySelector("input:not(:disabled)") || $("uninst-cancel")).focus();
  // the sizes in the background, each on its own (a folder may be tens of GB)
  const gen = unin.gen;
  for (const it of unin.items) {
    invoke("uninstall_size", { path: it.path })
      .catch(() => ({ bytes: 0, refused: null }))
      .then((s) => {
        if (gen === unin.gen) uninSizeDone(it, s);
      });
  }
}

// One size is known: shown, and a deep-check refusal unticks the row. The focus stays on the row.
function uninSizeDone(it, s) {
  unin.sizes[it.path] = s;
  if (unin.phase !== "ready") return;
  if (s.refused) unin.chosen.delete(it.path);
  const rows = [...$("uninst-list").children];
  const at = document.activeElement && document.activeElement.closest(".uninst-row");
  const index = at ? rows.indexOf(at) : -1;
  renderUninstForm();
  if (index >= 0) {
    const box = $("uninst-list").children[index].querySelector("input");
    (box && !box.disabled ? box : $("uninst-cancel")).focus();
  }
}

function closeUninstall() {
  if (!uninOpen() || unin.phase === "running") return;
  if (unin.started) return quitLauncher(); // after an uninstall the launcher goes
  unin.phase = "closed";
  $("uninst-modal").classList.add("hidden");
  if (unin.lastFocus && document.body.contains(unin.lastFocus)) unin.lastFocus.focus();
}

function quitLauncher() {
  clearInterval(unin.closeTimer);
  invoke("quit_launcher").catch((e) => toast(errText(e), true));
}

function uninLog(text) {
  const log = $("uninst-log");
  const el = document.createElement("span");
  el.textContent = text;
  log.append(el);
  log.scrollTop = log.scrollHeight;
}

async function startUninstall() {
  const paths = uninChosenPaths();
  if (unin.phase !== "ready" || !paths.length || uninBlock()) return;
  unin.phase = "running";
  $("uninst-form").classList.add("hidden");
  $("uninst-warn").classList.add("hidden");
  $("uninst-progress").classList.remove("hidden");
  $("uninst-saves").classList.add("hidden");
  $("uninst-fail").classList.add("hidden");
  $("uninst-ai").classList.add("hidden");
  $("uninst-log").replaceChildren();
  $("uninst-status").className = "uninst-status";
  setI18n($("uninst-status"), "uninst.running");
  renderUninstActions();
  $("uninst-log").focus();
  try {
    await invoke("start_uninstall", { paths, keepSaves: $("uninst-keep").checked });
  } catch (e) {
    // refused before anything started (larp runs, a job runs)
    uninstallDone({ ok: false, msg: errText(e) });
  }
}

// A list of { path, reason } rows.
function uninPathRows(rows, cls) {
  return rows.map((f) => {
    const li = document.createElement("li");
    const path = document.createElement("code");
    path.className = "uninst-path";
    path.textContent = f.path;
    const why = document.createElement("div");
    why.className = cls;
    why.textContent = f.reason;
    li.append(path, why);
    return li;
  });
}

// uninstall-done: { ok, msg, partial, saves_dir, failures: [{ path, reason }], after_exit,
// kept: [{ path, reason }] }
function uninstallDone(p) {
  if (unin.phase !== "running") return;
  const status = $("uninst-status");
  if (!p.ok) {
    unin.phase = "aborted";
    // partial: an internal error stopped it midway, some of it may already be gone
    if (p.partial) unin.started = true;
    status.className = "uninst-status err";
    setI18n(status, p.partial ? "uninst.stopped" : "uninst.aborted");
    if (p.msg) uninLog(p.msg);
    $("uninst-ai").classList.remove("hidden");
    renderUninstActions();
    $("uninst-cancel").focus();
    return;
  }
  unin.phase = "done";
  unin.started = true;
  const failures = p.failures || [];
  if (p.saves_dir) {
    $("uninst-saves").classList.remove("hidden");
    $("uninst-saves-path").textContent = p.saves_dir;
  }
  const kept = p.kept || [];
  const fail = $("uninst-fail");
  fail.classList.toggle("hidden", failures.length === 0);
  $("uninst-ai").classList.toggle("hidden", failures.length === 0);
  $("uninst-fail-list").replaceChildren(...uninPathRows(failures, "uninst-note err"));
  $("uninst-kept").classList.toggle("hidden", kept.length === 0);
  $("uninst-kept-list").replaceChildren(...uninPathRows(kept, "uninst-note"));
  renderUninstActions();
  if (failures.length || kept.length) {
    // failures: the user deletes these by hand; kept: left on purpose. Either way the launcher
    // waits for "Schließen" so the list can be read
    status.className = failures.length ? "uninst-status warn" : "uninst-status ok";
    setI18n(status, failures.length ? "uninst.partial_title" : "uninst.done_kept");
    $("uninst-cancel").focus();
    return;
  }
  status.className = "uninst-status ok";
  setI18n(status, "uninst.done");
  // a moment to see where the saves went (and open the folder); then the launcher closes
  let left = p.saves_dir ? 10 : 3;
  const countdown = () => setI18n($("uninst-cancel"), "uninst.close_in", { n: left });
  countdown();
  unin.closeTimer = setInterval(() => {
    left -= 1;
    if (left <= 0) quitLauncher();
    else countdown();
  }, 1000);
  (p.saves_dir ? $("uninst-open") : $("uninst-cancel")).focus();
}

function initUninstall() {
  $("uninst-btn").addEventListener("click", openUninstall);
  $("uninst-cancel").addEventListener("click", closeUninstall);
  $("uninst-x").addEventListener("click", closeUninstall);
  $("uninst-ok").addEventListener("click", startUninstall);
  $("uninst-keep").addEventListener("change", () => {
    renderUninstOpts();
    renderUninstTotal();
  });
  $("uninst-self").addEventListener("change", renderUninstActions);
  $("uninst-open").addEventListener("click", () => {
    invoke("open_saves_folder").catch((e) => toast(errText(e), true));
  });
  $("uninst-modal").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeUninstall();
    } else if (e.key === "Tab") {
      // keep the focus inside the dialog
      const f = [...$("uninst-modal").querySelectorAll("button, input, [tabindex='0']")].filter(
        (el) => !el.disabled && el.offsetParent !== null,
      );
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
  tauri.event.listen("uninstall-line", (e) => {
    const p = e.payload || {};
    if (unin.phase === "running") uninLog(String(p.text ?? ""));
  });
  tauri.event.listen("uninstall-done", (e) => uninstallDone(e.payload || {}));
}
