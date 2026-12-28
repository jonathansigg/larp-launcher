"use strict";

// The Logs page (index.html #page-logs; its card is filled here). Two tabs:
// - "Protokolle": the log files of the larp folder (src/logs.rs logs_list: play.log, larp's own
//   logs, crash logs, dumps listed only, VISE's log) and the launcher's job log of this session,
//   each with its path, size and time and "Ordner öffnen". The viewer loads a file's last 2 MB
//   (logs_read), "Ältere laden" the piece before; only the lines on screen are drawn (fixed row
//   height; with word wrap the last LOGS_WRAP_MAX lines). Search with highlights, a level
//   filter for larp's tracing lines (ERROR / WARN / INFO), word wrap, "Kopieren",
//   "Speichern unter …" and "Namen maskieren" (user and PC names, on by default; also for what
//   is copied or saved). play.log is followed live while the page is shown (logs_follow: the
//   "log-lines" event every 500 ms), with "Pausieren" / "Folgen"; the buffer keeps
//   LOGS_LIVE_CAP lines.
// - "Analyse": play.log's performance analysis (perf_analyze, src/perf.rs): a frame-time
//   summary with a sparkline and the findings, each with its evidence and suggestions;
//   "Anwenden" writes the setting through save_settings after a confirmation, "Zur Einstellung"
//   shows the field on the settings page.
//   "Export diagnostics" (diag.js) writes the zip for community test reports and shows the
//   "Report values" card above the summary.
// After every game session the backend analyses play.log ("perf-analysis" event): a toast
// links here and the menu item gets a dot until the analysis has been looked at.

const LOGS_ROW = 18; // px per line (style.css .lg-row)
const LOGS_LIVE_CAP = 20000;
const LOGS_WRAP_MAX = 4000;
const LOGS_JOB_CAP = 5000;
const LOGS_LEVEL_RE = /^\d{4}-\d\d-\d\dT[\d:.]+Z\s+(ERROR|WARN|INFO|DEBUG|TRACE)\b/;
const LOGS_JOB_ID = "job";

const LOGS = {
  built: false,
  shown: false,
  tab: "files",
  info: null, // logs_list
  sel: null, // the open entry's id
  lines: [],
  levels: [],
  tagged: 0, // lines with a tracing level
  start: 0, // byte range of the loaded piece
  end: 0,
  size: 0,
  trimmed: 0, // lines dropped from the front while following
  filter: [], // indices of the lines shown
  level: "all",
  wrap: false,
  mask: true,
  query: "",
  hits: [], // positions in filter
  hit: -1,
  follow: 0, // the follow's number (logs_follow), 0: none
  autoscroll: true,
  unseen: 0,
  note: null, // [key, params] above the viewer
  job: [],
  perf: null, // perf_analyze
  perfLoaded: false,
  perfBusy: false,
  perfCount: 0, // findings of the last session's analysis
  perfSeen: true,
  drawQueued: false,
  listTimer: 0,
};

const lgEntry = (id) => (LOGS.info ? LOGS.info.entries.find((e) => e.id === id) : null);

// The menu dot (nav.js renderNav): a session's analysis with findings not looked at yet.
function perfTipsPending() {
  return !LOGS.perfSeen && LOGS.perfCount > 0;
}

function lgSize(bytes) {
  const units = ["B", "KB", "MB", "GB"];
  let v = bytes;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) {
    v /= 1024;
    u++;
  }
  return `${v.toLocaleString(currentLang, { maximumFractionDigits: u ? 1 : 0 })} ${units[u]}`;
}

function lgDate(unix) {
  if (!unix) return "–";
  return new Date(unix * 1000).toLocaleString(currentLang, { dateStyle: "short", timeStyle: "short" });
}

function lgLevel(line) {
  const m = LOGS_LEVEL_RE.exec(line);
  return m ? m[1].toLowerCase() : "";
}

/* ---------- the card ---------- */

