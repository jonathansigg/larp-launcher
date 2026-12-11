"use strict";

// The "Quelle" (install source) card, the update banner that follows the source, and the job
// panel (the log of an install or build, its download progress and Cancel). Loaded before
// app.js, which calls initSource() and the render hooks (sourceRunState, renderSource).
//
// Before the first install (app.installed false) the card is the main place: Release with the
// newest non-test release preselected, or Branch; either way one "Install larp" job (Release:
// the FULL package; Branch: the base files from the newest release, then the branch built on
// top, main.rs start_build). The banner welcomes instead of checking for updates. A damaged
// larp folder (app.damaged) is repaired by a release install; Branch waits for that.

// larp's own Git server, and its copy on GitHub (as source.rs OFFICIAL_REPOS)
const DEFAULT_REPO = "https://git.larpcity.xyz/larpcity/larp";
const GITHUB_REPO = "https://github.com/larpcity/larp";
// the official address the card offers to switch to: the one not in use
const otherOfficialRepo = (repo) => (/^https:\/\/github\.com\//i.test(repo) ? DEFAULT_REPO : GITHUB_REPO);
// prerequisite (SourceInfo.prereqs field), its label, its id for the fixed download page
// (open_prereq_link) and winget install (install_prereq_with_winget: the id, never the command),
// the winget command shown for copying (build.rs winget_command, tested to match), the
// SourceInfo.prereqs field with its version, and a note under the command (or null)
const PREREQS = [
  ["git", "src.prereq_git", "git", 'winget install --id Git.Git -e --source winget', "git_version", null],
  ["cargo", "src.prereq_cargo", "rust", 'winget install --id Rustlang.Rustup -e --source winget', "cargo_version", "src.prereq_note_rust"],
  [
    "msvc",
    "src.prereq_msvc",
    "msvc",
    'winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"',
    "msvc_name",
    "src.prereq_note_msvc",
  ],
];
const PREREQ_FOCUS_GAP = 3000; // ms between two checks when the launcher gets the focus back
const LINE_NAMES = { nvidia: "NVIDIA", amd: "AMD", linux: "Linux" };
const REPO_DELAY = 700; // ms after the last keystroke before the repo URL is saved
const MAX_LOG_LINES = 4000;

const SRC = {
  info: null, // SourceInfo of get_source / set_source
  loadError: null,
  releases: null, // ReleaseList
  releasesFor: "", // the source fields the list was loaded for
  releasesError: null,
  releasesLoading: false,
  selected: null, // the tag picked in the list (not saved: it is what Install installs)
  branches: null,
  branchesFor: null, // repo the branch list belongs to
  branchesError: null,
  branchesLoading: false,
  repoError: null,
  repoTimer: 0,
  repoEditing: false, // the repo field is open (after the warning, or for a custom repo)
  queue: Promise.resolve(), // set_source calls, one after the other
  job: null, // { kind, cancellable, cancelling } while an install or build runs
  update: null, // last UpdateInfo
  checking: false,
  recheck: false,
  checkTimer: 0,
  prereqFocusAt: 0, // when the prerequisites were last checked on a window focus
  confirm: null, // { resolve, lastFocus } while the dialog is open
  busy: false, // restore or discard in flight
  freshModeSwitched: false, // a Branch source was switched to Release for a repair
  logLines: 0,
  rawNoted: false, // the job log's note on raw tool output is shown once per job
};

const srcInfo = () => SRC.info && SRC.info.source;
// No larp in the folder yet, and none to repair: a job installs it first.
const isFresh = () => !app.installed && !app.damaged;

// Hides (or shows) `el`; when it held the keyboard focus, the focus moves to `to` first
// (an element with tabindex -1 or a control), so it never falls back to the page.
function showKeepFocus(el, show, to) {
  if (!show && el.contains(document.activeElement) && to) to.focus({ preventScroll: true });
  el.classList.toggle("hidden", !show);
}
const isBlocked = (btn) => btn.getAttribute("aria-disabled") === "true";

// A size in MB in the current language.
function megabytes(bytes) {
  const n = new Intl.NumberFormat(currentLang, { maximumFractionDigits: bytes >= 1e8 ? 0 : 1 });
  return `${n.format(bytes / 1e6)} MB`;
}

// A short repo name for texts: github.com/owner/repo without the scheme.
function repoShort(url) {
  return String(url || "").replace(/^https?:\/\//, "").replace(/\.git$/, "").replace(/\/$/, "");
}

/* ---------- loading and saving ---------- */

async function loadSource(refresh = false) {
  try {
    SRC.info = await invoke("get_source", { refresh });
    SRC.loadError = null;
  } catch (e) {
    SRC.loadError = errText(e);
  }
  renderSource();
  loadModeData();
}

// What the shown mode needs from the network: the release list or the branch list.
function loadModeData() {
  const s = srcInfo();
  if (!s) return;
  if (s.mode === "release" && SRC.releasesFor !== releaseKey(s)) loadReleases(false);
  if (s.mode === "branch" && SRC.branchesFor !== s.repo) loadBranches();
}

// The source fields a release list depends on.
const releaseKey = (s) => `${s.repo}|${s.show_test}|${s.line}`;

async function loadReleases(refresh) {
  const s = srcInfo();
  if (!s) return;
  const key = releaseKey(s);
  SRC.releasesFor = key;
  SRC.releasesLoading = true;
  SRC.releasesError = null;
  renderReleases();
  try {
    const list = await invoke("list_releases", { refresh });
    if (SRC.releasesFor !== key) return; // the source changed meanwhile
    SRC.releases = list;
  } catch (e) {
    if (SRC.releasesFor !== key) return;
    SRC.releases = null;
    SRC.releasesError = errText(e);
    SRC.releasesFor = ""; // a later look tries again
  } finally {
    if (SRC.releasesFor === key || SRC.releasesFor === "") SRC.releasesLoading = false;
  }
  renderReleases();
}

// Branch lists per repo (list_branches), shared by the branch picker and the extras picker. A
// list is kept for BRANCH_TTL; a failed load is not kept, so Retry asks again.
const BRANCH_TTL = 5 * 60 * 1000;
const branchCache = new Map(); // lowercased repo -> { at, promise }
function fetchBranches(repo, fresh = false) {
  const key = repo.toLowerCase();
  const hit = branchCache.get(key);
  if (hit && !fresh && Date.now() - hit.at < BRANCH_TTL) return hit.promise;
  const promise = invoke("list_branches", { repo });
  branchCache.set(key, { at: Date.now(), promise });
  promise.catch(() => {
    if (branchCache.get(key) && branchCache.get(key).promise === promise) branchCache.delete(key);
  });
  return promise;
}

async function loadBranches() {
  const s = srcInfo();
  if (!s) return;
  const repo = s.repo;
  SRC.branchesFor = repo;
  SRC.branchesLoading = true;
  SRC.branchesError = null;
  renderBranches();
  try {
    const list = await fetchBranches(repo);
    if (SRC.branchesFor !== repo) return;
    SRC.branches = list;
  } catch (e) {
    if (SRC.branchesFor !== repo) return;
    SRC.branches = null;
    SRC.branchesError = errText(e);
    SRC.branchesFor = null;
  } finally {
    SRC.branchesLoading = false;
  }
  renderBranches();
}

// Stores the source with `patch` applied (one call at a time; each starts from the newest
// stored source). `patch` is an object or a function of the newest stored source returning
// one; a function is evaluated inside the queued call, so list edits (extras) made in quick
// succession build on each other. Resolves to true when it was stored. A repo or mode error is
// shown under the repo field, others as a toast; the controls then show the stored source again.
function saveSource(patchOrFn) {
  const run = async () => {
    if (!SRC.info) return false;
    const patch = typeof patchOrFn === "function" ? patchOrFn(SRC.info.source) : patchOrFn;
    if (!patch) return false;
    const next = { ...SRC.info.source, ...patch };
    try {
      SRC.info = await invoke("set_source", { source: next });
      if ("repo" in patch || "mode" in patch) SRC.repoError = null;
      renderSource();
      loadModeData();
      scheduleCheck();
      return true;
    } catch (e) {
      if ("repo" in patch || "mode" in patch) SRC.repoError = errText(e);
      else toast(errText(e), true);
      renderSource();
      return false;
    }
  };
  const p = SRC.queue.then(run, run);
  SRC.queue = p.catch(() => false);
  return p;
}

function saveRepoNow() {
  clearTimeout(SRC.repoTimer);
  SRC.repoTimer = 0;
  const s = srcInfo();
  const v = $("src-repo").value.trim();
  if (!s || (v === s.repo && !SRC.repoError)) return Promise.resolve(true);
  // owner/repo or another GitHub form is stored normalized; the field then shows that form
  return saveSource({ repo: v }).then((ok) => {
    if (ok && $("src-repo").value.trim() === v && srcInfo()) $("src-repo").value = srcInfo().repo;
    return ok;
  });
}

// The repo the card shows is larpcity/larp (the backend's check; the URL as a fallback).
function isOfficialRepo() {
  const info = SRC.info;
  if (!info) return true;
  return typeof info.official_repo === "boolean" ? info.official_repo : sameRepo(info.source.repo, DEFAULT_REPO);
}

// "Ändern …": the launcher is built for larpcity/larp, so leaving it asks first, with a box to
// tick; a custom repo already in use opens the field at once.
async function askRepoChange() {
  if (SRC.confirm || !SRC.info) return;
  if (isOfficialRepo()) {
    const ok = await confirmDialog("src.repo_warn_title", "src.repo_warn_text", "src.repo_warn_ok", undefined, "src.repo_warn_ack");
    if (!ok) return;
  }
  SRC.repoEditing = true;
  renderSource();
  $("src-repo").focus();
  $("src-repo").select();
}

// Closes the repo field: `save` stores the typed text first (a refused one keeps it open),
// otherwise the stored repo is shown again.
async function closeRepoEdit(save) {
  if (!srcInfo()) return;
  if (save) {
    if (!(await saveRepoNow())) return; // refused: the field stays open with the reason
  } else {
    clearTimeout(SRC.repoTimer);
    SRC.repoTimer = 0;
    SRC.repoError = null;
  }
  SRC.repoEditing = false;
  $("src-repo").value = srcInfo() ? srcInfo().repo : "";
  renderSource();
  $("src-repo-change").focus();
}

/* ---------- rendering ---------- */

function renderSource() {
  const info = SRC.info;
  const errBox = $("src-load-error");
  errBox.classList.toggle("hidden", !SRC.loadError);
  if (SRC.loadError) setI18n(errBox, "src.load_failed", { e: SRC.loadError });
  if (!info) {
    for (const id of ["src-release", "src-branch", "src-restore-row", "src-interrupted"]) $(id).classList.add("hidden");
    setRaw($("src-current"), "");
    sourceRunState();
    return;
  }
  const s = info.source;

  // current build and the migration note
  const cur = $("src-current");
  if (!app.installed) {
    setI18n(cur, app.damaged ? "damaged.current" : "fresh.current");
  } else if (info.local_build) {
    if (info.local_build.branch) setI18n(cur, "src.current_build", { commit: info.local_build.short, branch: info.local_build.branch });
    else setI18n(cur, "src.current_build_nobranch", { commit: info.local_build.short });
  } else if (info.installed_tag) {
    setI18n(cur, "src.current_release", { tag: info.installed_tag });
  } else setI18n(cur, "src.current_unknown");
  const mig = $("src-migrated");
  mig.classList.toggle("hidden", !info.migrated || !app.installed);
  if (info.migrated) {
    let what;
    if (s.mode === "branch") {
      what = t("src.migrated_branch", { branch: s.branch, repo: repoShort(s.repo) });
      for (const x of s.extras) what += ` ${t("src.migrated_extra", { branch: x.branch, repo: repoShort(x.repo) })}`;
    } else {
      what = t("src.mode_release") + (info.installed_tag ? ` ${info.installed_tag}` : "");
    }
    setI18n(mig, "src.migrated", { what });
  }

  // interrupted install
  $("src-interrupted").classList.toggle("hidden", !info.interrupted);
  const ie = $("src-int-error");
  ie.classList.toggle("hidden", !info.restore_error);
  if (info.restore_error) setI18n(ie, "src.interrupted_error", { e: info.restore_error });

  // repo card: read-only behind the lock; the field only after "Ändern …" (or while refused)
  const official = isOfficialRepo();
  const editing = SRC.repoEditing || !!SRC.repoError;
  const name = $("src-repo-name");
  setRaw(name, repoShort(s.repo));
  name.title = s.repo;
  $("src-repo-card").classList.toggle("custom", !official);
  $("src-repo-official").classList.toggle("hidden", !official);
  $("src-repo-custom").classList.toggle("hidden", official);
  showKeepFocus($("src-repo-reset"), !official, $("src-repo-change"));
  const sw = $("src-repo-switch");
  setI18n(sw, "src.repo_switch", { host: new URL(otherOfficialRepo(s.repo)).host });
  showKeepFocus(sw, official && !editing, $("src-repo-change"));
  showKeepFocus($("src-repo-change"), !editing, $("src-repo"));
  $("src-repo-edit").classList.toggle("hidden", !editing);
  // repo field: the typed text stays while it is being edited or was refused
  const repo = $("src-repo");
  if (document.activeElement !== repo && !SRC.repoError && !SRC.repoTimer) repo.value = s.repo;
  const msg = $("src-repo-msg");
  repo.classList.toggle("bad", !!SRC.repoError);
  repo.setAttribute("aria-invalid", String(!!SRC.repoError));
  msg.classList.toggle("err", !!SRC.repoError);
  if (SRC.repoError) setRaw(msg, SRC.repoError);
  else setRaw(msg, "");

  // mode; Branch on a damaged folder waits for its repair (a release install)
  for (const b of $("src-mode").querySelectorAll("button")) {
    setRadio(b, b.dataset.mode === s.mode);
    if (b.dataset.mode === "branch") setBlocked(b, null, app.damaged ? ["damaged.branch_note"] : null);
  }
  const help = $("src-mode-help");
  if (app.damaged) setI18n(help, "damaged.branch_note");
  else setI18n(help, s.mode === "branch" ? "src.mode_branch_help" : "src.mode_release_help");
  // a source stored in Branch mode for a damaged folder: Release for the repair
  if (app.damaged && s.mode === "branch" && !SRC.freshModeSwitched) {
    SRC.freshModeSwitched = true;
    saveSource({ mode: "release" });
  }
  $("src-release").classList.toggle("hidden", s.mode !== "release");
  $("src-branch").classList.toggle("hidden", s.mode !== "branch");
  // Branch before the first install: where the rest of larp comes from
  const base = $("src-branch-base");
  base.classList.toggle("hidden", !isFresh());
  if (isFresh()) setI18n(base, "fresh.branch_base", { line: LINE_NAMES[info.line] || "NVIDIA" });

  // release filters
  $("src-show-test").checked = s.show_test;
  const line = $("src-line");
  const autoLine = s.line ? autoVendorLine() : info.line;
  const opts = [
    textOption("", "src.line_auto", { vendor: LINE_NAMES[autoLine] || "NVIDIA" }),
    rawOption("nvidia", "NVIDIA"),
    rawOption("amd", "AMD"),
  ];
  line.replaceChildren(...opts);
  line.value = s.line || "";

  renderReleases();
  renderBranches();
  renderBuildSide();
  sourceRunState();
}

function rawOption(value, text) {
  const o = document.createElement("option");
  o.value = value;
  o.textContent = text;
  return o;
}

// The line "automatic" would pick: from the GPU vendor (hardware_info), NVIDIA otherwise.
function autoVendorLine() {
  return app.hw && app.hw.vendor === "amd" ? "amd" : "nvidia";
}

function releaseRows() {
  return (SRC.releases && SRC.releases.releases) || [];
}

function renderReleases() {
  const rows = releaseRows();
  const status = $("src-rel-status");
  const text = $("src-rel-status-text");
  const retry = $("src-rel-retry");
  if (SRC.releasesLoading) {
    status.classList.remove("hidden");
    setI18n(text, "src.releases_loading");
    showKeepFocus(retry, false, text);
  } else if (SRC.releasesError) {
    status.classList.remove("hidden");
    setI18n(text, "src.releases_failed", { e: SRC.releasesError });
    retry.classList.remove("hidden");
  } else if (SRC.releases && !rows.length) {
    status.classList.remove("hidden");
    setI18n(text, "src.releases_none");
    showKeepFocus(retry, false, text);
  } else status.classList.add("hidden");
  status.classList.toggle("err", !!SRC.releasesError && !SRC.releasesLoading);
  $("src-fallback").classList.toggle("hidden", !(SRC.releases && SRC.releases.fallback));
  $("src-rel-older").classList.toggle("hidden", !rows.length);

  if (!rows.some((r) => r.tag === SRC.selected)) {
    // the newest one not installed, else the newest; for a first install the newest that is
    // not a test release
    const pick = (!app.installed && rows.find((r) => !r.prerelease)) || rows.find((r) => !r.installed) || rows[0];
    SRC.selected = pick ? pick.tag : null;
  }
  const list = $("src-rel-list");
  const had = list.contains(document.activeElement) ? document.activeElement.dataset.tag : null;
  list.replaceChildren();
  for (const r of rows) list.append(releaseButton(r));
  if (had) {
    const again = [...list.children].find((b) => b.dataset.tag === had);
    if (again) again.focus();
  }
  renderReleaseDetail();
}

function releaseButton(r) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "src-rel";
  b.setAttribute("role", "radio");
  b.dataset.tag = r.tag;
  const tag = document.createElement("span");
  tag.className = "src-rel-tag";
  tag.textContent = r.tag;
  const date = document.createElement("span");
  date.className = "src-rel-date";
  const d = new Date(r.published);
  date.textContent = isNaN(d) ? "" : d.toLocaleDateString(currentLang, { year: "numeric", month: "short", day: "numeric" });
  const badges = document.createElement("span");
  badges.className = "src-rel-badges";
  if (r.prerelease) {
    const t1 = document.createElement("span");
    t1.className = "badge test";
    setI18n(t1, "src.badge_test");
    badges.append(t1);
  }
  if (r.installed) {
    const t2 = document.createElement("span");
    t2.className = "badge";
    setI18n(t2, "src.badge_installed");
    badges.append(t2);
  }
  const size = document.createElement("span");
  size.className = "src-rel-size";
  const useUpdate = r.package === "update" && r.size_update != null;
  setI18n(size, useUpdate ? "src.pkg_update" : "src.pkg_full", { size: megabytes(useUpdate ? r.size_update : r.size_full) });
  b.append(tag, badges, date, size);
  setRadio(b, r.tag === SRC.selected);
  b.addEventListener("click", () => {
    SRC.selected = r.tag;
    for (const x of $("src-rel-list").children) setRadio(x, x.dataset.tag === r.tag);
    renderReleaseDetail();
    sourceRunState();
  });
  return b;
}

function selectedRelease() {
  return releaseRows().find((r) => r.tag === SRC.selected) || null;
}

function renderReleaseDetail() {
  const r = selectedRelease();
  const list = $("src-rel-list");
  // nothing selected: the first row stays reachable by Tab
  if (!r && list.firstChild) list.firstChild.tabIndex = 0;
  $("src-rel-detail").classList.toggle("hidden", !r);
  if (!r) return;
  const cache = $("src-cache");
  const key =
    r.impact === "full"
      ? r.impact_certain
        ? "src.cache_full"
        : "src.cache_full_maybe"
      : r.impact_certain
        ? "src.cache_none"
        : "src.cache_none_maybe";
  setI18n(cache, key);
  cache.className = `src-cache ${r.impact === "full" ? "warn" : "ok"}`;
  const notes = $("src-rel-notes");
  const raw = r.notes_excerpt || "";
  const text = raw.trim();
  // the backend sends the first 600 chars (code points); a full excerpt was cut
  if (text) setRaw(notes, [...raw].length >= 600 ? `${text} …` : text);
  else setI18n(notes, "src.notes_none");
}

function renderBranches() {
  const s = srcInfo();
  if (!s) return;
  const all = SRC.branches || [];
  showBranchStatus("src-branch", { loading: SRC.branchesLoading, error: SRC.branchesError });

  // the main branch: the custom dropdown searches the list; the stored branch is always an option
  const sel = $("src-branch-sel");
  const names = all.includes(s.branch) ? all : [s.branch, ...all];
  sel.replaceChildren(...names.map((n) => rawOption(n, n)));
  sel.value = s.branch;

  renderExtraGroups(s);
  renderExtraPicker();
}

// The extras grouped by repo, in the order each repo first appears. Only the display groups:
// the stored list (and the merge order) stays as it is, new branches are appended.
function extraGroups(extras) {
  const groups = [];
  for (const x of extras) {
    let g = groups.find((y) => sameRepo(y.repo, x.repo));
    if (!g) groups.push((g = { repo: x.repo, branches: [] }));
    g.branches.push(x.branch);
  }
  return groups;
}

const isGithubRepo = (repo) => /^https:\/\/github\.com\/[^/]+\/[^/]+$/i.test(repo);

// One card per extra repo with its branches and "+ Branch hinzufügen"; the picker sits in the
// card of its repo, or under the cards while a new repo is added. The cards are rebuilt only
// when the extras change; the focus stays on the same control (or the card's add button).
function renderExtraGroups(s) {
  const box = $("src-extras");
  const pick = $("src-xpick");
  const keep = pick.contains(document.activeElement) ? document.activeElement : null;
  const sig = JSON.stringify([s.repo, s.extras, currentLang]);
  if (box.dataset.sig !== sig) {
    box.dataset.sig = sig;
    const had = box.contains(document.activeElement) && !keep ? document.activeElement.dataset.key : null;
    const groups = extraGroups(s.extras);
    if (!groups.length) {
      const none = document.createElement("div");
      none.className = "muted small src-extras-none";
      none.setAttribute("role", "listitem");
      setI18n(none, "src.extras_none");
      box.replaceChildren(none);
    } else box.replaceChildren(...groups.map((g) => extraGroupCard(g, s)));
    if (had) {
      const repo = had.split(" ")[1];
      const again = [...box.querySelectorAll("button")].find((b) => b.dataset.key === had)
        || [...box.querySelectorAll("button")].find((b) => b.dataset.key === `add ${repo}`)
        || $("src-xrepo-add");
      again.focus({ preventScroll: true });
    }
  }
  const card = XP.open && XP.target ? [...box.children].find((c) => c.dataset.repo && sameRepo(c.dataset.repo, XP.target)) : null;
  if (XP.open && XP.target && !card) XP.open = false; // its repo was removed
  for (const c of box.querySelectorAll(".src-xgroup")) c.querySelector(".src-xgroup-add").classList.toggle("hidden", c === card);
  const home = card || $("src-xpick-home");
  if (pick.parentElement !== home) home.append(pick);
  pick.classList.toggle("hidden", !XP.open);
  $("src-xpick-repo").classList.toggle("hidden", !!XP.target);
  const title = $("src-xpick-title");
  if (XP.target) setI18n(title, "src.xpick_title", { repo: repoShort(XP.target) });
  else setI18n(title, "src.xrepo_add_title");
  showKeepFocus($("src-xrepo-add"), !(XP.open && !XP.target), $("src-extra-repo"));
  if (keep && XP.open && !pick.contains(document.activeElement) && document.body.contains(keep)) keep.focus({ preventScroll: true });
}

function extraGroupCard(g, s) {
  const card = document.createElement("div");
  card.className = "src-xgroup";
  card.setAttribute("role", "listitem");
  card.dataset.repo = g.repo;
  const head = document.createElement("div");
  head.className = "src-xgroup-head";
  const name = document.createElement("span");
  name.className = "src-xgroup-repo";
  name.textContent = repoShort(g.repo);
  name.title = g.repo;
  head.append(name);
  if (sameRepo(g.repo, s.repo)) {
    const main = document.createElement("span");
    main.className = "badge own";
    setI18n(main, "src.xrepo_main");
    head.append(main);
  }
  const gap = document.createElement("span");
  gap.className = "spacer";
  const drop = document.createElement("button");
  drop.type = "button";
  drop.className = "link src-xgroup-drop";
  drop.dataset.key = `droprepo ${g.repo}`;
  setI18n(drop, "src.xrepo_remove");
  drop.setAttribute("aria-label", t("src.xrepo_remove_label", { repo: repoShort(g.repo) }));
  drop.addEventListener("click", () => removeExtraRepo(g.repo));
  head.append(gap, drop);

  const ul = document.createElement("ul");
  ul.className = "src-xgroup-branches";
  for (const branch of g.branches) {
    const li = document.createElement("li");
    const bn = document.createElement("span");
    bn.className = "src-extra-branch";
    bn.textContent = branch;
    const gap2 = document.createElement("span");
    gap2.className = "spacer";
    li.append(bn, gap2);
    if (isGithubRepo(g.repo)) {
      const open = document.createElement("button");
      open.type = "button";
      open.className = "link small src-xgroup-open";
      open.dataset.key = `open ${g.repo} ${branch}`;
      setI18n(open, "src.extra_open");
      open.setAttribute("aria-label", t("src.extra_open_label", { branch }));
      open.addEventListener("click", () =>
        invoke("open_branch_page", { repo: g.repo, branch }).catch((e) => toast(errText(e), true)),
      );
      li.append(open);
    }
    const rm = document.createElement("button");
    rm.type = "button";
    rm.className = "icon-btn";
    rm.textContent = "✕";
    rm.title = t("src.extra_remove", { branch });
    rm.setAttribute("aria-label", t("src.extra_remove", { branch }));
    rm.dataset.key = `rm ${g.repo} ${branch}`;
    rm.addEventListener("click", () => removeExtra({ repo: g.repo, branch }));
    li.append(rm);
    ul.append(li);
  }
  const add = document.createElement("button");
  add.type = "button";
  add.className = "btn ghost src-xgroup-add";
  add.dataset.key = `add ${g.repo}`;
  setI18n(add, "src.xrepo_add_branch");
  add.setAttribute("aria-label", t("src.xrepo_add_branch_label", { repo: repoShort(g.repo) }));
  add.addEventListener("click", () => openExtraPicker(g.repo));
  card.append(head, ul, add);
  return card;
}

// The state line of a branch list (`<prefix>-status`, its text and Retry): a refused repo
// (`raw`, a backend text), loading, failed with Retry, no match for the search, or empty.
function showBranchStatus(prefix, { raw, loading, error, nomatch, empty }) {
  const status = $(`${prefix}-status`);
  const text = $(`${prefix}-status-text`);
  const retry = $(`${prefix}-retry`);
  const failed = !raw && !loading && !!error;
  if (raw) setRaw(text, raw);
  else if (loading) setI18n(text, "src.branches_loading");
  else if (error) setI18n(text, "src.branches_failed", { e: error });
  else if (nomatch) setI18n(text, "src.branches_nomatch");
  else if (empty) setI18n(text, "src.extra_no_branches");
  status.classList.toggle("hidden", !(raw || loading || error || nomatch || empty));
  if (failed) retry.classList.remove("hidden");
  else showKeepFocus(retry, false, text);
  status.classList.toggle("err", !!raw || failed);
}

/* ---------- extras picker ---------- */

// Opened from a repo card ("+ Branch hinzufügen": that repo's branches) or by "+ Repository
// hinzufügen" (a repo field first: owner/repo or a GitHub URL, a /tree/<branch> one checks that
// branch; no list before a repo is entered). The branches load into a searchable list of
// checkboxes; Add appends the checked ones and closes the picker. Listed extras show checked and disabled, the main branch is left out. A name not
// in the list (list failed, rate limit) can still be added as typed.
const MAX_PICKS = 200; // rows shown at once; the search narrows the rest
const XP = {
  repo: "", // normalized repo the list is for ("" until known)
  branches: null,
  error: null,
  loading: false,
  repoError: null, // the typed repo was refused
  checked: new Set(),
  focus: "", // the list row that takes Tab (roving focus)
  timer: 0,
  open: false, // the picker is shown
  target: "", // the listed repo it adds to; "" while a new repo is typed
};
const sameRepo = (a, b) => a.toLowerCase() === b.toLowerCase();
const isAddedExtra = (repo, branch) => !!srcInfo() && srcInfo().extras.some((x) => sameExtra(x, { repo, branch }));
const isMainBranch = (repo, branch) => !!srcInfo() && sameRepo(repo, srcInfo().repo) && branch === srcInfo().branch;

async function loadExtraBranches(repo, fresh = false) {
  XP.repo = repo;
  XP.loading = true;
  XP.error = null;
  XP.branches = null;
  renderExtraPicker();
  try {
    const list = await fetchBranches(repo, fresh);
    if (XP.repo !== repo) return;
    XP.branches = list;
  } catch (e) {
    if (XP.repo !== repo) return;
    XP.error = errText(e);
  }
  XP.loading = false;
  renderExtraPicker();
}

// Reads the repo field (normalized by the backend, which also refuses non-https and odd
// input) and loads that repo's branches; `fresh` asks GitHub again.
async function resolveExtraRepo(fresh = false) {
  clearTimeout(XP.timer);
  XP.timer = 0;
  const s = srcInfo();
  if (!s) return;
  const field = $("src-extra-repo");
  const typed = field.value.trim();
  let repo;
  let branch = null;
  if (!typed) {
    Object.assign(XP, { repo: "", branches: null, error: null, loading: false, repoError: null });
    XP.checked.clear();
    renderExtraPicker();
    return;
  }
  try {
    ({ repo, branch } = await invoke("parse_repo", { input: typed }));
  } catch (e) {
    if (field.value.trim() !== typed) return;
    Object.assign(XP, { repo: "", branches: null, error: null, loading: false, repoError: errText(e) });
    XP.checked.clear();
    renderExtraPicker();
    return;
  }
  if (field.value.trim() !== typed) return; // typed on meanwhile
  field.value = repo;
  XP.repoError = null;
  if (repo !== XP.repo || fresh || (!XP.branches && !XP.loading)) {
    if (repo !== XP.repo) XP.checked.clear();
    loadExtraBranches(repo, fresh);
  }
  if (branch && !isAddedExtra(repo, branch) && !isMainBranch(repo, branch)) {
    XP.checked.add(branch);
    XP.focus = branch;
  }
  renderExtraPicker();
}

function renderExtraPicker() {
  const s = srcInfo();
  if (!s) return;
  const q = $("src-extra-search").value.trim();
  const ql = q.toLowerCase();
  const names = [...(XP.branches || [])];
  for (const n of XP.checked) if (!names.includes(n)) names.push(n);
  const pool = names.filter((n) => !isMainBranch(XP.repo, n));
  const shown = pool.filter((n) => !ql || n.toLowerCase().includes(ql));
  showBranchStatus("src-extra", {
    raw: XP.repoError,
    loading: XP.loading,
    error: XP.error,
    nomatch: !!ql && !shown.length,
    empty: !ql && !!XP.branches && !pool.length,
  });

  const ul = $("src-extra-picks");
  const hadFocus = ul.contains(document.activeElement);
  const rows = XP.repoError || !XP.repo ? [] : shown.slice(0, MAX_PICKS);
  const free = rows.filter((n) => !isAddedExtra(XP.repo, n));
  if (!free.includes(XP.focus)) XP.focus = free[0] || "";
  ul.replaceChildren(
    ...rows.map((n) => {
      const added = isAddedExtra(XP.repo, n);
      const li = document.createElement("li");
      const label = document.createElement("label");
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.dataset.branch = n;
      cb.checked = added || XP.checked.has(n);
      cb.disabled = added;
      cb.tabIndex = n === XP.focus ? 0 : -1;
      cb.addEventListener("change", () => {
        if (cb.checked) XP.checked.add(n);
        else XP.checked.delete(n);
        renderExtraActions();
      });
      cb.addEventListener("focus", () => setPickFocus(n, false));
      const name = document.createElement("span");
      name.className = "src-extra-branch";
      name.textContent = n;
      label.append(cb, name);
      if (added) {
        const note = document.createElement("span");
        note.className = "muted small";
        setI18n(note, "src.extra_added");
        label.append(note);
      }
      li.append(label);
      return li;
    }),
  );
  ul.classList.toggle("hidden", !rows.length);
  if (hadFocus && !ul.contains(document.activeElement)) {
    if (XP.focus) setPickFocus(XP.focus, true);
    else $("src-extra-search").focus();
  }
  const more = $("src-extra-more");
  const rest = XP.repoError || !XP.repo ? 0 : shown.length - rows.length;
  showKeepFocus($("src-extra-search"), !!XP.repo && !XP.repoError, XP.target ? $("src-xpick-cancel") : $("src-extra-repo"));
  more.classList.toggle("hidden", rest <= 0);
  if (rest > 0) setI18n(more, "src.extra_more", { n: rest });
  renderExtraActions();
}

// Makes `name` the list row Tab reaches, and focuses it when `move`.
function setPickFocus(name, move) {
  XP.focus = name;
  for (const cb of $("src-extra-picks").querySelectorAll("input")) {
    cb.tabIndex = cb.dataset.branch === name ? 0 : -1;
    if (move && cb.dataset.branch === name) cb.focus();
  }
}

// The checked names not yet listed.
const pendingPicks = () => [...XP.checked].filter((b) => !isAddedExtra(XP.repo, b) && !isMainBranch(XP.repo, b));

function renderExtraActions() {
  const n = pendingPicks().length;
  const add = $("src-extra-add");
  add.disabled = !n || !XP.repo;
  if (n > 1) setI18n(add, "src.extra_add_n", { n });
  else setI18n(add, "src.extra_add");
  const q = $("src-extra-search").value.trim();
  const typed = $("src-extra-typed");
  const offer = !!q && !!XP.repo && !XP.loading && !(XP.branches || []).includes(q) && !XP.checked.has(q)
    && !isAddedExtra(XP.repo, q) && !isMainBranch(XP.repo, q);
  showKeepFocus(typed, offer, $("src-extra-search"));
  if (offer) setI18n(typed, "src.extra_add_typed", { branch: q });
}

// Appends `names` of the picker's repo to the extras as stored when the queued save runs;
// listed ones and the main branch are skipped (the backend drops repeats as well).
async function addExtras(names) {
  const repo = XP.repo;
  if (!repo || !names.length) return false;
  const ok = await saveSource((cur) => {
    const add = names
      .map((branch) => ({ repo, branch }))
      .filter((x) => !cur.extras.some((y) => sameExtra(x, y)) && !(sameRepo(x.repo, cur.repo) && x.branch === cur.branch));
    return add.length ? { extras: [...cur.extras, ...add] } : null;
  });
  if (ok) {
    for (const n of names) XP.checked.delete(n);
    closeExtraPicker(repo);
  } else renderExtraPicker();
  return ok;
}

function addCheckedExtras() {
  return addExtras(pendingPicks());
}

async function addTypedExtra() {
  const q = $("src-extra-search").value.trim();
  if (q) await addExtras([q]);
}

// Opens the picker for the listed repo `target`, or ("") for a new repo.
function openExtraPicker(target) {
  clearTimeout(XP.timer);
  XP.timer = 0;
  XP.open = true;
  XP.target = target;
  XP.checked.clear();
  XP.repoError = null;
  $("src-extra-search").value = "";
  $("src-extra-repo").value = "";
  if (target) loadExtraBranches(target);
  else Object.assign(XP, { repo: "", branches: null, error: null, loading: false });
  renderBranches();
  (target ? $("src-extra-search") : $("src-extra-repo")).focus();
}

// Closes the picker; the focus goes to the "+ Branch hinzufügen" of `repo` (the picker's own
// by default), else to "+ Repository hinzufügen". `repo` null: the focus is left alone.
function closeExtraPicker(repo = XP.target || XP.repo) {
  if (!XP.open) return;
  clearTimeout(XP.timer);
  XP.timer = 0;
  XP.open = false;
  XP.checked.clear();
  renderBranches();
  if (repo === null) return;
  const card = repo ? [...$("src-extras").querySelectorAll(".src-xgroup")].find((c) => sameRepo(c.dataset.repo, repo)) : null;
  (card ? card.querySelector(".src-xgroup-add") : $("src-xrepo-add")).focus({ preventScroll: true });
}

// "Repository entfernen": all extras of `repo`, after a confirmation.
async function removeExtraRepo(repo) {
  const s = srcInfo();
  if (!s || SRC.confirm) return;
  const n = s.extras.filter((x) => sameRepo(x.repo, repo)).length;
  if (!(await confirmDialog("src.xrepo_remove_title", "src.xrepo_remove_text", "src.xrepo_remove_ok", { repo: repoShort(repo), n }))) return;
  if (XP.open && sameRepo(XP.target || XP.repo, repo)) closeExtraPicker(null);
  if (await saveSource((cur) => ({ extras: cur.extras.filter((x) => !sameRepo(x.repo, repo)) })))
    $("src-xrepo-add").focus({ preventScroll: true });
}

function renderBuildSide() {
  const info = SRC.info;
  const s = info.source;
  const dirText = $("src-dir-text");
  // the folder in use: the picked one, or the managed clone with its real path
  const dirShown = s.build_dir || info.managed_build_dir || "";
  setRaw(dirText, dirShown);
  dirText.title = dirShown;
  $("src-dir-kind").classList.toggle("hidden", !!s.build_dir);
  showKeepFocus($("src-dir-open"), !!info.build_dir_exists, $("src-dir-pick"));
  $("src-dir-new").classList.toggle("hidden", !!s.build_dir || !!info.build_dir_exists);
  $("src-dir-managed").classList.toggle("hidden", !s.build_dir);

  const ul = $("src-prereqs");
  const focused = ul.contains(document.activeElement) ? document.activeElement.dataset.prereq : null;
  ul.replaceChildren();
  for (const row of PREREQS) ul.append(prereqRow(row, info.prereqs));
  $("src-prereq-note").classList.toggle("hidden", !missingPrereqs().length);
  if (focused) {
    // the same row's button again; it is gone once the tool is found: the recheck link
    const again = ul.querySelector(`[data-prereq="${focused}"]`);
    (again || $("src-prereq-recheck")).focus({ preventScroll: true });
  }
}

// A row of the prerequisites list: found (with its version) or missing, then with the download
// page, the winget command to copy, and the winget install button (or how to get winget).
function prereqRow([field, label, link, command, versionField, note], prereqs) {
  const ok = !!prereqs[field];
  const li = document.createElement("li");
  li.className = ok ? "ok" : "missing";
  const mark = document.createElement("span");
  mark.className = "mark";
  mark.setAttribute("aria-hidden", "true");
  mark.textContent = ok ? "✓" : "✗";
  const name = document.createElement("span");
  name.className = "src-prereq-name";
  setI18n(name, label);
  const state = document.createElement("span");
  state.className = "muted small";
  const version = prereqs[versionField];
  if (ok && version) setI18n(state, "src.prereq_ok_version", { version });
  else setI18n(state, ok ? "src.prereq_ok" : "src.prereq_missing");
  li.append(mark, name, state);
  if (ok) return li;

  const get = prereqButton("link", "src.prereq_get", `${link}:get`, () =>
    invoke("open_prereq_link", { name: link }).catch((e) => toast(errText(e), true)),
  );
  get.setAttribute("aria-label", t("src.prereq_get_label", { name: t(label) }));
  li.append(get);

  const fix = document.createElement("div");
  fix.className = "src-prereq-fix";
  const box = document.createElement("div");
  box.className = "src-prereq-cmd";
  const code = document.createElement("code");
  code.textContent = command;
  code.setAttribute("aria-label", t("src.prereq_cmd_label", { name: t(label) }));
  const copy = prereqButton("btn ghost small-btn", "src.prereq_copy", `${link}:copy`, () => copyPrereqCommand(copy, code));
  copy.setAttribute("aria-label", t("src.prereq_copy_label", { name: t(label) }));
  box.append(code, copy);
  fix.append(box);
  if (prereqs.winget) {
    const run = prereqButton("btn small-btn", "src.prereq_winget", `${link}:winget`, () =>
      invoke("install_prereq_with_winget", { name: link })
        .then(() => toast(t("src.prereq_winget_started", { name: t(label) })))
        .catch((e) => toast(errText(e), true)),
    );
    run.setAttribute("aria-label", t("src.prereq_winget_label", { name: t(label) }));
    fix.append(run);
  } else {
    const none = document.createElement("div");
    none.className = "muted small";
    const why = document.createElement("span");
    setI18n(why, "src.prereq_no_winget");
    const store = prereqButton("link", "src.prereq_store", `${link}:store`, () =>
      invoke("open_prereq_link", { name: "winget" }).catch((e) => toast(errText(e), true)),
    );
    none.append(why, " ", store);
    fix.append(none);
  }
  if (note) {
    const n = document.createElement("div");
    n.className = "muted small";
    setI18n(n, note);
    fix.append(n);
  }
  li.append(fix);
  return li;
}

function prereqButton(className, key, id, onClick) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = className;
  setI18n(b, key);
  b.dataset.prereq = id;
  b.addEventListener("click", onClick);
  return b;
}

