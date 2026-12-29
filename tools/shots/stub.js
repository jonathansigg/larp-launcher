"use strict";

// A fake Tauri backend for the screenshot tool (make_shots.py): window.__TAURI__ with
// core.invoke and event.listen/emit, answering every command the UI calls with consistent demo
// data. Nothing here is a real user's: the PC is fictional, the user is "Player".
//
// Loaded before the UI's own scripts (cdp.py injects it into index.html). The language comes
// from ?lang=de|en. window.__shots lets the driver emit events and run the demo flows.
// Commands without a handler answer null and are listed in __shots.unknown (the driver warns).

(function () {
  const q = new URLSearchParams(location.search);
  const LANG = q.get("lang") || "en";
  const FX = window.__SHOTS_FIXTURES || {};

  const USER = "C:\\Users\\Player";
  const LARP = `${USER}\\AppData\\Local\\Larp`;
  const LARP2 = `${USER}\\AppData\\Local\\Larp-main`;
  const NOW = Math.floor(Date.UTC(2026, 11, 9, 18, 30) / 1000);
  const iso = (secsAgo) => new Date((NOW - secsAgo) * 1000).toISOString().replace(/\.\d+Z$/, "Z");
  // The page's clock runs from NOW, so "2 hours ago" and the dates stay the same on every run.
  const RealDate = Date;
  const shift = NOW * 1000 - RealDate.now();
  class DemoDate extends RealDate {
    constructor(...a) {
      if (a.length) super(...a);
      else super(RealDate.now() + shift);
    }
    static now() {
      return RealDate.now() + shift;
    }
  }
  window.Date = DemoDate;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  // In manual mode (the GIF) the flows wait for the driver: __shots.open("step") lets the next
  // line out, so every frame shows a known state; otherwise they run on timers.
  const gates = {};
  const gate = (name) => new Promise((r) => (gates[name] = r));
  const openGate = (name) => {
    const r = gates[name];
    delete gates[name];
    if (r) r();
    return !!r;
  };
  const pause = (ms) => (window.__shots.manual ? gate("step") : sleep(ms));

  /* ---------- state the flows change ---------- */

  const LMB_NEEDS = {
    needs: [
      { name: "git", ok: true },
      { name: "Rust (rustup)", ok: true },
      { name: "C compiler (cc)", ok: true },
      { name: "clang", ok: false },
      { name: "mingw-w64", ok: false },
    ],
    command: "sudo pacman -S --needed clang mingw-w64-gcc",
  };
  const S = {
    updating: false,
    // ?engine=lmb: larp-more-better is the selected engine; ?lmb=none: it is not installed;
    // ?lmb=kept: the user stays on an older version of it; ?lmb=newest: 0.9.1 is installed
    engine: q.get("engine") === "lmb" ? "lmb" : "larp",
    lmb: {
      ...window.__SHOTS_FIXTURES.lmb,
      options: window.__SHOTS_FIXTURES.lmb.options.map((o) => ({ ...o, fixed: o.id === "graphics.latency_mode" ? "LARP_REFLEX" : null })),
    },
    running: ["prepare", "stuck"].includes(q.get("scene")),
    // ?scene=stuck: larp ended, but Windows does not get rid of its process
    stuck: q.get("scene") === "stuck",
    // ?scene=prepare: the shaders are being prepared
    preparing: q.get("scene") === "prepare",
    driveFiles: null,
    lmbMods: [
      { id: "mods/better-map.asi", name: "better-map.asi", folder: "mods", on: true, size: 184320 },
      { id: "mods/photo-tools.dll.disabled", name: "photo-tools.dll", folder: "mods", on: false, size: 612352 },
    ],
    lmbBackups: [
      { id: "1790000000", created: NOW - 7200, files: 9, size: 1863680 },
      { id: "1789000000", created: NOW - 260000, files: 7, size: 1310720 },
    ],
    // ?os=linux: larp-more-better's Linux state; ?scene=lmb-setup is the one before its setup
    lmbGameDir: "/home/player/Games/TheGame",
    // ?lmbmode=branch: a branch of it is built here; on Linux ?lmbneeds=missing: not everything for it is there
    lmbSource: { repo: "https://github.com/larp-more-better/larp-more-better", mode: q.get("lmbmode") === "branch" ? "branch" : "release", branch: "main" },
    lmbSetUp: q.get("scene") !== "lmb-setup",
    // ?scene=branch: the current installation builds main + extensions (the Source shot)
    branch: q.get("scene") === "branch",
  };

  /* ---------- settings.ini (the fixture, parsed like src/ini.rs) ---------- */

  function parseValues(rest) {
    const i = rest.indexOf(". ");
    const list = i >= 0 ? rest.slice(0, i) : rest.trimEnd().replace(/\.+$/, "");
    const choices = [];
    let range = null;
    for (let item of list.split(", ")) {
      item = item.trim();
      const to = item.split(" to ");
      if (to.length === 2 && !isNaN(parseFloat(to[0])) && !isNaN(parseFloat(to[1]))) {
        range = [parseFloat(to[0]), parseFloat(to[1])];
        continue;
      }
      const p = item.indexOf(" (");
      if (p >= 0 && item.endsWith(")")) item = item.slice(0, p);
      choices.push(item);
    }
    return [choices, range];
  }

  function parseIni(text) {
    const out = [];
    let section = "";
    let block = [];
    for (const raw of text.split(/\r?\n/)) {
      const line = raw.trim();
      if (line.startsWith(";")) {
        block.push(line.replace(/^;\s?/, ""));
        continue;
      }
      if (!line) {
        block = [];
        continue;
      }
      const sec = /^\[(.*)\]$/.exec(line);
      if (sec) {
        section = sec[1];
        block = [];
        continue;
      }
      const eq = line.indexOf("=");
      if (eq < 0) {
        block = [];
        continue;
      }
      let choices = [];
      let range = null;
      const text = [];
      for (const l of block) {
        if (l.startsWith("Values: ")) [choices, range] = parseValues(l.slice(8));
        else text.push(l.trim());
      }
      const first = text[0] || "";
      const dot = first.indexOf(". ");
      const title = dot >= 0 ? first.slice(0, dot) : first.replace(/\.$/, "");
      const help = [dot >= 0 ? first.slice(dot + 2) : "", ...text.slice(1).filter(Boolean)].filter(Boolean).join(" ");
      out.push({ section, key: line.slice(0, eq).trim(), value: line.slice(eq + 1).trim(), title, help, choices, range });
      block = [];
    }
    return out;
  }

  // The demo's values: a tuned RTX 4080 SUPER setup (the recommendations then differ in a few).
  const GAME_VALUES = {
    keep_graphics_pipelines: "default",
    frame_rate: "60",
    upscaler: "dlss",
    upscaler_mode: "quality",
    frame_generation: "off",
    frame_generator: "default",
    reflex: "on",
    resolution: "2560x1440",
    hud_placement: "default",
  };
  const game = parseIni(FX.settingsIni || "").map((s) => (s.key in GAME_VALUES ? { ...s, value: GAME_VALUES[s.key] } : { ...s, value: "default" }));

  const START = [
    ["menu", "console", "series-x", ["series-x", "series-s"], null, "series-x"],
    ["menu", "controls", "auto", ["auto", "mnk", "pad"], null, "auto"],
    ["menu", "prompts", "auto", ["auto", "xbox", "playstation", "keys"], null, "auto"],
    ["menu", "ds_triggers", "auto", ["auto", "1", "0"], null, "auto"],
    ["menu", "display_mode", "borderless", ["windowed", "borderless"], null, "windowed"],
    ["menu", "stream_budget", "default", ["default"], [1, 1048576], "default"],
    ["launcher", "hdr", "on", ["off", "on"], null, "off"],
    ["launcher", "hdr_max_nits", "default", ["default"], [200, 10000], "default"],
    ["launcher", "hdr_paper_white", "default", ["default"], [80, 500], "default"],
    ["launcher", "pipeline_wait", "off", ["off"], [1, 99], "off"],
    ["launcher", "intro", "off", ["off", "on"], null, "off"],
  ].map(([store, key, value, choices, range, def]) => ({ store, default: def, section: "", key, value, title: "", help: "", choices, range }));

  const RECS = [
    { store: "settings", section: "picture", key: "frame_generation", value: "2x" },
    { store: "settings", section: "picture", key: "frame_generator", value: "dlss" },
    { store: "settings", section: "picture", key: "reflex", value: "boost" },
    { store: "settings", section: "picture", key: "upscaler_mode", value: "balanced" },
    { store: "settings", section: "", key: "keep_graphics_pipelines", value: "off" },
    // adapted from play.log (the streaming budget finding): the sparkle with the purple dot
    {
      store: "settings",
      section: "picture",
      key: "texture_detail",
      value: "1 level down",
      hardware: "default",
      adapted: { store: "settings", section: "picture", value: "1 level down", source: "log", finding: "stream_refusals", date: "2026-12-08", basis: { driver: "566.36", larp: "v1.3.0" } },
    },
  ];

  const REC_LABELS = {
    upscaler: "quick.upscaler",
    upscaler_mode: "quick.upscaler_mode",
    frame_generation: "quick.frame_generation",
    frame_generator: "rec.frame_generator",
    reflex: "quick.reflex",
    texture_detail: "rec.texture_detail",
    keep_graphics_pipelines: "rec.keep_graphics_pipelines",
  };

  /* ---------- controls (src/controls.rs tables, read by cdp.py) ---------- */

  const EXTRA_KEYS = { shoot_key: ["Mouse1"], aim_key: ["Mouse2"], jump: ["Space"], sprint: ["Shift"], interact: ["E", "Mouse4"], horn: ["H"], headlights: ["L"] };
  const CT = FX.controls || { actions: [], groups: [], key_names: [], classic: [] };

  /* ---------- installations ---------- */

  const SOURCE_RELEASE = {
    repo: "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp",
    mode: "release",
    release_tag: "v1.3.0",
    show_test: false,
    line: "nvidia",
    branch: "main",
    extras: [],
    build_dir: null,
  };
  const SOURCE_BRANCH = {
    repo: "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp",
    mode: "branch",
    release_tag: null,
    show_test: false,
    line: "nvidia",
    branch: "main",
    extras: [
      { repo: "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp", branch: "feat/hdr-tonemap" },
      { repo: "https://github.com/larp-community/larp", branch: "fix/stream-pool" },
    ],
    build_dir: null,
  };
  const INSTALLS = () => ({
    items: [
      {
        id: "a1",
        name: "Release v1.3.0",
        dir: LARP,
        created: iso(86400 * 41),
        last_used: iso(3600 * 2),
        is_default: true,
        is_current: !S.branch,
        installed: true,
        damaged: false,
        dir_exists: true,
        version: "v1.3.0",
        installed_tag: "v1.3.0",
        source: SOURCE_RELEASE,
        copy_pending: false,
      },
      {
        id: "b2",
        name: LANG === "de" ? "main + 2 Erweiterungen" : "main + 2 extensions",
        dir: LARP2,
        created: iso(86400 * 6),
        last_used: iso(86400 * 1),
        is_default: false,
        is_current: S.branch,
        installed: true,
        damaged: false,
        dir_exists: true,
        version: "main @ 4f2c9e1",
        installed_tag: null,
        source: SOURCE_BRANCH,
        copy_pending: false,
      },
    ],
    current: S.branch ? "b2" : "a1",
    default: "a1",
    locked: false,
  });

  /* ---------- releases ---------- */

  const rel = (tag, name, daysAgo, notes, extra = {}) => ({
    tag,
    name,
    prerelease: false,
    published: iso(86400 * daysAgo),
    notes_excerpt: notes,
    size_update: 48_200_000,
    size_full: 212_400_000,
    package: "update",
    impact: "none",
    impact_certain: true,
    installed: false,
    ...extra,
  });
  const RELEASES = {
    releases: [
      rel("v1.3.0", "larp v1.3.0", 9, "HDR tone mapping, faster pipeline warm-up, stream pool fixes.", { installed: true }),
      rel("v1.2.4", "larp v1.2.4", 27, "Fixes a hitch when entering vehicles; DLSS frame generation pacing."),
      rel("v1.2.3", "larp v1.2.3", 44, "Controller prompts follow the connected pad; smaller shader cache.", { impact: "full" }),
      rel("v1.3.1-rc1", "larp v1.3.1-rc1", 2, "Test build: new texture streaming budget.", { prerelease: true }),
    ],
    fallback: false,
  };

  /* ---------- logs ---------- */

  const PLAY_LOG = FX.playLog || "";
  const LOG_ENTRIES = () => {
    const e = (id, kind, size, ago, extra = {}) => {
      const parts = id.split("/");
      const name = parts.pop();
      const folder = [LARP, ...parts].join("\\");
      return { id, kind, name, path: `${folder}\\${name}`, folder, size, modified: NOW - ago, exists: true, readable: kind !== "dump", live: kind === "play", ...extra };
    };
    return {
      install: LARP,
      logs_dir: `${LARP}\\logs`,
      entries: [
        e("logs/play.log", "play", PLAY_LOG.length, 40),
        e("logs/larp.log", "larp", 812_331, 120),
        e("data/stalls.log", "stalls", 1_204, 86400 * 3),
        e("data/7952987A/crashes.log", "crashes", 3_410, 86400 * 12),
        e("bin/vise.log", "vise", 22_870, 3600),
      ],
    };
  };

  // The play.log sample's lines (for evidence) without ANSI codes.
  const plain = (s) => s.replace(/\x1b\[[0-9;?]*[@-~]/g, "");
  const LOG_LINES = PLAY_LOG.split(/\r?\n/);
  const findLine = (re) => {
    const i = LOG_LINES.findIndex((l) => re.test(plain(l)));
    return i < 0 ? 1 : i + 1;
  };
  const evidence = (re) => {
    const line = findLine(re);
    const text = plain(LOG_LINES[line - 1] || "");
    const tm = /^(\d{4}-\d\d-\d\dT[\d:.]+Z)\s+/.exec(text);
    return { line, time: tm ? tm[1] : null, text: tm ? text.slice(tm[0].length) : text };
  };
  const series = [];
  for (let i = 0; i < 48; i++) {
    const base = 59.6 - 0.8 * Math.abs(Math.sin(i * 1.3)) - (i % 9 === 4 ? 2.4 : 0);
    series.push(Math.round((i === 17 ? 41 : i === 33 ? 47 : base) * 10) / 10);
  }
  const PERF = () => ({
    lines: LOG_LINES.length,
    summary: { windows: series.length, avg_fps: 58.9, low1_fps: 44.2, median_ms: 16.7, hitches: 2, target_fps: 60, series },
    findings: [
      {
        id: "commit_low",
        severity: "warn",
        params: { headroom: "57816", below: "65536" },
        evidence: [evidence(/commit headroom is low/)],
        suggestions: [
          { id: "close_apps", params: {}, set: null, jump: null },
          { id: "page_file", params: {}, set: null, jump: "#pagefile" },
        ],
      },
      {
        id: "stream_refusals",
        severity: "warn",
        params: { n: "37", used: "3968", budget: "4096" },
        evidence: [evidence(/stream|budget/i)],
        suggestions: [
          {
            id: "texture_down",
            params: { value: "1 level down", current: "default" },
            set: { store: "settings", section: "picture", key: "texture_detail", value: "1 level down", current: "default" },
            jump: "g|picture|texture_detail",
          },
        ],
      },
      {
        id: "hitches",
        severity: "info",
        params: { n: "2", of: String(series.length), max: "86" },
        evidence: [evidence(/times between presents/)],
        suggestions: [{ id: "close_overlays", params: {}, set: null, jump: null }],
      },
    ],
    has_reports: true,
    modified: NOW - 40,
    partial: false,
  });

  // Live play.log lines while "larp runs" (the Logs scene): the sample's frame reports again,
  // with later timestamps.
  const LIVE_SRC = LOG_LINES.filter((l) => /larp_gpu::(host|shadow)/.test(plain(l)));
  let liveAt = 0;
  let liveClock = Date.parse("2026-12-09T10:22:00Z");
  function liveLines(n) {
    const out = [];
    for (let i = 0; i < n && LIVE_SRC.length; i++) {
      const src = LIVE_SRC[liveAt++ % LIVE_SRC.length];
      if (/times between presents/.test(plain(src))) liveClock += 5000;
      const ts = new RealDate(liveClock).toISOString().slice(0, 19) + "." + String(100000 + ((liveAt * 37) % 100000)).slice(1) + "1Z";
      out.push(src.replace(/\d{4}-\d\d-\d\dT[\d:.]+Z/, ts));
    }
    emit("log-lines", { follow: 7, lines: out, reset: false });
  }

  /* ---------- the job console and the AI answer ---------- */

  const BUILD_LINES = [
    [false, LANG === "de" ? "==> Quelle: main + 2 Erweiterungen (larpcity/larp)" : "==> Source: main + 2 extensions (larpcity/larp)"],
    [true, "From https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp"],
    [true, "   4f2c9e1..a9d03b7  main       -> origin/main"],
    [true, " * [new branch]      feat/hdr-tonemap -> origin/feat/hdr-tonemap"],
    [true, "Updating 4f2c9e1..a9d03b7"],
    [true, "Fast-forward"],
    [false, LANG === "de" ? "==> Erweiterungen zusammenführen (2)" : "==> Merging extensions (2)"],
    [true, "Merge made by the 'ort' strategy."],
    [true, " crates/larp-gpu/src/hdr.rs | 42 +++++++++++++++++++-----"],
    [false, LANG === "de" ? "==> Bauen (cargo build --release)" : "==> Building (cargo build --release)"],
    [true, "    Updating crates.io index"],
    [true, "   Compiling proc-macro2 v1.0.92"],
    [true, "   Compiling serde v1.0.215"],
    [true, "   Compiling windows-sys v0.59.0"],
    [true, "   Compiling ash v0.38.0+1.3.281"],
    [true, "   Compiling larp-hle v1.3.0 (C:\\Users\\Player\\AppData\\Local\\Larp-main\\src\\crates\\larp-hle)"],
    [true, "   Compiling larp-gpu v1.3.0 (C:\\Users\\Player\\AppData\\Local\\Larp-main\\src\\crates\\larp-gpu)"],
    [true, "warning: unused variable: `peak`"],
    [true, "   --> crates\\larp-gpu\\src\\hdr.rs:88:9"],
    [true, "error[E0061]: this function takes 3 arguments but 2 arguments were supplied"],
    [true, "   --> crates\\larp-gpu\\src\\pager.rs:214:17"],
    [true, "    |"],
    [true, "214 |         let pool = StreamPool::new(budget, device);"],
    [true, "    |                    ^^^^^^^^^^^^^^^ an argument of type `PoolLimits` is missing"],
    [true, "error: could not compile `larp-gpu` (lib) due to 1 previous error; 1 warning emitted"],
  ];
  const BUILD_ERROR = LANG === "de" ? "cargo build ist fehlgeschlagen (Exit-Code 101)" : "cargo build failed (exit code 101)";

  const AI_ANSWER = {
    de: [
      "## Was ist passiert?",
      "Die Erweiterung **fix/stream-pool** ist älter als `main`: `StreamPool::new` braucht seit a9d03b7 ein drittes Argument (`PoolLimits`), der Branch ruft es noch mit zwei auf.",
      "",
      "## So behebst du es",
      "1. Auf der Seite **Quelle** die Erweiterung `fix/stream-pool` vorerst abwählen und neu bauen.",
      "2. Oder warten, bis der Branch auf den neuen `main` aktualisiert ist – dann **Erneut bauen**.",
      "",
      "Die Warnung zu `peak` ist harmlos. Deine Release-Installation bleibt unverändert spielbar.",
    ],
    en: [
      "## What happened?",
      "The extension **fix/stream-pool** is behind `main`: since a9d03b7 `StreamPool::new` takes a third argument (`PoolLimits`), and the branch still calls it with two.",
      "",
      "## How to fix it",
      "1. On the **Source** page, untick the extension `fix/stream-pool` for now and build again.",
      "2. Or wait until the branch is updated to the new `main`, then click **Build again**.",
      "",
      "The warning about `peak` is harmless. Your release installation stays playable as it is.",
    ],
  };

  async function runBuild() {
    S.updating = true;
    emit("job-cancellable", true);
    for (const [raw, text] of BUILD_LINES) {
      await pause(window.__shots.lineDelay);
      emit("job-line", { text, raw });
    }
    await pause(window.__shots.lineDelay * 2);
    emit("job-cancellable", false);
    S.updating = false;
    emit("job-done", { ok: false, msg: BUILD_ERROR, warnings: [] });
  }

  const AI_PERF = {
    de: [
      "## Kurz gesagt",
      "Dein PC hält die 60 FPS fast immer. Die zwei Ruckler kommen vom **Streaming-Pool**: 37 Anfragen wurden abgelehnt, weil die Texturen das Budget gefüllt haben.",
      "",
      "1. `texture_detail` eine Stufe herunter – kaum sichtbar, aber viel Luft im Pool.",
      "2. `frame_rate` bei 60 lassen, Overlays (Discord, Game Bar) aus.",
      "",
      "```larp-changes",
      '{"key": "texture_detail", "value": "1 level down", "why": "Streaming-Pool voll"}',
      "```",
    ],
    en: [
      "## In short",
      "Your PC holds 60 FPS almost all the time. The two hitches come from the **streaming pool**: 37 requests were refused because textures filled the budget.",
      "",
      "1. Lower `texture_detail` by one level – barely visible, but lots of room in the pool.",
      "2. Keep `frame_rate` at 60 and turn off overlays (Discord, Game Bar).",
      "",
      "```larp-changes",
      '{"key": "texture_detail", "value": "1 level down", "why": "streaming pool full"}',
      "```",
    ],
  };

  async function runAi(run, prompt) {
    const perf = /perf/.test(prompt || "");
    emit("ai-line", { run, text: perf ? "Reading play.log and the settings …" : "Reading the job log and the source settings …", kind: "info" });
    await pause(window.__shots.aiDelay * 3);
    for (const line of (perf ? AI_PERF : AI_ANSWER)[LANG] || AI_ANSWER.en) {
      await pause(window.__shots.aiDelay);
      emit("ai-line", { run, text: line, kind: "text" });
    }
    emit("ai-done", { run, ok: true, msg: "" });
    return "";
  }

  /* ---------- Google Drive backups ---------- */

  const driveItem = (id, daysAgo, label, kind, size) => ({
    id,
    name: `larp-backup-${iso(86400 * daysAgo).slice(0, 10)}_${String(180000 - Math.round(daysAgo * 37)).padStart(6, "0")}.zip`,
    size,
    createdTime: iso(86400 * daysAgo + 3600 * 3),
    parts: { settings: true, saves: true },
    kind,
    label,
  });
  function driveFiles() {
    if (!S.driveFiles) {
      const de = LANG === "de";
      S.driveFiles = [
        driveItem("f1", 0.2, null, "auto", 18_400_000),
        driveItem("f2", 1.1, de ? "Vor dem Story-Finale" : "Before the story finale", "manual", 18_100_000),
        driveItem("f3", 2.3, null, "auto", 17_900_000),
        driveItem("f4", 5, de ? "100 % Sammelobjekte" : "100% collectibles", "manual", 17_200_000),
        driveItem("f5", 12, null, "auto", 16_800_000),
        driveItem("f6", 30, de ? "Neuer Spielstand" : "New game", "manual", 9_300_000),
      ];
    }
    return S.driveFiles;
  }

  /* ---------- VISE scripts (fictional) ---------- */

  const script = (name, enabled, summary, hotkeys, conflicts = []) => ({
    name,
    enabled,
    summary,
    hotkeys,
    keys: hotkeys.map((h) => h.split(" ")[0]).sort(),
    conflicts,
  });
  const de = LANG === "de";
  const VISE_SCRIPTS = [
    script("fps_overlay.luau", true, de ? "Kleine FPS- und Frame-Time-Anzeige in einer Bildschirmecke." : "Small FPS and frame-time overlay in a corner of the screen.", de ? ["F6 – Anzeige ein/aus", "Shift+F6 – nächste Ecke"] : ["F6 – show or hide the overlay", "Shift+F6 – next corner"]),
    script("photo_mode.luau", true, de ? "Freie Kamera mit Tiefenschärfe und ausgeblendetem HUD für Screenshots." : "Free camera with depth of field and a hidden HUD for screenshots.", de ? ["F7 – Fotomodus ein/aus", "Bild auf / Bild ab – Fokusabstand"] : ["F7 – photo mode on/off", "PageUp / PageDown – focus distance"]),
    script("quick_save.luau", true, de ? "Speichert das Spiel, wo immer du gerade bist, mit kurzem Ton." : "Saves the game wherever you are, with a short sound.", de ? ["F10 – Schnellspeichern"] : ["F10 – quick save"], [{ key: "F10", action: null }]),
    script("weather_cycle.luau", false, de ? "Wechselt die Wetter-Presets, eins pro Tastendruck." : "Cycles the weather presets, one per key press.", de ? ["F8 – nächstes Wetter"] : ["F8 – next weather"]),
    script("traffic_density.luau", true, de ? "Legt fest, wie viel Verkehr und wie viele Passanten unterwegs sind." : "Sets how much traffic and how many pedestrians are on the streets.", []),
  ];


  /* ---------- the handlers ---------- */

  const H = {
    get_state: () => ({
      engine: S.engine,
      larp_dir: S.branch ? LARP2 : LARP,
      lang: LANG,
      build: S.branch ? "larp main a9d03b7 (own build, 2026-12-08, + 2 extensions)" : "larp v1.3.0 (8c41f0e, 2026-11-30, release)",
      build_short: S.branch ? "main a9d03b7" : "v1.3.0",
      running: S.running,
      stuck: S.stuck,
      updating: S.updating,
      installed: true,
      target_error: null,
      dir_exists: true,
      damaged: false,
      launcher: "larp Launcher " + (window.__SHOTS_VERSION || "0.0.0"),
      os: q.get("os") === "linux" ? "linux" : "windows",
      safe_next: new URLSearchParams(location.search).get("scene") === "safe",
    }),
    set_lang: () => null,
    set_engine: ({ engine }) => {
      S.engine = engine;
      return null;
    },
    load_settings: () => ({
      start: START,
      game,
      game_available: true,
      sizes: ["default", "5120x1440", "3440x1440", "3840x2160", "2560x1440", "1920x1080", "1664x936", "1280x720"],
      game_defaults: false,
      first_start_only: [],
      migrated: [],
      migration_error: null,
      title_values: { resolution: "2560x1440", frame_rate: "30", motion_blur: "on", taa: "1" },
    }),
    save_settings: () => null,
    load_controls: () => ({
      view: {
        profile: "modern",
        sensitivity: "1.0",
        invert_y: false,
        wheel_invert: false,
        vehicle_auto_center: "auto",
        keyboard_driving: true,
        enabled: true,
        bindings: CT.actions.map((a) => ({ action: a.key, keys: EXTRA_KEYS[a.key] || (a.default === "none" ? [] : [a.default]) })),
      },
      file_exists: true,
      actions: CT.actions,
      groups: CT.groups,
      key_names: CT.key_names,
      sensitivity_range: [0.05, 10.0],
      auto_center_values: ["1", "auto", "0"],
      classic: CT.classic,
    }),
    hardware_info: () => ({
      gpu_name: "NVIDIA GeForce RTX 4080 SUPER",
      vendor: "nvidia",
      vram_gib: 16,
      gpu_gen: 40,
      ram_gib: 32,
      cores: 8,
      windows: "Windows 11 Pro 24H2",
      x64: true,
      windows_major: 11,
      monitor: { width: 2560, height: 1440, refresh_hz: 165, hdr_on: true },
      vram_tier: "x",
    }),
    package_check: () => [
      { item: "Microsoft Visual C++ Redistributable 2015–2022 (x64)", ok: true },
      { item: "DirectX End-User Runtime", ok: true },
      { item: "Microsoft Edge WebView2 Runtime", ok: true },
    ],
    game_check: () => "D:\\Games\\Title\\Title.exe",
    detect_game_dirs: () => ["D:\\Games\\Title"],
    get_source: () => ({
      source: S.branch ? SOURCE_BRANCH : SOURCE_RELEASE,
      migrated: false,
      installed_tag: S.branch ? null : "v1.3.0",
      local_build: S.branch
        ? {
            short: "a9d03b7",
            subject: "pager: stream pool limits per card",
            commit: "a9d03b7e51c2f04d8b6a1c93e7f25d0b4c8e1f62",
            repo: "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp",
            branch: "main",
            base: "v1.3.0",
            extras: [
              ["https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp", "feat/hdr-tonemap", "5e7a210"],
              ["https://github.com/larp-community/larp", "fix/stream-pool", "c03f9d4"],
            ],
            wanted: null,
          }
        : null,
      prereqs: { git: true, cargo: true, msvc: true, git_version: "2.47.1", cargo_version: "1.91.0", msvc_name: "Visual Studio Build Tools 2022", winget: true },
      has_previous: true,
      line: "nvidia",
      interrupted: false,
      restore_error: null,
      managed_build_dir: `${LARP}\\src`,
      build_dir_exists: true,
      needs_rebuild: false,
      official_repo: true,
    }),
    set_source: () => null,
    parse_repo: (a) => a.url || a.repo || "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp",
    list_releases: () => RELEASES,
    list_branches: () => ["main", "feat/hdr-tonemap", "fix/stream-pool", "exp/vrs", "release/1.3"],
    check_source_updates: () => ({ kind: "release", newer_tag: null, commits: [], extras_changed: [], note: null }),
    check_launcher_update: () => ({ offer: null, note: null }),
    list_installations: INSTALLS,
    installation_size: (a) => (a.id === "a1" ? 2_340_000_000 : 3_120_000_000),
    get_load_order: () => ({ items: [], locked: false }),
    get_vise_load_order: () => ({
      rows: [
        { file: "PhotoPlus.asi", shown: "PhotoPlus.asi", title: "pixelsmith/vise-photo-plus", kind: "movable", by_host: false, can_up: false, can_down: false },
        { file: "hello.asi", shown: "hello.asi", title: "VISE", kind: "fixed", by_host: false, can_up: false, can_down: false },
        { file: "vise-luau.asi", shown: "vise-luau.asi", title: "VISE", kind: "fixed", by_host: false, can_up: false, can_down: false },
        { file: "vise-menu.asi", shown: "vise-menu.asi", title: "VISE", kind: "fixed", by_host: false, can_up: false, can_down: false },
      ],
      host: null,
      ordered: false,
      exists: true,
    }),
    list_mods: () => ({
      mods: [
        {
          id: "worldsmith",
          name: "WorldSmith Trainer VI",
          url: "https://gitlab.com/WorldSmithVI/WorldSmithTrainerVI",
          host: "GitLab",
          license: "GPL-3.0",
          desc_key: "mods.desc_worldsmith",
          nvidia_only: false,
          experimental: false,
          target: "mods\\worldsmith.dll",
          file: `${LARP}\\mods\\worldsmith.dll`,
          installed: true,
          tag: "v6.4.1",
          manual: false,
          changed: [],
          gpu_block: null,
        },
        {
          id: "mfg-unlocker",
          name: "MFG Unlocker",
          url: "https://github.com/dashdogy/MFG-Unlocker",
          host: "GitHub",
          license: "MIT",
          desc_key: "mods.desc_mfg_unlocker",
          nvidia_only: true,
          experimental: true,
          target: "mfg\\winmm.dll",
          file: `${LARP}\\mfg\\winmm.dll`,
          installed: false,
          tag: null,
          manual: false,
          changed: [],
          gpu_block: null,
        },
      ],
      others: [],
    }),
    list_mods_extra: () => ({
      custom: [
        {
          id: "custom:pixelsmith/vise-photo-plus",
          repo: "pixelsmith/vise-photo-plus",
          url: "https://github.com/pixelsmith/vise-photo-plus",
          host: "GitHub",
          asset: "vise-photo-plus.zip",
          files: ["PhotoPlus.asi", "PhotoPlus/config.json"],
          kind: "vise_plugin",
          enabled: true,
          installed: true,
          tag: "v0.9.2",
          manual: false,
          changed: [],
        },
      ],
      vise: {
        id: "vise",
        name: "VISE",
        url: "https://github.com/letilav0/VISE",
        license: "MIT",
        plugins: 1,
        scripts: VISE_SCRIPTS,
        installed: true,
        tag: "v2.1.0",
        enabled: true,
        changed: [],
        proxy_foreign: false,
        disabled: false,
      },
    }),
    vise_release: () => ({ tag: "v2.1.0", published: iso(86400 * 15), size: 3_400_000 }),
    check_mod_updates: () => [],
    mod_releases: (a) =>
      a.id === "worldsmith"
        ? [{ tag: "v6.4.1", published: iso(86400 * 8), size: 1_850_000 }]
        : [{ tag: "v1.4.0", published: iso(86400 * 20), size: 420_000 }],
    recommended_values: () => RECS,
    preview_recommendations: () =>
      RECS.map((r) => {
        const cur = (r.store === "settings" ? game.find((g) => g.key === r.key) : START.find((g) => g.key === r.key)) || {};
        const rec = { store: r.store, section: r.section, key: r.key, value: r.value };
        const current = cur.value || "default";
        const p = { rec, current, label_key: REC_LABELS[r.key] || `opt.${r.key}` };
        // an adapted row: its value over the hardware one, which stays the standard
        if (r.adapted) {
          p.adapted = r.adapted;
          if (r.hardware != null && r.hardware !== current) p.standard = r.hardware;
        }
        return p;
      }).filter((p) => p.current !== p.rec.value),
    apply_recommendations: () => null,
    prepare_status: () => ({
      progress: S.preparing ? { phase: "making", done: 13655, total: 59371, percent: 23, eta_s: 100, can_cancel: true } : null,
      elapsed_s: 92,
      ready: !S.preparing,
      hidden: false,
    }),
    prepare_cancel: () => true,
    prepare_start: () => null,
    lmb_info: () => {
      const linux = q.get("os") === "linux";
      return {
        dir: S.lmbDir || (linux ? "/home/player/Games/larp-more-better" : "D:\\Games\\larp-more-better"),
        installed: q.get("lmb") === "none" ? null : q.get("lmb") === "newest" ? "0.9.1" : "0.9.0", latest: "0.9.1", update: !["none", "kept", "newest"].includes(q.get("lmb")), ready: q.get("lmb") !== "none", error: null,
        kept: q.get("lmb") === "kept",
        releases: [
          { version: "0.10.0-rc1", prerelease: true, published: "2026-12-28T10:00:00Z", size: 412_000_000, older: false },
          { version: "0.9.1", prerelease: false, published: "2026-12-26T18:00:00Z", size: 405_000_000, older: false },
          { version: "0.9.0", prerelease: false, published: "2026-12-26T09:00:00Z", size: 405_000_000, older: q.get("lmb") === "newest" },
        ].filter((r) => S.lmbSource.show_test || !r.prerelease),
        first: "0.9.0",
        linux: linux ? { game_dir: S.lmbGameDir, missing: S.lmbSetUp ? [] : ["umu-run"], set_up: S.lmbSetUp, build: q.get("lmbneeds") === "missing" ? LMB_NEEDS : { needs: LMB_NEEDS.needs.map((n) => ({ ...n, ok: true })), command: null } } : null,
        source: S.lmbSource,
        built: q.get("lmbmode") === "built" ? { repo: S.lmbSource.repo, branch: "main", commit: "0".repeat(40), short: "0000000" } : null,
      };
    },
    lmb_set_dir: ({ dir }) => {
      S.lmbDir = dir;
      return null;
    },
    lmb_set_game_dir: ({ dir }) => {
      if (!dir) throw "This folder does not hold the game.";
      S.lmbGameDir = dir;
      return null;
    },
    start_lmb_setup: () => {
      S.lmbSetUp = true;
      setTimeout(() => emit("job-done", { ok: true, msg: "", warnings: [] }), 50);
      return true;
    },
    start_lmb_install: () => null,
    lmb_set_source: (patch) => {
      if (patch.repo === "") patch.repo = "https://github.com/larp-more-better/larp-more-better";
      if (patch.repo && !patch.repo.startsWith("https://")) throw "Not a repository address.";
      const { showTest, ...rest } = patch;
      Object.assign(S.lmbSource, rest, showTest === undefined ? {} : { show_test: showTest });
      return null;
    },
    start_lmb_build: () => null,
    lmb_open: () => null,
    lmb_backup: () => null,
    lmb_open_folder: () => null,
    lmb_load_settings: () => ({
      file: q.get("os") === "linux" ? "/home/player/Games/larp-more-better/lmb.toml" : "D:\\Games\\larp-more-better\\lmb.toml",
      options: q.get("lset") === "old" ? [] : S.lmb.options,
      presets: q.get("lset") === "old" ? [] : S.lmb.presets,
      screens: q.get("os") === "linux" ? [] : [
        { id: "a", name: "Example 27", x: 0, y: 0, width: 2560, height: 1440, primary: true, hdr_on: false },
        { id: "b", name: "Example TV", x: 2560, y: 0, width: 3840, height: 2160, primary: false, hdr_on: true },
      ],
      error: q.get("lset") === "old" ? "The settings of larp-more-better (lmb.toml) cannot be changed here yet – open its own window once so it creates or updates them, then close it again" : null,
    }),
    // the Mods, Controls and Backup pages with larp-more-better selected
    lmb_load_controls: () => {
      const more = [
        { key: "partial_trigger", group: "triggers", default: "N" },
        { key: "vehicle_throttle", group: "extras", default: "W" },
        { key: "vehicle_brake", group: "extras", default: "S" },
      ];
      const c = H.load_controls();
      c.view.bindings.push(...more.map((a) => ({ action: a.key, keys: [a.default] })));
      return { ...c, actions: [...CT.actions, ...more], presets: [["modern", []], ["classic", CT.classic], ["vodka", CT.classic]] };
    },
    lmb_save_controls: () => H.lmb_load_controls().view,
    lmb_mods: () => ({ files: S.lmbMods, vise: false, shared: ["shared-overlay.dll"] }),
    lmb_mod_install: () => [],
    lmb_mod_set: ({ id, on }) => {
      S.lmbMods.find((m) => m.id === id).on = on;
      return null;
    },
    lmb_mod_remove: ({ id }) => {
      S.lmbMods = S.lmbMods.filter((m) => m.id !== id);
      return "D:\\Games\\larp-more-better\\launcher-backups\\mods\\1";
    },
    lmb_backups: () => ({ list: S.lmbBackups, export_default: "larp-more-better-backup.zip" }),
    lmb_restore: () => "D:\\Games\\larp-more-better\\launcher-backups\\1",
    lmb_export: () => 7,
    lmb_import: () => S.lmbBackups[0].id,
    lmb_drive_upload: () => "larp-more-better-backup.zip",
    lmb_drive_list: () => [{ id: "l1", name: "larp-more-better-backup.zip", size: 1810432, createdTime: iso(93600) }],
    lmb_drive_get: () => S.lmbBackups[0].id,
    lmb_drive_delete: () => null,
    // ?share=ask: the saves of both engines differ; ?share=failed: they cannot be synced
    share_state: () => ({ available: q.get("lmb") !== "none", enabled: true, at: Math.floor(Date.now() / 1000) - 7200 }),
    share_set: () => null,
    share_sync: ({ choice }) => {
      const side = (files, size, ago) => ({ files, size, newest: Math.floor(Date.now() / 1000) - ago });
      if (q.get("share") === "failed") return { status: "failed", error: "larp-more-better has not finished an exchange of saves of its own", outcome: null };
      if (q.get("share") === "ask" && !choice)
        return { status: "ask", error: null, outcome: { from: null, seen: "1", larp: side(12, 4400000, 90000), lmb: side(14, 4600000, 7200) } };
      return { status: "off", error: null, outcome: null };
    },
    share_settings_offer: () =>
      q.get("engine") === "lmb"
        ? { rows: [{ key: "upscaler_mode", id: "graphics.upscaler_mode", larp: null, from: "quality", to: "perf" }, { key: "frame_rate", id: "display.frame_rate", larp: null, from: "0", to: "60" }], skipped: ["frame_generator"] }
        : { rows: [{ key: "upscaler_mode", id: "", larp: { store: "settings", section: "picture", key: "upscaler_mode", value: "balanced" }, from: "quality", to: "balanced" }], skipped: ["display_mode"] },
    share_settings_larp: () => null,
    lmb_save_settings: ({ changes }) => {
      for (const c of changes) S.lmb.options.find((o) => o.id === c.id).value = c.value;
      return null;
    },
    list_runtimes: () => ({
      mfg_unlocker: false,
      runtimes: [
        { id: "d3d12", name: "Direct3D 12 Agility SDK", version: "1.620.2", dir: "bin/D3D12", state: "verified", missing: [], different: [], included: true, recommended: true, download: 0, removable: false },
        { id: "fsr", name: "AMD FidelityFX", version: "2.4.0", dir: "bin/fsr", state: "verified", missing: [], different: [], included: true, recommended: true, download: 0, removable: false },
        { id: "dlss", name: "NVIDIA DLSS", version: "310.9.16", dir: "bin/dlss", state: "verified", missing: [], different: [], included: true, recommended: true, download: 0, removable: false },
        { id: "dlss-rr", name: "NVIDIA DLSS Ray Reconstruction", version: "310.9.16", dir: "bin/dlss", state: "verified", missing: [], different: [], included: true, recommended: true, download: 0, removable: false },
        { id: "dlss-fg", name: "NVIDIA DLSS Frame Generation", version: "310.9.16", dir: "bin/dlss", state: "verified", missing: [], different: [], included: true, recommended: true, download: 0, removable: false },
        { id: "sdl3", name: "SDL3", version: "3.4.20", dir: "bin", state: "missing", missing: ["SDL3.dll"], different: [], included: false, recommended: false, download: 1166032, removable: false },
        { id: "streamline", name: "NVIDIA Streamline", version: "2.14.16", dir: "bin/streamline", state: "missing", missing: ["sl.interposer.dll", "sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll", "nvngx_dlssg.dll"], different: [], included: false, recommended: false, download: 276016170, removable: false },
      ],
    }),
    rebar_check: () => ({
      detected: {
        status: "on",
        bar1_mib: 16384,
        method: "nvapi",
        gpu: "NVIDIA GeForce RTX 4080 SUPER",
        vendor: "nvidia",
        cpu: "AMD Ryzen 7 7800X3D 8-Core Processor",
        board: {
          manufacturer: "ASUSTeK COMPUTER INC.",
          product: "ROG STRIX B650E-F GAMING WIFI",
          bios_vendor: "American Megatrends Inc.",
          bios_version: "3040",
          bios_date: "2026-08-14",
          system_manufacturer: "ASUS",
          system_product: "System Product Name",
        },
        firmware: "uefi",
      },
      assessment: { possible: "yes", gpu: "yes", cpu: "yes", reasons: [], steps: [], bios_update_hint: false },
      board_vendor: "asus",
      link_host: null,
    }),
    pagefile_check: () => ({
      detected: {
        ram_mib: 32768,
        commit_limit_mib: 81920,
        commit_now_mib: 21210,
        commit_peak_mib: 38400,
        setting: { kind: "automatic" },
        allocated: [{ drive: "C", mib: 49152 }],
        system_drive: "C",
        drive_free_mib: 612000,
        drive_total_mib: 1907000,
      },
      assessment: { state: "ok", target_commit_mib: 65536, effective_mib: 49152, pending_restart: false, recommended: null, wanted: null, room_mib: 612000 },
      manual: false,
      warning: null,
    }),
    list_gamepads: () => [{ kind: "xbox", name: "Xbox Wireless Controller", connection: "bluetooth", battery: "full" }],
    ai_agents_list: () => [
      {
        id: "claude",
        name: "Claude Code",
        provider: "Anthropic",
        found: true,
        path: `${USER}\\.local\\bin\\claude.exe`,
        version: "2.4.1",
        install: ["npm install -g @anthropic-ai/claude-code"],
        docs: "https://docs.anthropic.com/claude-code",
        enabled: true,
        is_default: true,
      },
      {
        id: "gemini",
        name: "Gemini CLI",
        provider: "Google",
        found: true,
        path: `${USER}\\AppData\\Roaming\\npm\\gemini.cmd`,
        version: "0.21.0",
        install: ["npm install -g @google/gemini-cli"],
        docs: "https://github.com/google-gemini/gemini-cli",
        enabled: true,
        is_default: false,
      },
      {
        id: "codex",
        name: "Codex CLI",
        provider: "OpenAI",
        found: false,
        path: null,
        version: null,
        install: ["npm install -g @openai/codex"],
        docs: "https://github.com/openai/codex",
        enabled: false,
        is_default: false,
      },
    ],
    ai_agents_set: (a) => ({ enabled: a.enabled || [], default: a.default || null }),
    ai_help_prompt: () => "demo build prompt",
    ai_perf_prompt: () => "demo perf prompt",
    ai_run: (a) => runAi(a.run, a.prompt),
    ai_parse_answer: (a) => {
      const text = String(a.text || "");
      const has = /larp-changes/i.test(text);
      return {
        markdown: text.replace(/```\s*larp-changes[\s\S]*?(```|$)/i, "").trimEnd(),
        changes: has
          ? [
              {
                store: "settings",
                section: "picture",
                key: "texture_detail",
                id: "g|picture|texture_detail",
                label: LANG === "de" ? "Texturdetails" : "Texture detail",
                value: "1 level down",
                current: "default",
                why: LANG === "de" ? "Der Streaming-Pool war voll (37 abgelehnte Anfragen)." : "The streaming pool was full (37 refused requests).",
              },
            ]
          : [],
        dropped: [],
        error: null,
      };
    },
    ai_instructions: () => ({ markdown: "# larp Launcher\n\nDemo instructions.", user: "", max: 4000 }),
    ai_user_instructions_set: (a) => a.text || "",
    adapted_reset: () => 0,
    open_support_link: () => null,
    ai_cancel: () => null,
    backup_info: () => ({
      export_default: `${USER}\\Documents\\larp-backup-2026-12-09.zip`,
      backups_dir: `${LARP}\\backups`,
      auto: { enabled: true, dir: `${USER}\\OneDrive\\Backups\\larp`, parts: { settings: true, saves: true } },
      last: { at: NOW - 2 * 3600, kind: "drive" },
    }),
    gdrive_info: () => ({ available: true, connected: true, email: "player@example.com", auto: true, signing_in: false, keep: 10 }),
    gdrive_list: () => driveFiles(),
    gdrive_backup_now: async (a) => {
      await pause(window.__shots.driveDelay);
      const item = driveItem("f" + Date.now(), 0, a.label || null, "manual", 18_500_000);
      item.createdTime = iso(0);
      S.driveFiles = [item, ...driveFiles()];
      return { name: item.name, id: item.id, files: 214, deleted: 0 };
    },
    gdrive_set_keep: () => null,
    gdrive_set_auto: () => null,
    cache_info: () => ({
      default_path: `${USER}\\Documents\\larp-cache-backups`,
      gpu: { name: "NVIDIA GeForce RTX 4080 SUPER", vendor_id: 4318, device_id: 9890, driver: "566.36", driver_raw: "32.0.15.6636" },
      larp: { version: "v1.3.0", commit: "8c41f0e", local_build: false, cache_same_as: [] },
      defaults: ["pipelines", "dstorage"],
      drive_limit_mb: 10240,
    }),
    cache_sizes: () => [
      { name: "pipelines", exists: true, bytes: 1_840_000_000, files: 3 },
      { name: "dstorage", exists: true, bytes: 5_358_000_000, files: 39620 },
      { name: "shaders", exists: true, bytes: 412_000_000, files: 86 },
      { name: "images", exists: true, bytes: 96_000_000, files: 212 },
    ],
    cache_copy_check: () => ({
      available: true,
      bytes: 2_252_000_000,
      files: 89,
      need: 2_477_200_000,
      free: 1_610_000_000_000,
      space_ok: true,
      driver: { fits: true, recorded: ["566.36"], current: "566.36" },
      larp: { version: "v1.3.0", commit: "8c41f0e", local_build: false, cache_same_as: [] },
    }),
    cache_drive_gate: (a) => ({ ok: true, reason: null, size: a.size || 0, limit: 10240 * 1048576, free: 1_610_000_000_000, total: 2_000_000_000_000 }),
    gdrive_cache_list: () => [],
    debug_state: () => ({
      installed: true,
      enabled: false,
      options: [],
      session: null,
      screenshots: [],
      issue_allowed: true,
      repo: "larpcity/larp",
      bundle_default: `${USER}\\Desktop\\larp-debug.zip`,
    }),
    logs_list: LOG_ENTRIES,
    logs_read: (a) => {
      const text = a.id === "logs/play.log" ? PLAY_LOG : "";
      return { text, start: 0, end: text.length, size: text.length };
    },
    logs_follow: () => 7,
    logs_unfollow: () => null,
    perf_analyze: PERF,
    // one screen: the choice stays hidden in the pictures; ?scene=screens shows it
    screens: () => ({
      screens: [
        { id: "A", name: "Monitor", x: 0, y: 0, width: 5120, height: 1440, primary: true, hdr_on: true, sizes: ["5120x1440"], auto: "5120x1440" },
        { id: "B", name: "TV", x: 5120, y: 0, width: 3840, height: 2160, primary: false, hdr_on: false, sizes: ["3840x2160", "2560x1440", "1920x1080", "1664x936", "1280x720"], auto: "3840x2160" },
      ].slice(0, new URLSearchParams(location.search).get("scene") === "screens" ? 2 : 1),
      chosen: null,
    }),
    screen_set: () => null,
    presentmon_state: () => ({
      enabled: false,
      installed: false,
      version: "2.6.1",
      license: "MIT",
      project: "https://github.com/GameTechDev/PresentMon",
      url: "https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe",
      size: 980320,
      dir: `${USER}\\AppData\\Roaming\\larp-launcher\\tools\\presentmon`,
    }),
    diag_default_path: () => `${USER}\\Documents\\larp-diagnostics-2026-12-09.zip`,
    // the "Report values" card (src/diag.rs report_values), for a picture of it
    diag_export: (a) => {
      const v = (id, value, note) => ({ id, value, flag: null, word: null, note: note || null });
      const flag = (id, on, note) => ({ id, value: null, flag: on, word: null, note });
      return {
        path: a.path,
        files: 6,
        frametimes: "frametimes/2026-12-09_102100.csv",
        screenshots: 2,
        values: [
          v("build", "v1.3.0 (Release) · v1.3.0 (8c41f0e123)"),
          v("launcher", "0.5.6"),
          v("pc", "NVIDIA GeForce RTX 4080 SUPER (driver 32.0.15.6636 (NVIDIA 566.36)), AMD Ryzen 7 7800X3D 8-Core Processor, 32 GB RAM, Windows 11 Pro 26100 (64-bit)"),
          v("resolution", "2560x1440", "settings_log"),
          v("upscaler", "dlss · quality", "settings_log"),
          v("frame_generation", "off", "settings_log"),
          v("frame_rate", "60", "settings_log"),
          flag("ray_tracing", true, "ray_tracing"),
          { id: "stage", value: null, flag: null, word: "input", note: "stage" },
          v("minutes", "42", "minutes_launcher"),
          v("crashes", "0", "crashes"),
          v("exit_code", "0"),
          v("fps_avg", "58.9", "fps_windows"),
          v("fps_low", "41.0", "fps_low"),
          v("fps_low1", "44.2", "fps_low1"),
          v("fps_high", "60.1", "fps_high"),
          v("vram", "11.2", "vram"),
          v("ram", "9.8", "ram"),
          flag("vram_full", false, "vram_full"),
          flag("ram_full", false, "ram_full"),
          v("hitches", "2 / 48", "hitches"),
          v("frametimes", "frametimes/2026-12-09_102100.csv", "frametimes"),
          v("screenshots", "2", "screenshots"),
        ],
      };
    },
    start_build: () => {
      runBuild();
      return true;
    },
    start_install: () => {
      runBuild();
      return true;
    },
    mod_catalog: () => [
      { name: "Sample Menu", repo: "someone/sample-menu", url: "https://github.com/someone/sample-menu", category: "menus", images: [], summary: "An example entry: a menu with a few switches.", installable: true, curated: false },
      { name: "Sample Radio", repo: "gitlab.com/someone/sample-radio", url: "https://gitlab.com/someone/sample-radio", category: "fun", images: [], summary: "An example entry: your own music in the car.", installable: true, curated: false },
      { name: "Sample Co-op", repo: "codeberg.org/someone/sample-coop", url: "https://codeberg.org/someone/sample-coop", category: "multiplayer", images: [], summary: "An example entry: a program of its own.", installable: false, curated: false },
    ],
    cancel_job: () => null,
    // ?scene=crash: a lost NVIDIA card whose larp.exe is in another program's driver profile
    crash_report: () =>
      new URLSearchParams(location.search).get("scene") === "crash"
        ? {
            exit_code: -2005270523,
            cause: {
              title: "GPU device removed (driver reset)",
              fix: "The fix in the launcher's language comes from the backend.",
              command: "& 'C:\\Games\\larp\\bin\\larp.exe' nv-profile --mb 2048 --allow-existing-profile",
            },
            prompt: "=== larp crash report ===",
          }
        : null,
    uninstall_size: () => 0,
  };

  // Actions the screenshots never take (dialogs, opening folders and links, installs,
  // deletions): they answer null on purpose. A command neither here nor in H is reported by
  // make_shots.py, so a new command of the UI gets noticed (and a handler if a page needs it).
  const NULL_OK = [
    "ai_open_docs", "backup_export", "backup_import", "backup_preview", "cache_cancel", "cache_preview",
    "create_installation", "custom_mod_lookup", "debug_bundle", "debug_report", "gdrive_cache_delete",
    "gdrive_cache_download", "gdrive_cancel_sign_in", "gdrive_delete", "gdrive_download",
    "gdrive_set_cache_limit", "gdrive_sign_in", "gdrive_sign_out", "install_launcher_update",
    "install_prereq_with_winget", "issue_draft", "logs_mask", "logs_open_folder", "logs_save",
    "move_load_order", "move_vise_load_order", "open_backup_folder", "open_branch_page", "open_build_folder", "open_chat",
    "open_catalog_link", "open_custom_mod_link", "open_install_folder", "open_installation_folder", "open_issue",
    "open_launcher_release", "open_mod_link", "open_prereq_link", "open_rebar_link", "open_runtime_link", "open_saves_folder",
    "open_vise_link", "pagefile_apply", "pagefile_restart", "play", "presentmon_disable", "presentmon_enable", "plugin:dialog|open", "plugin:dialog|save",
    "quit_launcher", "remove_installation", "rename_installation", "save_controls", "set_auto_backup",
    "set_custom_plugin_enabled", "set_debug_mode", "set_default_installation", "set_game_dir", "set_larp_dir",
    "set_vise_enabled", "set_vise_script_enabled", "start_mod_delete", "start_mod_install", "start_runtime_install", "start_runtime_delete", "start_uninstall",
    "suggest_installation", "suggest_target", "uninstall_inventory", "use_installation",
  ];
  for (const c of NULL_OK) if (!(c in H)) H[c] = () => null;

  /* ---------- the fake Tauri ---------- */

  const listeners = {};
  const calls = [];
  const unknown = new Set();
  function emit(ev, payload) {
    for (const cb of listeners[ev] || []) {
      try {
        cb({ event: ev, payload, id: 0 });
      } catch (e) {
        console.error(e);
      }
    }
  }
  async function invoke(cmd, args) {
    calls.push(cmd);
    if (!(cmd in H)) {
      unknown.add(cmd);
      return null;
    }
    const h = H[cmd];
    const v = typeof h === "function" ? await h(args || {}) : h;
    return v === undefined || v === null ? null : JSON.parse(JSON.stringify(v));
  }
  window.__TAURI__ = {
    core: { invoke, convertFileSrc: (p) => p },
    event: {
      listen: (ev, cb) => {
        (listeners[ev] = listeners[ev] || []).push(cb);
        return Promise.resolve(() => {});
      },
      emit: (ev, payload) => {
        emit(ev, payload);
        return Promise.resolve();
      },
    },
  };
  window.__shots = { emit, calls, unknown, listeners, handlers: H, state: S, manual: false, open: openGate, liveLines, pending: () => Object.keys(gates), lineDelay: 60, aiDelay: 180, driveDelay: 900 };
})();