function logsBuild() {
  const card = $("logs-card");
  card.innerHTML = `
    <div class="lg-tabs segmented" role="tablist" data-i18n-aria-label="page.logs.title">
      <button id="lg-tab-files" type="button" role="tab" data-tab="files" aria-controls="lg-files" class="active" aria-selected="true" data-i18n="logs.tab_files"></button>
      <button id="lg-tab-perf" type="button" role="tab" data-tab="perf" aria-controls="lg-perf" aria-selected="false" tabindex="-1"><span data-i18n="logs.tab_perf"></span><span id="lg-perf-count" class="badge lg-count hidden"></span></button>
    </div>
    <div id="lg-files" class="lg-panel" role="tabpanel" aria-labelledby="lg-tab-files">
      <div class="lg-where small">
        <span class="muted" data-i18n="logs.where"></span>
        <code id="lg-where-path"></code>
        <button id="lg-where-open" class="link" type="button" data-i18n="logs.open_folder"></button>
        <span class="spacer"></span>
        <button id="lg-refresh" class="btn ghost small-btn" type="button" data-i18n="logs.refresh"></button>
      </div>
      <ul id="lg-list" class="lg-list" data-i18n-aria-label="logs.list_label"></ul>
      <div id="lg-viewer" class="lg-viewer hidden">
        <div class="lg-bar">
          <strong id="lg-name" class="lg-name"></strong>
          <span id="lg-live" class="lg-live hidden"><span class="lg-live-dot" aria-hidden="true"></span><span id="lg-live-text"></span></span>
          <span class="spacer"></span>
          <button id="lg-follow" class="btn small-btn hidden" type="button"></button>
          <button id="lg-older" class="btn ghost small-btn" type="button" data-i18n="logs.older"></button>
          <button id="lg-copy" class="btn small-btn" type="button" data-i18n="logs.copy"></button>
          <button id="lg-save" class="btn small-btn" type="button" data-i18n="logs.save"></button>
        </div>
        <div class="lg-bar lg-tools">
          <input id="lg-search" class="lg-search" type="search" autocomplete="off" spellcheck="false" data-i18n-placeholder="logs.search" data-i18n-aria-label="logs.search">
          <span id="lg-hits" class="muted small lg-hits" aria-live="polite"></span>
          <button id="lg-prev" class="btn ghost small-btn" type="button" data-i18n-title="logs.prev" data-i18n-aria-label="logs.prev">↑</button>
          <button id="lg-next" class="btn ghost small-btn" type="button" data-i18n-title="logs.next" data-i18n-aria-label="logs.next">↓</button>
          <div id="lg-levels" class="segmented lg-levels hidden" role="group" data-i18n-aria-label="logs.level">
            <button type="button" data-level="all" class="active" aria-pressed="true" data-i18n="logs.level_all"></button>
            <button type="button" data-level="error" aria-pressed="false" data-i18n="logs.level_error"></button>
            <button type="button" data-level="warn" aria-pressed="false" data-i18n="logs.level_warn"></button>
            <button type="button" data-level="info" aria-pressed="false" data-i18n="logs.level_info"></button>
          </div>
          <span class="spacer"></span>
          <label class="check small"><input id="lg-wrap" type="checkbox"><span class="box" aria-hidden="true"></span><span data-i18n="logs.wrap"></span></label>
          <label class="check small" data-i18n-title="logs.mask_title"><input id="lg-mask" type="checkbox" checked><span class="box" aria-hidden="true"></span><span data-i18n="logs.mask"></span></label>
        </div>
        <div id="lg-note" class="lg-note small hidden"></div>
        <div id="lg-view" class="lg-view" tabindex="0" role="log" data-i18n-aria-label="logs.view_label">
          <div id="lg-spacer" class="lg-spacer"><div id="lg-rows" class="lg-rows"></div></div>
        </div>
        <div id="lg-status" class="muted small"></div>
      </div>
    </div>
    <div id="lg-perf" class="lg-panel hidden" role="tabpanel" aria-labelledby="lg-tab-perf">
      <div class="lg-bar">
        <span id="lg-perf-meta" class="muted small"></span>
        <span class="spacer"></span>
        <button id="lg-perf-run" class="btn small-btn" type="button" data-i18n="logs.perf_run"></button>
        <button id="diag-export" class="btn primary small-btn" type="button" data-i18n="diag.export" data-i18n-title="diag.export_help"></button>
      </div>
      <section id="diag-card" class="diag-card hidden" aria-labelledby="diag-title" aria-live="polite"></section>
      <div id="lg-summary" class="lg-summary hidden"></div>
      <div id="lg-frametimes" class="muted small lg-frametimes hidden"></div>
      <div id="lg-findings" class="lg-findings" aria-live="polite"></div>
      <div id="lg-perf-ai" class="ai-run-row hidden"></div>
      <div id="lg-perf-ai-out" class="ai-out hidden"></div>
    </div>`;
  applyI18n(card);
  LOGS.built = true;

  for (const b of card.querySelectorAll(".lg-tabs button")) b.addEventListener("click", () => logsTab(b.dataset.tab));
  segmentedKeys(card.querySelector(".lg-tabs"));
  $("lg-where-open").addEventListener("click", () => logsOpenFolder(null));
  $("lg-refresh").addEventListener("click", () => logsRefresh());
  $("lg-older").addEventListener("click", logsOlder);
  $("lg-copy").addEventListener("click", logsCopy);
  $("lg-save").addEventListener("click", logsSave);
  $("lg-follow").addEventListener("click", () => {
    LOGS.autoscroll = !LOGS.autoscroll;
    if (LOGS.autoscroll) logsToBottom();
    logsLiveUi();
  });
  let searchTimer = 0;
  $("lg-search").addEventListener("input", () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => logsSearch($("lg-search").value, true), 150);
  });
  $("lg-search").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      logsStep(e.shiftKey ? -1 : 1);
    }
  });
  $("lg-prev").addEventListener("click", () => logsStep(-1));
  $("lg-next").addEventListener("click", () => logsStep(1));
  for (const b of $("lg-levels").querySelectorAll("button")) {
    b.addEventListener("click", () => {
      LOGS.level = b.dataset.level;
      for (const o of $("lg-levels").querySelectorAll("button")) {
        o.classList.toggle("active", o === b);
        o.setAttribute("aria-pressed", String(o === b));
      }
      logsRefilter(true);
    });
  }
  $("lg-wrap").addEventListener("change", (e) => {
    LOGS.wrap = e.target.checked;
    $("lg-view").classList.toggle("wrap", LOGS.wrap);
    logsDraw();
    if (LOGS.autoscroll) logsToBottom();
  });
  $("lg-mask").addEventListener("change", (e) => {
    LOGS.mask = e.target.checked;
    if (LOGS.sel) logsOpen(LOGS.sel);
    if (LOGS.perfLoaded) perfRun();
  });
  const view = $("lg-view");
  view.addEventListener("scroll", () => {
    if (!LOGS.wrap) logsQueueDraw();
    // scrolled up while following: paused; back at the end: following again
    if (LOGS.follow) {
      const atEnd = view.scrollTop + view.clientHeight >= view.scrollHeight - LOGS_ROW * 2;
      if (atEnd !== LOGS.autoscroll) {
        LOGS.autoscroll = atEnd;
        if (atEnd) LOGS.unseen = 0;
        logsLiveUi();
      }
    }
  });
  $("lg-perf-run").addEventListener("click", perfRun);
  $("diag-export").addEventListener("click", diagExport);
}

