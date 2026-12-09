"use strict";

// The coloured console: the job log (source.js appendLog), the Logs page's viewer (logs.js
// logsRow) and the AI answers (aiagents.js) share these helpers. A line gets a kind (conKind:
// error, warning, ok, step, progress, cargo, git, path, info, dim) for its colour, and its text
// is split into spans – ANSI SGR colours when the program wrote them (conAnsi), else timestamps,
// URLs, paths, numbers and quoted names (conTokens). Everything goes in as text (textContent),
// never as HTML; conMarkdown escapes before it adds its few tags.

const CON_TRACE_RE = /^\d{4}-\d\d-\d\dT[\d:.]+Z?\s+(ERROR|WARN|INFO|DEBUG|TRACE)\b/;
const CON_CARGO_RE = /^(Compiling|Checking|Building|Fresh|Locking|Adding|Running|Installing|Documenting|Packaging|Removing|Replacing)\s/;
const CON_INFO_RE = /^(From\s|To\s|Updating\s|Downloaded\s|Downloading\s|Fetching\s|remote:|Cloning\s|Already\s|HEAD is now)/;
const CON_ERR_RE = /\b(error|errors|fehler|failed|failure|fehlgeschlagen|fatal|panicked|erreur|échec|échoué|erro|falha|falhou|falló|abgebrochen|denied|verweigert)\b/i;
const CON_WARN_RE = /\b(warning|warnung|warn|achtung|avertissement|attention|aviso|advertencia|atenção|hinweis)\b/i;
const CON_OK_RE = /^(✓|✔)|\b(finished|fertig|erfolgreich|done|success|successfully|installiert|installed|up to date|aktuell|terminé|réussi|listo|completado|concluído|sucesso|fast-forward)\b/i;
const CON_STEP_RE = /^(==>|::|##|▶|►|→|\[\d+\/\d+\]|(Schritt|Step|Paso|Étape|Etapa|Phase)\s+\d)/i;

// The kind of a log line; `raw`: a program's own output (git, cargo) rather than the launcher's.
function conKind(line, raw = false) {
  const t = String(line || "").trim();
  if (!t) return "plain";
  const tr = CON_TRACE_RE.exec(t);
  if (tr) return { ERROR: "err", WARN: "warn", INFO: "info" }[tr[1]] || "dim";
  if (/^(error(\[E\d+\])?|fatal|panic)\s*:/i.test(t)) return "err";
  if (/^warning(\[.+\])?\s*:/i.test(t)) return "warn";
  if (/^(hint|note|help)\s*:/i.test(t)) return "dim";
  if (/^-->\s/.test(t) || /^\d*\s*\|(\s|$)/.test(t)) return "path";
  if (CON_STEP_RE.test(t)) return "step";
  if (/\d\s?%/.test(t) || /(…|\.\.\.)$/.test(t)) return "progress";
  if (CON_ERR_RE.test(t)) return "err";
  if (CON_WARN_RE.test(t)) return "warn";
  if (CON_OK_RE.test(t)) return "ok";
  if (CON_CARGO_RE.test(t)) return "cargo";
  if (raw && (/\s->\s/.test(t) || /^[*+=!-]\s/.test(t))) return "git";
  if (CON_INFO_RE.test(t)) return "info";
  return "plain";
}

/* ---------- ANSI SGR ---------- */

// The basic colour (0–7) nearest to xterm-256 colour `n`.
function conAnsi256(n) {
  if (n < 16) return n;
  let r;
  let g;
  let b;
  if (n >= 232) {
    r = g = b = (n - 232) * 10 + 8;
  } else {
    const c = n - 16;
    [r, g, b] = [Math.floor(c / 36), Math.floor(c / 6) % 6, c % 6].map((v) => (v ? v * 40 + 55 : 0));
  }
  const max = Math.max(r, g, b);
  if (max - Math.min(r, g, b) < 40) return max > 160 ? 7 : max > 80 ? 8 : 0;
  return (r > max * 0.6 ? 1 : 0) | (g > max * 0.6 ? 2 : 0) | (b > max * 0.6 ? 4 : 0);
}

// `line` split at its ANSI escape sequences: [{ text, cls }], cls the SGR state as classes
// (a-bold, a-dim, a-it, a-ul, a-fg0…a-fg15). Other sequences (cursor, OSC titles) are dropped;
// the text stays text.
function conAnsi(line) {
  const s = String(line ?? "");
  const out = [];
  const st = { bold: false, dim: false, it: false, ul: false, fg: null };
  const cls = () =>
    [st.bold && "a-bold", st.dim && "a-dim", st.it && "a-it", st.ul && "a-ul", st.fg != null && `a-fg${st.fg}`].filter(Boolean).join(" ");
  // CSI … final byte, OSC … BEL/ST, or a lone ESC + one char
  const re = /\x1b\[([0-9;?]*)([@-~])|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)?|\x1b./g;
  let at = 0;
  let m;
  const push = (end) => {
    if (end > at) out.push({ text: s.slice(at, end), cls: cls() });
  };
  while ((m = re.exec(s))) {
    push(m.index);
    at = re.lastIndex;
    if (m[2] !== "m") continue;
    const codes = (m[1] || "0").split(";").map((c) => (c === "" ? 0 : Number(c)));
    for (let i = 0; i < codes.length; i++) {
      const c = codes[i];
      if (c === 0) Object.assign(st, { bold: false, dim: false, it: false, ul: false, fg: null });
      else if (c === 1) st.bold = true;
      else if (c === 2) st.dim = true;
      else if (c === 3) st.it = true;
      else if (c === 4) st.ul = true;
      else if (c === 22) st.bold = st.dim = false;
      else if (c === 23) st.it = false;
      else if (c === 24) st.ul = false;
      else if (c >= 30 && c <= 37) st.fg = c - 30;
      else if (c >= 90 && c <= 97) st.fg = c - 90 + 8;
      else if (c === 39) st.fg = null;
      else if (c === 38 && codes[i + 1] === 5) {
        st.fg = conAnsi256(codes[i + 2] || 0);
        i += 2;
      } else if (c === 38 && codes[i + 1] === 2) {
        st.fg = null; // true colour: the line's own colour reads better on our background
        i += 4;
      } else if (c === 48) i += codes[i + 1] === 5 ? 2 : 4;
    }
  }
  push(s.length);
  return out;
}

/* ---------- highlighted tokens ---------- */

const CON_TOKEN_RE = new RegExp(
  [
    String.raw`(\[\d\d:\d\d:\d\d(?:\.\d+)?\]|\d{4}-\d\d-\d\d[T ][\d:.]+Z?)`, // 1 timestamp
    String.raw`(https?:\/\/[^\s'"<>)\]]+)`, // 2 URL
    String.raw`([A-Za-z]:\\[^\s'"|*?]*|%[A-Z]+%\\[^\s'"|*?]*)`, // 3 Windows path
    String.raw`((?<=^|[\s(=:])(?:'[^'\n]{1,80}'|\x60[^\x60\n]{1,80}\x60)(?=$|[\s),.:;]))`, // 4 quoted name
    String.raw`(\bv?\d+\.\d+\.\d+(?:-[\w.]+)?\b|\b\d+(?:[.,]\d+)?\s?(?:%|[KMGT]i?B\b|ms\b|fps\b)|\b\d+(?:[.,]\d+)?\b)`, // 5 number
  ].join("|"),
  "g",
);
const CON_TOKEN_CLS = [null, "c-ts", "c-url", "c-path", "c-str", "c-num"];

// `text` as [{ text, cls }] with the highlighted parts marked (cls "" for the rest); joined,
// the texts are `text` again.
function conTokens(text) {
  const s = String(text ?? "");
  const out = [];
  let at = 0;
  CON_TOKEN_RE.lastIndex = 0;
  let m;
  while ((m = CON_TOKEN_RE.exec(s))) {
    if (!m[0]) {
      CON_TOKEN_RE.lastIndex++;
      continue;
    }
    if (m.index > at) out.push({ text: s.slice(at, m.index), cls: "" });
    const g = m.findIndex((v, i) => i > 0 && v !== undefined);
    out.push({ text: m[0], cls: CON_TOKEN_CLS[g] || "" });
    at = m.index + m[0].length;
  }
  if (at < s.length) out.push({ text: s.slice(at), cls: "" });
  return out;
}

// The parts of a line: its leading label (cargo's verb, "error[E0308]:", "warning:", "==>")
// marked, then its tokens; ANSI-coloured lines keep the program's own colours.
function conParts(line, kind) {
  const s = String(line ?? "");
  if (s.includes("\x1b")) return conAnsi(s);
  const lead = /^(\s*)(Compiling|Checking|Building|Fresh|Locking|Adding|Running|Installing|Finished|Downloaded|Downloading|Updating|error(?:\[E\d+\])?:|warning(?:\[[^\]]+\])?:|fatal:|hint:|note:|help:|==>|-->|remote:)/.exec(s);
  if (!lead || kind === "plain") return conTokens(s);
  const parts = [];
  if (lead[1]) parts.push({ text: lead[1], cls: "" });
  parts.push({ text: lead[2], cls: "c-label" });
  return parts.concat(conTokens(s.slice(lead[0].length)));
}