// Copies a winget command; the button says "copied" for a moment. Without clipboard access the
// command is selected for Ctrl+C.
async function copyPrereqCommand(btn, code) {
  try {
    await navigator.clipboard.writeText(code.textContent);
    setI18n(btn, "src.prereq_copied");
    btn.classList.add("copied");
    setTimeout(() => {
      setI18n(btn, "src.prereq_copy");
      btn.classList.remove("copied");
    }, 1500);
  } catch {
    const range = document.createRange();
    range.selectNodeContents(code);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
    toast(t("src.prereq_copy_manual"));
  }
}

// The launcher got the focus back (after an install in the PowerShell window?): check the
// prerequisites again while one is missing in Branch mode, at most every PREREQ_FOCUS_GAP ms.
function recheckPrereqsOnFocus() {
  const s = srcInfo();
  if (!s || s.mode !== "branch" || !missingPrereqs().length) return;
  if (Date.now() - SRC.prereqFocusAt < PREREQ_FOCUS_GAP) return;
  SRC.prereqFocusAt = Date.now();
  loadSource(true);
}

function missingPrereqs() {
  if (!SRC.info) return [];
  return PREREQS.filter(([field]) => !SRC.info.prereqs[field]).map(([, label]) => t(label));
}

// Why nothing may touch the larp folder now: larp runs or is starting (the window after a Play
// click, before the state poll sees it), or a job, restore or discard runs. [key] or null.
function runBlock() {
  if (app.running) return ["src.reason_running"];
  if (Date.now() < app.startingUntil) return ["src.reason_starting"];
  if (app.updating || SRC.job || SRC.busy) return ["src.reason_job"];
  return null;
}

