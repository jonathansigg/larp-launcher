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

// The marketing names of ratios that are not exactly what they are called: ultrawide 21:9 is
// 64:27, 43:18, 12:5 or 7:3 on the real panels, 16:10 is 8:5.
const ASPECT_NAMES = { "64:27": "21:9", "43:18": "21:9", "12:5": "21:9", "7:3": "21:9", "8:5": "16:10", "16:5": "32:10" };

// "16:9" for 1920x1080: the ratio reduced by the greatest common divisor, under its common name;
// near 16:9 (1366x768) it is 16:9; else the reduced ratio when both parts are at most 50, else
// "2.35:1" (two decimals). "" for a size that is not positive.
function aspectLabel(w, h) {
  if (!(w > 0 && h > 0)) return "";
  const gcd = (a, b) => (b ? gcd(b, a % b) : a);
  const g = gcd(w, h);
  const key = `${w / g}:${h / g}`;
  if (Object.prototype.hasOwnProperty.call(ASPECT_NAMES, key)) return ASPECT_NAMES[key];
  if (Math.abs(w / h - 16 / 9) < 0.01) return "16:9";
  return w / g <= 50 && h / g <= 50 ? key : `${(w / h).toFixed(2)}:1`;
}

// Whether the picture fills a screen of width x height with the output sizes `choices`,
// `picked` being the pending one. null when it does (a 16:9 screen, a size of exactly the
// screen's, or one of its shape picked) or nothing is known; else { screen, near }: near is a
// size of nearly the same shape, which fills the screen too, or null when there is none and
// the picture gets black bars. larp stretches a picture whose shape differs by under 1 %
// from its window's over the whole window (planes.rs aspect_viewport).
function screenFit(width, height, choices, picked) {
  if (!(width > 0 && height > 0)) return null;
  const same = (w, h) => Math.abs(width / height - w / h) / (w / h) < 0.01;
  const sizes = choices.map(parseResolution).filter(Boolean);
  const p = parseResolution(picked);
  if (!sizes.length || same(16, 9) || (p && same(...p))) return null;
  if (sizes.some(([w, h]) => w === width && h === height)) return null;
  // the largest that is not larger than the screen, else the smallest
  const alike = sizes.filter((s) => same(...s)).sort((a, b) => b[0] - a[0]);
  const near = alike.find(([w, h]) => w <= width && h <= height) || alike[alike.length - 1];
  return { screen: `${width}x${height}`, near: near ? near.join("x") : null };
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { UPSCALER_SCALE, OWN_UPSCALER_SCALE, renderSize, parseResolution, aspectLabel, screenFit };
}
