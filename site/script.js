/* larp Launcher website – small progressive enhancements:
   EN/DE text toggle, latest release tag from the GitHub API, screenshot swap, roadmap timeline,
   scroll reveal. The page is complete in English without this file. */
/* Donate link: set to e.g. https://buymeacoffee.com/<name> or https://ko-fi.com/<name>.
   While empty, the coffee button and every donate mention stay hidden. */
const DONATE_URL = "https://buymeacoffee.com/jonathansigg";
/* Showcase video per page language (YouTube). While a language has none, the English one is used;
   while both are empty, the video link stays hidden. Plain links: nothing loads from YouTube until a click. */
const VIDEO_URLS = { en: "https://youtu.be/qzuQIaUhyvw", de: "https://youtu.be/4ZVhTLOu0Yc" };

(function () {
  "use strict";

  var REPO = "jonathansigg/larp-launcher";
  var LANG_KEY = "larp-site-lang";
  var VER_KEY = "larp-site-version";

  /* German texts. English lives in index.html and is read from the DOM at start. */
  var DE = {
    "doc.title": "larp Launcher für Windows und Linux – larp installieren, aktualisieren und modden",
    "doc.desc": "larp Launcher ist eine kostenlose, quelloffene, portable App für Windows und Linux, die larp installiert, aktualisiert und startet, Einstellungen und Steuerung bearbeitet und Mods verwaltet. Inoffizielles Community-Tool.",
    "skip": "Zum Inhalt springen",
    "brand.aria": "larp Launcher – Startseite",
    "nav.label": "Hauptmenü",
    "nav.features": "Funktionen",
    "nav.backup": "Sicherung",
    "nav.how": "So geht’s",
    "nav.shots": "Screenshots",
    "nav.roadmap": "Roadmap",
    "nav.faq": "FAQ",
    "nav.support": "Unterstützen",
    "cta.star": "Stern auf GitHub geben",
    "hero.purpose": "<strong>Der larp Launcher ist eine kostenlose Desktop-App für Windows und Linux</strong>, die das quelloffene Projekt larp installiert, aktualisiert und konfiguriert und deine Spieleinstellungen und Spielstände sichert.",
    "bk.kicker": "Sicherung &amp; Cloud",
    "bk.title": "Deine Spielstände sicher in deinem eigenen Google Drive",
    "bk.sub": "Sichere deine larp-Einstellungen und Spielstände in deinem eigenen Google Drive und stelle sie wieder her – mit einem Klick oder nach jeder Spielsitzung. Kostenlos und ohne Server von uns dazwischen.",
    "bk.p1": "<strong>Kostenlos, in deinem eigenen Drive.</strong> Mit Google anmelden, und deine Sicherungen gehen direkt von deinem PC in dein Drive. Kein Konto bei uns, kein Server von uns.",
    "bk.p2": "<strong>Mehrere Sicherungen, mit Bezeichnung.</strong> „Vor dem Finale“, „100 % Sammelobjekte“ – jede lässt sich mit zwei Klicks wiederherstellen.",
    "bk.p3": "<strong>5, 10, 20, 50 oder alle behalten.</strong> Ältere Sicherungen wandern von selbst in den Drive-Papierkorb; solche mit Bezeichnung bleiben immer.",
    "bk.p4": "<strong>Automatisch nach jeder Sitzung.</strong> In Google Drive oder in einen beliebigen Ordner – OneDrive, Dropbox oder ein USB-Laufwerk.",
    "bk.p5": "<strong>Export &amp; Import als Zip.</strong> Du wählst, was hinein soll: Einstellungen, Spielstände und auch den Shader-Cache – praktisch für einen neuen PC oder eine Neuinstallation.",
    "bk.google": "So funktioniert der Zugriff auf Google Drive",
    "shot.backup.cap": "Sicherung: Google Drive, Bezeichnungen, Behalten, Wiederherstellen",
    "shot.backup.img": "Seite Sicherung: bei Google Drive angemeldet, jetzt sichern mit Bezeichnung, die Liste der Sicherungen",
    "bk.1": "Nutzt Google-Anmeldung und nur die Berechtigung <code>drive.file</code>. Die App sieht und ändert nur die Sicherungsdateien, die sie selbst angelegt hat, in einem Ordner namens „larp Launcher Backups“. Deine übrigen Drive-Dateien kann sie nicht sehen.",
    "bk.2": "Deine Daten gehen direkt von deinem PC in dein eigenes Google Drive. Es gibt keinen Server von uns dazwischen, nichts wird mit anderen geteilt, und nichts wird für Werbung oder KI verwendet.",
    "bk.3": "Der Launcher erzeugt keine Bilder und nutzt keine KI auf Google-Daten.",
    "bk.4": "Das Abmelden im Launcher widerruft seinen Zugriff. Die Funktion ist aus, bis du sie einschaltest.",
    "bk.policy": "Die Nutzung von Informationen, die von Google-APIs stammen, durch den larp Launcher entspricht der <a href=\"https://developers.google.com/terms/api-services-user-data-policy\" rel=\"noopener\">Google API Services User Data Policy</a>, einschließlich der Limited-Use-Anforderungen.",
    "bk.privacy": "Datenschutzerklärung",
    "bk.terms": "Nutzungsbedingungen",
    "sup.kicker": "Unterstützen",
    "sup.title": "Gefällt dir der Launcher?",
    "sup.text": "Der larp Launcher ist kostenlos und quelloffen und bleibt es auch. Wenn du helfen möchtest, gib dem Projekt auf GitHub einen Stern, teile es oder melde Fehler.",
    "sup.donate": "Du kannst mir auch einen Kaffee spendieren – ganz freiwillig.",
    "sup.star.d": "Hilft anderen, es zu finden.",
    "sup.share": "Teilen",
    "sup.share.d": "Erzähl Freunden davon.",
    "sup.bug": "Fehler melden",
    "sup.bug.d": "Eröffne ein Issue auf GitHub.",
    "sup.coffee": "Spendier mir einen Kaffee",
    "sup.coffee.d": "Freiwillig – der Launcher bleibt kostenlos.",
    "footer.coffee": "☕ Spendier mir einen Kaffee",
    "share.copied": "Link kopiert",
    "share.failed": "Kopieren nicht möglich – bitte die Adresse manuell kopieren.",
    "share.title": "larp Launcher",
    "lang.label": "Sprache",
    "gh.aria": "Quellcode auf GitHub",
    "hero.eyebrow": "Kostenlos &amp; Open Source · Windows 10/11 · Linux",
    "hero.title1": "larp installieren, einstellen, modden.",
    "hero.title2": "Eine kleine App.",
    "hero.lead": "Der larp Launcher installiert, aktualisiert und baut larp – das Community-Projekt, das ein Konsolenspiel auf dem PC laufen lässt –, startet es, bearbeitet Einstellungen und Steuerung, verwaltet deine Mods und sichert deine Spielstände in deinem eigenen Google Drive. Eine einzige portable Datei, nichts zu installieren.",
    "cta.download": "Für Windows herunterladen",
    "cta.linux": "Für Linux herunterladen",
    "dl.other.linux": "Auch für Linux",
    "dl.other.windows": "Auch für Windows",
    "cta.demo": "Im Browser ausprobieren",
    "cta.github": "Auf GitHub ansehen",
    "dl.count": "{n} Downloads",
    "ver.fallback": "Neueste Version auf GitHub",
    "ver.latest": "{v} · aktuell",
    "meta.license": "GPL-3.0",
    "meta.portable": "Eine portable Datei",
    "meta.backup": "Google-Drive-Sicherung",
    "meta.langs": "5 Sprachen",
    "shot.soon": "Screenshot folgt",
    "shot.start.alt": "Screenshot-Platzhalter: die Startseite des Launchers",
    "shot.start.cap": "Start: Spielen, Eingabemodus, ohne Mods starten, Absturzhilfe",
    "shot.start.img": "Startseite: Eingabemodus, Optionen und Spielen",
    "shot.demo.img": "Ein kurzer Rundgang durch den Launcher: Startseite, Google-Drive-Sicherung, Quelle, Grafikeinstellungen, Logs mit KI-Analyse und die Seite System",
    "shot.demo.cap": "Ein kurzer Rundgang: spielen, sichern, bauen, einstellen, analysieren",
    "video.link": "▶ Video-Rundgang ansehen (1 Min.)",
    "disclaimer.short": "<strong>Inoffizielles Community-Tool.</strong> Nicht mit LarpCity oder dem Publisher des Spiels verbunden und nicht von ihnen unterstützt. Du brauchst eine eigene legale Kopie des Spiels; der Launcher stellt sie nicht bereit.",
    "features.kicker": "Funktionen",
    "features.title": "Alles rund um larp an einem Ort",
    "features.sub": "Keine Skripte, kein Dateien-Suchen. Der Launcher erledigt das Lästige und sichert, was er ersetzt.",
    "f.install.t": "Installieren &amp; aktualisieren",
    "f.install.d": "Wähle eine fertige larp-Version – Größe, Release-Notes und Prüfsumme werden geprüft – oder aktualisiere mit einem Klick. Jede Installation sichert, was sie ersetzt; „Vorherige Version wiederherstellen“ holt es zurück.",
    "f.build.t": "Jeden Branch bauen",
    "f.build.d": "Baue einen larp-Branch mit git und Rust auf deinem PC. Wähle weitere Branches (Forks) aus einer durchsuchbaren Liste mit Checkboxen, mehrere auf einmal, oder füge GitHub-Links in beliebiger Form ein. Der verwaltete Build-Ordner öffnet sich mit einem Klick, und ein Hinweis sagt dir, wenn sich die Quelle geändert hat und neu gebaut werden sollte.",
    "f.settings.t": "Einstellungen, die man versteht",
    "f.settings.d": "Alle Grafik- und Anzeigeoptionen in deiner Sprache, jede mit Standardwert und Zurücksetzen. Die eigenen Werte des Spiels sind vorausgewählt und mit einem orangen „Spiel“-Tag markiert, der Upscaler zeigt seine interne Renderauflösung, und es schlägt Einstellungen für deine GPU vor.",
    "f.controls.t": "Tastenbelegung",
    "f.controls.d": "Belege Tasten für Maus und Tastatur, stelle die Mausempfindlichkeit ein und speichere Profile – ohne ini-Dateien von Hand zu bearbeiten.",
    "f.mods.t": "Mods mit einem Klick",
    "f.mods.d": "Finde Community-Mods mit Bildern, Kategorien und Suche, oder füge eine beliebige Git-Adresse hinzu – auch VISE-Plugins wie Charakter-Editoren, jedes mit Schalter. Installieren, aktualisieren und löschen mit einem Klick; nennt der Autor eine Prüfsumme, wird sie geprüft.",
    "f.vise.t": "VISE &amp; Ladereihenfolge",
    "f.vise.d": "Installiert den Script-Extender VISE als Paket mit eigenem Ein/Aus-Schalter, verwaltet seine Skripte mit je einem Schalter und warnt vor Hotkey-Konflikten (der Demo-Trainer ist standardmäßig aus) und legt die Ladereihenfolge für den <code>mods</code>-Ordner und für VISE-Plugins fest – Dateien, die ihren Namen brauchen, werden nie umbenannt.",
    "f.crash.t": "Absturzhilfe &amp; KI fragen",
    "f.crash.d": "Nach einem Absturz siehst du den Exit-Code und bekannte Lösungen. Nach jeder fehlgeschlagenen Aktion baut „KI um Hilfe bitten“ einen fertigen Prompt zum Einfügen, ohne Benutzer- und PC-Namen. Es wird nie etwas automatisch gesendet.",
    "f.self.t": "Selbst-Update &amp; saubere Deinstallation",
    "f.self.d": "Ein „Nach Updates suchen“ prüft larp, deine Mods und den Launcher selbst (gegen seine .sha256 geprüft). Der Deinstaller listet jedes Element mit Pfad und Größe und behält deine Spielstände.",
    "f.lang.t": "Spricht deine Sprache",
    "f.lang.d": "Deutsch, Englisch, Spanisch, Französisch und brasilianisches Portugiesisch – auch die Einstellungstexte des Spiels.",
    "how.kicker": "So geht’s",
    "how.title": "In drei Schritten vom Download zum Spielen",
    "how.1.t": "Herunterladen &amp; starten",
    "how.1.d": "Lade <code>larp-launcher.exe</code> herunter und starte sie. Kein Installer – es ist eine einzige portable Datei, und sie aktualisiert sich selbst. Unter Linux: Archiv entpacken und <code>larp-launcher</code> starten; Updates gehen dort vorerst von Hand. Auf der Releases-Seite liegt daneben eine <code>.sha256</code>-Datei.",
    "how.2.t": "larp installieren",
    "how.2.d": "Öffne <strong>Quelle</strong>, wähle eine Version (oder einen Branch zum Bauen) und klicke auf Installieren. Der Launcher lädt herunter, prüft und richtet alles ein.",
    "how.3.t": "Spielordner wählen &amp; spielen",
    "how.3.d": "Der Launcher sucht deine eigene Kopie des Spiels an den üblichen Orten. Dann auf <strong>Spielen</strong>. Der allererste Start kompiliert Shader und kann 10–60 Minuten dauern – das ist normal.",
    "how.guide": "Schritt für Schritt mit allen Befehlen, für Windows und Linux: <a href=\"https://github.com/jonathansigg/larp-launcher/blob/master/docs/install/de.md\">Installationsanleitung</a>.",
    "shots.kicker": "Screenshots",
    "shots.title": "Ein genauerer Blick",
    "shots.sub": "Dunkel, ruhig und schnell – derselbe Look wie die App selbst.",
    "shot.source.alt": "Screenshot-Platzhalter: die Seite Quelle",
    "shot.source.cap": "Quelle: Release oder Branch, Erweiterungen aus jedem Fork",
    "shot.source.img": "Seite Quelle: das offizielle Repository gesperrt, Release oder Branch, Erweiterungen nach Repository gruppiert",
    "shot.settings.alt": "Screenshot-Platzhalter: die Seite Grafik &amp; Anzeige",
    "shot.settings.cap": "Grafik &amp; Anzeige: Spielwerte, empfohlene Werte, Suche",
    "shot.settings.img": "Grafik- und Anzeigeeinstellungen: eine Auswahl mit markiertem empfohlenem Wert",
    "shot.mods.alt": "Screenshot-Platzhalter: die Seite Mods",
    "shot.mods.cap": "Mods: Katalog, eigene Mods, VISE, Ladereihenfolge",
    "shot.mods.img": "Seite Mods: kuratierte Mods, VISE und seine Skripte, eigene Mods",
    "shot.controls.alt": "Screenshot-Platzhalter: die Seite Steuerung",
    "shot.controls.cap": "Steuerung: Tastenbelegung, Empfindlichkeit, Profile",
    "shot.controls.img": "Seite Steuerung: Tastenbelegung für Maus und Tastatur",
    "shot.logs.cap": "Logs: Live-Ansicht und Leistungsanalyse mit Tipps",
    "shot.logs.img": "Seite Logs: Leistungsanalyse von play.log mit FPS, Bildraten-Kurve und Befunden",
    "shot.system.cap": "System: Resizable BAR, Auslagerungsdatei, KI-Assistenten",
    "shot.system.img": "Seite System: Systemcheck, Resizable BAR aktiv, Auslagerungsdatei passt",
    "rm.kicker": "Roadmap",
    "rm.title": "Was als Nächstes kommt",
    "rm.sub": "Was fertig ist, woran gearbeitet wird und was später kommt. Pläne können sich ändern – nichts hier ist ein Versprechen oder ein Termin.",
    "rm.ideas": "Ideen und Wünsche: <a href=\"https://github.com/jonathansigg/larp-launcher/issues\">eröffne ein Issue auf GitHub</a>.",
    "faq.kicker": "FAQ",
    "faq.title": "Fragen &amp; Antworten",
    "faq.safe.q": "Ist das sicher?",
    "faq.safe.a": "<p>Der Launcher ist Open Source, jeder kann nachlesen, was er tut. Zu jedem Release gibt es neben der exe eine <code>.sha256</code>-Datei – vergleiche sie vor dem Start. Downloads von larp und Mods werden gegen Größe und Prüfsumme geprüft, und alles, was der Launcher ersetzt, wird vorher gesichert.</p><p>Die exe ist nicht code-signiert, daher warnt Windows SmartScreen eventuell vor einem unbekannten Herausgeber. Klicke auf „Weitere Informationen“ und dann „Trotzdem ausführen“, wenn du dem Download vertraust. Mods verantworten ihre Autoren: Eine Prüfsumme beweist, dass die Datei die von GitHub veröffentlichte ist, nicht dass sie sicher ist.</p>",
    "faq.game.q": "Brauche ich das Spiel?",
    "faq.game.a": "<p>Ja. Du brauchst eine eigene legale Kopie des Spiels auf diesem PC. Der Launcher stellt das Spiel nicht bereit, lädt es nicht herunter und schaltet nichts frei – er richtet nur larp ein und startet es.</p>",
    "faq.official.q": "Ist das offiziell?",
    "faq.official.a": "<p>Nein. Der larp Launcher ist ein unabhängiges Community-Tool. Er ist nicht mit LarpCity oder dem Publisher des Spiels verbunden und wird nicht von ihnen unterstützt, und dies ist nicht die Website des larp-Projekts. larp selbst findest du unter <a href=\"https://git.larpcity.xyz/larpcity/larp\">git.larpcity.xyz/larpcity/larp</a>.</p>",
    "faq.langs.q": "Welche Sprachen spricht er?",
    "faq.langs.a": "<p>Deutsch, Englisch, Spanisch, Französisch und brasilianisches Portugiesisch. Du kannst jederzeit in der Seitenleiste wechseln. Übersetzungen sind auf GitHub willkommen.</p>",
    "faq.req.q": "Was brauche ich zum Ausführen?",
    "faq.req.a": "<p>Windows 10 oder 11 (x64) mit der WebView2-Runtime, die aktuelles Windows 11 und die meisten aktualisierten Windows-10-Systeme schon haben. Um einen Branch aus dem Quellcode zu bauen, brauchst du zusätzlich git, Rust und die MSVC Build Tools – die Seite Quelle verlinkt jedes davon.</p><p><strong>Linux:</strong> ein 64-Bit-Desktop mit WebKitGTK 4.1, dazu larps Linux-Version, umu-launcher und winetricks, denn larp läuft über Proton. Noch nicht dabei: einen Branch bauen, Selbst-Update, die Prüfung von Auslagerungsdatei und Resizable BAR und die Frame-Time-Aufnahme.</p>",
    "faq.cost.q": "Kostet das etwas?",
    "faq.cost.a": "<p>Nein. Er ist kostenlos und Open Source unter der Lizenz GPL-3.0-or-later. Fehlerberichte, Übersetzungen und Pull Requests sind willkommen.</p>",
    "cta.title": "Bereit, wenn du es bist.",
    "cta.sub": "Lade die neueste Version herunter – eine Datei, kein Installer.",
    "cta.changelog": "Changelog lesen",
    "footer.license": "Freie Software unter der Lizenz <a href=\"https://github.com/jonathansigg/larp-launcher/blob/master/LICENSE\">GPL-3.0-or-later</a>.",
    "footer.links": "Links",
    "footer.releases": "Releases",
    "footer.source": "Quellcode",
    "footer.issues": "Fehler melden",
    "footer.contrib": "Mitmachen",
    "footer.disclaimer": "Der larp Launcher ist ein unabhängiges, inoffizielles Community-Tool. Er ist nicht mit LarpCity oder dem Publisher des Spiels verbunden und wird nicht von ihnen unterstützt, und dies ist nicht die offizielle larp-Website. Du brauchst eine eigene legale Kopie des Spiels; der Launcher stellt sie nicht bereit. Alle Marken gehören ihren jeweiligen Inhabern."
  };

  /* English strings that are not in the DOM. */
  var EN_EXTRA = {
    "ver.latest": "{v} · latest",
    "share.copied": "Link copied",
    "share.failed": "Could not copy – please copy the address manually.",
    "share.title": "larp Launcher",
    "dl.count": "{n} downloads"
  };

  /* ---------- roadmap data ----------
     Single source for the website timeline. Keep in sync with ROADMAP.md in the repo root:
     to update the roadmap, edit this array (EN + DE per item). status: done | now | next | later.
     Item text may contain <code>; it is our own markup, never user input. */
  var ROADMAP = [
    { status: "done",
      pill: { en: "Done", de: "Fertig" },
      title: { en: "Released in 0.5.0 to 0.5.6", de: "Erschienen in 0.5.0 bis 0.5.6" },
      items: [
        { en: "<strong>larp from its new server</strong>, git.larpcity.xyz; existing folders switch by themselves", de: "<strong>larp vom neuen Server</strong> git.larpcity.xyz; vorhandene Ordner stellen sich selbst um" },
        { en: "<strong>More mods in one click</strong>: zips with a mods folder and its data", de: "<strong>Mehr Mods mit einem Klick</strong>: Zips mit einem mods-Ordner samt Daten" },
        { en: "<strong>Crash help</strong>: the NVIDIA shader heap command that fits your PC", de: "<strong>Absturzhilfe</strong>: der NVIDIA-Befehl für den Shader-Speicher, der zu deinem PC passt" },
        { en: "<strong>Choose the screen</strong> the game opens on, with its own resolution (Windows)", de: "<strong>Bildschirm wählen</strong>, auf dem das Spiel startet, mit eigener Auflösung (Windows)" },
        { en: "<strong>HDR on Linux</strong> (KDE Plasma with Wayland)", de: "<strong>HDR unter Linux</strong> (KDE Plasma mit Wayland)" },
        { en: "<strong>MFG Unlocker</strong> from the Mods page really switches on", de: "<strong>MFG Unlocker</strong> von der Mods-Seite wird wirklich eingeschaltet" },
        { en: "<strong>Prepare the shaders</strong> before you play, with percent and time left", de: "<strong>Shader vorbereiten</strong> vor dem Spielen, mit Prozent und Restzeit" },
        { en: "<strong>Runtimes</strong>: check the graphics files beside larp and fetch missing ones", de: "<strong>Runtimes</strong>: die Grafik-Dateien neben larp prüfen und fehlende holen" },
        { en: "larp's combined releases (v1.3.1 and newer) for AMD and Linux", de: "larps gemeinsame Releases (ab v1.3.1) für AMD und Linux" },
        { en: "An installation guide for Windows and Linux in five languages", de: "Eine Installationsanleitung für Windows und Linux in fünf Sprachen" }
      ] },
    { status: "now",
      pill: { en: "Now", de: "Jetzt" },
      title: { en: "In progress (0.5.x)", de: "In Arbeit (0.5.x)" },
      items: [
        { en: "<strong>larp from GTA HUB's mirror</strong> by default, with a clear message when a server is blocked", de: "<strong>larp standardmäßig vom Spiegel bei GTA HUB</strong>, mit klarer Meldung, wenn ein Server gesperrt ist" },
        { en: "Settings profiles (for example \"Performance\" and \"Quality\") to save and switch between", de: "Einstellungsprofile (zum Beispiel „Leistung“ und „Qualität“) zum Speichern und Wechseln" },
        { en: "Copy the shader cache into an existing installation too", de: "Shader-Cache auch in eine bestehende Installation kopieren" }
      ] },
    { status: "next",
      pill: { en: "Next", de: "Als Nächstes" },
      title: { en: "Planned", de: "Geplant" },
      items: [
        { en: "Steam Deck: try out and adapt the Linux version", de: "Steam Deck: die Linux-Version ausprobieren und anpassen" },
        { en: "Linux: the launcher updates itself", de: "Linux: der Launcher aktualisiert sich selbst" }
      ] },
    { status: "later",
      pill: { en: "Later", de: "Später" },
      title: { en: "Ideas", de: "Ideen" },
      items: [
        { en: "A signed exe, so Windows SmartScreen no longer warns", de: "Eine signierte exe, damit Windows SmartScreen nicht mehr warnt" },
        { en: "A changelog page on the website", de: "Eine Changelog-Seite auf der Website" },
        { en: "Optional direct OneDrive sign-in (free, no own server)", de: "Optionale direkte Anmeldung bei OneDrive (kostenlos, ohne eigenen Server)" }
      ] }
  ];

  function renderRoadmap() {
    var ol = document.getElementById("rm-timeline");
    if (!ol) return;
    var L = lang === "de" ? "de" : "en";
    ol.textContent = "";
    ROADMAP.forEach(function (stage, i) {
      var li = document.createElement("li");
      li.className = "rm-stage rm-" + stage.status;
      var hid = "rm-h-" + i;
      var pill = document.createElement("span");
      pill.className = "rm-pill";
      pill.textContent = stage.pill[L];
      var h = document.createElement("h3");
      h.id = hid;
      h.className = "rm-title";
      h.textContent = stage.title[L];
      var ul = document.createElement("ul");
      ul.className = "rm-items";
      ul.setAttribute("aria-labelledby", hid);
      stage.items.forEach(function (it) {
        var item = document.createElement("li");
        item.innerHTML = it[L]; // our own markup from ROADMAP above
        ul.appendChild(item);
      });
      li.appendChild(pill);
      li.appendChild(h);
      li.appendChild(ul);
      ol.appendChild(li);
    });
  }

  var EN = {};
  var lang = "en";
  var version = null;
  var descMeta = document.querySelector('meta[name="description"]');

  function collectEnglish() {
    EN["doc.title"] = document.title;
    EN["doc.desc"] = descMeta ? descMeta.getAttribute("content") : "";
    document.querySelectorAll("[data-i18n]").forEach(function (el) {
      var k = el.getAttribute("data-i18n");
      if (!(k in EN)) EN[k] = el.innerHTML.trim();
    });
    document.querySelectorAll("[data-i18n-attr]").forEach(function (el) {
      parseAttrs(el).forEach(function (p) {
        if (!(p.key in EN)) EN[p.key] = el.getAttribute(p.attr) || "";
      });
    });
    Object.keys(EN_EXTRA).forEach(function (k) { EN[k] = EN_EXTRA[k]; });
  }

  function parseAttrs(el) {
    return el.getAttribute("data-i18n-attr").split(";").map(function (s) {
      var i = s.indexOf(":");
      return { attr: s.slice(0, i).trim(), key: s.slice(i + 1).trim() };
    }).filter(function (p) { return p.attr && p.key; });
  }

  function t(key) {
    var dict = lang === "de" ? DE : EN;
    return key in dict ? dict[key] : EN[key];
  }

  /* Attribute values come from our own dictionaries; decode the few entities used. */
  function plain(s) {
    return String(s || "").replace(/&amp;/g, "&");
  }

  function applyLang(next) {
    lang = next === "de" ? "de" : "en";
    document.documentElement.lang = lang;
    document.querySelectorAll("a[data-demo]").forEach(function (l) { l.href = "demo/?lang=" + lang; });
    document.title = t("doc.title");
    if (descMeta) descMeta.setAttribute("content", t("doc.desc"));
    document.querySelectorAll("[data-i18n]").forEach(function (el) {
      var v = t(el.getAttribute("data-i18n"));
      if (v != null) el.innerHTML = v; // static strings from this file only
    });
    document.querySelectorAll("[data-i18n-attr]").forEach(function (el) {
      parseAttrs(el).forEach(function (p) {
        var v = t(p.key);
        if (v != null) el.setAttribute(p.attr, plain(v));
      });
    });
    document.querySelectorAll(".lang-toggle button").forEach(function (b) {
      b.setAttribute("aria-pressed", String(b.getAttribute("data-lang") === lang));
    });
    renderVersion();
    renderDownloads();
    renderStars();
    document.querySelectorAll("[data-shot] .win-body img[data-shot-img]").forEach(function (img) {
      img.src = shotSrc(img.getAttribute("data-shot-img"));
    });
    renderRoadmap();
    setupVideo();
    try { localStorage.setItem(LANG_KEY, lang); } catch (e) { /* storage blocked */ }
  }

  /* ---------- latest release tag ---------- */
  function renderVersion() {
    var el = document.getElementById("version-text");
    if (!el) return;
    if (version) {
      el.removeAttribute("data-i18n");
      el.textContent = t("ver.latest").replace("{v}", version);
    } else {
      el.textContent = plain(t("ver.fallback"));
    }
  }

  function validTag(tag) {
    return typeof tag === "string" && /^v?\d+(\.\d+){1,3}([-.+][0-9A-Za-z.-]+)?$/.test(tag) ? tag : null;
  }

  /* the release's .exe asset, so "Download" fetches the file directly (else the release page) */
  function exeUrl(data) {
    var prefix = "https://github.com/" + REPO + "/releases/download/";
    var assets = (data && data.assets) || [];
    var stable = prefix + (data && data.tag_name) + "/larp-launcher.exe";
    for (var j = 0; j < assets.length; j++) {
      if (assets[j] && assets[j].browser_download_url === stable) return stable;
    }
    for (var i = 0; i < assets.length; i++) {
      var u = assets[i] && assets[i].browser_download_url;
      if (typeof u === "string" && /\.exe$/i.test(u) && u.indexOf(prefix) === 0) return u;
    }
    return null;
  }

  function setDownload(url) {
    if (typeof url !== "string" || url.indexOf("https://github.com/" + REPO + "/releases/download/") !== 0) return;
    document.querySelectorAll("a[data-download]").forEach(function (a) { a.href = url; });
  }

  /* the release's Linux archive; without one the button keeps leading to the instructions */
  function setLinux(data) {
    var want = "https://github.com/" + REPO + "/releases/download/" + (data && data.tag_name) + "/larp-launcher-linux-x86_64.tar.gz";
    ((data && data.assets) || []).forEach(function (a) {
      if (a && a.browser_download_url === want) document.querySelectorAll("a[data-download-linux]").forEach(function (l) { l.href = want; });
    });
  }

  /* total downloads of every release's exe and Linux archive (GitHub counts them per asset), cached 1 h */
  var DL_KEY = "larp-site-downloads";
  var downloads = null;
  function renderDownloads() {
    var el = document.getElementById("dl-count");
    if (!el || downloads == null) return;
    var n = downloads.toLocaleString(lang === "de" ? "de-DE" : "en-US");
    el.textContent = t("dl.count").replace("{n}", n);
    el.classList.remove("hidden");
  }
  function loadDownloads() {
    try {
      var c = JSON.parse(localStorage.getItem(DL_KEY) || "null");
      if (c && typeof c.n === "number") { downloads = c.n; renderDownloads(); }
    } catch (e) { /* ignore */ }
    if (!window.fetch) return;
    fetch("https://api.github.com/repos/" + REPO + "/releases?per_page=100", { headers: { Accept: "application/vnd.github+json" } })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (list) {
        if (!Array.isArray(list)) return;
        var n = 0;
        list.forEach(function (rel) {
          ((rel && rel.assets) || []).forEach(function (a) {
            if (a && /\.(exe|tar\.gz)$/i.test(a.name || "") && typeof a.download_count === "number") n += a.download_count;
          });
        });
        downloads = n;
        renderDownloads();
        try { localStorage.setItem(DL_KEY, JSON.stringify({ n: n, at: Date.now() })); } catch (e) { /* ignore */ }
      })
      .catch(function () { /* offline or rate-limited: no count */ });
  }

  /* GitHub star count: cached value shown at once, always refreshed; hidden when unknown or 0 */
  var STAR_KEY = "larp-site-stars";
  var stars = null;
  function renderStars() {
    var show = typeof stars === "number" && stars > 0;
    var txt = show ? "★ " + stars.toLocaleString(lang === "de" ? "de-DE" : "en-US") : "";
    document.querySelectorAll("[data-star-count]").forEach(function (el) {
      el.textContent = txt;
      el.hidden = !show;
    });
  }
  function loadStars() {
    try {
      var c = JSON.parse(localStorage.getItem(STAR_KEY) || "null");
      if (c && typeof c.n === "number") { stars = c.n; renderStars(); }
    } catch (e) { /* ignore */ }
    if (!window.fetch) return;
    fetch("https://api.github.com/repos/" + REPO, { headers: { Accept: "application/vnd.github+json" } })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (d) {
        if (!d || typeof d.stargazers_count !== "number") return;
        stars = d.stargazers_count;
        renderStars();
        try { localStorage.setItem(STAR_KEY, JSON.stringify({ n: stars, at: Date.now() })); } catch (e) { /* ignore */ }
      })
      .catch(function () { /* offline or rate-limited: no count */ });
  }

  /* donate link: elements with data-donate stay hidden until DONATE_URL is set */
  function setupDonate() {
    var url = typeof DONATE_URL === "string" && /^https:\/\//.test(DONATE_URL) ? DONATE_URL : "";
    document.querySelectorAll("[data-donate]").forEach(function (el) {
      if (!url) { el.hidden = true; return; }
      if (el.tagName === "A") el.setAttribute("href", url);
      el.hidden = false;
    });
  }

  /* showcase video: elements with data-video stay hidden until VIDEO_URLS has an address */
  function setupVideo() {
    var ok = function (u) { return typeof u === "string" && /^https:\/\/(youtu\.be|www\.youtube\.com)\//.test(u) ? u : ""; };
    var urls = typeof VIDEO_URLS === "object" && VIDEO_URLS ? VIDEO_URLS : {};
    var url = ok(urls[lang]) || ok(urls.en);
    document.querySelectorAll("[data-video]").forEach(function (el) {
      if (!url) { el.hidden = true; return; }
      var a = el.tagName === "A" ? el : el.querySelector("a");
      if (a) a.setAttribute("href", url);
      el.hidden = false;
    });
  }

  /* share: native share sheet when available, else copy the site URL */
  var shareTimer = null;
  function shareNote(key) {
    var el = document.getElementById("share-status");
    if (!el) return;
    el.textContent = plain(t(key));
    clearTimeout(shareTimer);
    shareTimer = setTimeout(function () { el.textContent = ""; }, 3500);
  }
  function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) return navigator.clipboard.writeText(text);
    return new Promise(function (resolve, reject) {
      var ta = document.createElement("textarea");
      ta.value = text; ta.setAttribute("readonly", ""); ta.style.position = "fixed"; ta.style.opacity = "0";
      document.body.appendChild(ta); ta.select();
      var ok = false;
      try { ok = document.execCommand("copy"); } catch (e) { /* ignore */ }
      document.body.removeChild(ta);
      ok ? resolve() : reject(new Error("copy failed"));
    });
  }
  function setupShare() {
    var btn = document.getElementById("share-btn");
    if (!btn) return;
    btn.addEventListener("click", function () {
      var url = location.origin + location.pathname;
      if (navigator.share) {
        navigator.share({ title: plain(t("share.title")), url: url }).catch(function (e) {
          if (e && e.name === "AbortError") return;
          copyText(url).then(function () { shareNote("share.copied"); }, function () { shareNote("share.failed"); });
        });
        return;
      }
      copyText(url).then(function () { shareNote("share.copied"); }, function () { shareNote("share.failed"); });
    });
  }

  function loadVersion() {
    try {
      var cached = JSON.parse(localStorage.getItem(VER_KEY) || "null");
      if (cached && validTag(cached.tag) && Date.now() - cached.at < 3600 * 1000) {
        version = cached.tag;
        renderVersion();
        setDownload(cached.exe);
        // shown at once, but asked again below so a new release appears right away
      }
    } catch (e) { /* ignore */ }
    if (!window.fetch) return;
    var ctrl = window.AbortController ? new AbortController() : null;
    var timer = ctrl ? setTimeout(function () { ctrl.abort(); }, 6000) : null;
    fetch("https://api.github.com/repos/" + REPO + "/releases/latest", {
      headers: { Accept: "application/vnd.github+json" },
      signal: ctrl ? ctrl.signal : undefined
    })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (data) {
        var tag = data && validTag(data.tag_name);
        if (!tag) return;
        version = tag;
        renderVersion();
        var exe = exeUrl(data);
        setDownload(exe);
        setLinux(data);
        try { localStorage.setItem(VER_KEY, JSON.stringify({ tag: tag, exe: exe, at: Date.now() })); } catch (e) { /* ignore */ }
      })
      .catch(function () { /* offline or rate-limited: keep the fallback text */ })
      .then(function () { if (timer) clearTimeout(timer); });
  }

  /* ---------- screenshots: use assets/shots/<name>.png when the file exists ---------- */
  /* one file per language: assets/shots/<name>-en.png / <name>-de.png */
  function shotSrc(name) { return "assets/shots/" + name + "-" + lang + ".png"; }

  function loadShots() {
    document.querySelectorAll("[data-shot]").forEach(function (fig) {
      var name = fig.getAttribute("data-shot");
      if (!/^[a-z0-9-]+$/.test(name)) return;
      // a screenshot in the markup already: only its language (applyLang swaps it too)
      var own = fig.querySelector("img[data-shot-img]");
      if (own) {
        own.src = shotSrc(name);
        return;
      }
      var probe = new Image();
      probe.onload = function () {
        var body = fig.querySelector(".win-body");
        var win = fig.querySelector(".win");
        if (!body || !win) return;
        var img = document.createElement("img");
        img.src = probe.src;
        img.width = probe.naturalWidth;
        img.height = probe.naturalHeight;
        img.loading = "lazy";
        img.decoding = "async";
        img.setAttribute("data-i18n-attr", "alt:shot." + name + ".img");
        img.setAttribute("data-shot-img", name);
        img.alt = plain(t("shot." + name + ".img"));
        body.insertBefore(img, body.firstChild);
        win.removeAttribute("role");
        win.removeAttribute("aria-label");
        win.removeAttribute("data-i18n-attr");
        fig.classList.add("has-img");
      };
      probe.src = shotSrc(name);
    });
  }

  /* ---------- scroll reveal ---------- */
  function reveal() {
    var items = document.querySelectorAll(".reveal");
    var reduce = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduce || !("IntersectionObserver" in window)) {
      items.forEach(function (el) { el.classList.add("in"); });
      return;
    }
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (e.isIntersecting) {
          e.target.classList.add("in");
          io.unobserve(e.target);
        }
      });
    }, { rootMargin: "0px 0px -8% 0px", threshold: 0.08 });
    items.forEach(function (el) { io.observe(el); });
  }

  function init() {
    collectEnglish();
    renderRoadmap();
    var saved = null;
    try { saved = localStorage.getItem(LANG_KEY); } catch (e) { /* ignore */ }
    if (saved === "de") applyLang("de");
    document.querySelectorAll(".lang-toggle button").forEach(function (b) {
      b.addEventListener("click", function () { applyLang(b.getAttribute("data-lang")); });
    });
    reveal();
    loadVersion();
    loadDownloads();
    loadStars();
    setupDonate();
    setupVideo();
    setupShare();
    loadShots();
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