function logsTab(tab) {
  LOGS.tab = tab;
  for (const b of $("logs-card").querySelectorAll(".lg-tabs button")) {
    const on = b.dataset.tab === tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", String(on));
    b.tabIndex = on ? 0 : -1;
  }
  $("lg-files").classList.toggle("hidden", tab !== "files");
  $("lg-perf").classList.toggle("hidden", tab !== "perf");
  if (tab === "perf") {
    LOGS.perfSeen = true;
    renderNav();
    if (!LOGS.perfLoaded && !LOGS.perfBusy) perfRun();
  } else {
    logsDraw();
  }
}

/* ---------- the list ---------- */

async function logsRefresh() {
  if (!window.__TAURI__) return;
  let info;
  try {
    info = await invoke("logs_list");
  } catch (e) {
    console.error(e);
    return;
  }
  // redrawn only when something changed (a focused row keeps its focus)
  const changed = JSON.stringify(info) !== JSON.stringify(LOGS.info);
  LOGS.info = info;
  if (changed) logsRenderList();
  // play.log missing at first, there now: open it
  const sel = LOGS.sel ? lgEntry(LOGS.sel) : null;
  if (!LOGS.sel || (LOGS.sel !== LOGS_JOB_ID && !sel)) logsOpen("logs/play.log");
}

function logsKindKey(kind) {
  return `logs.kind_${kind}`;
}

function logsRenderList() {
  if (!LOGS.info) return;
  setRaw($("lg-where-path"), LOGS.info.logs_dir);
  const list = $("lg-list");
  const items = [...LOGS.info.entries];
  if (LOGS.job.length) items.push({ id: LOGS_JOB_ID, kind: "job", name: "", path: "", size: 0, modified: 0, exists: true, readable: true, live: false });
  list.replaceChildren(
    ...items.map((e) => {
      const li = document.createElement("li");
      li.className = "lg-item" + (e.id === LOGS.sel ? " sel" : "") + (e.exists ? "" : " missing");
      const open = document.createElement("button");
      open.type = "button";
      open.className = "lg-open";
      open.disabled = !e.readable;
      if (e.id === LOGS.sel) open.setAttribute("aria-current", "true");
      const name = document.createElement("span");
      name.className = "lg-item-name";
      if (e.kind === "job") setI18n(name, "logs.job_name");
      else setRaw(name, e.name);
      const kind = document.createElement("span");
      kind.className = `lg-kind k-${e.kind}`;
      setI18n(kind, logsKindKey(e.kind));
      const meta = document.createElement("span");
      meta.className = "lg-item-meta muted small";
      if (e.kind === "job") setI18n(meta, "logs.job_meta", { n: LOGS.job.length });
      else if (!e.exists) setI18n(meta, "logs.missing");
      else setRaw(meta, `${lgSize(e.size)} · ${lgDate(e.modified)}`);
      const path = document.createElement("span");
      path.className = "lg-item-path muted small";
      setRaw(path, e.path);
      path.title = e.path;
      open.append(name, kind, meta, path);
      if (e.kind === "dump") {
        const note = document.createElement("span");
        note.className = "muted small lg-dump-note";
        setI18n(note, "logs.dump_note");
        open.append(note);
      }
      if (e.live && app.running) {
        const live = document.createElement("span");
        live.className = "lg-live-dot";
        live.setAttribute("aria-hidden", "true");
        name.append(" ", live);
      }
      open.addEventListener("click", () => logsOpen(e.id));
      li.append(open);
      if (e.kind !== "job") {
        const folder = document.createElement("button");
        folder.type = "button";
        folder.className = "link small lg-folder";
        setI18n(folder, "logs.open_folder");
        folder.addEventListener("click", () => logsOpenFolder(e.id));
        li.append(folder);
      }
      return li;
    }),
  );
}

function logsOpenFolder(id) {
  invoke("logs_open_folder", { id }).catch((e) => toast(errText(e), true));
}

/* ---------- the viewer ---------- */

function logsSetLines(lines) {
  LOGS.lines = [];
  LOGS.levels = [];
  LOGS.tagged = 0;
  LOGS.trimmed = 0;
  logsPush(lines);
}

function logsPush(lines) {
  for (const l of lines) {
    const lv = lgLevel(l);
    if (lv) LOGS.tagged++;
    LOGS.lines.push(l);
    LOGS.levels.push(lv);
  }
}

