"use strict";

// Debug mode (main.rs debug_* and issue commands; debugmode.rs, issue.rs): the "Debug-Modus"
// switch under PLAY's start options shows the debug card below. Its options are larp's own
// diagnostic switches (LARP_* variables), each one switchable; the next PLAY starts larp with
// those that are on. After the session the card lists the screenshots taken meanwhile (Game Bar,
// Windows' Screenshots folder, larp's captured frames) to tick for "Debug-Paket erstellen" (a zip
// with logs, frame figures, system facts, versions, settings and report.md; names masked) and
// "Bericht kopieren" (report.md). "Problem melden", also in the crash help, opens a
// preview of the prefilled issue (every field editable), then larp's new-issue page in the
// browser: only for the official repo, and nothing is posted by the launcher.

const DBG = {
  state: null, // debug_state()
  unticked: new Set(), // screenshot paths the user left out
  busy: false,
  issueExit: null, // the crash's exit code while the preview is for a crash
  issueGen: 0,
  lastFocus: null,
  polled: 0, // when the poll last asked while the card is not on screen
};

// The issue form's fields in the preview, in the template's order: [field, label key, rows].
const DBG_ISSUE_FIELDS = [
  ["title", "dbg.field_title", 1],
  ["version", "dbg.field_version", 3],
  ["hardware", "dbg.field_hardware", 6],
  ["summary", "dbg.field_summary", 9],
  ["settings", "dbg.field_settings", 3],
  ["logs", "dbg.field_logs", 10],
];

// The URL stays under this length (issue.rs URL_MAX); the preview shows the count.
const DBG_URL_MAX = 7500;

function dbgTime(unix) {
  const d = new Date(unix * 1000);
  return d.toLocaleString(currentLang, { dateStyle: "medium", timeStyle: "short" });
}