// Why a job of `kind` ("install" | "build") cannot start now: [key, params] or null.
function jobBlock(kind) {
  const run = runBlock();
  if (run) return run;
  if (!SRC.info) return ["src.reason_loading"];
  if (SRC.info.interrupted) return ["src.reason_interrupted"];
  if (!app.installed && app.targetError) return ["src.reason_target", { e: app.targetError }];
  if (kind === "build" && app.damaged) return ["damaged.branch_note"];
  if (kind === "build") {
    const miss = missingPrereqs();
    if (miss.length) return ["src.reason_prereqs", { list: miss.join(", ") }];
  }
  return null;
}

// Blocks a button without disabling it (aria-disabled), so the keyboard focus stays on it;
// its click handler checks isBlocked. The reason goes into `why`.
function setBlocked(btn, why, reason) {
  const off = !!reason;
  btn.setAttribute("aria-disabled", String(off));
  btn.classList.toggle("blocked", off);
  if (why) {
    if (off) setI18n(why, reason[0], reason[1]);
    else setRaw(why, "");
  }
}

// Enables or blocks the job buttons for the run state (larp, a job, the interrupted install).
function sourceRunState() {
  const info = SRC.info;
  let inst = jobBlock("install");
  if (!inst) {
    const r = selectedRelease();
    if (!r) inst = ["src.reason_no_release"];
    else if (r.installed) inst = ["src.reason_installed"];
  }
  setBlocked($("src-install"), $("src-install-why"), inst);
  setI18n($("src-install"), app.installed ? "src.install" : app.damaged ? "damaged.install" : "fresh.install");
  setBlocked($("src-build"), $("src-build-why"), jobBlock("build"));
  // before the first install Branch installs larp too, in the same job
  setI18n($("src-build"), isFresh() ? "fresh.install" : "src.build");
  const showRestore = !!info && info.has_previous && !info.interrupted;
  $("src-restore-row").classList.toggle("hidden", !showRestore);
  const restoreBlock = runBlock();
  setBlocked($("src-restore"), $("src-restore-why"), restoreBlock);
  setBlocked($("src-int-restore"), $("src-int-why"), restoreBlock);
  setBlocked($("src-int-discard"), null, restoreBlock);
  renderRebuild();
  renderBannerAction();
}

