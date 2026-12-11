"use strict";

// "Mit KI um Hilfe fragen" after a failed action: a job that ended with an error (the button in
// the job panel's head), an error toast of a user's action (the button in the toast, app.js
// toast's `help`), a failed own-mod lookup (beside its status line) and an uninstall that did not
// finish (in its dialog). The button opens a dialog with the prompt the backend builds
// (main.rs ai_help_prompt: English, user and PC name redacted), editable, [Prompt kopieren], a
// chat site and [Öffnen] as in the crash help (crash.js: same site choice). Nothing is sent.

const AIH = {
  status: null, // the running or last job's openLog status: [key, params]
  action: "", // the job's action in English
  failed: null, // { action, error } of the last job that failed, while its panel shows it
  lastFocus: null,
  gen: 0, // the dialog's request, so a late answer does not fill a newer one
  job: false, // the dialog is a failed job's help (its log is in the console)
};

// The log lines the prompt takes (the backend keeps the newest 40).
const AIH_LOG_LINES = 40;

// What a job did, in English (the prompt is English), from openLog's status.
function aiJobAction(status) {
  const [key, p = {}] = status || [];
  switch (key) {
    case "job.install":
      return `install the larp release ${p.tag}`;
    case "job.build":
      return `build larp from the git branch ${p.branch}`;
    case "job.first_branch":
      return `first install of larp, built from the git branch ${p.branch}`;
    case "job.mod_install":
      return `install the mod ${p.name} ${p.tag}`;
    case "job.mod_delete":
      return `delete the mod ${p.name}`;
    default:
      return key ? String(I18N.en[key] || key) : "an action in the larp Launcher";
  }
}

// What a backend command with `args` did, in English; `tag` from the job's status if known.
function aiCmdAction(cmd, args = {}, tag = "") {
  const v = tag ? ` ${tag}` : "";
  switch (cmd) {
    case "start_custom_mod_install":
      return (
        `install the own mod ${args.repo}${v}` +
        (args.asset ? `, release asset ${args.asset}` : "") +
        (args.repair ? " (repairing changed files)" : "")
      );
    case "start_custom_mod_delete":
      return args.forget ? `remove the own mod ${args.repo} from the list and delete its files` : `delete the files of the own mod ${args.repo}`;
    case "start_vise_install":
      return `install the VISE plugin loader${v}`;
    case "start_vise_delete":
      return "delete the VISE plugin loader";
    case "set_vise_enabled":
      return args.on ? "switch the VISE plugin loader on" : "switch the VISE plugin loader off";
    case "restore_previous":
      return "restore the previous larp version from the backup";
    case "discard_previous":
      return "discard the backup of the previous larp version";
    case "check_mod_updates":
      return "check all mods for updates";
    case "custom_mod_lookup":
      return `look up the newest release of the Git project "${args.input}" to add it as an own mod`;
    case "backup_export":
      return "export a backup of the larp settings and saves to a zip file";
    case "backup_preview":
      return "read a backup zip of the larp settings and saves to import it";
    case "backup_import":
      return "import a backup zip of the larp settings and saves (the current files were backed up first)";
    case "gdrive_sign_in":
      return "sign in with a Google account (OAuth in the browser, loopback redirect) to back up to Google Drive";
    case "gdrive_sign_out":
      return "sign out of Google Drive (revoke the token, delete it from the Windows Credential Manager)";
    case "gdrive_backup_now":
      return "back up the larp settings and saves as a zip and upload it to Google Drive";
    case "gdrive_list":
      return "list the launcher's backups in Google Drive";
    case "gdrive_download":
      return "download a backup zip from Google Drive to import it";
    case "gdrive_delete":
      return "move one of the launcher's backups in Google Drive to the Drive trash";
    case "start_uninstall":
      return "uninstall larp and the launcher (delete the chosen folders)";
    default:
      return cmd;
  }
}

/* ---------- the job panel (source.js) ---------- */

// openLog: a new job starts.
function aiHelpJobStart(status) {
  AIH.status = status;
  AIH.action = aiJobAction(status);
  AIH.failed = null;
  $("log-ai").classList.add("hidden");
  aiaSync();
}

// startExtraJob (mods.js): the command says more than the panel's title.
function aiHelpJobDetail(cmd, args) {
  const tag = AIH.status && AIH.status[1] ? AIH.status[1].tag || "" : "";
  const a = aiCmdAction(cmd, args, tag);
  if (a !== cmd) AIH.action = a;
}