function logsShows(i) {
  const lv = LOGS.levels[i];
  switch (LOGS.level) {
    case "error":
      return lv === "error";
    case "warn":
      return lv === "error" || lv === "warn";
    case "info":
      return lv !== "debug" && lv !== "trace";
    default:
      return true;
  }
}

function logsRefilter(keepHit) {
  LOGS.filter = [];
  for (let i = 0; i < LOGS.lines.length; i++) if (logsShows(i)) LOGS.filter.push(i);
  $("lg-levels").classList.toggle("hidden", LOGS.tagged === 0);
  logsSearch(LOGS.query, keepHit);
}

function logsSplit(text) {
  const lines = text.split("\n");
  if (lines.length && lines[lines.length - 1] === "") lines.pop();
  return lines;
}

async function logsOpen(id) {
  logsStopFollow();
  LOGS.sel = id;
  LOGS.note = null;
  LOGS.autoscroll = true;
  LOGS.unseen = 0;
  $("lg-viewer").classList.remove("hidden");
  logsRenderList();
  const e = id === LOGS_JOB_ID ? null : lgEntry(id);
  setRaw($("lg-name"), e ? e.name : t("logs.job_name"));
  if (id === LOGS_JOB_ID) {
    let text = LOGS.job.join("\n");
    if (LOGS.mask && text) text = await invoke("logs_mask", { text }).catch(() => text);
    logsSetLines(logsSplit(text));
    LOGS.start = 0;
    LOGS.end = 0;
  } else if (!e || !e.exists) {
    logsSetLines([]);
    LOGS.start = 0;
    LOGS.end = 0;
    LOGS.note = ["logs.missing_note"];
  } else {
    setI18n($("lg-status"), "logs.loading");
    try {
      const c = await invoke("logs_read", { id, end: null, live: e.live, mask: LOGS.mask });
      if (LOGS.sel !== id) return;
      logsSetLines(logsSplit(c.text));
      LOGS.start = c.start;
      LOGS.end = c.end;
      LOGS.size = c.size;
    } catch (err) {
      if (LOGS.sel !== id) return;
      logsSetLines([]);
      LOGS.note = ["logs.read_failed", { e: errText(err) }];
    }
  }
  logsRefilter(false);
  logsToBottom();
  logsLiveUi();
  if (e && e.live && LOGS.shown) logsStartFollow();
}

async function logsOlder() {
  const id = LOGS.sel;
  if (!id || id === LOGS_JOB_ID || LOGS.start <= 0 || LOGS.trimmed) return;
  try {
    const c = await invoke("logs_read", { id, end: LOGS.start, live: false, mask: LOGS.mask });
    if (LOGS.sel !== id) return;
    const older = logsSplit(c.text);
    const view = $("lg-view");
    const before = view.scrollHeight;
    const levels = older.map(lgLevel);
    LOGS.tagged += levels.filter(Boolean).length;
    LOGS.lines = older.concat(LOGS.lines);
    LOGS.levels = levels.concat(LOGS.levels);
    LOGS.start = c.start;
    LOGS.autoscroll = false;
    logsRefilter(false);
    // the lines on screen stay where they were
    view.scrollTop += view.scrollHeight - before;
    logsDraw();
    logsLiveUi();
  } catch (e) {
    toast(errText(e), true);
  }
}

function logsQueueDraw() {
  if (LOGS.drawQueued) return;
  LOGS.drawQueued = true;
  requestAnimationFrame(() => {
    LOGS.drawQueued = false;
    logsDraw();
  });
}

function logsRow(pos) {
  const i = LOGS.filter[pos];
  const line = LOGS.lines[i];
  const d = document.createElement("div");
  const lv = LOGS.levels[i];
  d.className = "lg-row" + (lv === "error" || lv === "warn" ? ` lv-${lv}` : "");
  d.dataset.pos = pos;
  const q = LOGS.query.toLowerCase();
  if (!q || !line) {
    // coloured like the job console (console.js)
    if (line) d.classList.add(`k-${conFill(d, line, LOGS.sel === LOGS_JOB_ID)}`);
    else d.textContent = " ";
    return d;
  }
  const low = line.toLowerCase();
  const current = LOGS.hit >= 0 && LOGS.hits[LOGS.hit] === pos;
  let at = 0;
  for (let k = low.indexOf(q); k >= 0; k = low.indexOf(q, at)) {
    if (k > at) d.append(line.slice(at, k));
    const m = document.createElement("mark");
    if (current) m.className = "cur";
    m.textContent = line.slice(k, k + q.length);
    d.append(m);
    at = k + q.length;
  }
  if (at < line.length) d.append(line.slice(at));
  return d;
}

function logsDraw() {
  if (!LOGS.built || LOGS.tab !== "files") return;
  const view = $("lg-view");
  const rows = $("lg-rows");
  const spacer = $("lg-spacer");
  const n = LOGS.filter.length;
  if (LOGS.wrap) {
    const from = Math.max(0, n - LOGS_WRAP_MAX);
    spacer.style.height = "";
    rows.style.transform = "";
    const out = [];
    for (let p = from; p < n; p++) out.push(logsRow(p));
    rows.replaceChildren(...out);
  } else {
    spacer.style.height = `${n * LOGS_ROW}px`;
    const h = view.clientHeight || 400;
    const first = Math.max(0, Math.floor(view.scrollTop / LOGS_ROW) - 40);
    const last = Math.min(n, Math.ceil((view.scrollTop + h) / LOGS_ROW) + 40);
    rows.style.transform = `translateY(${first * LOGS_ROW}px)`;
    const out = [];
    for (let p = first; p < last; p++) out.push(logsRow(p));
    rows.replaceChildren(...out);
  }
  logsStatus();
}

