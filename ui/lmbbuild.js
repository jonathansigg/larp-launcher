"use strict";

// Release or a branch built on this PC, for the larp-more-better card (src/lmb_build.rs):
// lmb_info `source` and `built`, lmb_set_source, start_lmb_build. The branch list, the job panel
// and Windows' prerequisites are source.js's; Linux has its own (lmb_info `linux.build`).
// lmb.js calls renderLmbBuild() with every render of its card.

const LMBB = {
  branches: null,
  branchesFor: "", // the repository they were asked for
  branchesError: "",
  repoError: "", // why the typed address was refused; the text stays in the field
  shown: "", // what the dropdown and the prerequisites were made from: the focus in them stays
};
const LMB_REPO = "https://github.com/larp-more-better/larp-more-better";

const lmbBranchMode = () => !!LMB.info && LMB.info.source.mode === "branch";

// What a build needs and this PC does not have: names, or null while that is not known.
function lmbMissing() {
  if (LMB.info.linux) return LMB.info.linux.build.needs.filter((n) => !n.ok).map((n) => n.name);
  return SRC.info ? missingPrereqs() : null;
}

// The prerequisites on Linux: a row each, then the command that installs what is missing.
function lmbNeeds({ needs, command }) {
  const rows = needs.map(({ name, ok }) => {
    const li = document.createElement("li");
    li.className = ok ? "ok" : "missing";
    const mark = document.createElement("span");
    mark.className = "mark";
    mark.setAttribute("aria-hidden", "true");
    mark.textContent = ok ? "✓" : "✗";
    const label = document.createElement("span");
    label.className = "src-prereq-name";
    label.textContent = name;
    const state = document.createElement("span");
    state.className = "muted small";
    setI18n(state, ok ? "src.prereq_ok" : "src.prereq_missing");
    li.append(mark, label, state);
    return li;
  });
  if (needs.every((n) => n.ok)) return rows;
  const li = document.createElement("li");
  const fix = document.createElement("div");
  fix.className = "src-prereq-fix";
  const how = document.createElement("div");
  how.className = "muted small";
  setI18n(how, "lmb.build_get");
  fix.append(how);
  if (command) {
    const box = document.createElement("div");
    box.className = "src-prereq-cmd";
    const code = document.createElement("code");
    code.textContent = command;
    const copy = prereqButton("btn ghost small-btn", "src.prereq_copy", "linux:copy", () => copyPrereqCommand(copy, code));
    box.append(code, copy);
    fix.append(box);
  }
  li.append(fix);
  return [...rows, li];
}

function renderLmbBuild(blocked) {
  const s = LMB.info.source;
  const linux = LMB.info.linux;
  $("lmb-source").classList.remove("hidden");
  $("lmb-build").classList.toggle("hidden", !lmbBranchMode());
  for (const b of $("lmb-mode").querySelectorAll("button")) {
    setRadio(b, b.dataset.mode === s.mode);
    b.disabled = blocked;
  }
  setI18n($("lmb-mode-help"), s.mode === "branch" ? "src.mode_branch_help" : "src.mode_release_help");
  $("lmb-branch").classList.toggle("hidden", s.mode !== "branch");
  $("lmb-release").classList.toggle("hidden", s.mode === "branch");
  if (s.mode !== "branch") return;

  const repo = $("lmb-repo");
  if (document.activeElement !== repo && !LMBB.repoError) repo.value = s.repo;
  repo.disabled = blocked;
  repo.classList.toggle("bad", !!LMBB.repoError);
  $("lmb-repo-reset").classList.toggle("hidden", sameRepo(s.repo, LMB_REPO) && !LMBB.repoError);
  $("lmb-repo-reset").disabled = blocked;
  const status = $("lmb-branch-status");
  const error = LMBB.repoError || LMBB.branchesError;
  if (LMBB.repoError) setRaw(status, LMBB.repoError);
  else if (error) setI18n(status, "src.branches_failed", { e: error });
  else if (!LMBB.branches) setI18n(status, "src.branches_loading");
  status.classList.toggle("error", !!error);
  $("lmb-branch-row").classList.toggle("hidden", !error && !!LMBB.branches);
  $("lmb-branch-retry").classList.toggle("hidden", !LMBB.branchesError || !!LMBB.repoError);

  setI18n($("lmb-build-note"), linux ? "lmb.build_note_linux" : "lmb.build_note");
  const prereqs = linux ? linux.build : SRC.info ? SRC.info.prereqs : null;
  const sel = $("lmb-branch-sel");
  const shown = JSON.stringify([s.branch, LMBB.branches, prereqs, document.documentElement.lang]);
  if (shown !== LMBB.shown) {
    LMBB.shown = shown;
    const all = LMBB.branches || [];
    const names = all.includes(s.branch) ? all : [s.branch, ...all];
    sel.replaceChildren(...names.map((n) => rawOption(n, n)));
    const rows = !prereqs ? [] : linux ? lmbNeeds(prereqs) : PREREQS.map((row) => prereqRow(row, prereqs));
    $("lmb-prereqs").replaceChildren(...rows);
  }
  sel.value = s.branch;
  sel.disabled = blocked;
  const missing = lmbMissing() || [];
  const why = LMB.dirError || LMBB.repoError ? [] : runBlock() || (missing.length ? ["src.reason_prereqs", { list: missing.join(", ") }] : null);
  $("lmb-build").disabled = !!why || !lmbMissing();
  if (why && why.length) setI18n($("lmb-build-why"), why[0], why[1]);
  else setRaw($("lmb-build-why"), "");
  if (LMBB.branchesFor !== s.repo) lmbLoadBranches(false);
}