// jobEnded: a failed job (not a cancelled one) offers the button.
function aiHelpJobEnded(failed, error) {
  AIH.failed = failed ? { action: AIH.action || aiJobAction(null), error } : null;
  $("log-ai").classList.toggle("hidden", !failed);
  aiaSync(); // "Mit <Claude Code> analysieren" beside it (aiagents.js)
}

function lines(el) {
  // an AI answer in the console (aiagents.js) is no log line
  return [...el.children].filter((c) => !c.classList.contains("ai-block")).map((c) => c.textContent).slice(-AIH_LOG_LINES);
}

/* ---------- toasts (app.js) ---------- */

// The button in an error toast; `help`: the action in English (aiCmdAction or the job's).
function aiHelpToastButton(el, text, help) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "btn small-btn toast-ai";
  setI18n(b, "aihelp.button");
  b.addEventListener("click", () => {
    el.classList.remove("show");
    // a failed job's toast: its log too
    const log = AIH.failed && help === AIH.failed.action ? lines($("log")) : [];
    openAiHelp({ action: help, error: text, log });
  });
  el.append(" ", b);
}

/* ---------- the dialog ---------- */

async function openAiHelp({ action, error, log = [] }) {
  const modal = $("aihelp-modal");
  if (modal.classList.contains("hidden")) AIH.lastFocus = document.activeElement;
  const gen = ++AIH.gen;
  // a failed job's help: a local AI assistant's answer goes into its console (aiagents.js)
  AIH.job = log.length > 0 && !!AIH.failed && action === AIH.failed.action;
  $("aihelp-ai-out").replaceChildren();
  $("aihelp-ai-out").classList.add("hidden");
  const box = $("aihelp-prompt");
  box.value = "";
  setI18n($("aihelp-status"), "aihelp.loading");
  $("aihelp-status").classList.remove("hidden", "err");
  setBlocked($("aihelp-copy"), null, ["aihelp.loading"]);
  $("aihelp-site").value = storedSite();
  modal.classList.remove("hidden");
  $("aihelp-close").focus();
  try {
    const prompt = await invoke("ai_help_prompt", { action: String(action || ""), error: String(error || ""), log });
    if (gen !== AIH.gen) return;
    box.value = prompt;
    $("aihelp-status").classList.add("hidden");
    setBlocked($("aihelp-copy"), null, null);
    $("aihelp-copy").focus();
  } catch (e) {
    if (gen !== AIH.gen) return;
    $("aihelp-status").classList.add("err");
    setI18n($("aihelp-status"), "aihelp.failed", { e: errText(e) });
  }
}

function closeAiHelp() {
  const modal = $("aihelp-modal");
  if (modal.classList.contains("hidden")) return;
  AIH.gen++;
  modal.classList.add("hidden");
  // the toast's button is gone with its toast: back to the page's title
  const last = AIH.lastFocus;
  if (last && document.body.contains(last) && !last.closest("#toast")) last.focus();
  else focusPage();
}

function initAiHelp() {
  $("log-ai").addEventListener("click", () => {
    if (AIH.failed) openAiHelp({ ...AIH.failed, log: lines($("log")) });
  });
  $("mods-add-ai").addEventListener("click", () =>
    openAiHelp({
      action: aiCmdAction("custom_mod_lookup", { input: $("mods-add-input").value.trim() }),
      error: $("mods-add-status").textContent,
    }),
  );
  $("uninst-ai").addEventListener("click", () => {
    const fails = [...$("uninst-fail-list").children].map((li) => li.textContent);
    const error = [$("uninst-status").textContent, ...fails].filter(Boolean).join("\n");
    openAiHelp({ action: aiCmdAction("start_uninstall"), error, log: lines($("uninst-log")) });
  });
  $("aihelp-copy").addEventListener("click", () => {
    if (!isBlocked($("aihelp-copy"))) copyPrompt($("aihelp-prompt"));
  });
  const site = $("aihelp-site");
  site.addEventListener("change", () => {
    try {
      localStorage.setItem(SITE_KEY, site.value);
    } catch {
      // not remembered, no harm
    }
    $("crash-site").value = site.value;
  });
  $("aihelp-open").addEventListener("click", () =>
    invoke("open_chat", { site: site.value }).catch((e) => toast(errText(e), true)),
  );
  $("aihelp-close").addEventListener("click", closeAiHelp);
  $("aihelp-x").addEventListener("click", closeAiHelp);
  const modal = $("aihelp-modal");
  modal.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeAiHelp();
    } else if (e.key === "Tab") {
      // keep the focus inside the dialog
      const f = [...modal.querySelectorAll("button, select, textarea")].filter((el) => !el.disabled && el.offsetParent !== null);
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1;
      f[n].focus();
      e.preventDefault();
    }
  });
}
