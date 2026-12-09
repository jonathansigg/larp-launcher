"use strict";

// The title's own value of a settings.ini field of the game's (larp reports them in play.log on
// each run; load_settings passes the last run's as title_values). A field left at "default"
// shows that value: as its choice marked GAME_MARK when it is one of the field's choice words,
// else in the default choice's text ("Standard (16)").
// Pure helpers, also run by a Rust test under node (src/i18n.rs title_value_logic).

// The mark of the choice that is the game's own value (in the option text and the badge).
const GAME_MARK = "◆";

// The choice word (as the field lists it) that stands for the field's "default", or null: the
// title value when it is one of the field's choices other than "default", and the field has a
// "default" choice at all.
function titleChoice(choices, titleValue) {
  if (titleValue == null || !Array.isArray(choices) || !choices.includes("default")) return null;
  const v = String(titleValue).trim().toLowerCase();
  if (!v || v === "default") return null;
  const hit = choices.find((c) => c !== "default" && String(c).toLowerCase() === v);
  return hit === undefined ? null : hit;
}

// The title value for the default choice's text, or null: known, but not one of the choices.
function titleInDefault(choices, titleValue) {
  if (titleValue == null || String(titleValue).trim() === "") return null;
  return titleChoice(choices, titleValue) === null ? String(titleValue).trim() : null;
}

// The choices a select offers: with a title choice, it stands for "default", which goes.
function offeredChoices(choices, tc) {
  return tc === null ? choices.slice() : choices.filter((c) => c !== "default");
}

// The select's value for a pending value.
function selectValue(pending, tc) {
  return pending === "default" && tc !== null ? tc : pending;
}

// The pending value for the selected option: the title choice keeps the field at "default"
// (nothing is written to settings.ini).
function pendingValue(selected, tc) {
  return tc !== null && selected === tc ? "default" : selected;
}

// Whether the select shows the game's own value (the badge beside it): the field is at default
// and its title value is one of the choices.
function showsGameValue(pending, tc) {
  return tc !== null && pending === "default";
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { GAME_MARK, titleChoice, titleInDefault, offeredChoices, selectValue, pendingValue, showsGameValue };
}
