"use strict";

// What larp and larp-more-better share (src/share_pages.rs): the saves, kept in step before every
// start (share_state, share_set, share_sync), and their common settings (share_settings_offer,
// share_settings_larp; larp-more-better's are saved with lmb_save_settings), with the recommended
// settings for larp-more-better. The card is on the Backup page for both engines; the buttons for
// the settings are on the Settings page. lmb.js calls renderShare() with every render, and
// everything that starts an engine asks shareBefore() first.

const SHARE = {
  state: null, // share_state
  loadedFor: "", // the installs it is about
  busy: false,
  close: null, // answers the open dialog
};

const SHARE_NAMES = { larp: "larp", lmb: "larp-more-better" };

async function shareLoad() {
  try {
    SHARE.state = await invoke("share_state");
  } catch (e) {
    console.error(e);
    SHARE.state = null;
  }
  renderShare();
}

function renderShare() {
  const installs = `${app.installed}|${app.larpDir}|${lsetInstall()}`;
  if (LMB.info && SHARE.loadedFor !== installs) {
    SHARE.loadedFor = installs;
    shareLoad();
  }
  const s = SHARE.state;
  const both = !!(s && s.available);
  const lmb = engine() === "lmb";
  $("share-card").classList.toggle("hidden", !both);
  $("share-take").classList.toggle("hidden", !both || lmb);
  $("lset-take").classList.toggle("hidden", !both);
  const locked = !!runBlock() || SHARE.busy || PREP.active;
  for (const id of ["share-on", "share-now", "share-take", "lset-take"]) $(id).disabled = locked;
  $("lset-rec").disabled = locked || !lsetInstall();
  if (!both) return;
  $("share-on").checked = s.enabled;
  if (s.at) setI18n($("share-at"), "share.at", { date: lgDate(s.at) });
  else setI18n($("share-at"), "share.never");
}

/* ---------- the dialog ---------- */

// Shows the dialog; resolves to the `value` of the pressed button, null for closing it.
function shareDialog({ title, text, params, rows = [], notes = [], buttons }) {
  const before = document.activeElement;
  setI18n($("share-title"), title);
  setI18n($("share-text"), text, params);
  $("share-list").replaceChildren(...rows);
  $("share-list").classList.toggle("hidden", !rows.length);
  $("share-notes").replaceChildren(...notes);
  return new Promise((resolve) => {
    SHARE.close = (value) => {
      SHARE.close = null;
      $("share-modal").classList.add("hidden");
      if (before && before.focus) before.focus();
      resolve(value);
    };
    $("share-actions").replaceChildren(
      ...buttons.map((b) => {
        const e = document.createElement("button");
        e.type = "button";
        e.className = `btn ${b.cls || ""}`.trim();
        setI18n(e, b.key, b.params);
        e.addEventListener("click", () => SHARE.close && SHARE.close(b.value));
        return e;
      }));
    $("share-modal").classList.remove("hidden");
    // the first one changes nothing
    $("share-actions").firstElementChild.focus();
  });
}

function shareNote(key, params) {
  const d = document.createElement("div");
  setI18n(d, key, params);
  return d;
}

/* ---------- the saves ---------- */

function shareSide(side, info) {
  const li = document.createElement("li");
  const name = document.createElement("span");
  name.className = "rec-label";
  name.textContent = SHARE_NAMES[side];
  const about = document.createElement("span");
  about.className = "muted small";
  setI18n(about, "share.side", { date: lgDate(info.newest), n: info.files, size: lgSize(info.size) });
  li.append(name, about);
  return li;
}

const shareCancel = { key: "rec.cancel", cls: "ghost", value: null };

// One sync with its question. Resolves to whether the start may go on.
async function shareSync(start) {
  let choice = null;
  for (;;) {
    const a = await invoke("share_sync", { start, choice });
    if (a.status === "failed") {
      return !!(await shareDialog({
        title: "share.failed_title",
        text: "share.failed_text",
        params: { e: a.error },
        buttons: [shareCancel, { key: "share.start_anyway", value: true }],
      }));
    }
    if (a.status !== "ask") {
      if (a.status === "copied") toast(t(`share.from_${a.outcome.from}`));
      else if (!start) toast(t(a.status === "same" ? "share.same" : "share.nothing"));
      return true;
    }
    const keep = await shareDialog({
      title: "share.ask_title",
      text: "share.ask_text",
      rows: ["larp", "lmb"].map((side) => shareSide(side, a.outcome[side])),
      buttons: [shareCancel, ...["larp", "lmb"].map((side) => ({ key: "share.keep", params: { name: SHARE_NAMES[side] }, value: side }))],
    });
    if (!keep) return false;
    // another state than the one shown asks again
    choice = { keep, seen: a.outcome.seen };
  }
}