function logsStatus() {
  const note = $("lg-note");
  let n = LOGS.note;
  if (!n && LOGS.wrap && LOGS.filter.length > LOGS_WRAP_MAX) n = ["logs.wrap_cut", { n: LOGS_WRAP_MAX.toLocaleString(currentLang) }];
  if (!n && LOGS.trimmed) n = ["logs.trimmed", { n: LOGS.trimmed.toLocaleString(currentLang) }];
  note.classList.toggle("hidden", !n);
  if (n) setI18n(note, n[0], n[1]);
  const status = $("lg-status");
  if (!LOGS.lines.length) setI18n(status, "logs.empty");
  else if (LOGS.sel === LOGS_JOB_ID || !LOGS.size) setI18n(status, "logs.status_lines", { n: LOGS.lines.length.toLocaleString(currentLang) });
  else
    setI18n(status, "logs.status", {
      n: LOGS.lines.length.toLocaleString(currentLang),
      from: lgSize(LOGS.start),
      size: lgSize(Math.max(LOGS.size, LOGS.end)),
    });
  const older = $("lg-older");
  older.disabled = LOGS.sel === LOGS_JOB_ID || LOGS.start <= 0 || LOGS.trimmed > 0;
}

function logsToBottom() {
  const view = $("lg-view");
  logsDraw();
  view.scrollTop = view.scrollHeight;
  logsDraw();
}

/* ---------- search ---------- */

function logsSearch(query, keepHit) {
  LOGS.query = query;
  LOGS.hits = [];
  const q = query.toLowerCase();
  if (q) {
    for (let p = 0; p < LOGS.filter.length; p++) {
      if (LOGS.lines[LOGS.filter[p]].toLowerCase().includes(q)) LOGS.hits.push(p);
    }
  }
  if (!LOGS.hits.length) LOGS.hit = -1;
  else if (!keepHit || LOGS.hit < 0 || LOGS.hit >= LOGS.hits.length) LOGS.hit = LOGS.hits.length - 1;
  logsHitsUi();
  if (keepHit && LOGS.hit >= 0) logsReveal(LOGS.hits[LOGS.hit]);
  else logsDraw();
}

function logsHitsUi() {
  const el = $("lg-hits");
  if (!LOGS.query) setRaw(el, "");
  else if (!LOGS.hits.length) setI18n(el, "logs.no_hits");
  else setI18n(el, "logs.hits", { i: LOGS.hit + 1, n: LOGS.hits.length });
  $("lg-prev").disabled = LOGS.hits.length < 2;
  $("lg-next").disabled = LOGS.hits.length < 2;
}

function logsStep(dir) {
  if (!LOGS.hits.length) return;
  LOGS.hit = (LOGS.hit + dir + LOGS.hits.length) % LOGS.hits.length;
  logsHitsUi();
  logsReveal(LOGS.hits[LOGS.hit]);
}

// Scrolls the line at filter position `pos` into the middle of the viewer.
function logsReveal(pos) {
  const view = $("lg-view");
  LOGS.autoscroll = false;
  if (LOGS.wrap) {
    logsDraw();
    const row = $("lg-rows").querySelector(`[data-pos="${pos}"]`);
    if (row) view.scrollTop = row.offsetTop - view.clientHeight / 2;
  } else {
    view.scrollTop = pos * LOGS_ROW - view.clientHeight / 2;
    logsDraw();
  }
  logsLiveUi();
}

/* ---------- live ---------- */

async function logsStartFollow() {
  const e = lgEntry(LOGS.sel);
  if (!e || !e.live || LOGS.follow) return;
  try {
    LOGS.follow = await invoke("logs_follow", { id: e.id, from: e.exists ? LOGS.end : 0, mask: LOGS.mask });
  } catch (err) {
    console.error(err);
  }
  logsLiveUi();
}

function logsStopFollow() {
  if (!LOGS.follow) return;
  LOGS.follow = 0;
  invoke("logs_unfollow").catch(() => {});
  logsLiveUi();
}

function logsLines(p) {
  if (!p || p.follow !== LOGS.follow || !LOGS.follow) return;
  if (p.reset) {
    logsSetLines([]);
    LOGS.start = 0;
    LOGS.end = 0;
    LOGS.size = 0;
    LOGS.note = ["logs.reset_note"];
    logsRefresh();
  }
  logsPush(p.lines);
  for (const l of p.lines) LOGS.end += new TextEncoder().encode(l).length + 1;
  // the buffer's cap: the oldest lines go
  const cap = Math.max(LOGS_LIVE_CAP, LOGS.lines.length - p.lines.length);
  const over = LOGS.lines.length - cap;
  if (over > 0) {
    LOGS.tagged -= LOGS.levels.slice(0, over).filter(Boolean).length;
    LOGS.lines.splice(0, over);
    LOGS.levels.splice(0, over);
    LOGS.trimmed += over;
  }
  if (!LOGS.autoscroll) LOGS.unseen += p.lines.length;
  logsRefilter(true);
  if (LOGS.autoscroll) logsToBottom();
  logsLiveUi();
}

