"use strict";

// The language picker at the bottom of the sidebar: a button (flag and native name; the narrow
// sidebar shows the flag only) and a menu (flag + native name) that opens upward. Esc closes the
// menu, arrow keys / Home / End move through it, Enter or Space picks. Needs flags.js and
// i18n.js; calls onPick(code) with the chosen code.

const langPicker = {
  onPick: null,
};

function langItems() {
  return [...$("lang-menu").querySelectorAll("[role=menuitemradio]")];
}

function renderLangButton() {
  $("lang-flag").innerHTML = flagSvg(currentLang);
  $("lang-code").textContent = langShort(currentLang);
  $("lang-name").textContent = (LANGS.find(([c]) => c === currentLang) || ["", ""])[1];
  for (const li of langItems()) li.setAttribute("aria-checked", String(li.dataset.lang === currentLang));
}

function openLangMenu(focusCurrent = true) {
  const menu = $("lang-menu");
  menu.classList.remove("hidden");
  $("lang-btn").setAttribute("aria-expanded", "true");
  if (focusCurrent) {
    const items = langItems();
    (items.find((li) => li.dataset.lang === currentLang) || items[0]).focus();
  }
}

function closeLangMenu(refocus = true) {
  if ($("lang-menu").classList.contains("hidden")) return;
  $("lang-menu").classList.add("hidden");
  $("lang-btn").setAttribute("aria-expanded", "false");
  if (refocus) $("lang-btn").focus();
}

function pickLangItem(li) {
  closeLangMenu();
  if (li.dataset.lang !== currentLang && langPicker.onPick) langPicker.onPick(li.dataset.lang);
}

function initLangPicker(onPick) {
  langPicker.onPick = onPick;
  const menu = $("lang-menu");
  menu.replaceChildren();
  for (const [code, name] of LANGS) {
    const li = document.createElement("li");
    li.setAttribute("role", "menuitemradio");
    li.tabIndex = -1;
    li.dataset.lang = code;
    li.lang = code;
    const flag = document.createElement("span");
    flag.className = "flag";
    flag.innerHTML = flagSvg(code);
    const label = document.createElement("span");
    label.className = "lang-name";
    label.textContent = name;
    const tick = document.createElement("span");
    tick.className = "tick";
    tick.textContent = "✓";
    li.append(flag, label, tick);
    li.addEventListener("click", () => pickLangItem(li));
    menu.append(li);
  }
  const btn = $("lang-btn");
  btn.addEventListener("click", () => {
    if (menu.classList.contains("hidden")) openLangMenu();
    else closeLangMenu();
  });
  btn.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      openLangMenu();
    }
  });
  menu.addEventListener("keydown", (e) => {
    const items = langItems();
    const i = items.indexOf(document.activeElement);
    const go = (n) => items[(n + items.length) % items.length].focus();
    if (e.key === "ArrowDown") go(i + 1);
    else if (e.key === "ArrowUp") go(i - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(items.length - 1);
    else if (e.key === "Enter" || e.key === " ") {
      if (i >= 0) pickLangItem(items[i]);
    } else if (e.key === "Escape") closeLangMenu();
    else if (e.key === "Tab") closeLangMenu(false);
    else return;
    e.preventDefault();
  });
  document.addEventListener("mousedown", (e) => {
    if (!$("lang-picker").contains(e.target)) closeLangMenu(false);
  });
  renderLangButton();
}
