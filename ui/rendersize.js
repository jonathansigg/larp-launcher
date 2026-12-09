"use strict";

// The internal render size of larp's upscaler modes (settings.ini upscaler_mode): each side of
// the output times the mode's scale, to the nearest multiple of 16 pixels (larp's settings.rs).
// Pure helpers, also run by a Rust test under node (src/i18n.rs render_size_matches_larp).

// scale per side of each upscaler_mode word
const UPSCALER_SCALE = {
  native: 1,
  "ultra quality": 0.77,
  quality: 2 / 3,
  balanced: 0.58,
  performance: 0.5,
  "ultra performance": 1 / 3,
};

// The title's own upscaler (upscaler = off) renders at two thirds of the output.
const OWN_UPSCALER_SCALE = 2 / 3;

// [width, height] of the render size for an output of output_w x output_h.
function renderSize(outputW, outputH, scale) {
  const side = (n) => Math.round((n * scale) / 16) * 16;
  return [side(outputW), side(outputH)];
}

// "5120x1440" as [5120, 1440]; null for anything else (default, unknown words).
function parseResolution(value) {
  const m = /^(\d{3,5})x(\d{3,5})$/.exec(String(value));
  return m ? [Number(m[1]), Number(m[2])] : null;
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { UPSCALER_SCALE, OWN_UPSCALER_SCALE, renderSize, parseResolution };
}