function logsLiveUi() {
  if (!LOGS.built) return;
  const following = !!LOGS.follow;
  $("lg-live").classList.toggle("hidden", !following);
  $("lg-live").classList.toggle("on", following && app.running);
  setI18n($("lg-live-text"), app.running ? "logs.live" : "logs.live_waiting");
  const b = $("lg-follow");
  b.classList.toggle("hidden", !following);
  if (LOGS.autoscroll) setI18n(b, "logs.pause");
  else if (LOGS.unseen) setI18n(b, "logs.follow_new", { n: LOGS.unseen });
  else setI18n(b, "logs.follow");
  b.classList.toggle("primary", following && !LOGS.autoscroll);
}

/* ---------- copy and save ---------- */

function logsShownText() {
  return LOGS.filter.map((i) => LOGS.lines[i]).join("\n");
}

async function logsCopy() {
  let text = logsShownText();
  if (!text) return;
  // the files come masked from the backend already; the job log is the UI's own
  if (LOGS.mask && LOGS.sel === LOGS_JOB_ID) text = await invoke("logs_mask", { text });
  try {
    await navigator.clipboard.writeText(text);
    toast(t("logs.copied", { n: LOGS.filter.length.toLocaleString(currentLang) }));
  } catch (e) {
    toast(errText(e), true);
  }
}

