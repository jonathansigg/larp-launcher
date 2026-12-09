"use strict";

// The "Resizable BAR" card of the System page (src/rebar.rs: rebar_check, open_rebar_link):
// on/off, the detected graphics card, processor, mainboard and firmware, whether ReBAR can be
// turned on, and the BIOS steps for the board maker. While it is off, larp's CVV option in the
// settings gets a hint that it only helps with ReBAR. Everything is read locally; nothing is sent.
// Starts by itself once all scripts are loaded (app.js needs no call).

const rebar = {
  report: null, // rebar_check()
  error: "",
  busy: false,
};

const REBAR_STATUS = {
  on: ["ok", "rebar.status_on"],
  off: ["err", "rebar.status_off"],
  unknown: ["warn", "rebar.status_unknown"],
};
const REBAR_VERDICT = {
  yes: "rebar.verdict_yes",
  likely: "rebar.verdict_likely",
  no: "rebar.verdict_no",
  unknown: "rebar.verdict_unknown",
};
const REBAR_FIRMWARE = { uefi: "rebar.fw_uefi", legacy: "rebar.fw_legacy", unknown: "rebar.fw_unknown" };
// larp's option that only helps with ReBAR (settings.ini, section "untested")
const REBAR_CVV_KEY = "nvapi_cvv";

function rebarFactRow(labelKey, text, level = "") {
  const li = document.createElement("li");
  li.className = `sys-row ${level}`;
  const label = document.createElement("span");
  label.className = "sys-label";
  setI18n(label, labelKey);
  const detail = document.createElement("span");
  detail.className = "sys-detail";
  if (text) setRaw(detail, text);
  else setI18n(detail, "rebar.not_found");
  detail.title = detail.textContent;
  li.append(label, detail);
  return li;
}

function rebarBoardText(b) {
  const board = [b.manufacturer, b.product].filter(Boolean).join(" ");
  return b.product ? board : [b.system_manufacturer, b.system_product].filter(Boolean).join(" ");
}

function renderRebar() {
  const r = rebar.report;
  const pill = $("rebar-pill");
  const [level, statusKey] = rebar.busy || (!r && !rebar.error)
    ? ["busy", "rebar.status_loading"]
    : REBAR_STATUS[(r && r.detected.status) || "unknown"];
  pill.className = `rebar-pill ${level}`;
  setI18n(pill, statusKey);
  $("rebar-recheck").disabled = rebar.busy;
  const facts = $("rebar-facts");
  const verdict = $("rebar-verdict");
  const reasons = $("rebar-reasons");
  facts.replaceChildren();
  reasons.replaceChildren();
  const card = $("rebar");
  if (!r) {
    card.classList.remove("rebar-no");
    $("rebar-how").classList.add("hidden");
    $("rebar-cvv").classList.add("hidden");
    verdict.className = "rebar-verdict err";
    if (rebar.error) setI18n(verdict, "rebar.failed", { e: rebar.error });
    else setRaw(verdict, "");
    return;
  }
  const d = r.detected;
  const a = r.assessment;
  pill.title = d.bar1_mib ? t("rebar.bar1", { mib: d.bar1_mib }) : "";
  const gpu = d.bar1_mib && d.gpu ? `${d.gpu} · ${t("rebar.bar1", { mib: d.bar1_mib })}` : d.gpu;
  const fw = t(REBAR_FIRMWARE[d.firmware] || "rebar.fw_unknown");
  const b = d.board;
  facts.append(
    rebarFactRow("rebar.gpu", gpu, a.gpu === "no" ? "err" : ""),
    rebarFactRow("rebar.cpu", d.cpu, a.cpu === "no" ? "err" : ""),
    rebarFactRow("rebar.board", rebarBoardText(b)),
    rebarFactRow("rebar.bios", [b.bios_vendor, b.bios_version, b.bios_date].filter(Boolean).join(" · ")),
    rebarFactRow("rebar.firmware", fw, d.firmware === "legacy" ? "warn" : ""),
  );
  const on = d.status === "on";
  const no = !on && a.possible === "no";
  // not possible: the card is grayed out and the steps stay hidden
  card.classList.toggle("rebar-no", no);
  if (on) {
    verdict.className = "rebar-verdict ok";
    setI18n(verdict, "rebar.verdict_on");
  } else {
    verdict.className = `rebar-verdict ${a.possible}`;
    const reason = a.reasons.length ? t(a.reasons[0]) : "";
    setI18n(verdict, REBAR_VERDICT[a.possible], { reason });
  }
  // a "no" names its first reason in the verdict; the others (and every reason of the rest) below
  for (const key of on ? [] : no ? a.reasons.slice(1) : a.reasons) {
    const li = document.createElement("li");
    setI18n(li, key);
    reasons.append(li);
  }
  // CVV is NVIDIA's (NVAPI)
  $("rebar-cvv").classList.toggle("hidden", !(on && d.vendor === "nvidia"));
  $("rebar-cvv-jump").classList.toggle("hidden", !app.installed);
  const how = !on && !no && a.steps.length > 0;
  $("rebar-how").classList.toggle("hidden", !how);
  const steps = $("rebar-steps");
  steps.replaceChildren(...a.steps.map((key) => {
    const li = document.createElement("li");
    setI18n(li, key);
    return li;
  }));
  const update = $("rebar-bios-update");
  update.className = a.bios_update_hint ? "small rebar-warn" : "small muted";
  setI18n(update, a.bios_update_hint ? "rebar.bios_update_strong" : "rebar.bios_update");
  const link = $("rebar-link");
  link.classList.toggle("hidden", !r.link_host);
  if (r.link_host === "www.google.com") setI18n(link, "rebar.link_google");
  else if (r.link_host) setI18n(link, "rebar.link", { host: r.link_host });
  rebarDecorateCvv();
}

