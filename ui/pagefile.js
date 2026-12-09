"use strict";

// The "Auslagerungsdatei" card of the System page (src/pagefile.rs: pagefile_check,
// pagefile_apply, pagefile_restart): RAM, Windows' commit limit (RAM plus page file) and its
// use, the page file setting and what Windows uses now, the system drive's free space, the
// verdict with the recommended size, and larp's last "commit headroom low" warning from play.log.
// "Empfehlung anwenden" / "Zurück auf automatisch" ask first, then Windows asks for admin
// rights (UAC); "Jetzt neu starten" asks too. Starts by itself once all scripts are loaded.

const pagefile = {
  report: null, // pagefile_check()
  error: "",
  busy: false,
};

const PAGEFILE_STATUS = {
  ok: ["ok", "pagefile.status_ok"],
  recommend: ["warn", "pagefile.status_recommend"],
  no_space: ["err", "pagefile.status_nospace"],
  unknown: ["warn", "pagefile.status_unknown"],
};

const pagefileGb = (mib) => (mib / 1024).toLocaleString(currentLang, { maximumFractionDigits: 1 });

function pagefileRow(labelKey, key, params, level = "") {
  const li = document.createElement("li");
  li.className = `sys-row ${level}`;
  const label = document.createElement("span");
  label.className = "sys-label";
  setI18n(label, labelKey);
  const detail = document.createElement("span");
  detail.className = "sys-detail";
  if (key) setI18n(detail, key, params);
  else setRaw(detail, params);
  detail.title = detail.textContent;
  li.append(label, detail);
  return li;
}

// The setting as text, e.g. "C: 32768–65536 MB" or "Automatisch (…)".
function pagefileSettingText(setting) {
  if (!setting) return t("pagefile.status_unknown");
  if (setting.kind === "automatic") return t("pagefile.set_auto");
  if (setting.kind === "none") return t("pagefile.set_none");
  return setting.files
    .map((f) => f.initial_mib
      ? t("pagefile.set_manual", { drive: f.drive, initial: f.initial_mib, max: f.max_mib })
      : t("pagefile.set_system", { drive: f.drive }))
    .join(" · ");
}

function renderPagefile() {
  const r = pagefile.report;
  const pill = $("pagefile-pill");
  const loading = pagefile.busy || (!r && !pagefile.error);
  const a = r && r.assessment;
  const [level, statusKey] = loading ? ["busy", "pagefile.status_loading"] : PAGEFILE_STATUS[(a && a.state) || "unknown"];
  pill.className = `rebar-pill ${level}`;
  setI18n(pill, statusKey);
  for (const id of ["pagefile-recheck", "pagefile-apply", "pagefile-auto", "pagefile-restart"]) $(id).disabled = pagefile.busy;
  const facts = $("pagefile-facts");
  const verdict = $("pagefile-verdict");
  const why = $("pagefile-why");
  facts.replaceChildren();
  const pending = !!a && a.pending_restart;
  $("pagefile-pending").classList.toggle("hidden", !pending);
  $("pagefile-pending-text").classList.toggle("hidden", !pending);
  $("pagefile-restart").classList.toggle("hidden", !pending);
  if (!r) {
    for (const id of ["pagefile-warning", "pagefile-apply", "pagefile-auto"]) $(id).classList.add("hidden");
    why.classList.add("hidden");
    verdict.className = "rebar-verdict err";
    if (pagefile.error) setI18n(verdict, "pagefile.failed", { e: pagefile.error });
    else setRaw(verdict, "");
    return;
  }
  const d = r.detected;
  const low = d.commit_limit_mib > 0 && d.commit_limit_mib < a.target_commit_mib;
  facts.append(
    pagefileRow("pagefile.ram", "", d.ram_mib ? `${pagefileGb(d.ram_mib)} GB` : "–"),
    pagefileRow("pagefile.commit", "pagefile.commit_value", {
      limit: pagefileGb(d.commit_limit_mib),
      now: pagefileGb(d.commit_now_mib),
      peak: pagefileGb(d.commit_peak_mib),
    }, low ? "warn" : ""),
    pagefileRow("pagefile.setting", "", pagefileSettingText(d.setting)),
    d.allocated.length
      ? pagefileRow("pagefile.allocated", "", d.allocated.map((x) => `${x.drive}: ${x.mib} MB`).join(" · "))
      : pagefileRow("pagefile.allocated", "pagefile.allocated_none"),
  );
  if (d.drive_free_mib != null && d.drive_total_mib != null) {
    facts.append(pagefileRow("pagefile.drive", "pagefile.drive_value", {
      drive: d.system_drive,
      free: pagefileGb(d.drive_free_mib),
      total: pagefileGb(d.drive_total_mib),
    }, a.state === "no_space" ? "err" : ""));
  }
  // larp's warning of the last session
  const w = r.warning;
  const warn = $("pagefile-warning");
  warn.classList.toggle("hidden", !w);
  if (w) {
    setI18n(warn, w.paused ? "pagefile.warning_paused" : "pagefile.warning", {
      headroom: w.headroom || "?",
      time: w.time ? `, ${w.time}` : "",
    });
    warn.title = w.text;
  }
  const rec = a.recommended;
  const target = pagefileGb(a.target_commit_mib);
  verdict.className = `rebar-verdict ${{ ok: "ok", recommend: "likely", no_space: "no" }[a.state] || "unknown"}`;
  why.classList.toggle("hidden", !(a.state === "recommend" || a.state === "no_space"));
  if (a.state === "ok") {
    setI18n(verdict, "pagefile.verdict_ok", { target });
  } else if (a.state === "recommend") {
    setI18n(verdict, "pagefile.verdict_recommend", {
      drive: rec.drive, initial: rec.initial_mib, max: rec.max_mib, current: a.effective_mib, target,
    });
    setI18n(why, "pagefile.why", { drive: rec.drive, initial: rec.initial_mib });
  } else if (a.state === "no_space") {
    const initial = a.wanted ? a.wanted.initial_mib : "?";
    setI18n(verdict, "pagefile.verdict_nospace", { drive: d.system_drive, initial });
    setI18n(why, "pagefile.nospace_why", { drive: d.system_drive, room: a.room_mib ?? 0 });
  } else {
    setI18n(verdict, "pagefile.verdict_unknown");
  }
  $("pagefile-apply").classList.toggle("hidden", a.state !== "recommend" || !rec);
  $("pagefile-auto").classList.toggle("hidden", !r.manual);
}

