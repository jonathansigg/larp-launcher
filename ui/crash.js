"use strict";

// The crash panel, shown instead of an error toast when larp ends with a non-zero exit code:
// the known cause in plain words, the AI prompt (read-only, so the user sees what is shared),
// [Prompt kopieren], a chat site and [Öffnen]. After it is closed, "Letzter Absturz" in the
// Start page's head (and a dot on Start in the menu, nav.js) brings it back until the next clean run (larp was seen running and then ended
// without a crash). The report is kept here: the backend drops it at the next start.

const SITE_KEY = "larp.chatSite";
const SITES = ["claude", "chatgpt", "gemini"];

const crash = {
  report: null, // crash_report() of the last failed run, or null
  message: "", // the play-failed text
  runSeen: false, // larp was seen running since that crash
  lmb: false, // it was larp-more-better, of which the backend has no report
};

function storedSite() {
  try {
    const s = localStorage.getItem(SITE_KEY);
    return SITES.includes(s) ? s : "claude";
  } catch {
    return "claude";
  }
}

// A crash is kept (the panel or the pill can show it).
const crashPending = () => Boolean(crash.report || crash.message);

function renderCrash() {
  const r = crash.report;
  const has = crashPending();
  $("crash-link").classList.toggle("hidden", !has || !$("crash-panel").classList.contains("hidden"));
  renderNav();
  if (!has) return;
  const sub = $("crash-sub");
  if (r && r.exit_code != null) setI18n(sub, "crash.code", { code: r.exit_code });
  else setRaw(sub, "");
  const cause = r && r.cause;
  $("crash-cause").classList.toggle("hidden", !cause);
  if (cause) {
    $("crash-cause-title").textContent = cause.title;
    $("crash-cause-fix").textContent = cause.fix;
    $("crash-cmd").textContent = cause.command || "";
    $("crash-cmd-row").classList.toggle("hidden", !cause.command);
  }
  // larp's own message (stderr tail) when there is no known cause to explain it
  const msg = $("crash-msg");
  msg.classList.toggle("hidden", Boolean(cause) || !crash.message);
  msg.textContent = crash.message;
  $("crash-help").classList.toggle("hidden", !r);
  $("crash-prompt").value = r ? r.prompt : "";
}

function showCrashPanel() {
  $("crash-panel").classList.remove("hidden");
  renderCrash();
  $("crash-panel").scrollIntoView({ behavior: "smooth", block: "nearest" });
}

function hideCrashPanel() {
  $("crash-panel").classList.add("hidden");
  renderCrash();
}

// play-failed: fetch the report and show the panel.
async function crashFailed(msg) {
  crash.message = String(msg || t("play.failed"));
  crash.runSeen = false;
  crash.lmb = false;
  try {
    crash.report = await invoke("crash_report");
  } catch (e) {
    console.error(e);
    crash.report = null;
  }
  showCrashPanel();
}

// lmb-failed: larp-more-better ended with an error soon after its start (Linux).
function lmbFailed(msg) {
  Object.assign(crash, { report: null, message: String(msg), runSeen: false, lmb: true });
  showCrashPanel();
  toast(crash.message, true); // on every page
}

// Its next start puts that crash away.
function lmbCrashOver() {
  if (!crash.lmb) return;
  Object.assign(crash, { message: "", lmb: false });
  hideCrashPanel();
}

// Called on every state poll: a run seen running that ends without a new crash clears it.
function crashRunState(running, ended) {
  if (crash.lmb || (!crash.report && !crash.message)) return;
  if (running) crash.runSeen = true;
  if (ended && crash.runSeen) {
    // play-failed may still be on its way: ask the backend, which forgets older crashes at
    // a start and keeps this run's crash
    setTimeout(async () => {
      if (!crash.runSeen) return; // a new crash arrived meanwhile
      try {
        const r = await invoke("crash_report");
        if (r) return;
      } catch (e) {
        console.error(e);
        return;
      }
      if (!crash.runSeen) return;
      crash.report = null;
      crash.message = "";
      crash.runSeen = false;
      hideCrashPanel();
    }, 2500);
  }
}

// Copies the prompt in `box` (also the AI help dialog's, aihelp.js).
async function copyPrompt(box = $("crash-prompt")) {
  try {
    await navigator.clipboard.writeText(box.value);
    toast(t("crash.copied"));
  } catch {
    box.focus();
    box.select();
    toast(t("crash.copy_manual"));
  }
}

// Copies the fix's command; without a clipboard it is marked for Ctrl+C.
async function copyCommand() {
  const code = $("crash-cmd");
  try {
    await navigator.clipboard.writeText(code.textContent);
    toast(t("crash.cmd_copied"));
  } catch {
    getSelection().selectAllChildren(code);
    toast(t("crash.copy_manual"));
  }
}

function initCrash() {
  const site = $("crash-site");
  site.value = storedSite();
  site.addEventListener("change", () => {
    try {
      localStorage.setItem(SITE_KEY, site.value);
    } catch {
      // not remembered, no harm
    }
  });
  $("crash-open").addEventListener("click", () =>
    invoke("open_chat", { site: site.value }).catch((e) => toast(errText(e), true)),
  );
  $("crash-copy").addEventListener("click", () => copyPrompt());
  $("crash-cmd-copy").addEventListener("click", copyCommand);
  $("crash-close").addEventListener("click", hideCrashPanel);
  // its sibling for failed launcher actions shares the chat choice
  initAiHelp();
  // the pill is on Start; the panel opens there
  $("crash-link").addEventListener("click", () => {
    showPage("start");
    showCrashPanel();
  });
}
