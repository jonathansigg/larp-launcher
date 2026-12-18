"use strict";

// The web demo (site/demo/, built by make_demo.py): the real UI on the fake backend of the
// screenshots. This file makes whatever would change or open something on a PC answer "only a
// demo", and says so in a note at the bottom.
(function () {
  const TEXT = {
    de: { only: "Das ist nur eine Demo: Hier wird nichts installiert, gestartet oder gespeichert.", note: "Demo mit Beispieldaten", get: "Launcher herunterladen", close: "Hinweis schließen" },
    "de-CH": { only: "Das isch nur e Demo: Da wird nüt installiert, gstartet oder gspeicheret.", note: "Demo mit Biispiildate", get: "Launcher abelade", close: "Hiiwiis zuemache" },
    en: { only: "This is only a demo: nothing is installed, started or saved here.", note: "Demo with sample data", get: "Get the launcher", close: "Close the note" },
    es: { only: "Esto es solo una demo: aquí no se instala, inicia ni guarda nada.", note: "Demo con datos de ejemplo", get: "Descargar el launcher", close: "Cerrar el aviso" },
    fr: { only: "Ceci n’est qu’une démo : rien n’est installé, lancé ni enregistré ici.", note: "Démo avec des données d’exemple", get: "Télécharger le launcher", close: "Fermer la note" },
    "pt-BR": { only: "Isto é só uma demonstração: nada é instalado, iniciado ou salvo aqui.", note: "Demonstração com dados de exemplo", get: "Baixar o launcher", close: "Fechar o aviso" },
  };
  let lang = new URLSearchParams(location.search).get("lang");
  const text = () => TEXT[lang] || TEXT.en;

  // Handlers without data that may stay silent: they end something, or the page asks by itself.
  const QUIET = [
    "set_lang", "set_source", "gdrive_set_keep", "gdrive_set_auto", "gdrive_cancel_sign_in", "cache_cancel",
    "ai_cancel", "cancel_job", "logs_unfollow", "crash_report", "suggest_installation", "suggest_target",
  ];
  // These would act, though the stub has an answer for the screenshots.
  const ACT = ["start_build", "start_install"];
  const H = window.__shots.handlers;
  for (const c of Object.keys(H)) {
    const silent = typeof H[c] === "function" && /^\(\) => null$/.test(String(H[c]));
    if (ACT.includes(c) || (silent && !QUIET.includes(c))) {
      H[c] = () => {
        throw text().only;
      };
    }
  }
  H.set_lang = (a) => {
    if (a.lang in TEXT) {
      lang = a.lang;
      label();
    }
    return null;
  };

  let label = () => {};
  document.addEventListener("DOMContentLoaded", () => {
    document.title = "larp Launcher – Demo";
    const box = document.createElement("div");
    box.className = "demo-note";
    box.setAttribute("role", "note");
    const what = document.createElement("span");
    const get = document.createElement("a");
    get.href = "../";
    const close = document.createElement("button");
    close.type = "button";
    close.textContent = "×";
    close.addEventListener("click", () => box.remove());
    box.append(what, get, close);
    label = () => {
      what.textContent = text().note;
      get.textContent = text().get;
      close.setAttribute("aria-label", text().close);
    };
    label();
    document.body.append(box);
  });
})();