// "Source changed, build again": the stored branch source differs from the installed build
// (SourceInfo.needs_rebuild). Shown above every page and as a mark at the build pill.
function renderRebuild() {
  const info = SRC.info;
  const show = !!(info && info.needs_rebuild && app.installed && !SRC.job);
  $("rebuild-note").classList.toggle("hidden", !show);
  $("build-stale").classList.toggle("hidden", !show);
  if (show) setBlocked($("rebuild-now"), $("rebuild-why"), jobBlock("build"));
}

/* ---------- jobs ---------- */

async function startJob(kind, tag) {
  const s = srcInfo();
  // Cancel appears with the backend's job-cancellable, once the job has really started and
  // can still stop
  // fresh: a first install (Release, or Branch built on the newest release's files), which ends
  // in afterFreshInstall (app.js); a repair of a damaged folder ends like an update
  const job = { kind, cancellable: false, cancelling: false, fresh: isFresh() };
  SRC.job = job;
  const branch = s ? s.branch : "";
  if (kind === "install") openLog(["job.install", { tag }]);
  else openLog(job.fresh ? ["job.first_branch", { branch }] : ["job.build", { branch }]);
  renderRunState();
  try {
    const ok = kind === "install" ? await invoke("start_install", { tag }) : await invoke("start_build", { first: job.fresh });
    if (!ok && SRC.job === job) jobEnded(false, t("job.not_started"), []);
  } catch (e) {
    // refused before anything started (larp runs, interrupted install, ...)
    if (SRC.job === job) jobEnded(false, errText(e), []);
  }
}

