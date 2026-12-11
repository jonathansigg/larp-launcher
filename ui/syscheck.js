"use strict";

// The collapsible "Systemcheck": Windows x64, GPU vendor, VRAM, game folder and larp package,
// each ok (✓), a warning (!) or a problem (✗). Nothing is blocked: a red row only warns.
// Before the first install (app.installed false) only the hardware rows are shown.

const MARKS = { ok: "✓", warn: "!", err: "✗" };

const sys = {
  pkg: null, // [{ item, ok }] or an error text
  game: null, // { ok, text }
};

// GiB rounded to a whole number, as the VRAM tiers count them.
function gib(v) {
  return Math.round(Number(v) || 0);
}

function sysRows() {
  const rows = [];
  const hw = app.hw;
  if (hw) {
    // Windows 10/11 64-bit; an unknown version (0) is not held against it
    const oldWindows = hw.windows_major > 0 && hw.windows_major < 10;
    rows.push(
      hw.x64 && !oldWindows
        ? { level: "ok", label: app.os === "linux" ? "sys.linux" : "sys.windows", detail: hw.windows }
        : { level: "err", label: "sys.windows", detailKey: "sys.windows_bad", args: { os: hw.windows } },
    );
    const gpu = hw.gpu_name;
    if (!gpu) rows.push({ level: "warn", label: "sys.gpu", detailKey: "sys.gpu_unknown" });
    else if (hw.vendor === "nvidia") rows.push({ level: "ok", label: "sys.gpu", detail: gpu });
    else if (hw.vendor === "amd") {
      rows.push({ level: "warn", label: "sys.gpu", detailKey: "sys.gpu_amd", args: { gpu } });
    } else rows.push({ level: "warn", label: "sys.gpu", detailKey: "sys.gpu_other", args: { gpu } });
    const vram = gib(hw.vram_gib);
    if (!gpu) {
      // nothing detected: no VRAM row with a made-up 0
    } else if (vram < 6) rows.push({ level: "err", label: "sys.vram", detailKey: "sys.vram_low", args: { vram } });
    else if (vram < 8) rows.push({ level: "warn", label: "sys.vram", detailKey: "sys.vram_tight", args: { vram } });
    else rows.push({ level: "ok", label: "sys.vram", detailKey: "sys.vram_value", args: { vram } });
  }
  if (!app.installed) return rows;
  if (sys.game) {
    rows.push(
      sys.game.ok
        ? { level: "ok", label: "sys.game", detailKey: "sys.game_ok", title: sys.game.text }
        : { level: "err", label: "sys.game", detail: sys.game.text },
    );
  }
  if (typeof sys.pkg === "string") {
    rows.push({ level: "warn", label: "sys.package", detailKey: "sys.failed", args: { e: sys.pkg } });
  } else if (sys.pkg) {
    const missing = sys.pkg.filter((p) => !p.ok).map((p) => p.item);
    rows.push(
      missing.length
        ? { level: "err", label: "sys.package", detailKey: "sys.package_missing", args: { items: missing.join(", ") } }
        : { level: "ok", label: "sys.package", detailKey: "sys.package_ok" },
    );
  }
  return rows;
}

function renderSysCheck() {
  const rows = sysRows();
  const list = $("sys-rows");
  list.replaceChildren();
  for (const r of rows) {
    const li = document.createElement("li");
    li.className = `sys-row ${r.level}`;
    const mark = document.createElement("span");
    mark.className = `mark ${r.level}`;
    mark.textContent = MARKS[r.level];
    const label = document.createElement("span");
    label.className = "sys-label";
    setI18n(label, r.label);
    const detail = document.createElement("span");
    detail.className = "sys-detail";
    if (r.detailKey) setI18n(detail, r.detailKey, r.args);
    else setRaw(detail, r.detail || "");
    detail.title = r.title || detail.textContent;
    li.append(mark, label, detail);
    list.append(li);
  }
  const loading = !app.hw || (app.installed && (!sys.game || !sys.pkg));
  const errs = rows.filter((r) => r.level === "err").length;
  const warns = rows.filter((r) => r.level === "warn").length;
  const mark = $("sys-mark");
  const summary = $("sys-summary");
  if (errs) {
    mark.className = "mark err";
    mark.textContent = MARKS.err;
    setI18n(summary, "sys.summary_err", { n: errs + warns });
  } else if (warns) {
    mark.className = "mark warn";
    mark.textContent = MARKS.warn;
    setI18n(summary, "sys.summary_warn", { n: warns });
  } else if (loading) {
    mark.className = "mark busy";
    mark.textContent = "";
    setI18n(summary, "sys.loading");
  } else {
    mark.className = "mark ok";
    mark.textContent = MARKS.ok;
    setI18n(summary, "sys.all_ok");
  }
}

