"use strict";

// The connected controllers below the Start page's input mode (index.html: #pads-status,
// #pads-live; backend: gamepads.rs, list_gamepads). Polls every 2 s while the Start page is
// shown and the window has the focus, and once more when the window gets the focus back.
// Screen readers hear a change only when the set of pads changes (not a battery level).

const PAD_POLL_MS = 2000;

const PAD_NAMES = {
  xbox: "pads.kind.xbox",
  dualsense: "pads.kind.dualsense",
  dualsense_edge: "pads.kind.dualsense_edge",
  dualshock4: "pads.kind.dualshock4",
  switch_pro: "pads.kind.switch_pro",
  generic: "pads.kind.generic",
};
const PAD_CONNECTIONS = { usb: "pads.conn.usb", bluetooth: "pads.conn.bluetooth", wireless: "pads.conn.wireless" };
const PAD_BATTERY = { empty: "pads.battery.empty", low: "pads.battery.low", medium: "pads.battery.medium", full: "pads.battery.full" };
// the button symbols larp's automatic mode will most likely show for the first pad
const PAD_PROMPTS = { xbox: "input.xbox", dualsense: "input.playstation", dualsense_edge: "input.playstation", dualshock4: "input.playstation" };

const pads = {
  list: null, // null until the first answer
  sig: null, // the set of pads last announced
  html: "", // what #pads-status shows, to write only changes
  timer: null,
  busy: false,
};

// Small pad outlines (no logos): Xbox-like with offset sticks, PlayStation-like with the
// touchpad and level sticks, and a plain one.
const PAD_BODY = "M6.5 2.5h11c2.6 0 4.2 2 4.8 5l.9 4.6c.4 2-1.6 3.2-3 1.9L18 11.8H6l-2.2 2.2c-1.4 1.3-3.4.1-3-1.9L1.7 7.5c.6-3 2.2-5 4.8-5z";
const PAD_ICONS = {
  xbox: `<circle cx="7" cy="6.6" r="1.6"/><circle cx="14.6" cy="9.4" r="1.4"/><path d="M9.6 8.4v2.4M8.4 9.6h2.4"/><circle cx="17.4" cy="5.4" r=".55" fill="currentColor"/><circle cx="17.4" cy="7.8" r=".55" fill="currentColor"/><circle cx="16.2" cy="6.6" r=".55" fill="currentColor"/><circle cx="18.6" cy="6.6" r=".55" fill="currentColor"/>`,
  ps: `<rect x="9" y="3.6" width="6" height="3.2" rx=".8"/><circle cx="9" cy="9.6" r="1.4"/><circle cx="15" cy="9.6" r="1.4"/><path d="M5.6 5.8v2.6M4.3 7.1h2.6"/><circle cx="18.4" cy="5.8" r=".55" fill="currentColor"/><circle cx="18.4" cy="8.4" r=".55" fill="currentColor"/><circle cx="17.1" cy="7.1" r=".55" fill="currentColor"/><circle cx="19.7" cy="7.1" r=".55" fill="currentColor"/>`,
  generic: `<path d="M7 5.8v3M5.5 7.3h3"/><circle cx="16" cy="7.3" r=".7" fill="currentColor"/><circle cx="18.2" cy="7.3" r=".7" fill="currentColor"/>`,
};

function padIcon(kind) {
  const shape = kind === "xbox" ? "xbox" : kind.startsWith("dual") ? "ps" : "generic";
  return `<svg viewBox="0 0 24 16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"><path d="${PAD_BODY}"/>${PAD_ICONS[shape]}</svg>`;
}

const PAD_ESC = { "&": "&amp;", "<": "&lt;", ">": "&gt;", "\x22": "&quot;" };
const padEsc = (s) => String(s).replace(/[&<>\x22]/g, (c) => PAD_ESC[c]);

function padName(p) {
  return PAD_NAMES[p.kind] ? t(PAD_NAMES[p.kind]) : p.name;
}

// "DualSense verbunden (Bluetooth)", plus " · Akku voll" for a pad on battery
function padText(p) {
  const name = padName(p);
  const conn = PAD_CONNECTIONS[p.connection];
  let text = conn ? t("pads.connected_via", { name, conn: t(conn) }) : t("pads.connected", { name });
  const level = PAD_BATTERY[p.battery];
  return { text, battery: level ? t("pads.battery", { level: t(level) }) : "", low: p.battery === "low" || p.battery === "empty" };
}

// (Re)draws the line; app.js calls it from renderHero too (language, input mode).
function renderPads() {
  const box = $("pads-status");
  if (!box) return;
  let html = "";
  if (pads.list && !pads.list.length) {
    html = `<span class="pad-pill none">${padIcon("generic")}<span>${padEsc(t("pads.none"))}</span></span>`;
  } else if (pads.list) {
    for (const p of pads.list) {
      const { text, battery, low } = padText(p);
      const bat = battery ? ` · <span class="${low ? "pad-warn" : ""}">${padEsc(battery)}</span>` : "";
      html += `<span class="pad-pill">${padIcon(p.kind)}<span>${padEsc(text)}${bat}</span></span>`;
    }
    const prompts = PAD_PROMPTS[pads.list[0].kind];
    if (prompts && app.loaded && inputMode() === "auto") {
      html += `<span class="pads-hint">${padEsc(t("pads.auto_hint", { pad: t(prompts) }))}</span>`;
    }
  }
  if (html !== pads.html) {
    pads.html = html;
    box.innerHTML = html;
  }
}

// The live region: only when the set of pads changes after the first answer.
function announcePads() {
  const sig = pads.list.map((p) => `${p.kind}/${p.connection}`).sort().join(",");
  const first = pads.sig === null;
  if (sig === pads.sig) return;
  pads.sig = sig;
  if (first) return;
  const live = $("pads-live");
  if (!live) return;
  const text = pads.list.length ? pads.list.map((p) => padText(p).text).join(", ") : t("pads.none");
  setRaw(live, text);
}

async function refreshPads() {
  if (pads.busy || !tauri || !tauri.core) return;
  pads.busy = true;
  try {
    const list = await invoke("list_gamepads");
    pads.list = Array.isArray(list) ? list : [];
  } catch (e) {
    console.error(e);
    pads.list = [];
  } finally {
    pads.busy = false;
  }
  renderPads();
  announcePads();
}

const padsWanted = () => nav.page === "start" && !document.hidden && document.hasFocus();

// Starts or stops the 2 s poll to match padsWanted; a start asks at once.
function syncPadPolling() {
  const want = padsWanted();
  if (want && !pads.timer) {
    pads.timer = setInterval(() => {
      if (padsWanted()) refreshPads();
      else syncPadPolling();
    }, PAD_POLL_MS);
    refreshPads();
  } else if (!want && pads.timer) {
    clearInterval(pads.timer);
    pads.timer = null;
  }
}

function initPads() {
  window.addEventListener("focus", syncPadPolling);
  window.addEventListener("blur", syncPadPolling);
  document.addEventListener("visibilitychange", syncPadPolling);
  // the Start page shown or hidden (nav.js toggles its "hidden" class)
  const page = $("page-start");
  if (page) new MutationObserver(syncPadPolling).observe(page, { attributes: true, attributeFilter: ["class"] });
  // one answer even when the window starts without the focus
  refreshPads();
  syncPadPolling();
}