async function shareRun(f) {
  if (SHARE.busy) return false;
  SHARE.busy = true;
  renderShare();
  try {
    return await f();
  } catch (e) {
    toast(errText(e), true);
    return false;
  } finally {
    SHARE.busy = false;
    renderShare();
  }
}

// Before every start: the newer saves go to the other engine, if that is switched on.
const shareBefore = () => shareRun(() => shareSync(true));

const shareNow = () =>
  shareRun(async () => {
    await shareSync(false);
    await shareLoad();
  });

const shareSwitch = () =>
  shareRun(async () => {
    try {
      await invoke("share_set", { on: $("share-on").checked });
    } finally {
      await shareLoad();
    }
  });

/* ---------- the settings ---------- */

// A row of the offer: its texts are those of the engine that would change.
function shareRow(row, i) {
  const o = row.larp ? null : LSET.data.options.find((x) => x.id === row.id);
  const word = (v) => (o ? lsetWord(o, v) : valueText(row.key, v));
  const li = document.createElement("li");
  const check = document.createElement("label");
  check.className = "check rec-check";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = true;
  box.dataset.row = String(i);
  box.setAttribute("aria-describedby", `share-c-${i}`);
  box.addEventListener("change", () => li.classList.toggle("off", !box.checked));
  const mark = document.createElement("span");
  mark.className = "box";
  mark.setAttribute("aria-hidden", "true");
  const label = document.createElement("span");
  label.className = "rec-label";
  label.textContent = o ? lsetLabel(o) : recRowLabel({ rec: row.larp });
  label.title = o ? row.id : row.key;
  check.append(box, mark, label);
  const change = document.createElement("span");
  change.className = "rec-change";
  change.id = `share-c-${i}`;
  const part = (cls, text) => {
    const e = document.createElement("span");
    e.className = cls;
    e.textContent = text;
    return e;
  };
  change.append(part("rec-from", word(row.from)), part("rec-arrow", "→"), part("rec-to", word(row.to)));
  li.append(check, change);
  return li;
}

function shareKeyLabel(key) {
  const larp = larpText(key);
  if (larp && larp.label) return larp.label;
  const own = t(`opt.${key}`);
  return own === `opt.${key}` ? key : own;
}

// Offers the settings of the other engine, or the recommended ones, to the selected engine.
const shareOffer = (recommended) => {
  if (changedIds().length || ctlDirty() || lsetDirty()) return toast(t("engine.unsaved"), true);
  return shareRun(async () => {
    const lmb = engine() === "lmb";
    const offer = await invoke("share_settings_offer", { recommended });
    if (lmb && !LSET.data) await lsetLoad();
    const names = lmb ? ["larp", "larp-more-better"] : ["larp-more-better", "larp"];
    const some = offer.rows.length > 0;
    const yes = await shareDialog({
      title: recommended ? "rec.title" : "share.take_title",
      text: !some ? (recommended ? "rec.none" : "share.none") : recommended ? "share.rec_text" : "share.take_text",
      params: { from: names[0], to: names[1] },
      rows: offer.rows.map(shareRow),
      notes: offer.skipped.length ? [shareNote("share.skipped", { list: offer.skipped.map(shareKeyLabel).join(", ") })] : [],
      buttons: some ? [shareCancel, { key: "rec.apply", cls: "primary", value: true }] : [{ key: "rec.close", cls: "ghost", value: null }],
    });
    if (!yes) return;
    const rows = [...$("share-list").querySelectorAll("input:checked")].map((b) => offer.rows[Number(b.dataset.row)]);
    if (!rows.length) return;
    if (lmb) {
      await invoke("lmb_save_settings", { changes: rows.map((r) => ({ id: r.id, value: r.to })) });
      toast(t("settings.saved"));
      await lsetLoad();
      return;
    }
    const kept = await invoke("share_settings_larp", { changes: rows.map((r) => r.larp) });
    toast(kept ? t("share.taken", { p: kept }) : t("settings.saved"));
    await loadSettings();
  });
};

document.addEventListener("DOMContentLoaded", () => {
  $("share-on").addEventListener("change", shareSwitch);
  $("share-now").addEventListener("click", shareNow);
  $("share-take").addEventListener("click", () => shareOffer(false));
  $("lset-take").addEventListener("click", () => shareOffer(false));
  $("lset-rec").addEventListener("click", () => shareOffer(true));
  const modal = $("share-modal");
  const close = () => SHARE.close && SHARE.close(null);
  $("share-x").addEventListener("click", close);
  modal.addEventListener("mousedown", (e) => {
    if (e.target === modal) close();
  });
  modal.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "Tab") {
      // keep the focus inside the dialog
      const f = [...modal.querySelectorAll("button:not(:disabled), input:not(:disabled)")];
      const i = f.indexOf(document.activeElement);
      f[(i + (e.shiftKey ? f.length - 1 : 1)) % f.length].focus();
      e.preventDefault();
    }
  });
});
