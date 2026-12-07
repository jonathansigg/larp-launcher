//! Backend texts in the launcher's five languages. The UI's own texts live in ui/i18n.js.

/// The supported language codes, in the order of each row's texts.
pub const LANGS: [&str; 5] = ["de", "en", "es", "fr", "pt-BR"];

/// Language used for an unknown or unset code and for an empty text.
pub const FALLBACK: &str = "en";

/// key, then the text per language in `LANGS` order. `{name}` is a placeholder.
type Row = (&'static str, [&'static str; 5]);

static TEXTS: &[Row] = &[
    ("err.internal", [
        "Interner Fehler: {e}",
        "Internal error: {e}",
        "Error interno: {e}",
        "Erreur interne : {e}",
        "Erro interno: {e}",
    ]),
    ("err.app_start", [
        "larp Launcher konnte nicht gestartet werden",
        "larp Launcher could not be started",
        "No se pudo iniciar larp Launcher",
        "Impossible de démarrer larp Launcher",
        "Não foi possível iniciar o larp Launcher",
    ]),
    ("err.state_path", [
        "Speicherort für launcher.json unbekannt (%APPDATA% fehlt)",
        "Location of launcher.json unknown (%APPDATA% missing)",
        "Ubicación de launcher.json desconocida (falta %APPDATA%)",
        "Emplacement de launcher.json inconnu (%APPDATA% manquant)",
        "Local do launcher.json desconhecido (falta %APPDATA%)",
    ]),
    ("err.unknown_series", [
        "Unbekannte Konsole: {series}",
        "Unknown console: {series}",
        "Consola desconocida: {series}",
        "Console inconnue : {series}",
        "Console desconhecido: {series}",
    ]),
    ("err.save_choice", [
        "Auswahl konnte nicht gespeichert werden: {e}",
        "Could not save the selection: {e}",
        "No se pudo guardar la selección: {e}",
        "Impossible d’enregistrer la sélection : {e}",
        "Não foi possível salvar a seleção: {e}",
    ]),
    ("err.unknown_lang", [
        "Unbekannte Sprache: {lang}",
        "Unknown language: {lang}",
        "Idioma desconocido: {lang}",
        "Langue inconnue : {lang}",
        "Idioma desconhecido: {lang}",
    ]),
    ("err.save_lang", [
        "Sprache konnte nicht gespeichert werden: {e}",
        "Could not save the language: {e}",
        "No se pudo guardar el idioma: {e}",
        "Impossible d’enregistrer la langue : {e}",
        "Não foi possível salvar o idioma: {e}",
    ]),
    ("err.dir_not_found", [
        "Ordner nicht gefunden: {p}",
        "Folder not found: {p}",
        "Carpeta no encontrada: {p}",
        "Dossier introuvable : {p}",
        "Pasta não encontrada: {p}",
    ]),
    ("err.not_larp_dir", [
        "Kein larp-Ordner (bin\\larp.exe fehlt): {p}",
        "Not a larp folder (bin\\larp.exe missing): {p}",
        "No es una carpeta de larp (falta bin\\larp.exe): {p}",
        "Ce n’est pas un dossier larp (bin\\larp.exe manquant) : {p}",
        "Não é uma pasta do larp (falta bin\\larp.exe): {p}",
    ]),
    ("err.save_dir", [
        "Ordner konnte nicht gespeichert werden: {e}",
        "Could not save the folder: {e}",
        "No se pudo guardar la carpeta: {e}",
        "Impossible d’enregistrer le dossier : {e}",
        "Não foi possível salvar a pasta: {e}",
    ]),
    ("err.no_build_dir", [
        "Kein Build-Ordner gefunden",
        "No build folder found",
        "No se encontró la carpeta de build",
        "Aucun dossier de build trouvé",
        "Nenhuma pasta de build encontrada",
    ]),
    ("err.updating", [
        "Update läuft – bitte warten",
        "Update in progress – please wait",
        "Actualización en curso – espera, por favor",
        "Mise à jour en cours – veuillez patienter",
        "Atualização em andamento – aguarde",
    ]),
    ("err.running", [
        "Spiel läuft – erst beenden",
        "Game is running – close it first",
        "El juego está en marcha – ciérralo primero",
        "Le jeu est lancé – fermez-le d’abord",
        "O jogo está em execução – feche-o primeiro",
    ]),
    ("msg.update_done", [
        "Fertig – larp ist aktuell",
        "Done – larp is up to date",
        "Listo – larp está actualizado",
        "Terminé – larp est à jour",
        "Pronto – o larp está atualizado",
    ]),
    ("err.play_start", [
        "Spiel konnte nicht gestartet werden: {e}",
        "Could not start the game: {e}",
        "No se pudo iniciar el juego: {e}",
        "Impossible de lancer le jeu : {e}",
        "Não foi possível iniciar o jogo: {e}",
    ]),
    ("err.no_game_dir", [
        "Kein Spielordner gesetzt – bitte den Ordner mit game_scarlett_master.exe angeben",
        "No game folder set – please enter the folder that contains game_scarlett_master.exe",
        "No hay carpeta del juego – indica la carpeta que contiene game_scarlett_master.exe",
        "Aucun dossier du jeu défini – indiquez le dossier qui contient game_scarlett_master.exe",
        "Nenhuma pasta do jogo definida – informe a pasta que contém game_scarlett_master.exe",
    ]),
    ("err.game_missing", [
        "Spiel nicht gefunden: {p} – Spielordner prüfen",
        "Game not found: {p} – check the game folder",
        "Juego no encontrado: {p} – revisa la carpeta del juego",
        "Jeu introuvable : {p} – vérifiez le dossier du jeu",
        "Jogo não encontrado: {p} – verifique a pasta do jogo",
    ]),
    ("err.value_newline", [
        "{key}: Wert darf keinen Zeilenumbruch enthalten",
        "{key}: value must not contain a line break",
        "{key}: el valor no puede contener saltos de línea",
        "{key} : la valeur ne doit pas contenir de saut de ligne",
        "{key}: o valor não pode conter quebra de linha",
    ]),
    ("err.value_empty", [
        "{key}: Wert darf nicht leer sein",
        "{key}: value must not be empty",
        "{key}: el valor no puede estar vacío",
        "{key} : la valeur ne doit pas être vide",
        "{key}: o valor não pode ficar vazio",
    ]),
    ("err.unknown_option", [
        "Unbekannte Option: {key}",
        "Unknown option: {key}",
        "Opción desconocida: {key}",
        "Option inconnue : {key}",
        "Opção desconhecida: {key}",
    ]),
    ("err.unknown_game_setting", [
        "Unbekannte Spiel-Einstellung: {key}",
        "Unknown game setting: {key}",
        "Ajuste del juego desconocido: {key}",
        "Paramètre de jeu inconnu : {key}",
        "Configuração do jogo desconhecida: {key}",
    ]),
    ("err.game_settings_missing", [
        "Spiel-Einstellungen gibt es erst nach dem ersten Spielstart (settings.ini fehlt)",
        "Game settings exist only after the first game start (settings.ini missing)",
        "Los ajustes del juego existen solo tras el primer inicio (falta settings.ini)",
        "Les paramètres du jeu n’existent qu’après le premier lancement (settings.ini manquant)",
        "As configurações do jogo só existem após o primeiro início (falta settings.ini)",
    ]),
    ("err.invalid_allowed", [
        "{key}: „{value}“ ist ungültig (erlaubt: {allowed})",
        "{key}: “{value}” is invalid (allowed: {allowed})",
        "{key}: «{value}» no es válido (permitido: {allowed})",
        "{key} : « {value} » n’est pas valide (autorisé : {allowed})",
        "{key}: “{value}” é inválido (permitido: {allowed})",
    ]),
    // options.ini: the key's words or a number range
    ("err.invalid_words_or_range", [
        "{key}: „{value}“ ist ungültig ({words} oder {min} bis {max})",
        "{key}: “{value}” is invalid ({words} or {min} to {max})",
        "{key}: «{value}» no es válido ({words} o de {min} a {max})",
        "{key} : « {value} » n’est pas valide ({words} ou de {min} à {max})",
        "{key}: “{value}” é inválido ({words} ou de {min} a {max})",
    ]),
    // settings.ini: {words} is the key's choices, each followed by ", " (or empty)
    ("err.invalid_int_range", [
        "{key}: „{value}“ ist ungültig ({words}ganze Zahl von {min} bis {max})",
        "{key}: “{value}” is invalid ({words}whole number from {min} to {max})",
        "{key}: «{value}» no es válido ({words}número entero de {min} a {max})",
        "{key} : « {value} » n’est pas valide ({words}nombre entier de {min} à {max})",
        "{key}: “{value}” é inválido ({words}número inteiro de {min} a {max})",
    ]),
    ("err.read_file", [
        "{file} konnte nicht gelesen werden: {e}",
        "Could not read {file}: {e}",
        "No se pudo leer {file}: {e}",
        "Impossible de lire {file} : {e}",
        "Não foi possível ler {file}: {e}",
    ]),
    ("err.write_file", [
        "{file} konnte nicht geschrieben werden: {e}",
        "Could not write {file}: {e}",
        "No se pudo escribir {file}: {e}",
        "Impossible d’écrire {file} : {e}",
        "Não foi possível gravar {file}: {e}",
    ]),
    ("err.git_missing", [
        "git wurde nicht gefunden",
        "git was not found",
        "No se encontró git",
        "git est introuvable",
        "O git não foi encontrado",
    ]),
    ("err.git_start", [
        "git konnte nicht gestartet werden: {e}",
        "Could not start git: {e}",
        "No se pudo iniciar git: {e}",
        "Impossible de lancer git : {e}",
        "Não foi possível iniciar o git: {e}",
    ]),
    ("err.fetch_failed", [
        "Abruf fehlgeschlagen (keine Verbindung?)",
        "Fetch failed (no connection?)",
        "Error al descargar (¿sin conexión?)",
        "Échec de la récupération (pas de connexion ?)",
        "Falha ao obter as alterações (sem conexão?)",
    ]),
    ("err.log_failed", [
        "Änderungen konnten nicht gelesen werden",
        "Could not read the changes",
        "No se pudieron leer los cambios",
        "Impossible de lire les modifications",
        "Não foi possível ler as alterações",
    ]),
    ("err.wait_game", [
        "Warten auf das Spiel fehlgeschlagen: {e}",
        "Waiting for the game failed: {e}",
        "Error al esperar al juego: {e}",
        "Échec de l’attente du jeu : {e}",
        "Falha ao aguardar o jogo: {e}",
    ]),
    ("err.start_failed", [
        "Start fehlgeschlagen: {e}",
        "Start failed: {e}",
        "Error al iniciar: {e}",
        "Échec du lancement : {e}",
        "Falha ao iniciar: {e}",
    ]),
    ("err.game_exit_code", [
        "Spiel beendet mit Code {code}",
        "Game exited with code {code}",
        "El juego terminó con el código {code}",
        "Le jeu s’est terminé avec le code {code}",
        "O jogo terminou com o código {code}",
    ]),
    ("err.game_aborted", [
        "Spiel beendet (abgebrochen)",
        "Game ended (aborted)",
        "El juego terminó (interrumpido)",
        "Le jeu s’est terminé (interrompu)",
        "O jogo terminou (interrompido)",
    ]),
    ("err.powershell_start", [
        "PowerShell konnte nicht gestartet werden: {e}",
        "Could not start PowerShell: {e}",
        "No se pudo iniciar PowerShell: {e}",
        "Impossible de lancer PowerShell : {e}",
        "Não foi possível iniciar o PowerShell: {e}",
    ]),
    ("err.wait_update", [
        "Warten auf das Update-Skript fehlgeschlagen: {e}",
        "Waiting for the update script failed: {e}",
        "Error al esperar al script de actualización: {e}",
        "Échec de l’attente du script de mise à jour : {e}",
        "Falha ao aguardar o script de atualização: {e}",
    ]),
    ("err.update_exit_code", [
        "Update fehlgeschlagen (Exit-Code {code})",
        "Update failed (exit code {code})",
        "Error en la actualización (código de salida {code})",
        "Échec de la mise à jour (code de sortie {code})",
        "Falha na atualização (código de saída {code})",
    ]),
    ("err.update_aborted", [
        "Update fehlgeschlagen (abgebrochen)",
        "Update failed (aborted)",
        "Error en la actualización (interrumpida)",
        "Échec de la mise à jour (interrompue)",
        "Falha na atualização (interrompida)",
    ]),
    // ---- controls.ini ----
    ("err.unknown_action", [
        "Unbekannte Aktion: {action}",
        "Unknown action: {action}",
        "Acción desconocida: {action}",
        "Action inconnue : {action}",
        "Ação desconhecida: {action}",
    ]),
    ("err.invalid_key", [
        "Unbekannte Taste: „{key}“",
        "Unknown key: “{key}”",
        "Tecla desconocida: «{key}»",
        "Touche inconnue : « {key} »",
        "Tecla desconhecida: “{key}”",
    ]),
    ("err.invalid_decimal_range", [
        "{key}: „{value}“ ist ungültig (eine Zahl von {min} bis {max})",
        "{key}: “{value}” is invalid (a number from {min} to {max})",
        "{key}: «{value}» no es válido (un número de {min} a {max})",
        "{key} : « {value} » n’est pas valide (un nombre de {min} à {max})",
        "{key}: “{value}” é inválido (um número de {min} a {max})",
    ]),
];

