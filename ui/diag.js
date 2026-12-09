"use strict";

// "Export diagnostics" (Logs page, analysis tab; main.rs diag_*, src/diag.rs) and the optional
// frame-time recording with PresentMon (Start page switch; main.rs presentmon_*, src/presentmon.rs).
//
// The export writes a zip for community test sites that compare builds: summary.md and
// summary.json, the last session's play.log, its screenshots and its PresentMon CSV, names
// masked. Then the "Report values" card lists the values in the order such forms ask, each
// with a copy button and how it was measured. The launcher submits nothing.
//
// PresentMon (Intel, MIT license) is not bundled: switching the recording on for the first time
// shows what it is, its license and size, where it is stored and that PLAY asks for admin
// rights (UAC) to start it, then downloads the pinned release and checks its SHA-256. PLAY then
// starts it elevated beside larp; declined or failed, larp starts all the same (app.js toast).

const DIAG = {
  busy: false,
  done: null, // diag_export's answer
  pm: null, // presentmon_state
  pmBusy: false,
};

// A value of the card as text in the UI language.
function diagValueText(v) {
  if (v.value != null && v.value !== "") return v.value;
  if (v.flag != null) return t(v.flag ? "diag.yes" : "diag.no");
  if (v.word) return t(`diag.w.${v.word}`);
  return t("diag.unknown");
}

function diagRow(v) {
  const row = document.createElement("div");
  row.className = "diag-row";
  const label = document.createElement("span");
  label.className = "diag-label";
  setI18n(label, `diag.v.${v.id}`);
  const value = document.createElement("span");
  value.className = "diag-value";
  const text = diagValueText(v);
  setRaw(value, text);
  const copy = document.createElement("button");
  copy.type = "button";
  copy.className = "btn ghost small-btn diag-copy";
  setI18n(copy, "diag.copy");
  copy.setAttribute("aria-label", `${t("diag.copy")}: ${t(`diag.v.${v.id}`)}`);
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(diagValueText(v));
      toast(t("diag.copied", { label: t(`diag.v.${v.id}`) }));
    } catch (e) {
      toast(errText(e), true);
    }
  });
  row.append(label, value, copy);
  if (v.note) {
    const note = document.createElement("span");
    note.className = "muted small diag-note";
    setI18n(note, `diag.n.${v.note}`);
    row.append(note);
  }
  return row;
}

function diagRender() {
  const card = $("diag-card");
  const d = DIAG.done;
  card.classList.toggle("hidden", !d);
  if (!d) return;
  const head = document.createElement("div");
  head.className = "card-head";
  const h = document.createElement("h3");
  h.id = "diag-title";
  setI18n(h, "diag.values_title");
  const close = document.createElement("button");
  close.type = "button";
  close.className = "icon-btn";
  close.textContent = "✕";
  close.setAttribute("aria-label", t("diag.close"));
  close.title = t("diag.close");
  close.addEventListener("click", () => {
    DIAG.done = null;
    diagRender();
  });
  head.append(h, close);
  const intro = document.createElement("p");
  intro.className = "muted small";
  setI18n(intro, "diag.values_intro", { p: d.path, n: d.files });
  const rows = document.createElement("div");
  rows.className = "diag-rows";
  rows.append(...d.values.map(diagRow));
  const csv = document.createElement("p");
  csv.className = "small diag-csv";
  if (d.frametimes) setI18n(csv, "diag.csv_in_zip", { file: d.frametimes });
  else setI18n(csv, "diag.csv_none");
  const foot = document.createElement("p");
  foot.className = "muted small";
  setI18n(foot, "diag.values_note");
  card.replaceChildren(head, intro, rows, csv, foot);
}

async function diagExport() {
  if (!window.__TAURI__ || DIAG.busy) return;
  let path;
  try {
    const def = await invoke("diag_default_path");
    path = await invoke("plugin:dialog|save", {
      options: {
        title: t("diag.save_title"),
        defaultPath: def,
        filters: [{ name: t("diag.filter_name"), extensions: ["zip"] }],
      },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof path !== "string" || !path) return;
  if (!/\.zip$/i.test(path)) path += ".zip";
  DIAG.busy = true;
  $("diag-export").disabled = true;
  setI18n($("diag-export"), "diag.exporting");
  try {
    DIAG.done = await invoke("diag_export", { path });
    toast(t("diag.done", { n: DIAG.done.files, p: DIAG.done.path }));
    diagRender();
    $("diag-card").scrollIntoView({ block: "nearest" });
  } catch (e) {
    toast(errText(e), true, "write the diagnostics zip (summary, play.log, screenshots, frame-time CSV) of the last game session");
  } finally {
    DIAG.busy = false;
    $("diag-export").disabled = false;
    setI18n($("diag-export"), "diag.export");
  }
}

/* ---------- PresentMon ---------- */

function pmRender() {
  const sw = $("pm-switch");
  sw.checked = !!(DIAG.pm && DIAG.pm.enabled);
  sw.disabled = !DIAG.pm || DIAG.pmBusy;
}

async function pmLoad() {
  try {
    DIAG.pm = await invoke("presentmon_state");
  } catch (e) {
    console.error(e);
  }
  pmRender();
}

async function pmToggle(on) {
  if (DIAG.pmBusy || !DIAG.pm) return;
  if (on && !DIAG.pm.installed) {
    const mb = (DIAG.pm.size / 1048576).toLocaleString(currentLang, { maximumFractionDigits: 1 });
    const ok = await confirmDialog("pm.consent_title", "pm.consent_text", "pm.consent_ok", {
      version: DIAG.pm.version,
      license: DIAG.pm.license,
      size: mb,
      dir: DIAG.pm.dir,
      project: DIAG.pm.project,
    });
    if (!ok) {
      pmRender();
      return;
    }
  }
  DIAG.pmBusy = true;
  pmRender();
  try {
    DIAG.pm = await invoke(on ? "presentmon_enable" : "presentmon_disable");
    if (on) toast(t("pm.ready"));
  } catch (e) {
    toast(errText(e), true);
  } finally {
    DIAG.pmBusy = false;
    pmRender();
  }
}

// After PLAY (app.js): a recording that did not start gets a toast; larp runs all the same.
function pmAfterPlay(r) {
  if (!r || !r.state) return;
  if (r.state === "declined") toast(t("pm.declined"), true);
  else if (r.state === "failed") toast(t("pm.failed", { e: r.detail || "" }), true);
}

function initDiag() {
  $("pm-switch").addEventListener("change", (e) => pmToggle(e.target.checked));
  pmLoad();
}