function openLog(status) {
  const wrap = $("log-wrap");
  wrap.classList.remove("hidden");
  $("log").replaceChildren();
  SRC.logLines = 0;
  SRC.rawNoted = false;
  $("log-head").className = "log-head";
  setI18n($("log-status"), status[0], status[1]);
  $("job-progress").classList.add("hidden");
  $("log-close").classList.add("hidden");
  aiHelpJobStart(status);
  renderJob();
  wrap.scrollIntoView({ block: "nearest", behavior: "smooth" });
  // the clicked button is blocked now: the focus goes to the panel, and to its Cancel once the
  // job can be cancelled (jobCancellable)
  $("log").focus({ preventScroll: true });
}

// One log line. The launcher's own lines are in the UI language; raw ones (raw: true) are git's or
// cargo's output as the program wrote it, dimmed, after a translated note once per job.
function appendLog(line, raw = false) {
  const log = $("log");
  if (raw && !SRC.rawNoted) {
    SRC.rawNoted = true;
    appendLog(t("job.raw_note"));
    log.lastChild.dataset.i18n = "job.raw_note"; // follows a language switch (applyI18n)
  }
  // one block per line (style.css), so a re-translated line keeps its own row
  const el = document.createElement("span");
  // coloured by kind (console.js): errors, warnings, cargo's and git's lines, paths, numbers
  el.className = `${raw ? "raw " : ""}k-${conFill(el, line, raw)}`;
  log.append(el);
  SRC.logLines++;
  if (SRC.logLines > MAX_LOG_LINES && log.firstChild) {
    log.removeChild(log.firstChild);
    SRC.logLines--;
  }
  log.scrollTop = log.scrollHeight;
}