async function lmbLoadBranches(fresh) {
  const repo = LMB.info.source.repo;
  Object.assign(LMBB, { branches: null, branchesFor: repo, branchesError: "" });
  renderLmb();
  try {
    const list = await fetchBranches(repo, fresh);
    if (LMBB.branchesFor === repo) LMBB.branches = list;
  } catch (e) {
    if (LMBB.branchesFor === repo) LMBB.branchesError = errText(e);
  }
  renderLmb();
}

// Stores the given fields of the source; a refused address is shown under its field.
async function lmbSaveSource(patch) {
  try {
    await invoke("lmb_set_source", patch);
    LMBB.repoError = "";
  } catch (e) {
    if ("repo" in patch) LMBB.repoError = errText(e);
    else toast(errText(e), true);
    LMBB.shown = ""; // the dropdown goes back to the stored branch
    return renderLmb();
  }
  await loadLmb(false);
}

async function lmbRecheck() {
  if (LMB.info.linux) return loadLmb(false);
  await loadSource(true);
  renderLmb();
}

async function lmbBuild() {
  // an address or folder just typed is stored first
  await LMB.setting;
  await LMBB.saving;
  if (LMB.dirError || LMBB.repoError || !lmbBranchMode()) return;
  if (runBlock()) return toast(t(runBlock()[0]), true);
  startExtraJob("start_lmb_build", { dir: $("lmb-dir").value }, ["job.build", { branch: LMB.info.source.branch }]);
}

document.addEventListener("DOMContentLoaded", () => {
  $("lmb-mode").querySelectorAll("button").forEach((b) => {
    b.addEventListener("click", () => {
      if (LMB.info.source.mode === b.dataset.mode) return;
      LMBB.repoError = "";
      lmbSaveSource({ mode: b.dataset.mode });
    });
  });
  segmentedKeys($("lmb-mode"));
  const setRepo = (repo) => {
    LMBB.saving = lmbSaveSource({ repo });
  };
  $("lmb-repo").addEventListener("change", () => setRepo($("lmb-repo").value));
  $("lmb-repo-reset").addEventListener("click", () => setRepo(""));
  $("lmb-branch-sel").addEventListener("change", () => {
    LMBB.saving = lmbSaveSource({ branch: $("lmb-branch-sel").value });
  });
  $("lmb-branch-retry").addEventListener("click", () => lmbLoadBranches(true));
  $("lmb-prereq-recheck").addEventListener("click", lmbRecheck);
  $("lmb-build").addEventListener("click", lmbBuild);
  // back from an installer's window
  window.addEventListener("focus", () => {
    if (engine() !== "lmb" || nav.page !== "source" || !lmbBranchMode() || !(lmbMissing() || []).length) return;
    if (Date.now() - SRC.prereqFocusAt < PREREQ_FOCUS_GAP) return;
    SRC.prereqFocusAt = Date.now();
    lmbRecheck();
  });
});