/// The code itself if it is a supported language, else None.
pub fn supported(lang: &str) -> Option<&'static str> {
    LANGS.iter().copied().find(|l| *l == lang)
}

fn index(lang: &str) -> usize {
    LANGS.iter().position(|l| *l == lang).unwrap_or_else(|| {
        LANGS.iter().position(|l| *l == FALLBACK).expect("fallback is a language")
    })
}

/// The text of `key` in `lang`; an unknown language or an empty text gives the English
/// text, an unknown key the key itself.
pub fn tr<'a>(lang: &str, key: &'a str) -> &'a str {
    let Some((_, texts)) = TEXTS.iter().find(|(k, _)| *k == key) else {
        return key;
    };
    match texts[index(lang)] {
        "" => texts[index(FALLBACK)],
        t => t,
    }
}

/// `tr` with every `{name}` of `args` replaced by its value (in one pass, so a value that
/// itself contains braces stays as it is). Unknown placeholders are kept.
pub fn trf(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let text = tr(lang, key);
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match args.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn placeholders(text: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else { break };
            out.insert(after[..close].to_string());
            rest = &after[close + 1..];
        }
        out
    }

    #[test]
    fn every_key_in_all_languages_with_same_placeholders() {
        let mut seen = BTreeSet::new();
        for (key, texts) in TEXTS {
            assert!(seen.insert(*key), "duplicate key {key}");
            let first = placeholders(texts[0]);
            for (i, t) in texts.iter().enumerate() {
                assert!(!t.trim().is_empty(), "{key} empty in {}", LANGS[i]);
                assert_eq!(placeholders(t), first, "{key} placeholders in {}", LANGS[i]);
            }
        }
    }

    #[test]
    fn english_differs_from_german() {
        assert_eq!(tr("de", "err.running"), "Spiel läuft – erst beenden");
        assert_eq!(tr("en", "err.running"), "Game is running – close it first");
        let differing = TEXTS.iter().filter(|(_, t)| t[0] != t[1]).count();
        assert_eq!(differing, TEXTS.len(), "every text is translated");
    }

    #[test]
    fn fallbacks() {
        assert_eq!(tr("xx", "err.no_build_dir"), "No build folder found");
        assert_eq!(tr("", "err.no_build_dir"), tr("en", "err.no_build_dir"));
        assert_eq!(tr("de", "no.such.key"), "no.such.key");
        assert_eq!(supported("pt-BR"), Some("pt-BR"));
        assert_eq!(supported("pt"), None);
    }

    #[test]
    fn trf_replaces_placeholders_once() {
        assert_eq!(trf("de", "err.game_exit_code", &[("code", "3")]), "Spiel beendet mit Code 3");
        assert_eq!(
            trf("en", "err.dir_not_found", &[("p", "C:\\{p}")]),
            "Folder not found: C:\\{p}"
        );
        assert_eq!(trf("fr", "err.dir_not_found", &[]), "Dossier introuvable : {p}");
    }

    /// Every `"err.…"` / `"msg.…"` literal in the backend sources is a known key.
    #[test]
    fn keys_used_in_sources_exist() {
        let keys: BTreeSet<_> = TEXTS.iter().map(|(k, _)| *k).collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut used = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            for prefix in ["\"err.", "\"msg."] {
                for (pos, _) in src.match_indices(prefix) {
                    let rest = &src[pos + 1..];
                    let end = rest.find('"').unwrap();
                    let key = &rest[..end];
                    let keyish = key.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                    if !keyish || key.ends_with('.') {
                        continue; // not a key, e.g. this test's doc comment
                    }
                    assert!(keys.contains(key), "{}: unknown key {key}", path.display());
                    used += 1;
                }
            }
        }
        assert!(used > 20, "only {used} keys found");
    }

    // ---- ui/i18n.js ----

    /// Keys per language of ui/i18n.js. The file's layout: `  <lang>: {` (lang optionally
    /// quoted), one `    "key": "text",` per line, closed by `  },`.
    fn ui_keys() -> BTreeMap<String, Vec<String>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines() {
            if let Some(cur) = &current {
                let t = line.trim();
                if t == "}," || t == "}" {
                    current = None;
                } else if let Some(rest) = line.strip_prefix("    \"") {
                    let key = &rest[..rest.find('"').unwrap()];
                    out.get_mut(cur).unwrap().push(key.to_string());
                }
            } else if let Some(head) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(": {")) {
                let lang = head.trim_matches('"');
                if LANGS.contains(&lang) {
                    out.insert(lang.to_string(), Vec::new());
                    current = Some(lang.to_string());
                }
            }
        }
        out
    }

    #[test]
    fn ui_languages_have_identical_keys() {
        let ui = ui_keys();
        assert_eq!(ui.keys().map(String::as_str).collect::<BTreeSet<_>>(), LANGS.into_iter().collect());
        let de: BTreeSet<_> = ui["de"].iter().collect();
        assert!(de.len() > 50, "only {} keys parsed", de.len());
        for lang in LANGS {
            let keys = &ui[lang];
            let set: BTreeSet<_> = keys.iter().collect();
            assert_eq!(set.len(), keys.len(), "duplicate key in {lang}");
            assert_eq!(set, de, "keys of {lang} differ from de");
        }
    }

    /// The controls editor's labels: one per action and group, translated (not English copies,
    /// except where the word is the same, as key names are).
    #[test]
    fn ui_covers_controls_labels() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        let ui = ui_keys();
        let wanted: Vec<String> = crate::controls::ACTIONS
            .iter()
            .map(|a| format!("ctl.action.{}", a.key))
            .chain(crate::controls::GROUPS.iter().map(|g| format!("ctl.group.{g}")))
            .collect();
        for key in &wanted {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: {key}");
            }
        }
        // the German labels differ from the English ones for most keys
        let line = |lang_start: &str, key: &str| {
            let block = &text[text.find(lang_start).unwrap()..];
            let l = block.lines().find(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).unwrap();
            l.trim().to_string()
        };
        let same = wanted.iter().filter(|k| line("  de: {", k) == line("  en: {", k)).count();
        assert!(same * 10 < wanted.len(), "{same} German labels equal the English ones");
    }

    #[test]
    fn ui_covers_start_options_and_used_keys() {
        let ui = ui_keys();
        let en: BTreeSet<_> = ui["en"].iter().map(String::as_str).collect();
        for key in crate::stores::START_OPTIONS.iter().map(|o| o.key) {
            assert!(en.contains(format!("opt.{key}").as_str()), "opt.{key}");
            assert!(en.contains(format!("opt.{key}.help").as_str()), "opt.{key}.help");
        }
        for (key, label) in crate::recommend::LABELS {
            assert!(en.contains(label), "label of recommendation {key}: {label}");
        }
        // literals in app.js / index.html that look like keys of a known group
        let groups: BTreeSet<_> = en.iter().map(|k| k.split('.').next().unwrap()).collect();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        for file in ["app.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                let Some((group, tail)) = lit.split_once('.') else { continue };
                let keyish = !tail.is_empty()
                    && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                if keyish && groups.contains(group) {
                    assert!(en.contains(lit), "{file}: unknown key {lit}");
                }
            }
        }
    }
}