// Cancel is shown while the job can still stop (before the extract or copy step).
function renderJob() {
  const j = SRC.job;
  const cancel = $("job-cancel");
  const show = !!j && j.cancellable;
  if (!show && document.activeElement === cancel) {
    // keep the focus in the panel
    ($("log-close").classList.contains("hidden") ? $("log") : $("log-close")).focus({ preventScroll: true });
  }
  cancel.classList.toggle("hidden", !show);
  setBlocked(cancel, null, j && j.cancelling ? ["job.cancelling"] : null);
  setI18n(cancel, j && j.cancelling ? "job.cancelling" : "job.cancel");
}

function cancelJob() {
  const j = SRC.job;
  if (!j || !j.cancellable || j.cancelling) return;
  j.cancelling = true;
  renderJob();
  invoke("cancel_job").catch((e) => toast(errText(e), true));
}

function jobProgress(p) {
  if (!SRC.job || !p || !p.total) return;
  $("job-progress").classList.remove("hidden");
  const pct = Math.max(0, Math.min(100, Math.round((p.done / p.total) * 100)));
  $("job-bar-fill").style.width = `${pct}%`;
  const bar = $("job-bar");
  bar.setAttribute("aria-valuenow", String(pct));
  const text = t("job.progress", { done: megabytes(p.done), total: megabytes(p.total) });
  bar.setAttribute("aria-valuetext", text);
  setI18n($("job-bytes"), "job.progress", { done: megabytes(p.done), total: megabytes(p.total) });
}

function jobCancellable(on) {
  if (!SRC.job) return;
  // cancellable again: the next phase of a first install with Branch (the build after the
  // base release); its download is done
  if (on && !SRC.job.cancellable && SRC.job.fresh) $("job-progress").classList.add("hidden");
  SRC.job.cancellable = !!on;
  renderJob();
  if (on && document.activeElement === $("log")) $("job-cancel").focus({ preventScroll: true });
}

// job-done of an install or build
function jobDone(p) {
  jobEnded(!!p.ok, p.msg || "", p.warnings || []);
}

function jobEnded(ok, msg, warnings) {
  const cancelled = !ok && !!SRC.job && SRC.job.cancelling;
  const fresh = !!SRC.job && SRC.job.fresh;
  SRC.job = null;
  app.updating = false;
  $("log-wrap").classList.remove("hidden");
  $("log-close").classList.remove("hidden");
  $("job-progress").classList.add("hidden");
  renderJob();
  if (msg) appendLog(msg);
  for (const w of warnings) appendLog(w);
  $("log-head").className = `log-head ${ok ? "ok" : "err"}`;
  // a first install had no earlier version to keep (Branch: its error says what is installed)
  const failed = fresh ? "job.first_failed" : "job.failed";
  const stopped = fresh ? "job.first_cancelled" : "job.cancelled";
  const status = ok ? "job.done" : cancelled ? stopped : failed;
  setI18n($("log-status"), status);
  aiHelpJobEnded(!ok && !cancelled, msg || t(failed));
  if (ok) toast(msg || t("job.done"));
  else if (cancelled) toast(msg && fresh ? msg : t(stopped));
  else toast(msg ? `${t(failed)}: ${msg}` : t(failed), true, AIH.action);
  if (ok && fresh) {
    afterFreshInstall();
    renderRunState();
    return;
  }
  // a first install with Branch whose build failed leaves larp installed as a release: the
  // state poll sees it now (no longer held, app.js refreshState) and reloads everything
  refreshState();
  SRC.releasesFor = ""; // the installed row changed
  loadSource();
  checkUpdates();
  loadMods(); // after a mod job, and an install keeps mods\ as it was
  if (ok) refreshSysCheck();
  renderRunState();
}

/* ---------- restore and discard ---------- */

// A small yes/no dialog; resolves to true for OK. The focus goes back where it was. Also used
// by the settings cards' "all to default" (app.js), with textParams for its count.
// `ackKey`: a warning; OK waits for the box with that text to be ticked.
function confirmDialog(titleKey, textKey, okKey, textParams, ackKey) {
  return new Promise((resolve) => {
    SRC.confirm = { resolve, lastFocus: document.activeElement };
    setI18n($("src-confirm-title"), titleKey);
    setI18n($("src-confirm-text"), textKey, textParams);
    setI18n($("src-confirm-ok"), okKey);
    $("src-confirm-ack").checked = false;
    $("src-confirm-ack-row").classList.toggle("hidden", !ackKey);
    if (ackKey) setI18n($("src-confirm-ack-text"), ackKey);
    $("src-confirm-ok").disabled = !!ackKey;
    $("src-confirm").classList.toggle("warn", !!ackKey);
    $("src-confirm").classList.remove("hidden");
    $("src-confirm-cancel").focus();
  });
}

function closeConfirmDialog(ok) {
  const c = SRC.confirm;
  if (!c) return;
  SRC.confirm = null;
  $("src-confirm").classList.add("hidden");
  $("src-confirm-ack-row").classList.add("hidden");
  $("src-confirm-ok").disabled = false;
  if (c.lastFocus && document.body.contains(c.lastFocus)) c.lastFocus.focus();
  c.resolve(ok);
}

// After restore or discard the clicked button may be gone: the page title takes the focus.
function keepFocus(btn) {
  if (!btn.offsetParent) $("page-source-title").focus();
}

