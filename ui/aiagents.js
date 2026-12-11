"use strict";

// Local AI assistants (src/aiagents.rs): the "KI-Assistenten" card on the System page (which
// agent CLIs are installed, "Verwenden" per assistant, the default one, install hints) and the
// runs: "Mit <Claude Code> analysieren" beside "Mit KI um Hilfe fragen" after a failed job (the
// answer goes into the job console under the job's lines), in the AI help dialog, and "Mit KI
// vertiefen" in the crash panel and the Logs page's performance analysis (the answer under it).
// Nothing runs unless the user clicks; the answer streams in as `ai-line` events and is shown as
// minimal Markdown (console.js conMarkdown: escaped, no raw HTML); the settings it proposes to
// change follow it as "Vorgeschlagene Änderungen" with "Mit KI beheben" (aifix.js).

const AIA = {
  agents: [], // ai_agents_list
  loaded: false,
  loading: false,
  run: null, // { id, sink } of the running analysis
  pick: "", // the agent picked in a run row's choice (empty: the default)
};

// Installed and switched on, the default first.
function aiaUsable() {
  const on = AIA.agents.filter((a) => a.found && a.enabled);
  return on.sort((a, b) => Number(b.is_default) - Number(a.is_default));
}

// The agent a run uses: the one picked in a row's choice, else the default.
function aiaChosen() {
  const u = aiaUsable();
  return u.find((a) => a.id === AIA.pick) || u[0] || null;
}

/* ---------- the System card ---------- */

async function aiaLoad(refresh = false) {
  if (!window.__TAURI__ || AIA.loading) return;
  AIA.loading = true;
  if (!AIA.loaded || refresh) aiaRenderCard();
  try {
    AIA.agents = await invoke("ai_agents_list", { refresh });
    AIA.loaded = true;
  } catch (e) {
    toast(errText(e), true);
  } finally {
    AIA.loading = false;
  }
  aiaRenderCard();
  aiaSync();
}

async function aiaSave(enabled, def) {
  try {
    const s = await invoke("ai_agents_set", { enabled, default: def });
    for (const a of AIA.agents) {
      a.enabled = s.enabled.includes(a.id);
      a.is_default = s.default === a.id;
    }
  } catch (e) {
    toast(errText(e), true);
  }
  aiaRenderCard();
  aiaSync();
}

function aiaToggle(id, on) {
  const enabled = AIA.agents.filter((a) => (a.id === id ? on : a.enabled)).map((a) => a.id);
  const cur = AIA.agents.find((a) => a.is_default);
  aiaSave(enabled, cur && enabled.includes(cur.id) ? cur.id : enabled[0] || null);
}

function aiaCopyText(text) {
  navigator.clipboard.writeText(text).then(
    () => toast(t("aia.copied")),
    () => toast(text),
  );
}

