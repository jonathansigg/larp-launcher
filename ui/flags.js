"use strict";

// Small inline flags for the language picker (Windows draws no emoji flags). Simplified but
// recognizable; every flag fills a 3:2 box (slice crops the wider Union Jack).
const FLAGS = {
  de:
    '<svg viewBox="0 0 30 20" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' +
    '<rect width="30" height="6.67" fill="#000"/>' +
    '<rect y="6.67" width="30" height="6.67" fill="#DD0000"/>' +
    '<rect y="13.33" width="30" height="6.67" fill="#FFCE00"/></svg>',
  "de-CH":
    '<svg viewBox="0 0 30 20" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' +
    '<rect width="30" height="20" fill="#DA291C"/>' +
    '<path d="M13 4h4v4h4v4h-4v4h-4v-4H9V8h4z" fill="#fff"/></svg>',
  en:
    '<svg viewBox="0 0 60 30" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' +
    '<rect width="60" height="30" fill="#012169"/>' +
    '<path d="M0 0L60 30M60 0L0 30" stroke="#fff" stroke-width="6"/>' +
    '<path d="M0 0L60 30M60 0L0 30" stroke="#C8102E" stroke-width="2"/>' +
    '<path d="M30 0V30M0 15H60" stroke="#fff" stroke-width="10"/>' +
    '<path d="M30 0V30M0 15H60" stroke="#C8102E" stroke-width="6"/></svg>',
  es:
    '<svg viewBox="0 0 30 20" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' +
    '<rect width="30" height="20" fill="#AA151B"/>' +
    '<rect y="5" width="30" height="10" fill="#F1BF00"/></svg>',
  fr:
    '<svg viewBox="0 0 30 20" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' +
    '<rect width="10" height="20" fill="#0055A4"/>' +
    '<rect x="10" width="10" height="20" fill="#fff"/>' +
    '<rect x="20" width="10" height="20" fill="#EF4135"/></svg>',
  "pt-BR":
    '<svg viewBox="0 0 30 20" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' +
    '<rect width="30" height="20" fill="#009C3B"/>' +
    '<path d="M15 2.2L27.6 10 15 17.8 2.4 10z" fill="#FFDF00"/>' +
    '<circle cx="15" cy="10" r="4.6" fill="#002776"/>' +
    '<path d="M10.6 8.9Q15 7.6 19.5 10.6" fill="none" stroke="#fff" stroke-width="0.9"/></svg>',
};

// The flag's markup for a language code (an empty string for an unknown one).
function flagSvg(code) {
  return FLAGS[code] || "";
}

// The short code shown on the picker button (CH for Swiss German, which shares "de").
function langShort(code) {
  if (code === "de-CH") return "CH";
  return String(code).slice(0, 2).toUpperCase();
}
