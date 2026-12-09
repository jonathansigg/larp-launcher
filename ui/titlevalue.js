"use strict";

// The title's own value of a settings.ini field of the game's (larp reports them in play.log on
// each run; load_settings passes the last run's as title_values). A field left at "default"
// shows that value: as its choice when it is one of the field's choice words, else in the
// default choice's text ("Spiel: 4 (nicht in der Liste)"); either way a "Spiel" pill beside the
// control marks it as the game's value.
// Pure helpers, also run by a Rust test under node (src/i18n.rs title_value_logic).

// larp's quality scale in its order (low = 0 … ultra = 3): a number above it is "above ultra".
const QUALITY_SCALE = ["low", "medium", "high", "ultra"];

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

// The title value for the default choice's text (or a free-text field's pill), or null: known,
// but not one of the choices.
function titleInDefault(choices, titleValue) {
  if (titleValue == null) return null;
  const v = String(titleValue).trim();
  if (v === "" || v.toLowerCase() === "default") return null;
  return titleChoice(choices, titleValue) === null ? v : null;
}

// The highest choice (as the field lists it) a title value lies above, or null: only for a field
// whose choices are exactly larp's quality scale and a whole number past its last step
// ("4" -> "ultra").
function aboveChoice(choices, titleValue) {
  if (titleValue == null || !Array.isArray(choices)) return null;
  const words = choices.filter((c) => c !== "default");
  const scale = words.length === QUALITY_SCALE.length && words.every((w, i) => String(w).toLowerCase() === QUALITY_SCALE[i]);
  const v = String(titleValue).trim();
  if (!scale || !/^\d+$/.test(v) || Number(v) < words.length) return null;
  return words[words.length - 1];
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

// Whether the control shows the game's own value (the "Spiel" pill beside it): the field is at
// default and larp reported a value for it (a choice or not).
function showsGameValue(pending, choices, titleValue) {
  return pending === "default" && (titleChoice(choices, titleValue) !== null || titleInDefault(choices, titleValue) !== null);
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { QUALITY_SCALE, titleChoice, titleInDefault, aboveChoice, offeredChoices, selectValue, pendingValue, showsGameValue };
}