async function pagefileCheck() {
  if (pagefile.busy) return;
  pagefile.busy = true;
  renderPagefile();
  try {
    pagefile.report = await invoke("pagefile_check");
    pagefile.error = "";
  } catch (e) {
    pagefile.error = errText(e);
  } finally {
    pagefile.busy = false;
  }
  renderPagefile();
}

// "Empfehlung anwenden" (action "recommend") or "Zurück auf automatisch" ("automatic"),
// after a dialog that lists the change; Windows then asks for admin rights.
async function pagefileApply(action) {
  const r = pagefile.report;
  if (pagefile.busy || !r) return;
  const from = pagefileSettingText(r.detected.setting);
  const rec = r.assessment.recommended;
  let ok;
  if (action === "recommend") {
    if (!rec) return;
    ok = await confirmDialog("pagefile.confirm_title", "pagefile.confirm_text", "pagefile.confirm_ok", {
      from, drive: rec.drive, initial: rec.initial_mib, max: rec.max_mib,
    });
  } else {
    ok = await confirmDialog("pagefile.auto_title", "pagefile.auto_text", "pagefile.auto_ok", { from });
  }
  if (!ok || pagefile.busy) return;
  pagefile.busy = true;
  renderPagefile();
  try {
    const args = action === "recommend"
      ? { action, initialMib: rec.initial_mib, maxMib: rec.max_mib }
      : { action, initialMib: null, maxMib: null };
    const res = await invoke("pagefile_apply", args);
    pagefile.report = res.report;
    pagefile.error = "";
    if (res.outcome === "cancelled") toast(t("pagefile.cancelled"));
    else toast(t("pagefile.saved"));
  } catch (e) {
    toast(errText(e), true);
  } finally {
    pagefile.busy = false;
  }
  renderPagefile();
}

async function pagefileRestart() {
  if (pagefile.busy) return;
  if (!(await confirmDialog("pagefile.restart_title", "pagefile.restart_text", "pagefile.restart_ok"))) return;
  try {
    await invoke("pagefile_restart");
    toast(t("pagefile.restarting"));
  } catch (e) {
    toast(errText(e), true);
  }
}

function initPagefile() {
  if (!window.__TAURI__ || !window.__TAURI__.core) return;
  $("pagefile-recheck").addEventListener("click", pagefileCheck);
  $("pagefile-apply").addEventListener("click", () => pagefileApply("recommend"));
  $("pagefile-auto").addEventListener("click", () => pagefileApply("automatic"));
  $("pagefile-restart").addEventListener("click", pagefileRestart);
  // a language switch (applyI18n sets <html lang>): numbers and texts built from texts again
  new MutationObserver(() => {
    if (!pagefile.busy) renderPagefile();
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  pagefileCheck();
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", initPagefile);
else setTimeout(initPagefile);