function aiaEl(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

function aiaRow(a) {
  const li = aiaEl("li", `aia-row aia-${a.id}${a.found ? " found" : ""}${a.enabled && a.found ? " on" : ""}`);
  const logo = aiaEl("span", "aia-logo", a.name.charAt(0));
  logo.setAttribute("aria-hidden", "true");
  const main = aiaEl("div", "aia-main");
  const top = aiaEl("div", "aia-top");
  const name = aiaEl("strong", "aia-name", a.name);
  const prov = aiaEl("span", "muted small", a.provider);
  const pill = aiaEl("span", `aia-pill ${a.found ? "ok" : "off"}`);
  if (a.found && a.version) setI18n(pill, "aia.found", { version: a.version });
  else setI18n(pill, a.found ? "aia.no_version" : "aia.missing");
  top.append(name, prov, pill);
  main.append(top);
  if (a.found) {
    const path = aiaEl("code", "aia-path", a.path || "");
    main.append(path);
  } else {
    const hint = aiaEl("div", "aia-install");
    const lab = aiaEl("span", "muted small");
    setI18n(lab, a.shell === "terminal" ? "aia.install_hint_linux" : "aia.install_hint");
    hint.append(lab);
    for (const cmd of a.install) {
      const row = aiaEl("div", "aia-cmd");
      const code = aiaEl("code", "", cmd);
      const copy = aiaEl("button", "btn ghost small-btn");
      copy.type = "button";
      setI18n(copy, "aia.copy");
      copy.addEventListener("click", () => aiaCopyText(cmd));
      row.append(code, copy);
      hint.append(row);
    }
    main.append(hint);
  }
  const ctl = aiaEl("div", "aia-ctl");
  const sw = aiaEl("label", "opt-switch aia-use");
  const swText = aiaEl("span");
  setI18n(swText, "aia.use");
  const input = document.createElement("input");
  input.type = "checkbox";
  input.setAttribute("role", "switch");
  input.checked = a.found && a.enabled;
  input.disabled = !a.found;
  input.setAttribute("aria-label", `${a.name}: ${t("aia.use")}`);
  input.addEventListener("change", () => aiaToggle(a.id, input.checked));
  const knob = aiaEl("span", "knob");
  knob.setAttribute("aria-hidden", "true");
  sw.append(swText, input, knob);
  const def = aiaEl("label", "check aia-def");
  const radio = document.createElement("input");
  radio.type = "radio";
  radio.name = "aia-default";
  radio.checked = a.found && a.enabled && a.is_default;
  radio.disabled = !(a.found && a.enabled);
  radio.addEventListener("change", () => {
    if (radio.checked) aiaSave(aiaUsable().map((x) => x.id), a.id);
  });
  const box = aiaEl("span", "box");
  box.setAttribute("aria-hidden", "true");
  const defText = aiaEl("span");
  setI18n(defText, "aia.default");
  def.append(radio, box, defText);
  const docs = aiaEl("button", "link aia-docs");
  docs.type = "button";
  setI18n(docs, "aia.docs");
  docs.addEventListener("click", () => invoke("ai_open_docs", { id: a.id }).catch((e) => toast(errText(e), true)));
  ctl.append(sw, def, docs);
  li.append(logo, main, ctl);
  return li;
}

function aiaRenderCard() {
  const list = $("aia-list");
  if (!list) return;
  if (!AIA.loaded) {
    const li = aiaEl("li", "aia-loading muted small");
    setI18n(li, "aia.loading");
    list.replaceChildren(li);
    return;
  }
  list.replaceChildren(...AIA.agents.map(aiaRow));
  $("aia-refresh").disabled = AIA.loading;
}

/* ---------- the run buttons ---------- */

// A run row: [✦ Mit <name> analysieren] (or `labelKey`), the choice when several are on, and
// who gets the prompt. `go(agent)` starts the run.
function aiaRunRow(host, labelKey, go) {
  host.replaceChildren();
  const u = aiaUsable();
  host.classList.toggle("hidden", !u.length);
  if (!u.length) return;
  const a = aiaChosen();
  const b = aiaEl("button", "btn primary small-btn aia-go");
  b.type = "button";
  const star = aiaEl("span", "aia-star", "✦");
  star.setAttribute("aria-hidden", "true");
  const label = aiaEl("span");
  setI18n(label, labelKey || "aia.run", { name: a.name });
  b.append(star, label);
  b.disabled = !!AIA.run;
  b.title = t("aia.via", { name: a.name, provider: a.provider });
  b.addEventListener("click", () => go(aiaChosen()));
  host.append(b);
  if (u.length > 1) {
    const sel = aiaEl("select", "aia-pick");
    sel.setAttribute("aria-label", t("aia.choose"));
    for (const x of u) {
      const o = aiaEl("option", "", x.name);
      o.value = x.id;
      o.selected = x.id === a.id;
      sel.append(o);
    }
    sel.addEventListener("change", () => {
      AIA.pick = sel.value;
      aiaSync();
    });
    host.append(sel);
  }
  const via = aiaEl("span", "muted small aia-via");
  setI18n(via, "aia.via", { name: a.name, provider: a.provider });
  host.append(via);
}

// Shows the run buttons where they apply (after a change of the settings, a run or a job).
function aiaSync() {
  const u = aiaUsable();
  const jb = $("log-ai-run");
  if (jb) {
    const failed = !$("log-ai").classList.contains("hidden");
    jb.classList.toggle("hidden", !failed || !u.length);
    if (u.length) {
      setI18n(jb.querySelector("span:last-child"), "aia.run", { name: aiaChosen().name });
      jb.title = t("aia.via", { name: aiaChosen().name, provider: aiaChosen().provider });
    }
    jb.disabled = !!AIA.run;
    // the chat-site help becomes the secondary way
    $("log-ai").classList.toggle("ghost", !jb.classList.contains("hidden"));
  }
  const dlg = $("aihelp-agent");
  if (dlg) aiaRunRow(dlg, "aia.run", aiaRunDialog);
  const cr = $("crash-ai");
  if (cr) aiaRunRow(cr, "aia.deepen", aiaRunCrash);
  const lg = $("lg-perf-ai");
  if (lg) {
    const has = typeof LOGS !== "undefined" && LOGS.perf && (LOGS.perf.findings.length || LOGS.perf.summary);
    aiaRunRow(lg, "aia.deepen", aiaRunPerf);
    if (!has) lg.classList.add("hidden");
  }
}

/* ---------- a run's output ---------- */

// The answer box: a head (✦, "── KI-Analyse (Claude Code) ──", state, cancel / copy), the
// answer as Markdown and the CLI's own notes. `inLog`: inside the job console.
function aiaBlock(host, agent, inLog) {
  const box = aiaEl("div", `ai-block${inLog ? " in-log" : ""}`);
  box.setAttribute("role", "group");
  const head = aiaEl("div", "ai-head");
  const badge = aiaEl("span", "ai-badge", "✦");
  badge.setAttribute("aria-hidden", "true");
  const title = aiaEl("span", "ai-title", `── ${t("aia.header", { name: agent.name })} ──`);
  const state = aiaEl("span", "ai-state");
  state.setAttribute("role", "status");
  const spacer = aiaEl("span", "spacer");
  const cancel = aiaEl("button", "link ai-cancel");
  cancel.type = "button";
  setI18n(cancel, "aia.cancel");
  cancel.addEventListener("click", () => invoke("ai_cancel").catch(() => {}));
  const copy = aiaEl("button", "link ai-copy hidden");
  copy.type = "button";
  setI18n(copy, "aia.answer_copy");
  head.append(badge, title, state, spacer, cancel, copy);
  const body = aiaEl("div", "ai-md");
  afxWire(body); // its "→ Zur Einstellung" buttons (aifix.js)
  const notes = aiaEl("div", "ai-notes");
  box.append(head, body, notes);
  box.setAttribute("aria-label", title.textContent);
  host.append(box);
  host.classList.remove("hidden");
  const start = Date.now();
  let md = "";
  let noteLines = [];
  const secs = () => Math.max(1, Math.round((Date.now() - start) / 1000));
  const tick = () => setI18n(state, "aia.running", { s: secs() });
  tick();
  box.classList.add("running");
  const timer = setInterval(tick, 1000);
  const scroll = () => {
    if (inLog) host.scrollTop = host.scrollHeight;
  };
  copy.addEventListener("click", () => aiaCopyText(md.trim()));
  scroll();
  return {
    line(text, kind) {
      if (kind === "info") {
        noteLines = noteLines.concat(String(text)).slice(-6);
        notes.replaceChildren(
          ...noteLines.map((l) => {
            const d = aiaEl("div", "ai-note");
            d.classList.add(`k-${conFill(d, l, true)}`);
            return d;
          }),
        );
      } else {
        md += `${text}\n`;
        afxRender(body, md); // escaped by conMarkdown, its own tags only; the larp-changes block hidden
      }
      scroll();
    },
    done(ok, msg) {
      clearInterval(timer);
      box.classList.remove("running");
      box.classList.add(ok ? "ok" : "err");
      cancel.remove();
      if (ok) setI18n(state, "aia.done", { s: secs() });
      else setRaw(state, msg || t("aia.failed"));
      copy.classList.toggle("hidden", !md.trim());
      // the setting changes it proposes: "Vorgeschlagene Änderungen", "Mit KI beheben" (aifix.js)
      if (ok) afxFinish(box, body, md, agent).then(scroll);
      scroll();
    },
  };
}

// Starts a run of `agent` with `prompt` into `sink` (aiaBlock).
async function aiaStart(agent, prompt, sink) {
  const id = Date.now() * 1000 + Math.floor(Math.random() * 1000);
  AIA.run = { id, sink };
  aiaSync();
  try {
    await invoke("ai_run", { run: id, agent: agent.id, prompt: String(prompt || "") });
  } catch (e) {
    if (AIA.run && AIA.run.id === id) {
      AIA.run = null;
      sink.done(false, errText(e));
      aiaSync();
    }
  }
}

// After a failed job, straight from the job panel's head: into the console under its lines.
async function aiaRunJob(agent) {
  if (!AIH.failed || AIA.run || !agent) return;
  const log = $("log");
  const sink = aiaBlock(log, agent, true);
  try {
    const prompt = await invoke("ai_help_prompt", { action: AIH.failed.action, error: AIH.failed.error, log: lines(log) });
    await aiaStart(agent, prompt, sink);
  } catch (e) {
    sink.done(false, errText(e));
  }
}

// From the AI help dialog, with its (editable) prompt: a job's into the console, else below.
function aiaRunDialog(agent) {
  const prompt = $("aihelp-prompt").value.trim();
  if (!prompt || AIA.run || !agent) return;
  if (AIH.job && !$("log-wrap").classList.contains("hidden")) {
    closeAiHelp();
    aiaStart(agent, prompt, aiaBlock($("log"), agent, true));
    return;
  }
  const out = $("aihelp-ai-out");
  out.replaceChildren();
  aiaStart(agent, prompt, aiaBlock(out, agent, false));
}

function aiaRunCrash(agent) {
  const r = crash.report;
  if (!r || AIA.run || !agent) return;
  const out = $("crash-ai-out");
  out.replaceChildren();
  aiaStart(agent, r.prompt, aiaBlock(out, agent, false));
}

async function aiaRunPerf(agent) {
  if (AIA.run || !agent) return;
  const out = $("lg-perf-ai-out");
  out.replaceChildren();
  const sink = aiaBlock(out, agent, false);
  try {
    const prompt = await invoke("ai_perf_prompt");
    await aiaStart(agent, prompt, sink);
  } catch (e) {
    sink.done(false, errText(e));
  }
}

/* ---------- init ---------- */

function initAiAgents() {
  // the job panel's head: the direct run before "Mit KI um Hilfe fragen"
  const jb = aiaEl("button", "btn primary small-btn aia-go hidden");
  jb.id = "log-ai-run";
  jb.type = "button";
  const star = aiaEl("span", "aia-star", "✦");
  star.setAttribute("aria-hidden", "true");
  jb.append(star, aiaEl("span"));
  jb.addEventListener("click", () => aiaRunJob(aiaChosen()));
  $("log-ai").before(jb);
  $("aia-refresh").addEventListener("click", () => aiaLoad(true));
  const ev = window.__TAURI__.event;
  ev.listen("ai-line", (e) => {
    const p = e.payload || {};
    if (AIA.run && AIA.run.id === p.run) AIA.run.sink.line(String(p.text ?? ""), p.kind);
  });
  ev.listen("ai-done", (e) => {
    const p = e.payload || {};
    if (!AIA.run || AIA.run.id !== p.run) return;
    const { sink } = AIA.run;
    AIA.run = null;
    sink.done(!!p.ok, String(p.msg || ""));
    aiaSync();
  });
  aiaLoad(false);
}