async function logsSave() {
  const id = LOGS.sel;
  if (!id) return;
  const e = lgEntry(id);
  const name = e ? e.name.replace(/\.(log|txt)$/i, "") : "larp-launcher-jobs";
  let path;
  try {
    path = await invoke("plugin:dialog|save", {
      options: {
        title: t("logs.save_title"),
        defaultPath: `${name}${LOGS.mask ? "-masked" : ""}.txt`,
        filters: [{ name: t("logs.filter_name"), extensions: ["txt", "log"] }],
      },
    });
  } catch (err) {
    toast(errText(err), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  const args = id === LOGS_JOB_ID ? { path, id: null, text: LOGS.job.join("\n"), mask: LOGS.mask } : { path, id, text: null, mask: LOGS.mask };
  try {
    await invoke("logs_save", args);
    toast(t("logs.saved", { p: path }));
  } catch (err) {
    toast(errText(err), true);
  }
}

/* ---------- the analysis ---------- */

async function perfRun() {
  if (!window.__TAURI__ || LOGS.perfBusy) return;
  LOGS.perfBusy = true;
  $("lg-perf-run").disabled = true;
  setI18n($("lg-perf-meta"), "logs.loading");
  try {
    LOGS.perf = await invoke("perf_analyze", { mask: LOGS.mask });
    LOGS.perfLoaded = true;
  } catch (e) {
    toast(errText(e), true);
  } finally {
    LOGS.perfBusy = false;
    $("lg-perf-run").disabled = false;
  }
  perfRender();
}

function perfCountUi() {
  const n = LOGS.perf ? LOGS.perf.findings.length : LOGS.perfCount;
  const c = $("lg-perf-count");
  c.classList.toggle("hidden", !n);
  setRaw(c, n ? String(n) : "");
}

// The sparkline of the windows' frame rates, with the title's target as a dashed line.
function perfSpark(series, target) {
  const w = 240;
  const h = 48;
  // from a little under the lowest value (or the target) to a little over the highest
  const hi = Math.max(...series, target || 0, 1) * 1.08;
  const lo = Math.max(0, Math.min(...series, target || Infinity) * 0.8);
  const x = (i) => (series.length < 2 ? w / 2 : (i * w) / (series.length - 1));
  const y = (v) => h - 2 - ((v - lo) / (hi - lo || 1)) * (h - 4);
  const pts = series.map((v, i) => `${x(i).toFixed(1)},${y(v).toFixed(1)}`).join(" ");
  const last = series.length - 1;
  const goal = target ? `<line class="lg-spark-target" x1="0" x2="${w}" y1="${y(target).toFixed(1)}" y2="${y(target).toFixed(1)}"/>` : "";
  return `<svg class="lg-spark" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" role="img" aria-label="${t("logs.sum_spark_label").replace(/"/g, "&quot;")}">${goal}<polyline points="${pts}"/><circle cx="${x(last).toFixed(1)}" cy="${y(series[last]).toFixed(1)}" r="2.5"/></svg>`;
}

function perfTile(labelKey, value, sub) {
  const d = document.createElement("div");
  d.className = "lg-tile";
  const l = document.createElement("span");
  l.className = "muted small";
  setI18n(l, labelKey);
  const v = document.createElement("strong");
  setRaw(v, value);
  d.append(l, v);
  if (sub) {
    const s = document.createElement("span");
    s.className = "muted small";
    setI18n(s, sub[0], sub[1]);
    d.append(s);
  }
  return d;
}

function perfRender() {
  perfCountUi();
  aiaSync(); // "Mit KI vertiefen" (aiagents.js) once there is something to deepen
  const r = LOGS.perf;
  const meta = $("lg-perf-meta");
  const sumEl = $("lg-summary");
  const list = $("lg-findings");
  list.replaceChildren();
  sumEl.classList.add("hidden");
  perfFrametimes(r);
  if (!r) {
    setI18n(meta, "logs.perf_none");
    return;
  }
  setI18n(meta, r.partial ? "logs.perf_meta_partial" : "logs.perf_meta", { date: lgDate(r.modified) });
  const s = r.summary;
  if (s) {
    const num = (v, d = 0) => v.toLocaleString(currentLang, { maximumFractionDigits: d, minimumFractionDigits: d });
    sumEl.replaceChildren(
      perfTile("logs.sum_avg", num(s.avg_fps), s.target_fps ? ["logs.sum_target", { fps: num(s.target_fps) }] : null),
      perfTile("logs.sum_low", num(s.low1_fps)),
      perfTile("logs.sum_median", `${num(s.median_ms, 1)} ms`),
      perfTile("logs.sum_hitches", t("logs.sum_hitches_val", { n: s.hitches, of: s.windows })),
    );
    if (s.series.length > 1) {
      const sp = document.createElement("div");
      sp.className = "lg-tile lg-spark-tile";
      const l = document.createElement("span");
      l.className = "muted small";
      setI18n(l, "logs.sum_spark", { n: s.windows });
      sp.append(l);
      sp.insertAdjacentHTML("beforeend", perfSpark(s.series, s.target_fps));
      sumEl.append(sp);
    }
    sumEl.classList.remove("hidden");
  }
  if (!r.findings.length) {
    const ok = document.createElement("div");
    ok.className = "lg-clean";
    const h = document.createElement("strong");
    setI18n(h, r.has_reports ? "logs.perf_clean" : "logs.perf_no_data");
    const p = document.createElement("p");
    p.className = "muted small";
    setI18n(p, r.has_reports ? "logs.perf_clean_sub" : "logs.perf_no_data_sub");
    ok.append(h, p);
    list.append(ok);
    return;
  }
  for (const f of r.findings) list.append(perfFinding(f));
}

// The PresentMon recording of the analysed run (src/presentmon.rs), one row per frame.
function perfFrametimes(r) {
  const el = $("lg-frametimes");
  const f = r && r.frametimes;
  el.classList.toggle("hidden", !f);
  if (!f) return;
  const num = (v, d = 1) => v.toLocaleString(currentLang, { maximumFractionDigits: d, minimumFractionDigits: d });
  setI18n(el, "logs.frametimes", { n: f.frames.toLocaleString(currentLang), avg: num(f.avg_fps), low: num(f.low1_fps), file: f.file });
}

// A value as the settings page shows it ("default" → "Standard", "dlss" → "DLSS").
function perfValue(v) {
  return typeof choiceText === "function" ? choiceText(v) : v;
}

function perfFinding(f) {
  const box = document.createElement("article");
  box.className = `lg-finding sev-${f.severity}`;
  const head = document.createElement("div");
  head.className = "lg-f-head";
  const sev = document.createElement("span");
  sev.className = `lg-sev sev-${f.severity}`;
  setI18n(sev, `logs.sev_${f.severity}`);
  const title = document.createElement("h3");
  setI18n(title, `perf.f.${f.id}.title`, f.params);
  head.append(sev, title);
  const text = document.createElement("p");
  text.className = "lg-f-text";
  setI18n(text, `perf.f.${f.id}.text`, f.params);
  box.append(head, text);
  if (f.suggestions.length) {
    const ul = document.createElement("ul");
    ul.className = "lg-sugs";
    for (const s of f.suggestions) ul.append(perfSuggestion(s));
    box.append(ul);
  }
  if (f.evidence.length) {
    const det = document.createElement("details");
    det.className = "lg-evidence";
    const sum = document.createElement("summary");
    setI18n(sum, "logs.evidence", { n: f.evidence.length });
    det.append(sum);
    for (const ev of f.evidence) {
      const row = document.createElement("div");
      row.className = "lg-ev";
      const where = document.createElement("span");
      where.className = "muted small lg-ev-where";
      setI18n(where, ev.time ? "logs.line_time" : "logs.line", { n: ev.line, time: ev.time || "" });
      const code = document.createElement("code");
      code.textContent = ev.text;
      const show = document.createElement("button");
      show.type = "button";
      show.className = "link small";
      setI18n(show, "logs.show_in_log");
      show.addEventListener("click", () => perfShowLine(ev));
      row.append(where, show, code);
      det.append(row);
    }
    box.append(det);
  }
  return box;
}

function perfSuggestion(s) {
  const li = document.createElement("li");
  const p = { ...s.params };
  if (p.value !== undefined) p.value = perfValue(p.value);
  if (p.current !== undefined) p.current = perfValue(p.current);
  const text = document.createElement("span");
  setI18n(text, `perf.s.${s.id}`, p);
  li.append(text);
  if (s.set || s.jump) {
    const acts = document.createElement("span");
    acts.className = "lg-sug-acts";
    if (s.set) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn primary small-btn";
      setI18n(b, "logs.apply");
      b.addEventListener("click", () => perfApply(s));
      acts.append(b);
    }
    if (s.jump) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "link small";
      // "#pagefile": a card of the System page, not a setting
      setI18n(b, s.jump.startsWith("#") ? `logs.jump_${s.jump.slice(1)}` : "logs.jump");
      b.addEventListener("click", () => perfJump(s.jump));
      acts.append(b);
    }
    li.append(acts);
  }
  return li;
}