// Restore or discard after a confirmation. While it runs (SRC.busy) every job, restore and
// discard button is blocked, so a second click opens no second dialog.
async function backupAction(btn, cmd, dialog, doneKey) {
  if (isBlocked(btn) || SRC.busy || SRC.confirm) return;
  if (!(await confirmDialog(...dialog))) return;
  if (SRC.busy || runBlock()) return; // something started while the dialog was open
  SRC.busy = true;
  sourceRunState();
  try {
    await invoke(cmd);
    toast(t(doneKey));
  } catch (e) {
    toast(errText(e), true, aiCmdAction(cmd));
  }
  SRC.releasesFor = "";
  try {
    await refreshState();
    await loadSource();
  } finally {
    SRC.busy = false;
    sourceRunState();
  }
  checkUpdates();
  keepFocus(btn);
}

const restorePrevious = (btn) =>
  backupAction(btn, "restore_previous", ["src.restore_title", "src.restore_text", "src.restore_ok"], "src.restored");
const discardPrevious = (btn) =>
  backupAction(btn, "discard_previous", ["src.discard_title", "src.discard_text", "src.discard"], "src.discarded");

/* ---------- branch mode edits ---------- */

// An extra is identified by repo and branch, not by its row, and removed from the source as
// stored when the queued save runs.
const sameExtra = (a, b) => a.repo.toLowerCase() === b.repo.toLowerCase() && a.branch === b.branch;

function removeExtra(x) {
  return saveSource((cur) => ({ extras: cur.extras.filter((y) => !sameExtra(x, y)) }));
}

async function pickBuildDir() {
  const s = srcInfo();
  if (!s) return;
  let picked;
  try {
    // tauri-plugin-dialog; null when the user cancels the picker
    picked = await invoke("plugin:dialog|open", {
      options: { directory: true, title: t("src.build_dir"), defaultPath: s.build_dir || undefined },
    });
  } catch (e) {
    // the picker failed: the path can be typed instead, with a note why
    console.error(e);
    showDirEdit(true, s.build_dir || "");
    return;
  }
  if (typeof picked === "string" && picked) {
    if (await saveSource({ build_dir: picked })) $("src-dir-pick").focus();
  }
}

// The typed-path fallback of the folder picker.
function showDirEdit(on, value) {
  if (!on && $("src-dir-edit").contains(document.activeElement)) $("src-dir-pick").focus();
  $("src-dir-edit").classList.toggle("hidden", !on);
  $("src-dir-hint").classList.toggle("hidden", !on);
  if (on) {
    $("src-dir-input").value = value;
    $("src-dir-input").focus();
  }
}

/* ---------- update banner ---------- */

// Sets the banner line; an unchanged text is not rewritten, so the live region does not
// announce it again on every state poll.
function setBanner(kind, key, params) {
  $("banner-dot").className = `dot ${kind}`;
  const el = $("banner-text");
  const args = params ? JSON.stringify(params) : undefined;
  if (el.dataset.i18n === key && el.dataset.i18nArgs === args) return;
  setI18n(el, key, params);
}

// The banner before the first install: a welcome instead of an update check; for a damaged
// larp folder (bin\larp.exe gone) the way to repair it instead.
function renderFreshBanner() {
  if (app.damaged) setBanner("err", "damaged.banner");
  else setBanner("new", "fresh.banner");
  $("banner-extra").classList.add("hidden");
  $("banner-toggle").classList.add("hidden");
  $("commits").classList.add("hidden");
  renderBannerAction();
}

function scheduleCheck() {
  clearTimeout(SRC.checkTimer);
  SRC.checkTimer = setTimeout(checkUpdates, 800);
}

async function checkUpdates() {
  if (!app.installed) {
    renderFreshBanner();
    return;
  }
  if (SRC.checking) {
    SRC.recheck = true;
    return;
  }
  SRC.checking = true;
  SRC.update = null;
  // a focused banner control is hidden during the check: the focus waits on the banner text
  // and comes back when the control is shown again
  const held = ["banner-toggle", "update-btn"].find((id) => document.activeElement === $(id));
  if (held) $("banner-texts").focus({ preventScroll: true });
  setBanner("busy", "banner.checking");
  $("banner-extra").classList.add("hidden");
  $("banner-toggle").classList.add("hidden");
  $("commits").classList.add("hidden");
  renderBannerAction();
  try {
    SRC.update = await invoke("check_source_updates");
    renderBanner();
  } catch (e) {
    setBanner("err", "banner.check_failed", { e: errText(e) });
  } finally {
    SRC.checking = false;
    renderBannerAction();
    if (held && document.activeElement === $("banner-texts") && !$(held).classList.contains("hidden")) $(held).focus();
    if (SRC.recheck) {
      SRC.recheck = false;
      checkUpdates();
    }
  }
}

function renderBanner() {
  const info = SRC.update;
  if (!info) return;
  if (!app.installed) {
    renderFreshBanner();
    return;
  }
  const commits = info.commits || [];
  const extras = info.extras_changed || [];
  const branch = srcInfo() ? srcInfo().branch : "main";
  const list = $("commits");
  list.replaceChildren();
  const extra = $("banner-extra");
  extra.classList.add("hidden");
  if (info.kind === "release") {
    if (info.newer_tag) {
      setBanner("new", "banner.new_release", { tag: info.newer_tag });
      if (info.note) {
        setI18n(extra, info.note);
        extra.classList.remove("hidden");
      }
    }
    else setBanner("ok", "banner.up_to_date");
  } else if (info.kind === "unknown") {
    setBanner("ok", info.note || "banner.up_to_date");
  } else if (commits.length === 0) {
    if (info.note) setBanner("new", info.note);
    else if (extras.length) setBanner("new", "banner.extras_changed", { branches: extras.join(", ") });
    else setBanner("ok", "banner.up_to_date");
  } else {
    if (commits.length === 1) setBanner("new", "banner.commits_one", { branch });
    else setBanner("new", "banner.commits_many", { n: commits.length, branch });
    if (extras.length) {
      setI18n(extra, "banner.extras_changed", { branches: extras.join(", ") });
      extra.classList.remove("hidden");
    }
    for (const line of commits) {
      const i = line.indexOf(" ");
      const li = document.createElement("li");
      const code = document.createElement("code");
      code.textContent = i > 0 ? line.slice(0, i) : line;
      const span = document.createElement("span");
      span.textContent = i > 0 ? line.slice(i + 1) : "";
      li.append(code, span);
      list.append(li);
    }
    setI18n($("banner-toggle"), "banner.details");
    $("banner-toggle").setAttribute("aria-expanded", "false");
    $("banner-toggle").classList.remove("hidden");
  }
}

// The last update check found a newer release, or new commits to build (also the menu's dot
// on Source, nav.js).
function updateAvailable() {
  const u = SRC.update;
  if (!app.installed || !u) return false;
  if (u.kind === "release") return !!u.newer_tag;
  if (u.kind === "branch") {
    return !!((u.commits || []).length || (u.extras_changed || []).length || u.note === "update.commits_unknown");
  }
  return false;
}

// What the banner offers: install the newer release, or build the new commits. While the
// install is interrupted the banner says so and points to the card instead.
function bannerAction() {
  const u = SRC.update;
  if (SRC.info && SRC.info.interrupted) return null;
  // before the first install the card's own button installs
  if (!app.installed) return null;
  // while a job runs its panel is the banner's content
  if (SRC.checking || SRC.job || !updateAvailable()) return null;
  return u.kind === "release" ? { kind: "install", tag: u.newer_tag } : { kind: "build" };
}

function renderBannerAction() {
  const btn = $("update-btn");
  const why = $("update-why");
  const interrupted = !!(SRC.info && SRC.info.interrupted);
  // "Zur Quelle": to the interrupted install's buttons, and to the first install (not needed
  // on the Source page itself)
  const goto = $("banner-goto");
  goto.classList.toggle("hidden", !interrupted && (app.installed || nav.page === "source"));
  // before the first install it is the way to the install: a main button, not a link
  const fresh = !app.installed && !interrupted;
  goto.classList.toggle("link", !fresh);
  goto.classList.toggle("btn", fresh);
  goto.classList.toggle("primary", fresh);
  if (interrupted && !SRC.checking) setBanner("err", "src.interrupted");
  renderNav();
  const a = bannerAction();
  btn.classList.toggle("hidden", !a);
  if (!a) {
    why.classList.add("hidden");
    return;
  }
  setI18n(btn, a.kind === "install" ? "src.install" : "src.build");
  const reason = jobBlock(a.kind);
  setBlocked(btn, why, reason);
  why.classList.toggle("hidden", !reason);
}

function bannerGo() {
  const btn = $("update-btn");
  const a = bannerAction();
  if (!a || isBlocked(btn)) return;
  startJob(a.kind, a.tag);
}

function toggleCommits() {
  const list = $("commits");
  const open = list.classList.toggle("hidden") === false;
  $("banner-toggle").setAttribute("aria-expanded", String(open));
  setI18n($("banner-toggle"), open ? "banner.hide" : "banner.details");
}

/* ---------- wiring ---------- */