async function rebarCheck(refresh) {
  if (rebar.busy) return;
  rebar.busy = true;
  renderRebar();
  try {
    rebar.report = await invoke("rebar_check", { refresh });
    rebar.error = "";
  } catch (e) {
    rebar.error = errText(e);
  } finally {
    rebar.busy = false;
  }
  renderRebar();
}

// larp's CVV field in the settings, if the installed larp has it.
const rebarCvvField = () => document.querySelector(`.field[data-id^="g|"][data-id$="|${REBAR_CVV_KEY}"]`);

// The CVV field's hint while ReBAR is off (renderSettings rebuilds the fields: called again then).
function rebarDecorateCvv() {
  const field = rebarCvvField();
  if (!field) return;
  const off = !!rebar.report && rebar.report.detected.status === "off";
  let hint = field.querySelector(".rebar-cvv-hint");
  if (!off) {
    if (hint) hint.remove();
    return;
  }
  if (!hint) {
    hint = document.createElement("div");
    hint.className = "help rebar-cvv-hint";
    field.append(hint);
  }
  setI18n(hint, "rebar.cvv_hint");
}

// Settings → all settings, opened at larp's CVV option (the search cleared if it hides it).
function rebarJumpToCvv() {
  const field = rebarCvvField();
  if (!field || !app.installed) {
    showPage("settings", { focus: true });
    return;
  }
  if ($("drawer").classList.contains("hidden")) {
    $("drawer").classList.remove("hidden");
    $("drawer-arrow").classList.add("open");
    $("drawer-toggle").setAttribute("aria-expanded", "true");
  }
  if (field.classList.contains("hidden")) {
    $("search").value = "";
    applySearch();
  }
  const target = field.querySelector("select, input, button, [tabindex]") || field;
  showPage("settings", { focus: target });
}

function initRebar() {
  if (!window.__TAURI__ || !window.__TAURI__.core) return;
  $("rebar-recheck").addEventListener("click", () => rebarCheck(true));
  $("rebar-cvv-jump").addEventListener("click", rebarJumpToCvv);
  $("rebar-link").addEventListener("click", () => invoke("open_rebar_link").catch((e) => toast(errText(e), true)));
  // the settings are rebuilt into #groups: the CVV hint goes back on
  new MutationObserver(rebarDecorateCvv).observe($("groups"), { childList: true });
  // a language switch (applyI18n sets <html lang>): texts built from other texts are rebuilt
  new MutationObserver(() => {
    if (!rebar.busy) renderRebar();
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  rebarCheck(false);
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", initRebar);
else setTimeout(initRebar);