function dbgSize(bytes) {
  return bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

// `quiet`: the poll; nothing is redrawn when nothing changed (a ticked box keeps its focus).
async function dbgLoad(quiet = false) {
  let next = null;
  try {
    next = await invoke("debug_state");
  } catch (e) {
    console.error(e);
  }
  if (quiet && JSON.stringify(next) === JSON.stringify(DBG.state)) return;
  DBG.state = next;
  renderDebugMode();
}

// The options as the backend stores them: { id: on }.
function dbgPicks() {
  const out = {};
  for (const o of (DBG.state && DBG.state.options) || []) out[o.id] = o.on;
  return out;
}

async function dbgSave() {
  const s = DBG.state;
  if (!s) return;
  try {
    await invoke("set_debug_mode", { enabled: s.enabled, options: dbgPicks() });
  } catch (e) {
    toast(errText(e), true);
    await dbgLoad();
  }
}

function dbgOptionRow(o) {
  const row = document.createElement("label");
  row.className = "check dbg-opt";
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = o.on;
  input.addEventListener("change", () => {
    o.on = input.checked;
    renderDebugMode();
    dbgSave();
  });
  const box = document.createElement("span");
  box.className = "box";
  box.setAttribute("aria-hidden", "true");
  const text = document.createElement("span");
  text.className = "dbg-opt-text";
  const name = document.createElement("span");
  name.className = "dbg-opt-name";
  setI18n(name, `dbg.opt.${o.id}`);
  const env = document.createElement("code");
  env.className = "dbg-env";
  env.textContent = o.env + (o.cache_neutral ? "" : " *");
  const help = document.createElement("span");
  help.className = "muted small dbg-opt-help";
  setI18n(help, `dbg.opt.${o.id}.help`);
  text.append(name, " ", env);
  if (o.slow) {
    const warn = document.createElement("span");
    warn.className = "badge dbg-slow";
    setI18n(warn, "dbg.slow");
    text.append(" ", warn);
  }
  text.append(help);
  row.append(input, box, text);
  return row;
}

function dbgShotRow(shot) {
  const row = document.createElement("label");
  row.className = "check dbg-shot";
  const input = document.createElement("input");
  input.type = "checkbox";
  input.checked = !DBG.unticked.has(shot.path);
  input.addEventListener("change", () => {
    if (input.checked) DBG.unticked.delete(shot.path);
    else DBG.unticked.add(shot.path);
  });
  const box = document.createElement("span");
  box.className = "box";
  box.setAttribute("aria-hidden", "true");
  const text = document.createElement("span");
  const name = document.createElement("span");
  name.textContent = shot.name;
  const meta = document.createElement("span");
  meta.className = "muted small";
  setI18n(meta, "dbg.shot_meta", { time: dbgTime(shot.modified_unix), size: dbgSize(shot.size), source: t(`dbg.source.${shot.source}`) });
  text.append(name, " ", meta);
  row.append(input, box, text);
  return row;
}

// The reason the issue buttons are blocked, or null.
function dbgIssueBlock() {
  const s = DBG.state;
  if (!s || !s.installed) return ["dbg.issue_loading"];
  if (!s.issue_allowed) return ["dbg.issue_only_official", { repo: s.repo || "?" }];
  return null;
}

function renderDebugMode() {
  const s = DBG.state;
  const sw = $("dbg-switch");
  sw.checked = !!(s && s.enabled);
  sw.disabled = !s || !s.installed;
  $("dbg-card").classList.toggle("hidden", !(s && s.enabled && s.installed));
  const block = dbgIssueBlock();
  setBlocked($("dbg-crash-issue"), $("dbg-crash-why"), block);
  if (!s) return;
  const opts = $("dbg-options");
  opts.replaceChildren(...s.options.map(dbgOptionRow));
  $("dbg-cache-note").classList.toggle("hidden", !s.options.some((o) => o.on && !o.cache_neutral));
  const on = s.options.filter((o) => o.on).length;
  setI18n($("dbg-status"), "dbg.status", { n: on });

  const sess = s.session;
  const box = $("dbg-session");
  if (!sess) setI18n(box, "dbg.session_none");
  else if (sess.stuck) setI18n(box, "run.stuck_blocked");
  else if (sess.running) setI18n(box, "dbg.session_running", { start: dbgTime(sess.started_unix) });
  else if (sess.ended_unix) {
    const min = Math.max(1, Math.round((sess.ended_unix - sess.started_unix) / 60));
    setI18n(box, "dbg.session_done", { start: dbgTime(sess.started_unix), end: dbgTime(sess.ended_unix), min, n: sess.env.length });
  } else setI18n(box, "dbg.session_open", { start: dbgTime(sess.started_unix) });

  const shots = s.screenshots || [];
  $("dbg-shots-block").classList.toggle("hidden", !sess);
  $("dbg-shots").replaceChildren(...shots.map(dbgShotRow));
  $("dbg-shots-none").classList.toggle("hidden", shots.length > 0);

  const noSession = !sess ? ["dbg.need_session"] : sess.running ? [sess.stuck ? "run.stuck_blocked" : "dbg.wait_end"] : null;
  setBlocked($("dbg-bundle"), null, DBG.busy ? ["dbg.busy"] : noSession);
  setBlocked($("dbg-copy"), null, noSession);
  setBlocked($("dbg-issue"), $("dbg-issue-why"), block);
}

/* ---------- the package and the report ---------- */

async function dbgBundle() {
  if (isBlocked($("dbg-bundle")) || !DBG.state) return;
  let path;
  try {
    path = await invoke("plugin:dialog|save", {
      options: {
        title: t("dbg.bundle_title"),
        defaultPath: DBG.state.bundle_default,
        filters: [{ name: t("dbg.bundle_filter"), extensions: ["zip"] }],
      },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  if (!/\.zip$/i.test(path)) path += ".zip";
  const screenshots = (DBG.state.screenshots || []).map((s) => s.path).filter((p) => !DBG.unticked.has(p));
  DBG.busy = true;
  renderDebugMode();
  try {
    const done = await invoke("debug_bundle", { path, screenshots });
    toast(t("dbg.bundle_done", { n: done.files, p: done.path }));
  } catch (e) {
    toast(errText(e), true, "write the debug package (zip with logs, system info, settings and screenshots) of the last debug session");
  } finally {
    DBG.busy = false;
    renderDebugMode();
  }
}

async function dbgCopyReport() {
  if (isBlocked($("dbg-copy"))) return;
  try {
    const text = await invoke("debug_report");
    await navigator.clipboard.writeText(text);
    toast(t("dbg.report_copied"));
  } catch (e) {
    toast(errText(e), true);
  }
}

/* ---------- the issue preview ---------- */

// The fields as the preview holds them now.
function dbgIssueValues() {
  const out = {};
  for (const [field] of DBG_ISSUE_FIELDS) {
    const el = $(`dbg-f-${field}`);
    out[field] = el ? el.value : "";
  }
  return out;
}

// The length of the URL the fields give (as issue.rs encodes them: UTF-8, %XX).
function dbgUrlLength(values) {
  const enc = (s) => encodeURIComponent(s).replace(/[!'()*]/g, (c) => "%" + c.charCodeAt(0).toString(16).toUpperCase());
  let n = "https://git.larpcity.xyz/larpcity/larp/issues/new?template=.github%2FISSUE_TEMPLATE%2Fbug_report.yml".length;
  for (const [field] of DBG_ISSUE_FIELDS) {
    const v = values[field] || "";
    // "&title=" and "&field:<id>="
    if (v.trim()) n += (field === "title" ? 0 : "field:".length) + field.length + 2 + enc(v).length;
  }
  return n;
}

function dbgRenderLength() {
  const n = dbgUrlLength(dbgIssueValues());
  const el = $("dbg-issue-len");
  setI18n(el, n > DBG_URL_MAX ? "dbg.issue_len_cut" : "dbg.issue_len", { n, max: DBG_URL_MAX });
  el.classList.toggle("warn-text", n > DBG_URL_MAX);
}

async function dbgOpenIssue(exitCode = null) {
  if (dbgIssueBlock()) return;
  const modal = $("dbg-issue-modal");
  if (modal.classList.contains("hidden")) DBG.lastFocus = document.activeElement;
  const gen = ++DBG.issueGen;
  DBG.issueExit = exitCode;
  $("dbg-issue-fields").replaceChildren();
  setI18n($("dbg-issue-status"), "dbg.issue_loading");
  $("dbg-issue-status").classList.remove("hidden", "err");
  setBlocked($("dbg-issue-open"), null, ["dbg.issue_loading"]);
  setRaw($("dbg-issue-len"), "");
  modal.classList.remove("hidden");
  $("dbg-issue-cancel").focus();
  let draft;
  try {
    draft = await invoke("issue_draft", { exitCode });
  } catch (e) {
    if (gen !== DBG.issueGen) return;
    $("dbg-issue-status").classList.add("err");
    setRaw($("dbg-issue-status"), errText(e));
    return;
  }
  if (gen !== DBG.issueGen) return;
  const box = $("dbg-issue-fields");
  for (const [field, key, rows] of DBG_ISSUE_FIELDS) {
    const label = document.createElement("label");
    label.className = "field-label";
    label.htmlFor = `dbg-f-${field}`;
    setI18n(label, key);
    const input = rows === 1 ? document.createElement("input") : document.createElement("textarea");
    input.id = `dbg-f-${field}`;
    input.className = rows === 1 ? "dbg-issue-input" : "prompt-box dbg-issue-area";
    input.spellcheck = false;
    if (rows > 1) input.rows = rows;
    else input.type = "text";
    input.value = draft[field] || "";
    input.addEventListener("input", dbgRenderLength);
    box.append(label, input);
  }
  $("dbg-issue-status").classList.add("hidden");
  setBlocked($("dbg-issue-open"), null, null);
  dbgRenderLength();
  $("dbg-f-summary").focus();
}

function dbgCloseIssue() {
  const modal = $("dbg-issue-modal");
  if (modal.classList.contains("hidden")) return;
  DBG.issueGen++;
  modal.classList.add("hidden");
  const last = DBG.lastFocus;
  if (last && document.body.contains(last)) last.focus();
  else focusPage();
}

async function dbgSubmitIssue() {
  if (isBlocked($("dbg-issue-open"))) return;
  try {
    const cut = await invoke("open_issue", { fields: dbgIssueValues() });
    toast(t(cut ? "dbg.issue_opened_cut" : "dbg.issue_opened"));
    dbgCloseIssue();
  } catch (e) {
    toast(errText(e), true);
  }
}

function initDebugMode() {
  $("dbg-switch").addEventListener("change", async (e) => {
    if (!DBG.state) return;
    DBG.state.enabled = e.target.checked;
    renderDebugMode();
    await dbgSave();
    if (DBG.state.enabled) dbgLoad();
  });
  $("dbg-bundle").addEventListener("click", dbgBundle);
  $("dbg-copy").addEventListener("click", dbgCopyReport);
  $("dbg-issue").addEventListener("click", () => dbgOpenIssue(null));
  $("dbg-crash-issue").addEventListener("click", () => {
    const r = crash.report;
    dbgOpenIssue(r && r.exit_code != null ? r.exit_code : null);
  });
  $("dbg-issue-open").addEventListener("click", dbgSubmitIssue);
  $("dbg-issue-cancel").addEventListener("click", dbgCloseIssue);
  $("dbg-issue-x").addEventListener("click", dbgCloseIssue);
  const modal = $("dbg-issue-modal");
  modal.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      dbgCloseIssue();
    } else if (e.key === "Tab") {
      // keep the focus inside the dialog
      const f = [...modal.querySelectorAll("button, input, textarea")].filter((el) => !el.disabled && el.offsetParent !== null);
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
  dbgLoad();
  // the session's end and new screenshots: looked at while the card is on screen
  setInterval(() => {
    if (document.hidden || DBG.busy) return;
    const s = DBG.state;
    // also after an install or a folder change, which decide whether the switch can be used
    if (s && s.installed && (!s.enabled || $("dbg-card").offsetParent === null)) {
      if (Date.now() - (DBG.polled || 0) < 20000) return;
    }
    DBG.polled = Date.now();
    dbgLoad(true);
  }, 4000);
}