// Fills `el` with the coloured parts of `line` (as text nodes and spans); the line's kind.
function conFill(el, line, raw = false) {
  const kind = conKind(line, raw);
  el.replaceChildren();
  for (const p of conParts(line, kind)) {
    if (!p.cls) {
      el.append(p.text);
      continue;
    }
    const sp = document.createElement("span");
    sp.className = p.cls;
    sp.textContent = p.text;
    el.append(sp);
  }
  return kind;
}

/* ---------- minimal Markdown (AI answers) ---------- */

function conEscape(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

// One line's inline Markdown as HTML: `code`, **bold**, *italic*, [text](link) as its text.
// `links` (aifix.js afxLinks): the settings the line names become buttons to their field.
function conInline(text, links) {
  const codes = [];
  const held = [];
  let s = String(text)
    .replace(/[\u0000\u0001]/g, "") // the placeholders' marks
    .replace(/`([^`]+)`/g, (m, c) => {
      codes.push(c);
      return `\u0000${codes.length - 1}\u0000`;
    });
  s = conEscape(s);
  if (links) s = links.text(s, held);
  s = s
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/__(.+?)__/g, "<strong>$1</strong>")
    .replace(/(^|[^*\w])\*(?!\s)([^*]+?)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/(^|[^\w])_(?!\s)([^_]+?)_(?!\w)/g, "$1<em>$2</em>");
  // in reading order, so that the first mention of a setting is the one that says so
  return s.replace(/\u0000(\d+)\u0000|\u0001(\d+)\u0001/g, (m, i, j) => {
    if (j !== undefined) return held[Number(j)]();
    const c = codes[Number(i)];
    const html = `<code>${conEscape(c)}</code>`;
    return links ? links.code(c, html) : html;
  });
}

// Markdown → HTML for headings, paragraphs, lists, block quotes and code blocks. Every piece of
// the source is escaped; the only tags are the ones added here (no links, no images, no HTML;
// with `links`, the setting buttons of aifix.js afxLinks, escaped there).
function conMarkdown(src, links) {
  if (links) links.reset();
  const inline = (s) => conInline(s, links);
  const lines = String(src ?? "").replace(/\r/g, "").split("\n");
  const html = [];
  let list = null; // "ol" | "ul"
  let para = [];
  let code = null;
  const flushPara = () => {
    if (para.length) html.push(`<p>${para.map(inline).join("<br>")}</p>`);
    para = [];
  };
  const closeList = () => {
    if (list) html.push(`</${list}>`);
    list = null;
  };
  for (const raw of lines) {
    if (code) {
      if (/^\s*```/.test(raw)) {
        html.push(`<pre><code>${conEscape(code.join("\n"))}</code></pre>`);
        code = null;
      } else code.push(raw);
      continue;
    }
    if (/^\s*```/.test(raw)) {
      flushPara();
      closeList();
      code = [];
      continue;
    }
    const line = raw.trim();
    if (!line) {
      flushPara();
      closeList();
      continue;
    }
    const h = /^(#{1,6})\s+(.*)$/.exec(line);
    const ol = /^\d+[.)]\s+(.*)$/.exec(line);
    const ul = /^[-*+•]\s+(.*)$/.exec(line);
    if (h) {
      flushPara();
      closeList();
      const tag = h[1].length <= 2 ? "h3" : "h4";
      html.push(`<${tag}>${inline(h[2].replace(/\s*#+$/, ""))}</${tag}>`);
    } else if (ol || ul) {
      flushPara();
      const want = ol ? "ol" : "ul";
      if (list !== want) {
        closeList();
        html.push(`<${want}>`);
        list = want;
      }
      html.push(`<li>${inline((ol || ul)[1])}</li>`);
    } else if (/^>\s?/.test(line)) {
      flushPara();
      closeList();
      html.push(`<blockquote>${inline(line.replace(/^>\s?/, ""))}</blockquote>`);
    } else if (/^(-{3,}|\*{3,}|_{3,})$/.test(line)) {
      flushPara();
      closeList();
      html.push("<hr>");
    } else {
      closeList();
      para.push(line);
    }
  }
  if (code) html.push(`<pre><code>${conEscape(code.join("\n"))}</code></pre>`);
  flushPara();
  closeList();
  return html.join("");
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { conKind, conAnsi, conAnsi256, conTokens, conParts, conEscape, conInline, conMarkdown };
}