// Re-reads what depends on the larp folder (game folder, package).
async function refreshSysCheck() {
  const [pkg, game] = await Promise.allSettled([invoke("package_check"), invoke("game_check")]);
  sys.pkg = pkg.status === "fulfilled" ? pkg.value : errText(pkg.reason);
  sys.game =
    game.status === "fulfilled" ? { ok: true, text: game.value } : { ok: false, text: errText(game.reason) };
  renderSysCheck();
  // no game folder: the game folder card offers the folders it finds (source of Play's block)
  renderRunState();
  // the folders found are searched once per session (up to 10 s of disk walking); "Neu suchen"
  // searches again
  if (app.installed && !sys.game.ok && !GD.info) loadGameDirs();
  else renderGameCard();
}

/* ---------- game folder card ---------- */

const GD = {
  info: null, // detect_game_dirs: { current, current_ok, found }
  loading: false,
  saving: false,
};

async function loadGameDirs() {
  if (GD.loading) return;
  GD.loading = true;
  renderGameCard();
  try {
    GD.info = await invoke("detect_game_dirs");
  } catch (e) {
    console.error(e);
    GD.info = { current: "", current_ok: false, found: [] };
  } finally {
    GD.loading = false;
  }
  renderGameCard();
}

// Shown while larp is installed and game_check fails: what is set now, then the one folder
// found (Apply), a select of several, or none (Choose folder …).
function renderGameCard() {
  const card = $("game-card");
  const show = app.installed && !!sys.game && !sys.game.ok;
  if (!show) {
    if (card.contains(document.activeElement)) $("play").focus({ preventScroll: true });
    card.classList.add("hidden");
    return;
  }
  card.classList.remove("hidden");
  const info = GD.info;
  const cur = $("game-current");
  if (info && info.current) setI18n(cur, info.current_ok ? "game.current" : "game.current_bad", { p: info.current });
  else setI18n(cur, "game.current_none");
  cur.title = (info && info.current) || "";
  const found = (info && info.found) || [];
  const text = $("game-found");
  const sel = $("game-select");
  const apply = $("game-apply");
  if (GD.loading || !info) setI18n(text, "game.searching");
  else if (found.length === 1) setI18n(text, "game.found_one", { p: found[0] });
  else if (found.length > 1) setI18n(text, "game.found_many", { n: found.length });
  else setI18n(text, "game.found_none");
  const many = !GD.loading && found.length > 1;
  sel.classList.toggle("hidden", !many);
  if (many) {
    const keep = sel.value;
    sel.replaceChildren(...found.map((f) => {
      const o = document.createElement("option");
      o.value = f;
      o.textContent = f;
      return o;
    }));
    if (found.includes(keep)) sel.value = keep;
  }
  const canApply = !GD.loading && found.length > 0;
  if (!canApply && document.activeElement === apply) $("game-pick").focus({ preventScroll: true });
  apply.classList.toggle("hidden", !canApply);
  // with nothing found the picker is the way: it becomes the main button
  $("game-pick").classList.toggle("primary", !GD.loading && !found.length);
  for (const b of [apply, $("game-pick")]) b.disabled = GD.saving || app.updating;
  $("game-rescan").disabled = GD.loading || GD.saving;
}

async function setGameDir(p) {
  if (!p || GD.saving) return;
  GD.saving = true;
  renderGameCard();
  try {
    await invoke("set_game_dir", { p });
    toast(t("game.saved"));
  } catch (e) {
    toast(errText(e), true);
  } finally {
    GD.saving = false;
  }
  await refreshSysCheck();
  if (sys.game && sys.game.ok) $("play").focus({ preventScroll: true });
}

async function pickGameDir() {
  let picked;
  try {
    picked = await invoke("plugin:dialog|open", {
      options: { directory: true, title: t("game.pick_title") },
    });
  } catch (e) {
    toast(errText(e), true);
    return;
  }
  if (typeof picked === "string" && picked) setGameDir(picked);
}

function initSysCheck() {
  $("game-apply").addEventListener("click", () => {
    const found = (GD.info && GD.info.found) || [];
    setGameDir(found.length > 1 ? $("game-select").value : found[0]);
  });
  $("game-pick").addEventListener("click", pickGameDir);
  $("game-rescan").addEventListener("click", loadGameDirs);
  $("sys-toggle").addEventListener("click", () => {
    const open = $("sys-body").classList.toggle("hidden") === false;
    $("sys-toggle").setAttribute("aria-expanded", String(open));
    $("sys-arrow").classList.toggle("open", open);
  });
  renderSysCheck();
}
