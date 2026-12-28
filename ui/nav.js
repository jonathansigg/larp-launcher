"use strict";

// The sidebar menu and its pages (index.html: <nav id="side-nav"> and the .page containers).
// One page is shown at a time; showPage is the only place that switches them, so every jump to
// a control on another page (banner, crash pill, focus targets) goes through it. The banner and
// the notes above the pages stay on every page.

const PAGES = ["start", "source", "mods", "settings", "controls", "backup", "system", "logs"];
// Pages that need an installed larp. The first install itself lives on Source (source.js), so
// Source is never one of them.
const NEEDS_INSTALL = new Set(["mods", "settings", "controls", "backup"]);

const nav = {
  page: "start",
};

const navButtons = () => [...$("side-nav").querySelectorAll(".nav-item")];
const pageBlocked = (id) => !app.installed && NEEDS_INSTALL.has(id);
// the narrow sidebar shows icons only (style.css, the same width)
const narrowMenu = window.matchMedia("(max-width: 759px)");

// Shows page `id` and marks its menu item. focus: true focuses the page title, an element
// focuses that element (and scrolls it into view; a hidden one gives the title); without it the
// page starts at the top. A focus that was on the page being hidden goes to the new title.
function showPage(id, opts = {}) {
  if (!PAGES.includes(id)) return;
  const changed = nav.page !== id;
  const active = document.activeElement;
  const lost = changed && (!active || active === document.body || !!active.closest(".page"));
  nav.page = id;
  for (const p of document.querySelectorAll(".page")) p.classList.toggle("hidden", p.dataset.page !== id);
  for (const b of navButtons()) {
    if (b.dataset.page === id) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  }
  // the banner's "Zur Quelle" depends on the page; it re-renders the menu too (renderNav)
  renderBannerAction();
  renderLmb(); // lmb.js loads its card when its page is first shown
  let f = opts.focus || (lost ? true : null);
  if (f && f !== true && !f.offsetParent) f = true;
  if (f && f !== true) {
    f.focus({ preventScroll: true });
    f.scrollIntoView({ block: "center" });
  } else {
    if (f) $(`page-${id}-title`).focus({ preventScroll: true });
    if (changed || f) window.scrollTo(0, 0);
  }
}

// The focus goes to the shown page's title (a control that was focused is gone).
function focusPage() {
  $(`page-${nav.page}-title`).focus({ preventScroll: true });
}

// Blocked items, tooltips and dots; a blocked page that is shown goes back to Start. Runs on
// every state poll (renderRunState), so it only writes what changed.
function renderNav() {
  for (const b of navButtons()) {
    const id = b.dataset.page;
    const blocked = pageBlocked(id);
    if (isBlocked(b) !== blocked) setBlocked(b, null, blocked ? ["nav.needs_install"] : null);
    // a tooltip only says what is not on screen: the reason of a blocked item, or the label of
    // an icon-only item (else it would repeat the item's name to screen readers)
    const label = b.querySelector(".nav-label").textContent;
    const title = blocked ? t("nav.needs_install") : narrowMenu.matches ? label : "";
    if (b.title !== title) b.title = title;
    if (blocked) b.setAttribute("aria-describedby", "nav-needs-install");
    else b.removeAttribute("aria-describedby");
    let dot = "";
    if (id === "source") dot = !app.installed ? (app.damaged ? "damaged.current" : "fresh.current") : updateAvailable() ? "nav.badge_update" : "";
    else if (id === "mods") dot = modsUpdateAvailable() ? "nav.badge_update" : "";
    else if (id === "logs") dot = perfTipsPending() ? "logs.badge_tips" : "";
    else if (id === "backup") dot = backupDue() ? "backup.badge_due" : "";
    else if (id === "start") dot = crashPending() && (nav.page !== "start" || !$("crash-link").classList.contains("hidden")) ? "crash.last" : "";
    b.querySelector(".nav-dot").classList.toggle("hidden", !dot);
    b.querySelector(".nav-dot").classList.toggle("err", id === "start");
    const text = b.querySelector(".nav-dot-text");
    if (dot && text.dataset.i18n !== dot) setI18n(text, dot);
    else if (!dot && text.textContent) setRaw(text, "");
  }
  if (pageBlocked(nav.page)) showPage("start");
}

function initNav() {
  const menu = $("side-nav");
  for (const b of navButtons()) {
    b.addEventListener("click", () => {
      if (isBlocked(b)) return;
      showPage(b.dataset.page);
    });
  }
  // Up / Down (and Home / End) move between the items; Enter or Space opens one
  menu.addEventListener("keydown", (e) => {
    const btns = navButtons();
    const i = btns.indexOf(document.activeElement);
    if (i < 0) return;
    const n = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: btns.length - 1 }[e.key];
    if (n === undefined) return;
    e.preventDefault();
    btns[(n + btns.length) % btns.length].focus();
  });
  narrowMenu.addEventListener("change", renderNav);
  // "Zum Inhalt springen": past the menu to the shown page's title
  $("skip-link").addEventListener("click", (e) => {
    e.preventDefault();
    focusPage();
    window.scrollTo(0, 0);
  });
  showPage("start");
}