function initSource() {
  const repo = $("src-repo");
  repo.addEventListener("input", () => {
    clearTimeout(SRC.repoTimer);
    SRC.repoTimer = setTimeout(saveRepoNow, REPO_DELAY);
  });
  repo.addEventListener("blur", () => {
    if (SRC.repoTimer) saveRepoNow();
  });
  repo.addEventListener("keydown", (e) => {
    if (e.key === "Enter") closeRepoEdit(true);
    else if (e.key === "Escape") {
      e.preventDefault();
      closeRepoEdit(false);
    }
  });
  $("src-repo-reset").addEventListener("click", () => {
    repo.value = DEFAULT_REPO;
    clearTimeout(SRC.repoTimer);
    SRC.repoTimer = 0;
    SRC.repoError = null;
    SRC.repoEditing = false;
    saveSource({ repo: DEFAULT_REPO }).then(() => $("src-repo-change").focus());
  });
  $("src-repo-switch").addEventListener("click", () => {
    const s = srcInfo();
    if (s) saveSource({ repo: otherOfficialRepo(s.repo) });
  });
  $("src-repo-change").addEventListener("click", askRepoChange);
  $("src-repo-done").addEventListener("click", () => closeRepoEdit(true));

  const modeSeg = $("src-mode");
  modeSeg.querySelectorAll("button").forEach((b) =>
    b.addEventListener("click", () => {
      const s = srcInfo();
      if (!s || s.mode === b.dataset.mode || isBlocked(b)) return;
      // a refused repo URL that is still typed goes along: it may be valid in the other mode
      const patch = { mode: b.dataset.mode };
      if (SRC.repoError) patch.repo = $("src-repo").value.trim();
      saveSource(patch);
    }),
  );
  segmentedKeys(modeSeg);
  segmentedKeys($("src-rel-list"));

  $("src-show-test").addEventListener("change", (e) => saveSource({ show_test: e.target.checked }));
  $("src-line").addEventListener("change", (e) => saveSource({ line: e.target.value || null }));
  $("src-rel-retry").addEventListener("click", () => loadReleases(true));
  $("src-install").addEventListener("click", (e) => {
    const r = selectedRelease();
    if (!isBlocked(e.currentTarget) && r) startJob("install", r.tag);
  });

  $("src-branch-sel").addEventListener("change", (e) => saveSource({ branch: e.target.value }));
  $("src-branch-retry").addEventListener("click", loadBranches);
  const extraRepo = $("src-extra-repo");
  extraRepo.addEventListener("input", () => {
    clearTimeout(XP.timer);
    XP.timer = setTimeout(() => resolveExtraRepo(), REPO_DELAY);
  });
  extraRepo.addEventListener("blur", () => {
    if (XP.timer) resolveExtraRepo();
  });
  extraRepo.addEventListener("keydown", (e) => {
    if (e.key === "Enter") resolveExtraRepo();
  });
  $("src-extra-load").addEventListener("click", () => resolveExtraRepo(true));
  $("src-extra-retry").addEventListener("click", () => {
    if (XP.repo) loadExtraBranches(XP.repo, true);
    else resolveExtraRepo(true);
  });
  const extraSearch = $("src-extra-search");
  extraSearch.addEventListener("input", renderExtraPicker);
  extraSearch.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" && XP.focus) {
      e.preventDefault();
      setPickFocus(XP.focus, true);
    } else if (e.key === "Enter") {
      // Enter checks the first free match, so names can be typed one after the other;
      // without a match it adds the typed name
      const q = extraSearch.value.trim().toLowerCase();
      if (!q) return;
      const hit = [...$("src-extra-picks").querySelectorAll("input")].find(
        (cb) => !cb.disabled && cb.dataset.branch.toLowerCase().includes(q),
      );
      if (hit) {
        XP.checked.add(hit.dataset.branch);
        extraSearch.value = "";
        renderExtraPicker();
      } else if (!$("src-extra-typed").classList.contains("hidden")) addTypedExtra();
    }
  });
  // the list is one Tab stop: arrows, Home and End move, Space checks, Enter adds the checked
  $("src-extra-picks").addEventListener("keydown", (e) => {
    const boxes = [...$("src-extra-picks").querySelectorAll("input")].filter((cb) => !cb.disabled);
    const i = boxes.indexOf(document.activeElement);
    if (i < 0) return;
    let next = null;
    if (e.key === "ArrowDown") next = boxes[Math.min(i + 1, boxes.length - 1)];
    else if (e.key === "ArrowUp") {
      if (i === 0) {
        e.preventDefault();
        extraSearch.focus();
        return;
      }
      next = boxes[i - 1];
    } else if (e.key === "Home") next = boxes[0];
    else if (e.key === "End") next = boxes[boxes.length - 1];
    else if (e.key === "Enter") {
      e.preventDefault();
      addCheckedExtras();
      return;
    }
    if (next) {
      e.preventDefault();
      setPickFocus(next.dataset.branch, true);
    }
  });
  $("src-extra-add").addEventListener("click", addCheckedExtras);
  $("src-xrepo-add").addEventListener("click", () => openExtraPicker(""));
  $("src-xpick-cancel").addEventListener("click", () => closeExtraPicker());
  $("src-xpick").addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !e.defaultPrevented) {
      e.preventDefault();
      e.stopPropagation();
      closeExtraPicker();
    }
  });
  $("src-confirm-ack").addEventListener("change", (e) => {
    $("src-confirm-ok").disabled = !e.target.checked;
  });
  $("src-extra-typed").addEventListener("click", addTypedExtra);
  $("src-dir-open").addEventListener("click", () => invoke("open_build_folder").catch((e) => toast(errText(e), true)));
  $("rebuild-now").addEventListener("click", (e) => {
    if (!isBlocked(e.currentTarget)) startJob("build");
  });
  $("src-dir-pick").addEventListener("click", pickBuildDir);
  $("src-dir-managed").addEventListener("click", () =>
    saveSource({ build_dir: null }).then(() => $("src-dir-pick").focus()),
  );
  $("src-dir-apply").addEventListener("click", async () => {
    const v = $("src-dir-input").value.trim();
    if (await saveSource({ build_dir: v || null })) showDirEdit(false);
  });
  $("src-dir-cancel").addEventListener("click", () => showDirEdit(false));
  $("src-dir-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") $("src-dir-apply").click();
    if (e.key === "Escape") showDirEdit(false);
  });
  $("src-prereq-recheck").addEventListener("click", () => loadSource(true));
  window.addEventListener("focus", recheckPrereqsOnFocus);
  $("src-build").addEventListener("click", (e) => {
    if (!isBlocked(e.currentTarget)) startJob("build");
  });

  $("src-restore").addEventListener("click", (e) => restorePrevious(e.currentTarget));
  $("src-int-restore").addEventListener("click", (e) => restorePrevious(e.currentTarget));
  $("src-int-discard").addEventListener("click", (e) => discardPrevious(e.currentTarget));
  $("src-int-open").addEventListener("click", () => invoke("open_install_folder").catch((e) => toast(errText(e), true)));

  $("src-confirm-ok").addEventListener("click", () => closeConfirmDialog(true));
  $("src-confirm-cancel").addEventListener("click", () => closeConfirmDialog(false));
  $("src-confirm").addEventListener("mousedown", (e) => {
    if (e.target === $("src-confirm")) closeConfirmDialog(false);
  });
  $("src-confirm").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeConfirmDialog(false);
    } else if (e.key === "Tab") {
      const f = [$("src-confirm-ack"), $("src-confirm-link"), $("src-confirm-cancel"), $("src-confirm-ok")].filter(
        (b) => !b.disabled && !(b.closest(".hidden") || b.classList.contains("hidden")),
      );
      const i = f.indexOf(document.activeElement);
      f[(i < 0 ? 0 : i + (e.shiftKey ? f.length - 1 : 1)) % f.length].focus();
      e.preventDefault();
    }
  });

  $("update-btn").addEventListener("click", bannerGo);
  $("banner-toggle").addEventListener("click", toggleCommits);
  $("banner-goto").addEventListener("click", () => {
    // the interrupted install's Restore, else the job button of the mode shown (Install in
    // Release, Build in Branch); showPage falls back to the page title for a hidden target
    const interrupted = !!(SRC.info && SRC.info.interrupted);
    const mode = srcInfo() ? srcInfo().mode : "release";
    showPage("source", { focus: interrupted ? $("src-int-restore") : mode === "branch" ? $("src-build") : $("src-install") });
  });
  $("job-cancel").addEventListener("click", cancelJob);
  $("log-close").addEventListener("click", () => {
    $("log-wrap").classList.add("hidden");
    // the panel is gone: back to the title of the page shown
    focusPage();
  });

  // job-line: { text, raw } (main.rs JobLine)
  tauri.event.listen("job-line", (e) => {
    const p = e.payload || {};
    appendLog(String(p.text ?? ""), !!p.raw);
  });
  tauri.event.listen("job-progress", (e) => jobProgress(e.payload));
  tauri.event.listen("job-cancellable", (e) => jobCancellable(e.payload));
  tauri.event.listen("job-done", (e) => jobDone(e.payload || {}));
}