function perfLabel(id, key) {
  try {
    if (id && app.settings && app.settings.has(id)) return fieldText(id).label;
  } catch (e) {
    console.error(e);
  }
  return key;
}

// "Anwenden": one value through the settings' own save (save_settings), after a confirmation.
async function perfApply(s) {
  if (app.running) {
    toast(t(runningKey("logs.apply_running")), true);
    return;
  }
  if (changedIds().length || ctlDirty()) {
    toast(t("logs.apply_unsaved"), true);
    return;
  }
  const label = perfLabel(s.jump, s.set.key);
  const ok = await confirmDialog("logs.apply_title", "logs.apply_text", "logs.apply_ok", {
    label,
    from: perfValue(s.set.current),
    to: perfValue(s.set.value),
  });
  if (!ok) return;
  const { store, section, key, value } = s.set;
  try {
    await invoke("save_settings", { changes: [{ store, section, key, value }] });
    toast(t("logs.applied", { label, value: perfValue(value) }));
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  await loadSettings();
  perfRun();
}

// "Zur Einstellung": the settings page with the field focused (the drawer opened if it is there).
function perfJump(id) {
  if (id.startsWith("#")) {
    const card = $(id.slice(1));
    showPage("system", { focus: card && (card.querySelector("h2") || card) });
    if (card) {
      card.classList.add("lg-flash");
      setTimeout(() => card.classList.remove("lg-flash"), 2400);
    }
    return;
  }
  showPage("settings");
  const f = [...document.querySelectorAll(".field[data-id]")].find((x) => x.dataset.id === id);
  if (!f) {
    toast(t("logs.jump_missing"), true);
    return;
  }
  const drawer = $("drawer");
  if (drawer && drawer.contains(f) && drawer.classList.contains("hidden")) $("drawer-toggle").click();
  const ctl = f.querySelector("input, select, .cs-trigger, button") || f;
  showPage("settings", { focus: ctl });
  f.classList.add("lg-flash");
  setTimeout(() => f.classList.remove("lg-flash"), 2400);
}

// "Im Log zeigen": play.log in the viewer, searched for the line's time (or its start).
async function perfShowLine(ev) {
  logsTab("files");
  if (LOGS.sel !== "logs/play.log") await logsOpen("logs/play.log");
  const q = ev.time ? ev.text.slice(0, 27) : ev.text.slice(0, 60);
  $("lg-search").value = q;
  logsSearch(q, false);
  if (LOGS.hits.length) {
    // the first line with it
    LOGS.hit = 0;
    logsHitsUi();
    logsReveal(LOGS.hits[0]);
  }
}

// The toast after a game session with findings, with a button to the analysis.
function perfToast(n) {
  toast(t("logs.tips_toast", { n }));
  const el = $("toast");
  const b = document.createElement("button");
  b.type = "button";
  b.className = "btn small-btn toast-ai";
  setI18n(b, "logs.tips_open");
  b.addEventListener("click", () => {
    el.classList.remove("show");
    logsShowPerf();
  });
  el.append(b);
  el.classList.add("has-ai");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 12000);
}

function logsShowPerf() {
  showPage("logs", { focus: true });
  logsTab("perf");
  perfRun();
}

/* ---------- page ---------- */

function logsPageShown(on) {
  if (on === LOGS.shown) return;
  LOGS.shown = on;
  clearInterval(LOGS.listTimer);
  if (!on) {
    logsStopFollow();
    return;
  }
  logsRefresh().then(() => {
    const e = lgEntry(LOGS.sel);
    if (e && e.live) logsStartFollow();
  });
  // sizes and times, and play.log's live dot while larp runs
  LOGS.listTimer = setInterval(() => {
    logsRefresh();
    logsLiveUi();
  }, 5000);
  if (LOGS.tab === "perf" && !LOGS.perfLoaded) perfRun();
  logsDraw();
}

function logsInit() {
  if (!$("logs-card")) return;
  logsBuild();
  const page = $("page-logs");
  new MutationObserver(() => logsPageShown(!page.classList.contains("hidden"))).observe(page, { attributes: true, attributeFilter: ["class"] });
  // dates and numbers in the new language's format
  new MutationObserver(() => {
    logsRenderList();
    if (LOGS.perfLoaded) perfRender();
    logsStatus();
    logsHitsUi();
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  window.addEventListener("resize", logsQueueDraw);
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.event) return;
  tauri.event.listen("log-lines", (e) => logsLines(e.payload));
  // the job log of this session (main.rs JobLine), beside source.js's panel
  tauri.event.listen("job-line", (e) => {
    const p = e.payload || {};
    LOGS.job.push(String(p.text ?? ""));
    if (LOGS.job.length > LOGS_JOB_CAP) LOGS.job.splice(0, LOGS.job.length - LOGS_JOB_CAP);
  });
  tauri.event.listen("perf-analysis", (e) => {
    const p = e.payload || {};
    LOGS.perfCount = p.findings || 0;
    LOGS.perfSeen = LOGS.shown && LOGS.tab === "perf";
    LOGS.perfLoaded = false;
    perfCountUi();
    renderNav();
    if (LOGS.perfSeen) perfRun();
    if (LOGS.perfCount) perfToast(LOGS.perfCount);
  });
}

document.addEventListener("DOMContentLoaded", logsInit);
