//! Backend texts in the launcher's six languages. The UI's own texts live in ui/i18n.js.

/// The supported language codes, in the order of each row's texts.
pub const LANGS: [&str; 6] = ["de", "en", "es", "fr", "pt-BR", "de-CH"];

/// Language used for an unknown or unset code and for an empty text.
pub const FALLBACK: &str = "en";

/// key, then the text per language in `LANGS` order. `{name}` is a placeholder.
type Row = (&'static str, [&'static str; 6]);

static TEXTS: &[Row] = &[
    ("err.internal", [
        "Interner Fehler: {e}",
        "Internal error: {e}",
        "Error interno: {e}",
        "Erreur interne : {e}",
        "Erro interno: {e}",
        "Interne Fähler: {e}",
    ]),
    ("err.app_start", [
        "larp Launcher konnte nicht gestartet werden",
        "larp Launcher could not be started",
        "No se pudo iniciar larp Launcher",
        "Impossible de démarrer larp Launcher",
        "Não foi possível iniciar o larp Launcher",
        "De larp Launcher hät nöd chöne gstartet werde",
    ]),
    ("err.state_path", [
        "Speicherort für launcher.json unbekannt (%APPDATA% fehlt)",
        "Location of launcher.json unknown (%APPDATA% missing)",
        "Ubicación de launcher.json desconocida (falta %APPDATA%)",
        "Emplacement de launcher.json inconnu (%APPDATA% manquant)",
        "Local do launcher.json desconhecido (falta %APPDATA%)",
        "Speicherort für launcher.json unbekannt (%APPDATA% fehlt)",
    ]),
    ("err.repo_scheme", [
        "Nur Adressen mit https:// sind erlaubt",
        "Only https:// addresses are allowed",
        "Solo se permiten direcciones https://",
        "Seules les adresses https:// sont autorisées",
        "Somente endereços https:// são permitidos",
        "Nur Adresse mit https:// sind erlaubt",
    ]),
    ("err.repo_invalid", [
        "Ungültige Repo-Adresse (ohne Zugangsdaten, Leerzeichen, ? oder #)",
        "Invalid repo address (no credentials, spaces, ? or #)",
        "Dirección de repositorio no válida (sin credenciales, espacios, ? ni #)",
        "Adresse de dépôt invalide (sans identifiants, espaces, ? ni #)",
        "Endereço de repositório inválido (sem credenciais, espaços, ? ou #)",
        "Ungültigi Repo-Adresse (ohni Zuegangsdate, Leerzeiche, ? oder #)",
    ]),
    ("err.repo_github", [
        "Für Releases wird eine öffentliche Adresse wie https://github.com/<Besitzer>/<Repo> gebraucht",
        "Releases need a public address like https://github.com/<owner>/<repo>",
        "Las versiones necesitan una dirección pública como https://github.com/<propietario>/<repo>",
        "Les versions nécessitent une adresse publique comme https://github.com/<propriétaire>/<dépôt>",
        "Os releases precisam de um endereço público como https://github.com/<dono>/<repo>",
        "Für Releases bruuchts e öffentlichi Adresse wie https://github.com/<Besitzer>/<Repo>",
    ]),
    ("err.mod_repo", [
        "Gib die Adresse eines öffentlichen Git-Projekts ein, zum Beispiel https://github.com/<Besitzer>/<Repo> oder https://gitlab.com/<Gruppe>/<Projekt>",
        "Enter the address of a public Git project, for example https://github.com/<owner>/<repo> or https://gitlab.com/<group>/<project>",
        "Escribe la dirección de un proyecto Git público, por ejemplo https://github.com/<propietario>/<repo> o https://gitlab.com/<grupo>/<proyecto>",
        "Saisissez l’adresse d’un projet Git public, par exemple https://github.com/<propriétaire>/<dépôt> ou https://gitlab.com/<groupe>/<projet>",
        "Digite o endereço de um projeto Git público, por exemplo https://github.com/<dono>/<repo> ou https://gitlab.com/<grupo>/<projeto>",
        "Gib d Adresse vo me öffentliche Git-Projekt ii, zum Biispiil https://github.com/<Besitzer>/<Repo> oder https://gitlab.com/<Gruppe>/<Projekt>",
    ]),
    ("err.catalog", [
        "Das Mod-Verzeichnis konnte nicht geladen werden: {e}",
        "Could not load the mod directory: {e}",
        "No se pudo cargar el directorio de mods: {e}",
        "Impossible de charger l’annuaire de mods : {e}",
        "Não foi possível carregar o diretório de mods: {e}",
        "S Mod-Verzeichnis hät nöd chöne glade werde: {e}",
    ]),
    ("err.mod_git_no_files", [
        "{repo} ist ein Git-Repository, enthält aber keine fertige Mod-Datei (.dll, .asi oder .zip), weder in einem Release noch im Repository selbst.",
        "{repo} is a Git repository, but has no ready-made mod file (.dll, .asi or .zip), neither in a release nor in the repository itself.",
        "{repo} es un repositorio Git, pero no contiene ningún archivo de mod listo (.dll, .asi o .zip), ni en una versión ni en el propio repositorio.",
        "{repo} est un dépôt Git, mais ne contient aucun fichier de mod prêt à l’emploi (.dll, .asi ou .zip), ni dans une version ni dans le dépôt lui-même.",
        "{repo} é um repositório Git, mas não tem nenhum arquivo de mod pronto (.dll, .asi ou .zip), nem em um release nem no próprio repositório.",
        "{repo} isch es Git-Repository, hät aber kei fertigi Mod-Datei (.dll, .asi oder .zip), weder imene Release no im Repository sälber.",
    ]),
    ("err.mod_git_missing", [
        "{repo} hat keine Releases, die der Launcher lesen kann. Um die Dateien aus dem Repository zu holen, muss git installiert sein.",
        "{repo} has no releases the launcher can read. To get the files from the repository, git must be installed.",
        "{repo} no tiene versiones que el launcher pueda leer. Para obtener los archivos del repositorio hay que tener git instalado.",
        "{repo} n’a pas de versions que le launcher puisse lire. Pour récupérer les fichiers du dépôt, git doit être installé.",
        "{repo} não tem releases que o launcher consiga ler. Para obter os arquivos do repositório, o git precisa estar instalado.",
        "{repo} hät kei Releases, wo de Launcher cha läse. Zum d Dateie us em Repository hole, mues git installiert sii.",
    ]),
    ("err.mod_git_read", [
        "Das Git-Repository {repo} konnte nicht gelesen werden: {e}",
        "The Git repository {repo} could not be read: {e}",
        "No se pudo leer el repositorio Git {repo}: {e}",
        "Le dépôt Git {repo} n’a pas pu être lu : {e}",
        "Não foi possível ler o repositório Git {repo}: {e}",
        "S Git-Repository {repo} hät nöd chöne gläse werde: {e}",
    ]),
    ("err.mod_git_bad_file", [
        "{name} im Repository ist keine echte Mod-Datei (vielleicht nur ein Verweis von Git LFS).",
        "{name} in the repository is not a real mod file (maybe only a Git LFS pointer).",
        "{name} en el repositorio no es un archivo de mod real (quizá solo un puntero de Git LFS).",
        "{name} dans le dépôt n’est pas un vrai fichier de mod (peut-être un simple pointeur Git LFS).",
        "{name} no repositório não é um arquivo de mod de verdade (talvez só um ponteiro do Git LFS).",
        "{name} im Repository isch kei echti Mod-Datei (villicht nur en Verwiis vo Git LFS).",
    ]),
    ("err.mod_not_git", [
        "Unter {repo} wurde kein öffentliches Git-Repository gefunden.",
        "No public Git repository was found at {repo}.",
        "No se encontró ningún repositorio Git público en {repo}.",
        "Aucun dépôt Git public n’a été trouvé à l’adresse {repo}.",
        "Nenhum repositório Git público foi encontrado em {repo}.",
        "Under {repo} isch kei öffentlichs Git-Repository gfunde worde.",
    ]),
    ("msg.runtime_file", [
        "{file} installiert, Prüfsumme stimmt",
        "{file} installed, checksum matches",
        "{file} instalado, la suma de verificación coincide",
        "{file} installé, la somme de contrôle correspond",
        "{file} instalado, a soma de verificação confere",
        "{file} installiert, Prüefsumme stimmt",
    ]),
    ("msg.runtime_kept", [
        "Die bisherige {file} bleibt als {bak} erhalten",
        "The previous {file} is kept as {bak}",
        "El {file} anterior se conserva como {bak}",
        "L’ancien {file} est conservé sous {bak}",
        "O {file} anterior foi mantido como {bak}",
        "Di bisherig {file} blibt als {bak} erhalte",
    ]),
    ("msg.mod_sum_from_notes", [
        "{host} nennt selbst keine Prüfsumme – ein Mod {name} wird mit der geprüft, die der Autor in den Release-Notizen angibt",
        "{host} itself gives no checksum – {name} is checked against the one its author states in the release notes",
        "{host} no indica ninguna suma de verificación – {name} se comprueba con la que su autor indica en las notas de la versión",
        "{host} ne fournit pas de somme de contrôle – {name} est vérifié avec celle que son auteur indique dans les notes de version",
        "{host} não informa soma de verificação – {name} é verificado com a que o autor indica nas notas do release",
        "{host} nennt sälber kei Prüefsumme – de Mod {name} wird mit dere prüeft, wo de Autor i de Release-Notize aagit",
    ]),
    ("err.unknown_series", [
        "Unbekannte Konsole: {series}",
        "Unknown console: {series}",
        "Consola desconocida: {series}",
        "Console inconnue : {series}",
        "Console desconhecido: {series}",
        "Unbekannti Konsole: {series}",
    ]),
    ("err.save_choice", [
        "Auswahl konnte nicht gespeichert werden: {e}",
        "Could not save the selection: {e}",
        "No se pudo guardar la selección: {e}",
        "Impossible d’enregistrer la sélection : {e}",
        "Não foi possível salvar a seleção: {e}",
        "D Uswahl hät nöd chöne gspeicheret werde: {e}",
    ]),
    ("err.unknown_lang", [
        "Unbekannte Sprache: {lang}",
        "Unknown language: {lang}",
        "Idioma desconocido: {lang}",
        "Langue inconnue : {lang}",
        "Idioma desconhecido: {lang}",
        "Unbekannti Sprach: {lang}",
    ]),
    ("err.save_lang", [
        "Sprache konnte nicht gespeichert werden: {e}",
        "Could not save the language: {e}",
        "No se pudo guardar el idioma: {e}",
        "Impossible d’enregistrer la langue : {e}",
        "Não foi possível salvar o idioma: {e}",
        "D Sprach hät nöd chöne gspeicheret werde: {e}",
    ]),
    ("err.dir_not_found", [
        "Ordner nicht gefunden: {p}",
        "Folder not found: {p}",
        "Carpeta no encontrada: {p}",
        "Dossier introuvable : {p}",
        "Pasta não encontrada: {p}",
        "Ordner nöd gfunde: {p}",
    ]),
    ("err.not_larp_dir", [
        "Kein larp-Ordner (bin\\larp.exe fehlt): {p}",
        "Not a larp folder (bin\\larp.exe missing): {p}",
        "No es una carpeta de larp (falta bin\\larp.exe): {p}",
        "Ce n’est pas un dossier larp (bin\\larp.exe manquant) : {p}",
        "Não é uma pasta do larp (falta bin\\larp.exe): {p}",
        "Kei larp-Ordner (bin\\larp.exe fehlt): {p}",
    ]),
    ("err.lmb_larp_dir", [
        "Das ist ein larp-Ordner. larp-more-better braucht einen eigenen Ordner: {p}",
        "This is a larp folder. larp-more-better needs a folder of its own: {p}",
        "Es una carpeta de larp. larp-more-better necesita su propia carpeta: {p}",
        "C’est un dossier larp. larp-more-better a besoin de son propre dossier : {p}",
        "Esta é uma pasta do larp. O larp-more-better precisa de uma pasta própria: {p}",
        "Das isch en larp-Ordner. larp-more-better bruucht en eigene Ordner: {p}",
    ]),
    ("err.larp_lmb_dir", [
        "Das ist der Ordner von larp-more-better. larp braucht einen eigenen Ordner: {p}",
        "This is larp-more-better’s folder. larp needs a folder of its own: {p}",
        "Es la carpeta de larp-more-better. larp necesita su propia carpeta: {p}",
        "C’est le dossier de larp-more-better. larp a besoin de son propre dossier : {p}",
        "Esta é a pasta do larp-more-better. O larp precisa de uma pasta própria: {p}",
        "Das isch de Ordner vo larp-more-better. larp bruucht en eigene Ordner: {p}",
    ]),
    ("err.lmb_overlap", [
        "larp-more-better braucht einen eigenen Ordner, der weder in {q} liegt noch diesen Ordner enthält: {p}",
        "larp-more-better needs a folder of its own that is neither inside {q} nor contains it: {p}",
        "larp-more-better necesita su propia carpeta, que no esté dentro de {q} ni la contenga: {p}",
        "larp-more-better a besoin de son propre dossier, qui ne soit pas dans {q} et ne le contienne pas : {p}",
        "O larp-more-better precisa de uma pasta própria, que não esteja dentro de {q} nem a contenha: {p}",
        "larp-more-better bruucht en eigene Ordner, wo weder i {q} liit no de Ordner enthaltet: {p}",
    ]),
    ("err.lmb_not_empty", [
        "In diesem Ordner liegen schon andere Dateien – wähle einen leeren oder neuen Ordner für larp-more-better: {p}",
        "This folder already has other files in it – pick an empty or new folder for larp-more-better: {p}",
        "Esta carpeta ya contiene otros archivos – elige una carpeta vacía o nueva para larp-more-better: {p}",
        "Ce dossier contient déjà d’autres fichiers – choisissez un dossier vide ou nouveau pour larp-more-better : {p}",
        "Esta pasta já tem outros arquivos – escolha uma pasta vazia ou nova para o larp-more-better: {p}",
        "I dem Ordner häts scho anderi Dateie – wähl en leere oder neue Ordner für larp-more-better: {p}",
    ]),
    ("err.lmb_busy", [
        "larp-more-better ist noch offen oder arbeitet gerade (Einrichtung, Update) – warte, bis es fertig ist, und schließe sein Fenster",
        "larp-more-better is still open or working (setup, update) – wait until it is done and close its window",
        "larp-more-better sigue abierto o trabajando (preparación, actualización) – espera a que termine y cierra su ventana",
        "larp-more-better est encore ouvert ou au travail (préparation, mise à jour) – attendez qu’il ait fini et fermez sa fenêtre",
        "O larp-more-better ainda está aberto ou trabalhando (preparação, atualização) – aguarde até ele terminar e feche a janela dele",
        "larp-more-better isch no offe oder am Schaffe (Iirichtig, Update) – wart, bis es fertig isch, und mach sis Fänschter zue",
    ]),
    ("err.lmb_pending", [
        "larp-more-better hat ein eigenes Update noch nicht abgeschlossen – öffne es einmal, damit es fertig wird, und schließe es wieder",
        "larp-more-better has not finished an update of its own – open it once so it can finish, then close it again",
        "larp-more-better no ha terminado una actualización propia – ábrelo una vez para que la termine y ciérralo de nuevo",
        "larp-more-better n’a pas terminé sa propre mise à jour – ouvrez-le une fois pour qu’il la termine, puis refermez-le",
        "O larp-more-better não concluiu uma atualização própria – abra-o uma vez para que ele termine e feche-o de novo",
        "larp-more-better hät es eigets Update nonig abgschlosse – mach s eimal uf, damit s fertig wird, und wider zue",
    ]),
    ("err.lmb_settings_open", [
        "Die Einstellungen von larp-more-better (lmb.toml) lassen sich hier noch nicht ändern – öffne einmal sein eigenes Fenster, damit es sie anlegt oder auf den neuesten Stand bringt, und schließe es wieder",
        "The settings of larp-more-better (lmb.toml) cannot be changed here yet – open its own window once so it creates or updates them, then close it again",
        "Los ajustes de larp-more-better (lmb.toml) aún no se pueden cambiar aquí – abre una vez su propia ventana para que los cree o los actualice y ciérrala de nuevo",
        "Les réglages de larp-more-better (lmb.toml) ne peuvent pas encore être modifiés ici – ouvrez une fois sa propre fenêtre pour qu’il les crée ou les mette à jour, puis refermez-la",
        "Os ajustes do larp-more-better (lmb.toml) ainda não podem ser alterados aqui – abra uma vez a janela dele para que ele os crie ou atualize e feche-a de novo",
        "D Iistellige vo larp-more-better (lmb.toml) lönd sich da nonig ändere – mach eimal sis eigete Fänschter uf, damit s si aaleit oder uf de neuscht Stand bringt, und mach s wider zue",
    ]),
    ("err.lmb_setting", [
        "larp-more-better nimmt diesen Wert nicht an: {key} = {v}",
        "larp-more-better does not take this value: {key} = {v}",
        "larp-more-better no acepta este valor: {key} = {v}",
        "larp-more-better n’accepte pas cette valeur : {key} = {v}",
        "O larp-more-better não aceita este valor: {key} = {v}",
        "larp-more-better nimmt de Wert nöd aa: {key} = {v}",
    ]),
    ("err.lmb_mod_gone", [
        "Diese Mod-Datei ist nicht mehr da oder eine Verknüpfung, die der Launcher nicht ändert: {name}",
        "This mod file is no longer there, or it is a link that the launcher does not change: {name}",
        "Este archivo de mod ya no está o es un enlace que el launcher no cambia: {name}",
        "Ce fichier de mod n’existe plus ou est un lien que le launcher ne modifie pas : {name}",
        "Este arquivo de mod não existe mais ou é um link que o launcher não altera: {name}",
        "Die Mod-Datei isch nüme da oder isch e Verchnüpfig, wo de Launcher nöd änderet: {name}",
    ]),
    ("err.lmb_mod_type", [
        "Das ist keine Mod, die larp-more-better laden kann (nötig ist eine 64-Bit-.dll oder -.asi, einzeln oder in einer .zip): {name}",
        "This is not a mod larp-more-better can load (it needs a 64-bit .dll or .asi, alone or in a .zip): {name}",
        "No es un mod que larp-more-better pueda cargar (hace falta un .dll o .asi de 64 bits, suelto o en un .zip): {name}",
        "Ce n’est pas un mod que larp-more-better peut charger (il faut un .dll ou .asi 64 bits, seul ou dans un .zip) : {name}",
        "Não é um mod que o larp-more-better possa carregar (é preciso um .dll ou .asi de 64 bits, solto ou em um .zip): {name}",
        "Das isch kei Mod, wo larp-more-better chan lade (es bruucht e 64-Bit-.dll oder -.asi, einzeln oder inere .zip): {name}",
    ]),
    ("err.lmb_mod_protected", [
        "{name} gehört zur Engine, zum Grafiktreiber oder zu VISE und wird hier nicht als Mod installiert",
        "{name} belongs to the engine, the graphics driver or VISE and is not installed as a mod here",
        "{name} pertenece al motor, al controlador gráfico o a VISE y no se instala aquí como mod",
        "{name} appartient au moteur, au pilote graphique ou à VISE et n’est pas installé ici comme mod",
        "{name} pertence ao motor, ao driver de vídeo ou ao VISE e não é instalado aqui como mod",
        "{name} ghört zu de Engine, zum Grafiktriiber oder zu VISE und wird da nöd als Mod inschtalliert",
    ]),
    ("err.lmb_mod_vise", [
        "Das ist ein VISE-Plugin. Installiere zuerst VISE im eigenen Fenster von larp-more-better",
        "This is a VISE plugin. Install VISE in larp-more-better’s own window first",
        "Es un complemento de VISE. Instala primero VISE en la propia ventana de larp-more-better",
        "C’est un plugin VISE. Installez d’abord VISE dans la fenêtre de larp-more-better",
        "Este é um plugin do VISE. Instale primeiro o VISE na janela do próprio larp-more-better",
        "Das isch es VISE-Plugin. Inschtallier zersch VISE im eigete Fänschter vo larp-more-better",
    ]),
    ("err.lmb_mod_twice", [
        "Zwei der gewählten Dateien haben denselben Namen: {name}",
        "Two of the chosen files have the same name: {name}",
        "Dos de los archivos elegidos tienen el mismo nombre: {name}",
        "Deux des fichiers choisis portent le même nom : {name}",
        "Dois dos arquivos escolhidos têm o mesmo nome: {name}",
        "Zwei vo de gwählte Dateie händ de gliich Name: {name}",
    ]),
    ("err.lmb_backup_invalid", [
        "Das ist keine Sicherung von larp-more-better, oder sie ist beschädigt: {p}",
        "This is not a backup of larp-more-better, or it is damaged: {p}",
        "No es una copia de seguridad de larp-more-better o está dañada: {p}",
        "Ce n’est pas une sauvegarde de larp-more-better, ou elle est endommagée : {p}",
        "Não é um backup do larp-more-better ou está danificado: {p}",
        "Das isch kei Sicherig vo larp-more-better, oder si isch beschädigt: {p}",
    ]),
    ("err.lmb_restore_moved", [
        "Diese Sicherung enthält Spielstände aus einem verschobenen Datenordner (LARP_DATA_DIR). Stelle ihn zuerst wieder in larp-more-better ein, dann lassen sie sich zurückspielen",
        "This backup has saves from a moved data folder (LARP_DATA_DIR). Set that folder in larp-more-better again first, then they can be restored",
        "Esta copia contiene partidas de una carpeta de datos movida (LARP_DATA_DIR). Vuelve a configurarla primero en larp-more-better y después se podrán restaurar",
        "Cette sauvegarde contient des parties d’un dossier de données déplacé (LARP_DATA_DIR). Réglez-le d’abord de nouveau dans larp-more-better, elles pourront ensuite être restaurées",
        "Este backup tem jogos salvos de uma pasta de dados movida (LARP_DATA_DIR). Defina-a primeiro de novo no larp-more-better e depois eles poderão ser restaurados",
        "I dere Sicherig häts Spielständ usemene verschobne Dateordner (LARP_DATA_DIR). Stell en zersch wider i larp-more-better ii, dänn chönd si zruggspilt werde",
    ]),
    ("err.engine_lmb", [
        "Gewählt ist larp-more-better, larps Dateien bleiben deshalb unverändert – wähle unter „Engine“ larp, um sie zu ändern",
        "larp-more-better is selected, so larp’s files are left alone – select larp under Engine to change them",
        "Está elegido larp-more-better, así que los archivos de larp no se tocan – elige larp en Motor para cambiarlos",
        "larp-more-better est sélectionné, les fichiers de larp restent donc intacts – choisissez larp dans Moteur pour les modifier",
        "O larp-more-better está selecionado, por isso os arquivos do larp não são alterados – escolha larp em Motor para alterá-los",
        "Usgwählt isch larp-more-better, drum bliibed d Dateie vo larp unveränderet – wähl under «Engine» larp, zum si z ändere",
    ]),
    ("err.engine_larp", [
        "Gewählt ist larp, die Einstellungen von larp-more-better bleiben deshalb unverändert – wähle es unter „Engine“, um sie zu ändern",
        "larp is selected, so the settings of larp-more-better are left alone – select it under Engine to change them",
        "Está elegido larp, así que los ajustes de larp-more-better no se tocan – elígelo en Motor para cambiarlos",
        "larp est sélectionné, les réglages de larp-more-better restent donc intacts – choisissez-le dans Moteur pour les modifier",
        "O larp está selecionado, por isso os ajustes do larp-more-better não são alterados – escolha-o em Motor para alterá-los",
        "Usgwählt isch larp, drum bliibed d Iistellige vo larp-more-better unveränderet – wähl s under «Engine», zum si z ändere",
    ]),
    ("msg.lmb_updated", [
        "Fertig – larp-more-better {tag} ist installiert. Startet das Spiel nicht, öffne einmal „Einrichtung und Einstellungen“",
        "Done – larp-more-better {tag} is installed. If the game does not start, open “Setup and settings” once",
        "Listo – larp-more-better {tag} está instalado. Si el juego no arranca, abre una vez «Preparación y ajustes»",
        "Terminé – larp-more-better {tag} est installé. Si le jeu ne démarre pas, ouvrez une fois « Préparation et réglages »",
        "Pronto – o larp-more-better {tag} está instalado. Se o jogo não iniciar, abra uma vez “Preparação e ajustes”",
        "Fertig – larp-more-better {tag} isch installiert. Startet s Spiil nöd, mach eimal «Iirichtig und Iistellige» uf",
    ]),
    ("msg.lmb_older", [
        "Das ist eine ältere Version als vorher. Liest sie deine Spielstände oder Einstellungen nicht, stelle auf der Seite „Sicherung“ die Sicherung von vorhin wieder her",
        "This is an older version than before. If it cannot read your saves or settings, restore the backup made just now on the Backup page",
        "Esta versión es anterior a la que había. Si no lee tus partidas o ajustes, restaura en la página «Copia de seguridad» la copia que se acaba de hacer",
        "Cette version est plus ancienne que la précédente. Si elle ne lit pas vos sauvegardes ou vos réglages, restaurez la copie qui vient d’être faite sur la page « Sauvegarde »",
        "Esta versão é mais antiga que a anterior. Se ela não ler seus saves ou configurações, restaure na página “Backup” o backup feito agora",
        "Das isch en älteri Version als vorhär. Liist si dini Spielständ oder Iistellige nöd, stell uf de Siite «Sicherig» d Sicherig vo vorher wider her",
    ]),
    ("err.lmb_build_again", [
        "Die Einrichtungsprogramme zu diesem selbst gebauten larp-more-better fehlen. Baue den Branch noch einmal oder installiere das Release",
        "The setup tools of this larp-more-better built on this PC are missing. Build the branch again or install the release",
        "Faltan las herramientas de preparación de este larp-more-better compilado en este PC. Compila la rama otra vez o instala la versión publicada",
        "Les outils de préparation de ce larp-more-better compilé sur ce PC manquent. Compilez de nouveau la branche ou installez la version publiée",
        "Faltam as ferramentas de preparação deste larp-more-better compilado neste PC. Compile a branch de novo ou instale a versão publicada",
        "D Iirichtigsprogramm zu dem sälber baute larp-more-better fähled. Bau de Branch nomal oder inschtallier s Release",
    ]),
    ("msg.lmb_build_part", [
        "Baue {name} ({n}) …",
        "Building {name} ({n}) …",
        "Compilando {name} ({n}) …",
        "Compilation de {name} ({n}) …",
        "Compilando {name} ({n}) …",
        "Baue {name} ({n}) …",
    ]),
    ("msg.lmb_build_package", [
        "Setze das Gebaute in das Paket des Releases ein …",
        "Putting the built files into the release’s package …",
        "Colocando lo compilado en el paquete de la versión publicada …",
        "Insertion des fichiers compilés dans le paquet de la version publiée …",
        "Colocando os arquivos compilados no pacote da versão publicada …",
        "Setze s Gebaute is Paket vom Release ii …",
    ]),
    ("msg.lmb_build_hal", [
        "Der Branch ändert Dateien, die zu larp_hal.dll gehören. Diese lässt sich hier nicht bauen und bleibt die des Releases. Vielleicht startet das Spiel deshalb nicht; dann wieder das Release installieren",
        "The branch changes files that belong to larp_hal.dll. That file cannot be built here and stays the release’s. The game may not start because of it; if so, install the release again",
        "La rama cambia archivos que pertenecen a larp_hal.dll. Ese archivo no se puede compilar aquí y sigue siendo el de la versión publicada. Puede que por eso el juego no arranque; en ese caso, vuelve a instalar la versión publicada",
        "La branche modifie des fichiers liés à larp_hal.dll. Ce fichier ne peut pas être compilé ici et reste celui de la version publiée. Le jeu risque de ne pas démarrer ; dans ce cas, réinstallez la version publiée",
        "A branch altera arquivos que pertencem ao larp_hal.dll. Esse arquivo não pode ser compilado aqui e continua sendo o da versão publicada. Talvez o jogo não inicie por isso; nesse caso, instale a versão publicada de novo",
        "De Branch änderet Dateie, wo zu larp_hal.dll ghöred. Die cha mer da nöd baue und si bliibt die vom Release. Villicht startet s Spiel drum nöd; dänn wider s Release inschtalliere",
    ]),
    ("msg.lmb_built", [
        "Fertig – larp-more-better {tag} aus {branch} ist installiert. Öffne jetzt „Einrichtung und Einstellungen“ und lass die Einrichtung einmal laufen, erst dann startet das Spiel damit",
        "Done – larp-more-better {tag} from {branch} is installed. Now open “Setup and settings” and run the setup once; the game starts with it only after that",
        "Listo – larp-more-better {tag} de {branch} está instalado. Abre ahora «Preparación y ajustes» y ejecuta la preparación una vez; solo entonces el juego arranca con él",
        "Terminé – larp-more-better {tag} de {branch} est installé. Ouvrez maintenant « Préparation et réglages » et lancez la préparation une fois ; le jeu ne démarre avec qu’après cela",
        "Pronto – o larp-more-better {tag} de {branch} está instalado. Agora abra “Preparação e ajustes” e execute a preparação uma vez; só então o jogo inicia com ele",
        "Fertig – larp-more-better {tag} us {branch} isch inschtalliert. Mach jetzt «Iirichtig und Iistellige» uf und la d Iirichtig eimal laufe, erscht dänn startet s Spiel demit",
    ]),
    ("msg.lmb_built_linux", [
        "Fertig – larp-more-better {tag} aus {branch} ist installiert. Klicke jetzt auf „Einrichten“, erst dann startet das Spiel damit. Ob ein unter Linux gebautes larp-more-better richtig läuft, ist noch nicht erprobt",
        "Done – larp-more-better {tag} from {branch} is installed. Now click “Set up”; the game starts with it only after that. Whether a larp-more-better built on Linux runs properly has not been tried yet",
        "Listo – larp-more-better {tag} de {branch} está instalado. Pulsa ahora «Preparar»; solo entonces el juego arranca con él. Aún no se ha probado si un larp-more-better compilado en Linux funciona bien",
        "Terminé – larp-more-better {tag} de {branch} est installé. Cliquez maintenant sur « Préparer » ; le jeu ne démarre avec qu’après cela. Personne n’a encore vérifié si un larp-more-better compilé sous Linux fonctionne bien",
        "Pronto – o larp-more-better {tag} de {branch} está instalado. Agora clique em “Preparar”; só então o jogo inicia com ele. Ainda não foi testado se um larp-more-better compilado no Linux funciona bem",
        "Fertig – larp-more-better {tag} us {branch} isch inschtalliert. Klick jetzt uf «Iirichte», erscht dänn startet s Spiel demit. Öb es under Linux bauts larp-more-better richtig lauft, isch nonig usprobiert",
    ]),
    ("err.lmb_data_dir", [
        "Der Datenordner von larp-more-better (LARP_DATA_DIR in lmb.toml) ist nicht erreichbar, die Spielstände darin können nicht gesichert werden. Schließe das Laufwerk an, lege den Ordner an oder ändere die Einstellung: {p}",
        "larp-more-better’s data folder (LARP_DATA_DIR in lmb.toml) cannot be reached, so the saves in it cannot be backed up. Connect the drive, create the folder or change the setting: {p}",
        "No se puede acceder a la carpeta de datos de larp-more-better (LARP_DATA_DIR en lmb.toml), así que no se pueden copiar sus partidas guardadas. Conecta la unidad, crea la carpeta o cambia el ajuste: {p}",
        "Le dossier de données de larp-more-better (LARP_DATA_DIR dans lmb.toml) est inaccessible, ses sauvegardes ne peuvent pas être copiées. Branchez le lecteur, créez le dossier ou modifiez le réglage : {p}",
        "A pasta de dados do larp-more-better (LARP_DATA_DIR no lmb.toml) não está acessível, então os jogos salvos nela não podem ser copiados. Conecte a unidade, crie a pasta ou altere o ajuste: {p}",
        "De Dateordner vo larp-more-better (LARP_DATA_DIR i lmb.toml) isch nöd erreichbar, d Spielständ dri chönd nöd gsicheret werde. Schlüss s Laufwerk aa, leg de Ordner aa oder ändere d Iistellig: {p}",
    ]),
    ("err.lmb_start", [
        "larp-more-better konnte nicht gestartet werden: {e}",
        "Could not start larp-more-better: {e}",
        "No se pudo iniciar larp-more-better: {e}",
        "Impossible de démarrer larp-more-better : {e}",
        "Não foi possível iniciar o larp-more-better: {e}",
        "larp-more-better hät nöd chöne gstartet werde: {e}",
    ]),
    ("err.lmb_ended", [
        "larp-more-better ist nach {s} Sekunden mit einem Fehler beendet worden (Code: {code}).\nProtokoll des Starts: {log}\nProtokolle des Spiels: {logs}",
        "larp-more-better ended with an error after {s} seconds (code: {code}).\nLog of the start: {log}\nThe game’s logs: {logs}",
        "larp-more-better terminó con un error después de {s} segundos (código: {code}).\nRegistro del inicio: {log}\nRegistros del juego: {logs}",
        "larp-more-better s’est arrêté avec une erreur après {s} secondes (code : {code}).\nJournal du démarrage : {log}\nJournaux du jeu : {logs}",
        "O larp-more-better terminou com um erro depois de {s} segundos (código: {code}).\nLog do início: {log}\nLogs do jogo: {logs}",
        "larp-more-better isch nach {s} Sekunde mit emene Fähler beändet worde (Code: {code}).\nProtokoll vom Start: {log}\nProtokoll vom Spiel: {logs}",
    ]),
    ("err.lmb_proton", [
        "larp-more-better braucht GE-Proton11-19 oder neuer, gestartet wurde es mit einem anderen Proton. Installiere GE-Proton (zum Beispiel mit ProtonUp-Qt) und starte noch einmal.",
        "larp-more-better needs GE-Proton11-19 or newer, but it was started with another Proton. Install GE-Proton (for example with ProtonUp-Qt) and start again.",
        "larp-more-better necesita GE-Proton11-19 o posterior, pero se inició con otro Proton. Instala GE-Proton (por ejemplo con ProtonUp-Qt) y vuelve a iniciar.",
        "larp-more-better a besoin de GE-Proton11-19 ou plus récent, mais il a été lancé avec un autre Proton. Installez GE-Proton (par exemple avec ProtonUp-Qt) et relancez.",
        "O larp-more-better precisa do GE-Proton11-19 ou mais novo, mas foi iniciado com outro Proton. Instale o GE-Proton (por exemplo com o ProtonUp-Qt) e inicie de novo.",
        "larp-more-better bruucht GE-Proton11-19 oder nöier, gstartet worde isch s mit emene andere Proton. Inschtallier GE-Proton (zum Biischpil mit ProtonUp-Qt) und start nomal.",
    ]),
    ("msg.lmb_backup", [
        "Spielstände gesichert: {p}",
        "Saves backed up: {p}",
        "Partidas guardadas copiadas: {p}",
        "Sauvegardes copiées : {p}",
        "Jogos salvos copiados: {p}",
        "Spielständ gsicheret: {p}",
    ]),
    ("err.lmb_missing", [
        "Es fehlen Programme: {names}. Installiere sie und versuche es noch einmal.",
        "Programs are missing: {names}. Install them and try again.",
        "Faltan programas: {names}. Instálalos e inténtalo de nuevo.",
        "Il manque des programmes : {names}. Installez-les et réessayez.",
        "Faltam programas: {names}. Instale-os e tente de novo.",
        "Es fähled Programm: {names}. Installier sie und versuech s nomal.",
    ]),
    ("err.lmb_incomplete", [
        "Im Ordner von larp-more-better fehlen Dateien: {files}. Installiere es in einen neuen Ordner.",
        "Files are missing in larp-more-better’s folder: {files}. Install it into a new folder.",
        "Faltan archivos en la carpeta de larp-more-better: {files}. Instálalo en una carpeta nueva.",
        "Des fichiers manquent dans le dossier de larp-more-better : {files}. Installez-le dans un nouveau dossier.",
        "Faltam arquivos na pasta do larp-more-better: {files}. Instale-o em uma pasta nova.",
        "Im Ordner vo larp-more-better fähled Dateie: {files}. Installier s in en neue Ordner.",
    ]),
    ("err.lmb_game_dir", [
        "Der Spielordner ist nicht vollständig, es fehlt {files}: {p}",
        "The game folder is not complete, {files} is missing: {p}",
        "La carpeta del juego no está completa, falta {files}: {p}",
        "Le dossier du jeu n’est pas complet, il manque {files} : {p}",
        "A pasta do jogo não está completa, falta {files}: {p}",
        "De Spiilordner isch nöd vollständig, es fehlt {files}: {p}",
    ]),
    ("err.lmb_game_twice", [
        "Im Spielordner gibt es zwei Texturarchive, die sich nur in der Groß- und Kleinschreibung unterscheiden: {name}",
        "The game folder has two texture archives that differ only in upper and lower case: {name}",
        "En la carpeta del juego hay dos archivos de texturas que solo se diferencian en mayúsculas y minúsculas: {name}",
        "Le dossier du jeu contient deux archives de textures qui ne diffèrent que par la casse : {name}",
        "A pasta do jogo tem dois arquivos de texturas que só diferem em maiúsculas e minúsculas: {name}",
        "Im Spiilordner häts zwei Texturarchiv, wo sich nur i de Gross- und Chliischriibig underscheided: {name}",
    ]),
    ("err.lmb_path", [
        "Mit diesem Pfad kommen Windows-Programme nicht zurecht (Zeichen wie : ? * oder ein Name mit Punkt oder Leerzeichen am Ende). Benenne den Ordner um: {p}",
        "Windows programs cannot use this path (characters such as : ? * or a name ending in a dot or space). Rename the folder: {p}",
        "Los programas de Windows no pueden usar esta ruta (caracteres como : ? * o un nombre que termina en punto o espacio). Cambia el nombre de la carpeta: {p}",
        "Les programmes Windows ne peuvent pas utiliser ce chemin (caractères comme : ? * ou nom finissant par un point ou une espace). Renommez le dossier : {p}",
        "Programas do Windows não conseguem usar este caminho (caracteres como : ? * ou um nome que termina em ponto ou espaço). Renomeie a pasta: {p}",
        "Mit dem Pfad chömed Windows-Programm nöd z Schlag (Zeiche wie : ? * oder en Name mit Punkt oder Leerzeiche am Schluss). Benenn de Ordner um: {p}",
    ]),
    ("err.lmb_in_git", [
        "larp-more-better darf zum Einrichten nicht in einem Git-Repository liegen ({q}). Verschiebe es: {p}",
        "larp-more-better must not be inside a Git repository ({q}) to be set up. Move it: {p}",
        "Para prepararlo, larp-more-better no puede estar dentro de un repositorio Git ({q}). Muévelo: {p}",
        "Pour être préparé, larp-more-better ne doit pas se trouver dans un dépôt Git ({q}). Déplacez-le : {p}",
        "Para ser preparado, o larp-more-better não pode estar dentro de um repositório Git ({q}). Mova-o: {p}",
        "Zum Iirichte dörf larp-more-better nöd imene Git-Repository ligge ({q}). Verschieb s: {p}",
    ]),
    ("err.lmb_link_game", [
        "Dieser Ordner führt über einen Link in den Spielordner, dort wird nichts geschrieben: {p}",
        "This folder is linked into the game folder, where nothing may be written: {p}",
        "Esta carpeta lleva por un enlace a la carpeta del juego, donde no se escribe nada: {p}",
        "Ce dossier mène par un lien dans le dossier du jeu, où rien ne doit être écrit : {p}",
        "Esta pasta leva por um link à pasta do jogo, onde nada é gravado: {p}",
        "De Ordner füehrt über en Link in Spiilordner, det wird nüt gschribe: {p}",
    ]),
    ("err.lmb_setup_pending", [
        "Die eigene Einrichtung von larp-more-better wurde unterbrochen. Schließe sie in seinem Fenster ab, oder installiere es in einen neuen Ordner.",
        "larp-more-better’s own setup was interrupted. Finish it in its window, or install it into a new folder.",
        "La preparación propia de larp-more-better se interrumpió. Termínala en su ventana o instálalo en una carpeta nueva.",
        "La préparation propre à larp-more-better a été interrompue. Terminez-la dans sa fenêtre ou installez-le dans un nouveau dossier.",
        "A preparação do próprio larp-more-better foi interrompida. Conclua-a na janela dele ou instale-o em uma pasta nova.",
        "Di eiget Iirichtig vo larp-more-better isch underbroche worde. Mach sie i sim Fänschter fertig, oder installier s in en neue Ordner.",
    ]),
    ("err.lmb_converter", [
        "Das Ergebnis von larp-convert ist nicht wie erwartet ({e}). Es wurde nichts übernommen.",
        "The result of larp-convert is not as expected ({e}). None of it was used.",
        "El resultado de larp-convert no es el esperado ({e}). No se ha usado nada de él.",
        "Le résultat de larp-convert n’est pas celui attendu ({e}). Rien n’en a été repris.",
        "O resultado do larp-convert não é o esperado ({e}). Nada dele foi usado.",
        "S Resultat vo larp-convert isch nöd wie erwartet ({e}). Es isch nüt übernoh worde.",
    ]),
    ("err.lmb_tool", [
        "{name} ist fehlgeschlagen ({e}). Was es gemeldet hat, steht im Protokoll.",
        "{name} failed ({e}). What it reported is in the log.",
        "{name} falló ({e}). Lo que indicó está en el registro.",
        "{name} a échoué ({e}). Ses messages sont dans le journal.",
        "{name} falhou ({e}). O que ele informou está no registro.",
        "{name} hät nöd funktioniert ({e}). Was es gmeldet hät, staht im Protokoll.",
    ]),
    ("err.lmb_undo", [
        "{e} Die vorherigen Dateien konnten nicht alle zurückgelegt werden ({why}). Starte das Einrichten noch einmal, es holt das nach. Sicherung: {p}",
        "{e} Not all of the previous files could be put back ({why}). Run the setup again, it will finish that. Backup: {p}",
        "{e} No se pudieron devolver todos los archivos anteriores ({why}). Vuelve a ejecutar la preparación para completarlo. Copia: {p}",
        "{e} Les fichiers précédents n’ont pas tous pu être remis en place ({why}). Relancez la préparation, elle terminera. Copie : {p}",
        "{e} Nem todos os arquivos anteriores puderam ser devolvidos ({why}). Execute a preparação de novo para concluir isso. Cópia: {p}",
        "{e} Di vorherige Dateie händ nöd alli chöne zruggleit werde ({why}). Start s Iirichte nomal, es holt das nah. Sicherig: {p}",
    ]),
    ("err.lmb_bake", [
        "{e} Fertige Texturpakete bleiben erhalten: Starte das Einrichten noch einmal, dann geht es dort weiter.",
        "{e} Finished texture packs are kept: run the setup again to go on from there.",
        "{e} Los paquetes de texturas terminados se conservan: vuelve a ejecutar la preparación para continuar.",
        "{e} Les packs de textures terminés sont conservés : relancez la préparation pour continuer.",
        "{e} Os pacotes de texturas prontos são mantidos: execute a preparação de novo para continuar.",
        "{e} Fertigi Texturpäckli bliibed: Start s Iirichte nomal, dänn gaht s det wiiter.",
    ]),
    ("err.lmb_pack_damaged", [
        "Ein Texturpaket ist beschädigt und wurde umbenannt: {p}. Starte das Einrichten noch einmal, dann wird es neu erstellt.",
        "A texture pack is damaged and was renamed: {p}. Run the setup again to make it anew.",
        "Un paquete de texturas está dañado y se ha renombrado: {p}. Vuelve a ejecutar la preparación para crearlo de nuevo.",
        "Un pack de textures est endommagé et a été renommé : {p}. Relancez la préparation pour le recréer.",
        "Um pacote de texturas está danificado e foi renomeado: {p}. Execute a preparação de novo para recriá-lo.",
        "Es Texturpäckli isch beschädigt und isch umbenannt worde: {p}. Start s Iirichte nomal, dänn wird s neu gmacht.",
    ]),
    ("err.lmb_cancelled", [
        "Einrichten abgebrochen.",
        "Setup cancelled.",
        "Preparación cancelada.",
        "Préparation annulée.",
        "Preparação cancelada.",
        "Iirichte abbroche.",
    ]),
    ("msg.lmb_tools", [
        "Baue die Einrichtungsprogramme von larp-more-better {tag} (einmal pro Version, dauert etwas) …",
        "Building the setup tools of larp-more-better {tag} (once per version, takes a while) …",
        "Compilando las herramientas de preparación de larp-more-better {tag} (una vez por versión, tarda un poco) …",
        "Compilation des outils de préparation de larp-more-better {tag} (une fois par version, cela prend un moment) …",
        "Compilando as ferramentas de preparação do larp-more-better {tag} (uma vez por versão, demora um pouco) …",
        "Baue d Iirichtigsprogramm vo larp-more-better {tag} (eimal pro Version, gaht e Wiili) …",
    ]),
    ("msg.lmb_convert", [
        "Schritt 1 von 2: Wandle das Programm um …",
        "Step 1 of 2: converting the program …",
        "Paso 1 de 2: convirtiendo el programa …",
        "Étape 1 sur 2 : conversion du programme …",
        "Etapa 1 de 2: convertendo o programa …",
        "Schritt 1 vo 2: Wandle s Programm um …",
    ]),
    ("msg.lmb_uptodate", [
        "Die umgewandelten Dateien sind schon aktuell.",
        "The converted files are already up to date.",
        "Los archivos convertidos ya están al día.",
        "Les fichiers convertis sont déjà à jour.",
        "Os arquivos convertidos já estão atualizados.",
        "Di umgwandlete Dateie sind scho aktuell.",
    ]),
    ("msg.lmb_replaced", [
        "Die ersetzten Dateien liegen hier: {p}",
        "The files that were replaced are here: {p}",
        "Los archivos reemplazados están aquí: {p}",
        "Les fichiers remplacés se trouvent ici : {p}",
        "Os arquivos substituídos estão aqui: {p}",
        "Di ersetzte Dateie ligged da: {p}",
    ]),
    ("msg.lmb_restored", [
        "Die vorherigen Dateien sind wieder an ihrem Platz.",
        "The previous files are back in place.",
        "Los archivos anteriores vuelven a estar en su sitio.",
        "Les fichiers précédents sont de nouveau en place.",
        "Os arquivos anteriores estão de volta no lugar.",
        "Di vorherige Dateie sind wider a ihrem Platz.",
    ]),
    ("msg.lmb_undone", [
        "Ein früheres Einrichten wurde unterbrochen. Seine Änderungen sind rückgängig gemacht.",
        "An earlier setup was interrupted. Its changes were undone.",
        "Una preparación anterior se interrumpió. Sus cambios se han deshecho.",
        "Une préparation précédente a été interrompue. Ses modifications ont été annulées.",
        "Uma preparação anterior foi interrompida. As alterações dela foram desfeitas.",
        "Es früehners Iirichte isch underbroche worde. Sini Änderige sind rückgängig gmacht.",
    ]),
    ("msg.lmb_packs", [
        "Schritt 2 von 2: Erstelle {n} Texturpakete, {kept} sind schon fertig (dauert lange) …",
        "Step 2 of 2: making {n} texture packs, {kept} are done already (takes long) …",
        "Paso 2 de 2: creando {n} paquetes de texturas, {kept} ya están listos (tarda mucho) …",
        "Étape 2 sur 2 : création de {n} packs de textures, {kept} sont déjà prêts (c’est long) …",
        "Etapa 2 de 2: criando {n} pacotes de texturas, {kept} já estão prontos (demora bastante) …",
        "Schritt 2 vo 2: Mache {n} Texturpäckli, {kept} sind scho fertig (gaht lang) …",
    ]),
    ("msg.lmb_pack_renamed", [
        "Ein veraltetes Texturpaket wurde umbenannt, du kannst es löschen: {p}",
        "An outdated texture pack was renamed, you can delete it: {p}",
        "Se ha renombrado un paquete de texturas obsoleto, puedes borrarlo: {p}",
        "Un pack de textures obsolète a été renommé, vous pouvez le supprimer : {p}",
        "Um pacote de texturas desatualizado foi renomeado, você pode apagá-lo: {p}",
        "Es veraltets Texturpäckli isch umbenannt worde, du chasch es lösche: {p}",
    ]),
    ("msg.lmb_set_up", [
        "Fertig – larp-more-better {tag} ist eingerichtet",
        "Done – larp-more-better {tag} is set up",
        "Listo – larp-more-better {tag} está preparado",
        "Terminé – larp-more-better {tag} est prêt",
        "Pronto – o larp-more-better {tag} está preparado",
        "Fertig – larp-more-better {tag} isch iigrichtet",
    ]),
    ("err.save_dir", [
        "Ordner konnte nicht gespeichert werden: {e}",
        "Could not save the folder: {e}",
        "No se pudo guardar la carpeta: {e}",
        "Impossible d’enregistrer le dossier : {e}",
        "Não foi possível salvar a pasta: {e}",
        "De Ordner hät nöd chöne gspeicheret werde: {e}",
    ]),
    ("err.share_missing", [
        "Dafür müssen larp und larp-more-better installiert sein",
        "larp and larp-more-better must both be installed for this",
        "Para esto deben estar instalados larp y larp-more-better",
        "larp et larp-more-better doivent tous deux être installés pour cela",
        "Para isso, o larp e o larp-more-better precisam estar instalados",
        "Dafür müend larp und larp-more-better installiert si",
    ]),
    ("err.share_same", [
        "larp und larp-more-better benutzen schon denselben Datenordner – es gibt nichts abzugleichen",
        "larp and larp-more-better already use the same data folder – there is nothing to sync",
        "larp y larp-more-better ya usan la misma carpeta de datos: no hay nada que sincronizar",
        "larp et larp-more-better utilisent déjà le même dossier de données – il n’y a rien à synchroniser",
        "O larp e o larp-more-better já usam a mesma pasta de dados – não há nada para sincronizar",
        "larp und larp-more-better bruuched scho de gliich Dateordner – es git nüt abzgliiche",
    ]),
    ("err.share_link", [
        "{p} ist eine Verknüpfung (Link) – der Launcher gleicht die Spielstände dann nicht ab, um nichts an einem anderen Ort zu ändern",
        "{p} is a link – the launcher does not sync the saves then, so that nothing is changed somewhere else",
        "{p} es un enlace: en ese caso el launcher no sincroniza las partidas, para no cambiar nada en otro lugar",
        "{p} est un lien – dans ce cas, le launcher ne synchronise pas les sauvegardes, pour ne rien modifier ailleurs",
        "{p} é um link – nesse caso o launcher não sincroniza os saves, para não alterar nada em outro lugar",
        "{p} isch e Verchnüpfig (Link) – de Launcher gliicht d Spielständ dänn nöd ab, zum nüt amene andere Ort z ändere",
    ]),
    ("err.share_layout", [
        "Der Launcher kennt den Aufbau dieses Spielstands nicht und gleicht ihn deshalb nicht ab: {p}",
        "The launcher does not know the layout of this save and therefore does not sync it: {p}",
        "El launcher no conoce la estructura de esta partida y por eso no la sincroniza: {p}",
        "Le launcher ne connaît pas la structure de cette sauvegarde et ne la synchronise donc pas : {p}",
        "O launcher não conhece a estrutura deste save e por isso não o sincroniza: {p}",
        "De Launcher kännt de Ufbau vo dem Spielstand nöd und gliicht en drum nöd ab: {p}",
    ]),
    ("err.share_half", [
        "Die Spielstände von {name} sind nicht vollständig: Es braucht die Ordner saves und storage. Starte {name} einmal, speichere und versuche es dann noch einmal",
        "The saves of {name} are not complete: the folders saves and storage are both needed. Start {name} once, save, then try again",
        "Las partidas de {name} no están completas: hacen falta las carpetas saves y storage. Inicia {name} una vez, guarda e inténtalo de nuevo",
        "Les sauvegardes de {name} ne sont pas complètes : les dossiers saves et storage sont tous deux nécessaires. Lancez {name} une fois, sauvegardez, puis réessayez",
        "Os saves do {name} não estão completos: as pastas saves e storage são necessárias. Inicie o {name} uma vez, salve e tente de novo",
        "D Spielständ vo {name} sind nöd vollständig: Es bruucht d Ordner saves und storage. Start {name} eimal, spicher und probier s dänn nomal",
    ]),
    ("err.share_old_larp", [
        "larp-more-better speichert in einem neueren Format, und dein larp hat noch keinen Spielstand in diesem Format geschrieben. Ob es ihn lesen kann, ist nicht sicher, deshalb wurde nichts kopiert. Aktualisiere larp, starte es einmal und speichere, dann gleiche noch einmal ab",
        "larp-more-better saves in a newer format, and your larp has not written a save in it yet. Whether it can read one is not certain, so nothing was copied. Update larp, start it once and save, then sync again",
        "larp-more-better guarda en un formato más nuevo y tu larp aún no ha escrito ninguna partida en él. No es seguro que pueda leerla, por eso no se ha copiado nada. Actualiza larp, inícialo una vez y guarda; luego sincroniza de nuevo",
        "larp-more-better sauvegarde dans un format plus récent, et votre larp n’a encore écrit aucune sauvegarde dans ce format. Il n’est pas certain qu’il puisse la lire, rien n’a donc été copié. Mettez larp à jour, lancez-le une fois et sauvegardez, puis synchronisez à nouveau",
        "O larp-more-better salva em um formato mais novo, e o seu larp ainda não gravou nenhum save nele. Não é certo que consiga ler, por isso nada foi copiado. Atualize o larp, inicie-o uma vez e salve; depois sincronize de novo",
        "larp-more-better spicheret imene neuere Format, und dis larp hät no kei Spielstand i dem Format gschribe. Öb s en cha läse, isch nöd sicher, drum isch nüt kopiert worde. Aktualisier larp, start s eimal und spicher, dänn gliich nomal ab",
    ]),
    ("err.share_pending", [
        "larp-more-better hat einen eigenen Tausch von Spielständen noch nicht abgeschlossen – öffne es einmal, damit es ihn beendet, und schließe es wieder",
        "larp-more-better has not finished an exchange of saves of its own – open it once so it can finish, then close it again",
        "larp-more-better no ha terminado un cambio de partidas propio: ábrelo una vez para que lo termine y ciérralo de nuevo",
        "larp-more-better n’a pas terminé son propre échange de sauvegardes – ouvrez-le une fois pour qu’il le termine, puis refermez-le",
        "O larp-more-better ainda não terminou uma troca de saves própria – abra-o uma vez para ele terminar e feche de novo",
        "larp-more-better hät en eigete Tuusch vo Spielständ no nöd abgschlosse – mach s eimal uf, dass es fertig wird, und mach s wieder zue",
    ]),
    ("err.share_backup", [
        "Die Sicherung der Spielstände ist nicht vollständig, deshalb wurde nichts ersetzt",
        "The backup of the saves is not complete, so nothing was replaced",
        "La copia de las partidas no está completa, por eso no se ha reemplazado nada",
        "La copie de sécurité des sauvegardes n’est pas complète, rien n’a donc été remplacé",
        "O backup dos saves não está completo, por isso nada foi substituído",
        "D Sicherig vo de Spielständ isch nöd vollständig, drum isch nüt ersetzt worde",
    ]),
    ("err.share_interrupted", [
        "Ein abgebrochener Abgleich der Spielstände lässt sich nicht rückgängig machen ({e}). Starte das Spiel noch nicht: Die Spielstände liegen in {p}",
        "A sync of the saves that broke off cannot be undone ({e}). Do not start the game yet: the saves are in {p}",
        "No se puede deshacer una sincronización de partidas interrumpida ({e}). No inicies el juego todavía: las partidas están en {p}",
        "Une synchronisation interrompue des sauvegardes ne peut pas être annulée ({e}). Ne lancez pas encore le jeu : les sauvegardes sont dans {p}",
        "Uma sincronização de saves interrompida não pode ser desfeita ({e}). Não inicie o jogo ainda: os saves estão em {p}",
        "En abbrochene Abgliich vo de Spielständ laat sich nöd rückgängig mache ({e}). Start s Spiel no nöd: D Spielständ liged i {p}",
    ]),
    ("msg.lmb_recommended", [
        "Empfohlene Einstellungen für diesen PC gesetzt",
        "Recommended settings for this PC applied",
        "Ajustes recomendados para este PC aplicados",
        "Réglages recommandés pour ce PC appliqués",
        "Configurações recomendadas para este PC aplicadas",
        "Empfohleni Iistellige für de PC gsetzt",
    ]),
    ("err.updating", [
        "Update läuft – bitte warten",
        "Update in progress – please wait",
        "Actualización en curso – espera, por favor",
        "Mise à jour en cours – veuillez patienter",
        "Atualização em andamento – aguarde",
        "Update lauft – bitte warte",
    ]),
    ("err.other_launcher", [
        "Ein anderes Launcher-Fenster arbeitet gerade in diesem larp-Ordner – warte, bis es fertig ist, oder schließe es",
        "Another launcher window is working in this larp folder – wait until it is done, or close it",
        "Otra ventana del launcher está trabajando en esta carpeta de larp – espera a que termine o ciérrala",
        "Une autre fenêtre du launcher travaille dans ce dossier larp – attendez qu’elle ait fini ou fermez-la",
        "Outra janela do launcher está trabalhando nesta pasta do larp – aguarde até ela terminar ou feche-a",
        "Es anders Launcher-Fänster schaffet grad i dem larp-Ordner – wart, bis es fertig isch, oder mach s zue",
    ]),
    ("selfupdate.no_pair", [
        "Launcher {tag}: Programmdatei oder Prüfsummen-Datei fehlt im Release – kein Update angeboten",
        "Launcher {tag}: the exe or its checksum file is missing from the release – no update offered",
        "Launcher {tag}: falta el ejecutable o su archivo de suma de verificación en la versión – no se ofrece actualización",
        "Launcher {tag} : l’exécutable ou son fichier de somme de contrôle manque dans la version – aucune mise à jour proposée",
        "Launcher {tag}: o executável ou o arquivo de checksum não está na versão – nenhuma atualização oferecida",
        "Launcher {tag}: Programmdatei oder Prüefsumme-Datei fehlt im Release – kei Update aabote",
    ]),
    ("selfupdate.sha_mismatch", [
        "Launcher {tag}: Die Prüfsumme passt nicht zur Programmdatei – kein Update angeboten",
        "Launcher {tag}: the checksum does not match the exe – no update offered",
        "Launcher {tag}: la suma de verificación no coincide con el ejecutable – no se ofrece actualización",
        "Launcher {tag} : la somme de contrôle ne correspond pas à l’exécutable – aucune mise à jour proposée",
        "Launcher {tag}: o checksum não confere com o executável – nenhuma atualização oferecida",
        "Launcher {tag}: D Prüefsumme passt nöd zur Programmdatei – kei Update aabote",
    ]),
    ("selfupdate.sha_unreadable", [
        "Launcher {tag}: Prüfsumme nicht lesbar ({e}) – kein Update angeboten",
        "Launcher {tag}: the checksum could not be read ({e}) – no update offered",
        "Launcher {tag}: no se pudo leer la suma de verificación ({e}) – no se ofrece actualización",
        "Launcher {tag} : somme de contrôle illisible ({e}) – aucune mise à jour proposée",
        "Launcher {tag}: não foi possível ler o checksum ({e}) – nenhuma atualização oferecida",
        "Launcher {tag}: Prüefsumme nöd läsbar ({e}) – kei Update aabote",
    ]),
    ("selfupdate.too_big", [
        "Launcher {tag}: Die Dateigröße im Release ist unplausibel – kein Update angeboten",
        "Launcher {tag}: the file size in the release is implausible – no update offered",
        "Launcher {tag}: el tamaño del archivo en la versión no es plausible – no se ofrece actualización",
        "Launcher {tag} : la taille du fichier dans la version est invraisemblable – aucune mise à jour proposée",
        "Launcher {tag}: o tamanho do arquivo na versão não é plausível – nenhuma atualização oferecida",
        "Launcher {tag}: D Dateigrössi im Release isch unplausibel – kei Update aabote",
    ]),
    ("selfupdate.changed", [
        "Inzwischen gibt es eine andere Launcher-Version – bitte erneut nach Updates suchen",
        "A different launcher version is available now – please check for updates again",
        "Ahora hay otra versión del launcher – busca actualizaciones de nuevo, por favor",
        "Une autre version du launcher est disponible – veuillez relancer la recherche de mises à jour",
        "Agora há outra versão do launcher – procure atualizações de novo",
        "Inzwüsche git s e anderi Launcher-Version – bitte nomal nach Updates sueche",
    ]),
    ("selfupdate.swap_failed", [
        "Der Launcher konnte nicht ausgetauscht werden, die alte Version bleibt: {e}",
        "The launcher could not be replaced, the old version stays: {e}",
        "No se pudo reemplazar el launcher, la versión anterior se mantiene: {e}",
        "Le launcher n’a pas pu être remplacé, l’ancienne version reste : {e}",
        "Não foi possível substituir o launcher, a versão antiga permanece: {e}",
        "De Launcher hät nöd chöne usgwechslet werde, di alt Version blibt: {e}",
    ]),
    ("selfupdate.start_failed", [
        "Der neue Launcher ließ sich nicht starten, die alte Version ist wieder da: {e}",
        "The new launcher could not be started, the old version is back: {e}",
        "No se pudo iniciar el nuevo launcher, la versión anterior está de vuelta: {e}",
        "Le nouveau launcher n’a pas pu démarrer, l’ancienne version est de retour : {e}",
        "Não foi possível iniciar o novo launcher, a versão antiga voltou: {e}",
        "De neu Launcher hät sich nöd la starte, di alt Version isch wieder da: {e}",
    ]),
    ("selfupdate.unpack_failed", [
        "Das Linux-Archiv des Updates ließ sich nicht entpacken, die alte Version bleibt: {e}",
        "The update’s Linux archive could not be unpacked, the old version stays: {e}",
        "No se pudo descomprimir el archivo Linux de la actualización, la versión anterior se mantiene: {e}",
        "L’archive Linux de la mise à jour n’a pas pu être décompressée, l’ancienne version reste : {e}",
        "Não foi possível descompactar o arquivo Linux da atualização, a versão antiga permanece: {e}",
        "S Linux-Archiv vom Update hät sich nöd la uspacke, di alt Version blibt: {e}",
    ]),
    ("selfupdate.unsupported", [
        "Für dieses System gibt es keine Launcher-Releases – Updates bitte von Hand laden",
        "There are no launcher releases for this system – please get updates by hand",
        "No hay versiones del launcher para este sistema – descarga las actualizaciones a mano",
        "Il n’y a pas de versions du launcher pour ce système – téléchargez les mises à jour à la main",
        "Não há versões do launcher para este sistema – baixe as atualizações manualmente",
        "Für das System git s kei Launcher-Releases – Updates bitte vo Hand lade",
    ]),
    ("selfupdate.exe_unknown", [
        "Der Pfad des Launchers ist unbekannt: {e}",
        "The launcher’s own path is unknown: {e}",
        "Se desconoce la ruta del propio launcher: {e}",
        "Le chemin du launcher est inconnu : {e}",
        "O caminho do próprio launcher é desconhecido: {e}",
        "De Pfad vom Launcher isch unbekannt: {e}",
    ]),
    ("msg.install_skip_linked", [
        "Übersprungen: {folder} ist eine Verknüpfung (Junction oder Symlink), Dateien darin werden nicht installiert",
        "Skipped: {folder} is a link (junction or symlink), files in it are not installed",
        "Omitido: {folder} es un enlace (junction o symlink), los archivos que contiene no se instalan",
        "Ignoré : {folder} est un lien (jonction ou lien symbolique), les fichiers qu’il contient ne sont pas installés",
        "Ignorado: {folder} é um link (junção ou symlink), os arquivos dentro dele não são instalados",
        "Übersprunge: {folder} isch e Verknüpfig (Junction oder Symlink), Dateie drin werded nöd installiert",
    ]),
    ("msg.install_no_checksum", [
        "Für {name} ist keine Prüfsumme angegeben – geprüft wird nur die Größe",
        "No checksum is given for {name} – only its size is checked",
        "No se indica suma de comprobación para {name} – solo se comprueba el tamaño",
        "Aucune somme de contrôle n’est fournie pour {name} – seule la taille est vérifiée",
        "Nenhum checksum é informado para {name} – só o tamanho é verificado",
        "Für {name} isch kei Prüefsumme aagä – prüeft wird nur d Grössi",
    ]),
    ("err.running", [
        "Spiel läuft – erst beenden",
        "Game is running – close it first",
        "El juego está en marcha – ciérralo primero",
        "Le jeu est lancé – fermez-le d’abord",
        "O jogo está em execução – feche-o primeiro",
        "S Spiil lauft – zerscht beände",
    ]),
    ("err.larp_stuck", [
        "larp ist beendet, aber Windows wird seinen Prozess nicht los. Starte Windows neu, vorher geht das nicht",
        "larp has ended, but Windows cannot remove its process. Restart Windows; this is not possible before that",
        "larp ha terminado, pero Windows no puede eliminar su proceso. Reinicia Windows; antes no es posible",
        "larp est terminé, mais Windows n’arrive pas à supprimer son processus. Redémarrez Windows ; ce n’est pas possible avant",
        "O larp foi encerrado, mas o Windows não consegue remover o processo. Reinicie o Windows; antes disso não é possível",
        "larp isch beändet, aber Windows wird sin Prozäss nöd los. Start Windows neu, vorher gaht das nöd",
    ]),
    ("err.stop_failed", [
        "larp ließ sich nicht beenden und läuft weiter. Schließe es selbst, notfalls im Task-Manager. Klappt auch das nicht, starte Windows neu",
        "larp could not be stopped and is still running. Close it yourself, in the Task Manager if needed. If that fails too, restart Windows",
        "No se pudo detener larp y sigue en marcha. Ciérralo tú mismo, si hace falta en el Administrador de tareas. Si tampoco funciona, reinicia Windows",
        "Impossible d’arrêter larp, il tourne encore. Fermez-le vous-même, au besoin dans le Gestionnaire des tâches. Si cela échoue aussi, redémarrez Windows",
        "Não foi possível parar o larp e ele continua em execução. Feche-o você mesmo, se preciso no Gerenciador de Tarefas. Se isso também falhar, reinicie o Windows",
        "larp hät sich nöd la beände und lauft wiiter. Mach s sälber zue, zur Not im Task-Manager. Gaht das au nöd, start Windows neu",
    ]),
    ("err.play_start", [
        "Spiel konnte nicht gestartet werden: {e}",
        "Could not start the game: {e}",
        "No se pudo iniciar el juego: {e}",
        "Impossible de lancer le jeu : {e}",
        "Não foi possível iniciar o jogo: {e}",
        "S Spiil hät nöd chöne gstartet werde: {e}",
    ]),
    ("err.target_not_empty", [
        "In diesem Ordner liegen schon andere Dateien – wähle einen leeren oder neuen Ordner für larp: {p}",
        "This folder already has other files in it – pick an empty or new folder for larp: {p}",
        "Esta carpeta ya contiene otros archivos – elige una carpeta vacía o nueva para larp: {p}",
        "Ce dossier contient déjà d’autres fichiers – choisissez un dossier vide ou nouveau pour larp : {p}",
        "Esta pasta já tem outros arquivos – escolha uma pasta vazia ou nova para o larp: {p}",
        "I dem Ordner häts scho anderi Dateie – wähl en leere oder neue Ordner für larp: {p}",
    ]),
    ("err.target_link", [
        "Dieser Ordner ist eine Verknüpfung (Junction oder Symlink) – wähle einen echten Ordner für larp: {p}",
        "This folder is a link (junction or symlink) – pick a real folder for larp: {p}",
        "Esta carpeta es un enlace (junction o symlink) – elige una carpeta real para larp: {p}",
        "Ce dossier est un lien (jonction ou lien symbolique) – choisissez un vrai dossier pour larp : {p}",
        "Esta pasta é um link (junção ou symlink) – escolha uma pasta real para o larp: {p}",
        "De Ordner isch e Verknüpfig (Junction oder Symlink) – wähl en echte Ordner für larp: {p}",
    ]),
    ("err.target_system", [
        "larp kann nicht unter „Programme“ oder „Windows“ installiert werden: {p}",
        "larp cannot be installed inside Program Files or Windows: {p}",
        "larp no se puede instalar dentro de Archivos de programa o Windows: {p}",
        "larp ne peut pas être installé dans Program Files ou Windows : {p}",
        "O larp não pode ser instalado em Arquivos de Programas ou Windows: {p}",
        "larp cha nöd under «Programme» oder «Windows» installiert werde: {p}",
    ]),
    ("err.target_game", [
        "larp gehört nicht in den Spielordner – wähle einen eigenen Ordner: {p}",
        "larp does not belong in the game folder – pick a folder of its own: {p}",
        "larp no va en la carpeta del juego – elige una carpeta propia: {p}",
        "larp n’a pas sa place dans le dossier du jeu – choisissez un dossier à part : {p}",
        "O larp não deve ficar na pasta do jogo – escolha uma pasta própria: {p}",
        "larp ghört nöd in Spiilordner – wähl en eigete Ordner: {p}",
    ]),
    ("err.target_relative", [
        "Bitte einen vollständigen Pfad angeben (z. B. C:\\Spiele\\Larp): {p}",
        "Please enter a full path (for example C:\\Games\\Larp): {p}",
        "Indica una ruta completa (por ejemplo C:\\Juegos\\Larp): {p}",
        "Indiquez un chemin complet (par exemple C:\\Jeux\\Larp) : {p}",
        "Informe um caminho completo (por exemplo C:\\Jogos\\Larp): {p}",
        "Bitte en vollständige Pfad aagä (z. B. C:\\Spiele\\Larp): {p}",
    ]),
    ("err.fresh_needs_full", [
        "Für eine Erstinstallation wird das FULL-Paket gebraucht",
        "A first install needs the FULL package",
        "Una primera instalación necesita el paquete FULL",
        "Une première installation nécessite le paquet FULL",
        "Uma primeira instalação precisa do pacote FULL",
        "Für e Erschtinstallation bruuchts s FULL-Paket",
    ]),
    ("err.game_dir_no_exe", [
        "In diesem Ordner liegt keine game_scarlett_master.exe: {p}",
        "This folder has no game_scarlett_master.exe: {p}",
        "Esta carpeta no contiene game_scarlett_master.exe: {p}",
        "Ce dossier ne contient pas game_scarlett_master.exe : {p}",
        "Esta pasta não contém game_scarlett_master.exe: {p}",
        "I dem Ordner hät s kei game_scarlett_master.exe: {p}",
    ]),
    ("err.no_run_sh", [
        "Das ist keine Linux-Version von larp: {p} fehlt. Installiere auf der Seite „Engine“ eine Linux-Version.",
        "This is not a Linux version of larp: {p} is missing. Install a Linux version on the Engine page.",
        "Esta no es una versión de larp para Linux: falta {p}. Instala una versión para Linux en la página Motor.",
        "Ce n’est pas une version Linux de larp : {p} est absent. Installe une version Linux sur la page Moteur.",
        "Esta não é uma versão do larp para Linux: {p} está faltando. Instale uma versão para Linux na página Motor.",
        "Das isch kei Linux-Version vo larp: {p} fehlt. Installier uf de Siite «Engine» e Linux-Version.",
    ]),
    ("err.no_game_dir", [
        "Kein Spielordner gesetzt – bitte den Ordner mit game_scarlett_master.exe angeben",
        "No game folder set – please enter the folder that contains game_scarlett_master.exe",
        "No hay carpeta del juego – indica la carpeta que contiene game_scarlett_master.exe",
        "Aucun dossier du jeu défini – indiquez le dossier qui contient game_scarlett_master.exe",
        "Nenhuma pasta do jogo definida – informe a pasta que contém game_scarlett_master.exe",
        "Kei Spiilordner gsetzt – bitte de Ordner mit game_scarlett_master.exe aagä",
    ]),
    ("err.game_missing", [
        "Spiel nicht gefunden: {p} – Spielordner prüfen",
        "Game not found: {p} – check the game folder",
        "Juego no encontrado: {p} – revisa la carpeta del juego",
        "Jeu introuvable : {p} – vérifiez le dossier du jeu",
        "Jogo não encontrado: {p} – verifique a pasta do jogo",
        "Spiil nöd gfunde: {p} – Spiilordner prüefe",
    ]),
    ("err.value_newline", [
        "{key}: Wert darf keinen Zeilenumbruch enthalten",
        "{key}: value must not contain a line break",
        "{key}: el valor no puede contener saltos de línea",
        "{key} : la valeur ne doit pas contenir de saut de ligne",
        "{key}: o valor não pode conter quebra de linha",
        "{key}: De Wert darf kei Zeileumbruch ha",
    ]),
    ("err.value_empty", [
        "{key}: Wert darf nicht leer sein",
        "{key}: value must not be empty",
        "{key}: el valor no puede estar vacío",
        "{key} : la valeur ne doit pas être vide",
        "{key}: o valor não pode ficar vazio",
        "{key}: De Wert darf nöd leer sii",
    ]),
    ("err.unknown_option", [
        "Unbekannte Option: {key}",
        "Unknown option: {key}",
        "Opción desconocida: {key}",
        "Option inconnue : {key}",
        "Opção desconhecida: {key}",
        "Unbekannti Option: {key}",
    ]),
    ("err.rec_stale", [
        "Die Empfehlung für {key} gilt nicht mehr – bitte die Empfehlungen neu öffnen",
        "The recommendation for {key} no longer applies – please open the recommendations again",
        "La recomendación para {key} ya no es válida – vuelve a abrir las recomendaciones",
        "La recommandation pour {key} ne s’applique plus – rouvre les recommandations",
        "A recomendação para {key} não vale mais – abra as recomendações de novo",
        "D Empfehlig für {key} gilt nümme – bitte d Empfehlige neu uftue",
    ]),
    ("err.unknown_game_setting", [
        "Unbekannte Spiel-Einstellung: {key}",
        "Unknown game setting: {key}",
        "Ajuste del juego desconocido: {key}",
        "Paramètre de jeu inconnu : {key}",
        "Configuração do jogo desconhecida: {key}",
        "Unbekannti Spiil-Iistellig: {key}",
    ]),
    ("err.first_start_only", [
        "{key}: erst nach dem ersten Spielstart einstellbar (settings.ini fehlt noch)",
        "{key}: can only be set after the first game start (settings.ini is missing)",
        "{key}: solo se puede ajustar tras el primer inicio (falta settings.ini)",
        "{key} : réglable seulement après le premier lancement (settings.ini manquant)",
        "{key}: só pode ser definido após o primeiro início (falta settings.ini)",
        "{key}: erscht nach em erschte Spiilstart iistellbar (settings.ini fehlt no)",
    ]),
    ("err.invalid_allowed", [
        "{key}: „{value}“ ist ungültig (erlaubt: {allowed})",
        "{key}: “{value}” is invalid (allowed: {allowed})",
        "{key}: «{value}» no es válido (permitido: {allowed})",
        "{key} : « {value} » n’est pas valide (autorisé : {allowed})",
        "{key}: “{value}” é inválido (permitido: {allowed})",
        "{key}: «{value}» isch ungültig (erlaubt: {allowed})",
    ]),
    // options.ini: the key's words or a number range
    ("err.invalid_words_or_range", [
        "{key}: „{value}“ ist ungültig ({words} oder {min} bis {max})",
        "{key}: “{value}” is invalid ({words} or {min} to {max})",
        "{key}: «{value}» no es válido ({words} o de {min} a {max})",
        "{key} : « {value} » n’est pas valide ({words} ou de {min} à {max})",
        "{key}: “{value}” é inválido ({words} ou de {min} a {max})",
        "{key}: «{value}» isch ungültig ({words} oder {min} bis {max})",
    ]),
    // settings.ini: {words} is the key's choices, each followed by ", " (or empty)
    ("err.invalid_int_range", [
        "{key}: „{value}“ ist ungültig ({words}ganze Zahl von {min} bis {max})",
        "{key}: “{value}” is invalid ({words}whole number from {min} to {max})",
        "{key}: «{value}» no es válido ({words}número entero de {min} a {max})",
        "{key} : « {value} » n’est pas valide ({words}nombre entier de {min} à {max})",
        "{key}: “{value}” é inválido ({words}número inteiro de {min} a {max})",
        "{key}: «{value}» isch ungültig ({words}ganzi Zahl vo {min} bis {max})",
    ]),
    ("err.read_file", [
        "{file} konnte nicht gelesen werden: {e}",
        "Could not read {file}: {e}",
        "No se pudo leer {file}: {e}",
        "Impossible de lire {file} : {e}",
        "Não foi possível ler {file}: {e}",
        "{file} hät nöd chöne gläse werde: {e}",
    ]),
    ("err.write_file", [
        "{file} konnte nicht geschrieben werden: {e}",
        "Could not write {file}: {e}",
        "No se pudo escribir {file}: {e}",
        "Impossible d’écrire {file} : {e}",
        "Não foi possível gravar {file}: {e}",
        "{file} hät nöd chöne gschribe werde: {e}",
    ]),
    ("err.git_missing", [
        "git wurde nicht gefunden",
        "git was not found",
        "No se encontró git",
        "git est introuvable",
        "O git não foi encontrado",
        "git isch nöd gfunde worde",
    ]),
    ("err.releases_fetch", [
        "Die Release-Liste konnte nicht geladen werden: {e}",
        "Could not load the release list: {e}",
        "No se pudo cargar la lista de versiones: {e}",
        "Impossible de charger la liste des versions : {e}",
        "Não foi possível carregar a lista de versões: {e}",
        "D Release-Lischte hät nöd chöne glade werde: {e}",
    ]),
    ("err.wait_game", [
        "Warten auf das Spiel fehlgeschlagen: {e}",
        "Waiting for the game failed: {e}",
        "Error al esperar al juego: {e}",
        "Échec de l’attente du jeu : {e}",
        "Falha ao aguardar o jogo: {e}",
        "S Warte uf s Spiil hät nöd funktioniert: {e}",
    ]),
    ("err.start_failed", [
        "Start fehlgeschlagen: {e}",
        "Start failed: {e}",
        "Error al iniciar: {e}",
        "Échec du lancement : {e}",
        "Falha ao iniciar: {e}",
        "Start hät nöd funktioniert: {e}",
    ]),
    ("err.game_exit_code", [
        "Spiel beendet mit Code {code}",
        "Game exited with code {code}",
        "El juego terminó con el código {code}",
        "Le jeu s’est terminé avec le code {code}",
        "O jogo terminou com o código {code}",
        "S Spiil isch mit Code {code} beändet worde",
    ]),
    ("err.game_aborted", [
        "Spiel beendet (abgebrochen)",
        "Game ended (aborted)",
        "El juego terminó (interrumpido)",
        "Le jeu s’est terminé (interrompu)",
        "O jogo terminou (interrompido)",
        "S Spiil isch beändet worde (abbroche)",
    ]),
    // ---- controls.ini ----
    ("err.unknown_action", [
        "Unbekannte Aktion: {action}",
        "Unknown action: {action}",
        "Acción desconocida: {action}",
        "Action inconnue : {action}",
        "Ação desconhecida: {action}",
        "Unbekannti Aktion: {action}",
    ]),
    ("err.invalid_key", [
        "Unbekannte Taste: „{key}“",
        "Unknown key: “{key}”",
        "Tecla desconocida: «{key}»",
        "Touche inconnue : « {key} »",
        "Tecla desconhecida: “{key}”",
        "Unbekannti Taste: «{key}»",
    ]),
    ("err.invalid_decimal_range", [
        "{key}: „{value}“ ist ungültig (eine Zahl von {min} bis {max})",
        "{key}: “{value}” is invalid (a number from {min} to {max})",
        "{key}: «{value}» no es válido (un número de {min} a {max})",
        "{key} : « {value} » n’est pas valide (un nombre de {min} à {max})",
        "{key}: “{value}” é inválido (um número de {min} a {max})",
        "{key}: «{value}» isch ungültig (e Zahl vo {min} bis {max})",
    ]),
    ("err.single_key", [
        "{action}: nur eine Taste möglich",
        "{action}: only one key is possible",
        "{action}: solo se admite una tecla",
        "{action} : une seule touche possible",
        "{action}: só é possível uma tecla",
        "{action}: nur ei Taste möglich",
    ]),
    // ---- crash help (crash.rs, known_crashes.json) ----
    ("msg.crash_prompt_intro", [
        "Ich spiele den Titel über die Kompatibilitätsschicht larp am PC, es ist abgestürzt – hilf mir Schritt für Schritt, die Ursache und eine Lösung zu finden.",
        "I play the game through the larp compatibility layer on PC, it crashed, help me find the cause and a fix step by step.",
        "Juego al título en PC con la capa de compatibilidad larp y se ha cerrado por un fallo; ayúdame paso a paso a encontrar la causa y una solución.",
        "Je joue au titre sur PC via la couche de compatibilité larp, le jeu a planté : aide-moi pas à pas à trouver la cause et une solution.",
        "Eu jogo o título no PC pela camada de compatibilidade larp, o jogo travou e fechou; me ajude passo a passo a encontrar a causa e uma solução.",
        "Ich spiele s Spiil über d Kompatibilitätsschicht larp am PC, es isch abgstürzt – hilf mir Schritt für Schritt, d Ursach und e Lösig z finde.",
    ]),
    ("err.unknown_chat_site", [
        "Unbekannte Chat-Seite: {site}",
        "Unknown chat site: {site}",
        "Sitio de chat desconocido: {site}",
        "Site de chat inconnu : {site}",
        "Site de chat desconhecido: {site}",
        "Unbekannti Chat-Siite: {site}",
    ]),
    ("err.unknown_link", [
        "Unbekannter Link: {name}",
        "Unknown link: {name}",
        "Enlace desconocido: {name}",
        "Lien inconnu : {name}",
        "Link desconhecido: {name}",
        "Unbekannte Link: {name}",
    ]),
    ("err.winget_missing", [
        "winget fehlt – über den Microsoft Store „App Installer“ installieren",
        "winget is missing – install “App Installer” from the Microsoft Store",
        "Falta winget: instala «Instalador de aplicación» desde Microsoft Store",
        "winget manquant – installe « Programme d’installation d’application » depuis le Microsoft Store",
        "winget ausente – instale o “Instalador de Aplicativo” pela Microsoft Store",
        "winget fehlt – über de Microsoft Store «App Installer» installiere",
    ]),
    ("err.winget_start", [
        "PowerShell-Fenster konnte nicht geöffnet werden: {e}",
        "Could not open the PowerShell window: {e}",
        "No se pudo abrir la ventana de PowerShell: {e}",
        "Impossible d’ouvrir la fenêtre PowerShell : {e}",
        "Não foi possível abrir a janela do PowerShell: {e}",
        "S PowerShell-Fänster hät nöd chöne uftaa werde: {e}",
    ]),
    ("err.open_chat", [
        "Browser konnte nicht geöffnet werden: {e}",
        "Could not open the browser: {e}",
        "No se pudo abrir el navegador: {e}",
        "Impossible d’ouvrir le navigateur : {e}",
        "Não foi possível abrir o navegador: {e}",
        "De Browser hät nöd chöne uftaa werde: {e}",
    ]),
    ("err.pagefile_failed", [
        "Auslagerungsdatei konnte nicht geändert werden: {e}",
        "Could not change the page file: {e}",
        "No se pudo cambiar el archivo de paginación: {e}",
        "Impossible de modifier le fichier d’échange : {e}",
        "Não foi possível alterar o arquivo de paginação: {e}",
        "D Uslagerigsdatei hät nöd chöne gänderet werde: {e}",
    ]),
    ("err.pagefile_changed", [
        "Die Werte haben sich inzwischen geändert – bitte erneut prüfen. Nichts wurde geändert.",
        "The values have changed in the meantime – please check again. Nothing was changed.",
        "Los valores han cambiado entretanto; vuelve a comprobar. No se cambió nada.",
        "Les valeurs ont changé entre-temps – vérifie à nouveau. Rien n’a été modifié.",
        "Os valores mudaram nesse meio-tempo – verifique de novo. Nada foi alterado.",
        "D Wert händ sich inzwüsche gänderet – bitte nomal prüefe. Es isch nüt gänderet worde.",
    ]),
    ("err.pagefile_timeout", [
        "Die Änderung der Auslagerungsdatei hat nicht innerhalb von 2 Minuten geantwortet – bitte erneut prüfen.",
        "Changing the page file did not answer within 2 minutes – please check again.",
        "El cambio del archivo de paginación no respondió en 2 minutos; vuelve a comprobar.",
        "La modification du fichier d’échange n’a pas répondu en 2 minutes – vérifie à nouveau.",
        "A alteração do arquivo de paginação não respondeu em 2 minutos – verifique de novo.",
        "D Änderig vo de Uslagerigsdatei hät nöd innert 2 Minute antwortet – bitte nomal prüefe.",
    ]),
    ("err.pagefile_restart", [
        "Neustart konnte nicht gestartet werden: {e}",
        "Could not start the restart: {e}",
        "No se pudo iniciar el reinicio: {e}",
        "Impossible de lancer le redémarrage : {e}",
        "Não foi possível iniciar a reinicialização: {e}",
        "De Neustart hät nöd chöne gstartet werde: {e}",
    ]),
    ("err.checksum", [
        "Download beschädigt (Größe oder Prüfsumme stimmt nicht) – nichts wurde installiert",
        "Download damaged (size or checksum does not match) – nothing was installed",
        "Descarga dañada (el tamaño o la suma de comprobación no coinciden) – no se instaló nada",
        "Téléchargement endommagé (taille ou somme de contrôle incorrecte) – rien n’a été installé",
        "Download danificado (tamanho ou checksum não confere) – nada foi instalado",
        "Download kaputt (Grössi oder Prüefsumme stimmt nöd) – es isch nüt installiert worde",
    ]),
    ("err.download", [
        "Download fehlgeschlagen: {e}",
        "Download failed: {e}",
        "Error en la descarga: {e}",
        "Échec du téléchargement : {e}",
        "Falha no download: {e}",
        "Download hät nöd funktioniert: {e}",
    ]),
    ("err.download_unreachable", [
        "Download fehlgeschlagen: {host} ist nicht erreichbar. Entweder ist der Server ausgefallen, oder dein Internet-Anbieter oder ein Webschutz sperrt die Adresse; ob das so ist, zeigt dir die Seite im Browser. ({e})",
        "Download failed: {host} cannot be reached. Either the server is down, or your internet provider or a web filter blocks the address; open it in the browser to see which. ({e})",
        "Error en la descarga: no se puede acceder a {host}. O el servidor no funciona, o tu proveedor de internet o un filtro web bloquea la dirección; ábrela en el navegador para comprobarlo. ({e})",
        "Échec du téléchargement : {host} est injoignable. Soit le serveur est en panne, soit ton fournisseur d’accès ou un filtre web bloque l’adresse ; ouvre-la dans le navigateur pour le savoir. ({e})",
        "Falha no download: não foi possível acessar {host}. Ou o servidor está fora do ar, ou seu provedor de internet ou um filtro web bloqueia o endereço; abra-o no navegador para verificar. ({e})",
        "Download hät nöd funktioniert: {host} isch nöd erreichbar. Entweder isch de Server usgfalle, oder din Internet-Aabieter oder en Webschutz sperrt d Adresse; öb das so isch, zeigt dir d Siite im Browser. ({e})",
    ]),
    ("err.download_host", [
        "Download-Adresse nicht erlaubt: {host}",
        "Download address not allowed: {host}",
        "Dirección de descarga no permitida: {host}",
        "Adresse de téléchargement non autorisée : {host}",
        "Endereço de download não permitido: {host}",
        "Download-Adresse nöd erlaubt: {host}",
    ]),
    ("err.download_cancelled", [
        "Download abgebrochen",
        "Download cancelled",
        "Descarga cancelada",
        "Téléchargement annulé",
        "Download cancelado",
        "Download abbroche",
    ]),
    ("err.zip_invalid", [
        "Das Release-Archiv ist ungültig: {e}",
        "The release archive is invalid: {e}",
        "El archivo de la versión no es válido: {e}",
        "L’archive de la version est invalide : {e}",
        "O arquivo do release é inválido: {e}",
        "S Release-Archiv isch ungültig: {e}",
    ]),
    ("err.zip_layout", [
        "Das Release-Archiv hat keinen eindeutigen larp-Ordner (bin\\ fehlt oder kommt mehrfach vor)",
        "The release archive has no single larp folder (bin\\ is missing or appears more than once)",
        "El archivo de la versión no tiene una única carpeta de larp (falta bin\\ o aparece varias veces)",
        "L’archive de la version n’a pas de dossier larp unique (bin\\ manque ou apparaît plusieurs fois)",
        "O arquivo do release não tem uma única pasta do larp (bin\\ falta ou aparece mais de uma vez)",
        "S Release-Archiv hät kein eidüütige larp-Ordner (bin\\ fehlt oder chunt mehrmals vor)",
    ]),
    ("err.zip_unsafe", [
        "Unsicherer Pfad im Release-Archiv, nichts wurde installiert: {name}",
        "Unsafe path in the release archive, nothing was installed: {name}",
        "Ruta no segura en el archivo de la versión, no se instaló nada: {name}",
        "Chemin non sûr dans l’archive de la version, rien n’a été installé : {name}",
        "Caminho inseguro no arquivo do release, nada foi instalado: {name}",
        "Unsichere Pfad im Release-Archiv, es isch nüt installiert worde: {name}",
    ]),
    ("err.disk_space", [
        "Nicht genug Speicherplatz: {need} nötig, {free} frei",
        "Not enough disk space: {need} needed, {free} free",
        "No hay suficiente espacio en disco: se necesitan {need}, hay {free} libres",
        "Espace disque insuffisant : {need} nécessaires, {free} libres",
        "Espaço em disco insuficiente: {need} necessários, {free} livres",
        "Nöd gnueg Speicherplatz: {need} nötig, {free} frei",
    ]),
    ("err.install_conflict", [
        "{file} kann im larp-Ordner nicht ersetzt werden (ein Ordner oder eine neue Datei ist im Weg)",
        "{file} cannot be replaced in the larp folder (a folder or a new file is in the way)",
        "{file} no se puede reemplazar en la carpeta de larp (una carpeta o un archivo nuevo lo impide)",
        "{file} ne peut pas être remplacé dans le dossier larp (un dossier ou un nouveau fichier gêne)",
        "{file} não pode ser substituído na pasta do larp (uma pasta ou um arquivo novo está no caminho)",
        "{file} cha im larp-Ordner nöd ersetzt werde (en Ordner oder e neui Datei isch im Weg)",
    ]),
    ("err.install_failed", [
        "Installation fehlgeschlagen, die vorherigen Dateien wurden wiederhergestellt: {e}",
        "Installation failed, the previous files were restored: {e}",
        "La instalación falló, se restauraron los archivos anteriores: {e}",
        "Échec de l’installation, les fichiers précédents ont été restaurés : {e}",
        "A instalação falhou, os arquivos anteriores foram restaurados: {e}",
        "Installation hät nöd funktioniert, di vorherige Dateie sind wiederhergstellt worde: {e}",
    ]),
    ("err.install_restore_failed", [
        "Installation fehlgeschlagen ({e}) und die Wiederherstellung war unvollständig ({restore}). Die Sicherung liegt in bin\\previous.",
        "Installation failed ({e}) and the restore was incomplete ({restore}). The backup is in bin\\previous.",
        "La instalación falló ({e}) y la restauración quedó incompleta ({restore}). La copia de seguridad está en bin\\previous.",
        "Échec de l’installation ({e}) et restauration incomplète ({restore}). La sauvegarde se trouve dans bin\\previous.",
        "A instalação falhou ({e}) e a restauração ficou incompleta ({restore}). O backup está em bin\\previous.",
        "Installation hät nöd funktioniert ({e}) und s Wiederherstelle isch unvollständig gsi ({restore}). D Sicherig isch i bin\\previous.",
    ]),
    ("err.restore_failed", [
        "Wiederherstellen unvollständig, die Sicherung in bin\\previous bleibt erhalten: {e}",
        "Restore incomplete, the backup in bin\\previous is kept: {e}",
        "Restauración incompleta, se conserva la copia de seguridad en bin\\previous: {e}",
        "Restauration incomplète, la sauvegarde dans bin\\previous est conservée : {e}",
        "Restauração incompleta, o backup em bin\\previous foi mantido: {e}",
        "Wiederherstelle unvollständig, d Sicherig i bin\\previous blibt erhalte: {e}",
    ]),
    ("err.nothing_to_restore", [
        "Es gibt keine vorherige Version zum Wiederherstellen",
        "There is no previous version to restore",
        "No hay ninguna versión anterior para restaurar",
        "Il n’y a pas de version précédente à restaurer",
        "Não há versão anterior para restaurar",
        "Es git kei vorherigi Version zum Wiederherstelle",
    ]),
    ("err.linked_folder", [
        "Der Ordner {folder} im larp-Ordner ist eine Verknüpfung (Junction oder Symlink) – dorthin wird nicht geschrieben",
        "The folder {folder} in the larp folder is a link (junction or symlink) – nothing is written through it",
        "La carpeta {folder} dentro de la carpeta de larp es un enlace (junction o symlink) – no se escribe a través de ella",
        "Le dossier {folder} du dossier larp est un lien (jonction ou lien symbolique) – rien n’y est écrit",
        "A pasta {folder} dentro da pasta do larp é um link (junção ou symlink) – nada é gravado através dela",
        "De Ordner {folder} im larp-Ordner isch e Verknüpfig (Junction oder Symlink) – det ane wird nüt gschribe",
    ]),
    ("err.install_commit", [
        "Die Installation ist erfolgreich, aber die ältere Sicherung konnte nicht beiseitegelegt werden ({e}). Weitere Installationen bleiben gesperrt, bis die Sicherung verworfen oder wiederhergestellt wird.",
        "The install succeeded, but the older backup could not be set aside ({e}). Further installs stay blocked until the backup is discarded or restored.",
        "La instalación se completó, pero la copia de seguridad anterior no se pudo apartar ({e}). Las siguientes instalaciones quedan bloqueadas hasta que se descarte o restaure la copia.",
        "L’installation a réussi, mais l’ancienne sauvegarde n’a pas pu être mise de côté ({e}). Les prochaines installations restent bloquées jusqu’à ce que la sauvegarde soit abandonnée ou restaurée.",
        "A instalação foi concluída, mas o backup mais antigo não pôde ser posto de lado ({e}). Novas instalações ficam bloqueadas até o backup ser descartado ou restaurado.",
        "D Installation hät klappet, aber di älter Sicherig hät nöd chöne uf d Siite gleit werde ({e}). Wiiteri Installatione bliibed gsperrt, bis d Sicherig verworfe oder wiederhergstellt wird.",
    ]),
    ("err.backup_commit", [
        "Die neue Sicherung ist angelegt, aber die ältere konnte nicht beiseitegelegt werden ({e}). Es wurde nichts geändert; weitere Installationen bleiben gesperrt, bis die Sicherung verworfen oder wiederhergestellt wird.",
        "The new backup was made, but the older one could not be set aside ({e}). Nothing was changed; further installs stay blocked until the backup is discarded or restored.",
        "Se creó la nueva copia de seguridad, pero la anterior no se pudo apartar ({e}). No se cambió nada; las siguientes instalaciones quedan bloqueadas hasta que se descarte o restaure la copia.",
        "La nouvelle sauvegarde a été créée, mais l’ancienne n’a pas pu être mise de côté ({e}). Rien n’a été modifié ; les prochaines installations restent bloquées jusqu’à ce que la sauvegarde soit abandonnée ou restaurée.",
        "O novo backup foi criado, mas o mais antigo não pôde ser posto de lado ({e}). Nada foi alterado; novas instalações ficam bloqueadas até o backup ser descartado ou restaurado.",
        "D neu Sicherig isch aagleit, aber di älter hät nöd chöne uf d Siite gleit werde ({e}). Es isch nüt gänderet worde; wiiteri Installatione bliibed gsperrt, bis d Sicherig verworfe oder wiederhergstellt wird.",
    ]),
    ("err.restore_pending", [
        "Eine frühere Wiederherstellung ist nicht abgeschlossen – bitte zuerst 'Vorherige Version wiederherstellen'",
        "An earlier restore did not finish – please use 'Restore previous version' first",
        "Una restauración anterior no se completó – usa primero 'Restaurar la versión anterior'",
        "Une restauration précédente n’est pas terminée – utilisez d’abord « Restaurer la version précédente »",
        "Uma restauração anterior não foi concluída – use primeiro 'Restaurar versão anterior'",
        "Es früehers Wiederherstelle isch nöd fertig – bitte zerscht 'Vorherigi Version wiederherstelle'",
    ]),
    ("err.rate_limit", [
        "{host} lässt gerade keine weiteren Abfragen zu (HTTP {code}) – bitte in einer Stunde erneut versuchen",
        "{host} allows no more requests right now (HTTP {code}) – please try again in an hour",
        "{host} no permite más consultas por ahora (HTTP {code}) – vuelve a intentarlo dentro de una hora",
        "{host} n’accepte plus de requêtes pour le moment (HTTP {code}) – réessayez dans une heure",
        "{host} não permite mais consultas agora (HTTP {code}) – tente novamente em uma hora",
        "{host} laht grad kei wiiteri Abfroge zue (HTTP {code}) – bitte innere Stund nomal probiere",
    ]),
    ("err.not_git", [
        "{p} ist kein git-Ordner (Arbeitskopie)",
        "{p} is not a git folder (work tree)",
        "{p} no es una carpeta de git (copia de trabajo)",
        "{p} n’est pas un dossier git (copie de travail)",
        "{p} não é uma pasta do git (cópia de trabalho)",
        "{p} isch kein git-Ordner (Arbeitskopie)",
    ]),
    ("err.install_interrupted", [
        "Die letzte Installation wurde unterbrochen – bitte wiederherstellen oder Sicherung beiseitelegen",
        "The last install was interrupted – please restore or set the backup aside",
        "La última instalación se interrumpió – restaura o aparta la copia de seguridad",
        "La dernière installation a été interrompue – restaurez ou mettez la sauvegarde de côté",
        "A última instalação foi interrompida – restaure ou ponha o backup de lado",
        "Di letscht Installation isch unterbroche worde – bitte wiederherstelle oder d Sicherig uf d Siite lege",
    ]),
    ("err.branch_missing", [
        "Den Branch {branch} gibt es im Repository nicht (mehr)",
        "The branch {branch} does not exist in the repository (any more)",
        "La rama {branch} no existe (ya) en el repositorio",
        "La branche {branch} n’existe pas (ou plus) dans le dépôt",
        "O branch {branch} não existe (mais) no repositório",
        "De Branch {branch} git s im Repository nöd (meh)",
    ]),
    ("err.release_not_found", [
        "Release {tag} nicht gefunden",
        "Release {tag} not found",
        "No se encontró la versión {tag}",
        "Version {tag} introuvable",
        "Versão {tag} não encontrada",
        "Release {tag} nöd gfunde",
    ]),
    ("err.cargo_missing", [
        "cargo (Rust) wurde nicht gefunden – bitte über rustup.rs installieren",
        "cargo (Rust) was not found – please install it from rustup.rs",
        "No se encontró cargo (Rust) – instálalo desde rustup.rs",
        "cargo (Rust) est introuvable – installez-le depuis rustup.rs",
        "O cargo (Rust) não foi encontrado – instale-o pelo rustup.rs",
        "cargo (Rust) isch nöd gfunde worde – bitte über rustup.rs installiere",
    ]),
    ("err.msvc_missing", [
        "Die MSVC Build Tools (C++) fehlen – bitte die Visual Studio Build Tools mit „Desktopentwicklung mit C++“ installieren",
        "The MSVC build tools (C++) are missing – please install the Visual Studio Build Tools with “Desktop development with C++”",
        "Faltan las herramientas de compilación MSVC (C++) – instala Visual Studio Build Tools con «Desarrollo para el escritorio con C++»",
        "Les outils de build MSVC (C++) manquent – installez les Visual Studio Build Tools avec « Développement Desktop en C++ »",
        "Faltam as ferramentas de build MSVC (C++) – instale o Visual Studio Build Tools com “Desenvolvimento para desktop com C++”",
        "D MSVC Build Tools (C++) fehled – bitte d Visual Studio Build Tools mit «Desktopentwicklung mit C++» installiere",
    ]),
    ("err.open_folder", [
        "Ordner konnte nicht geöffnet werden: {e}",
        "Could not open the folder: {e}",
        "No se pudo abrir la carpeta: {e}",
        "Impossible d’ouvrir le dossier : {e}",
        "Não foi possível abrir a pasta: {e}",
        "De Ordner hät nöd chöne uftaa werde: {e}",
    ]),
    ("msg.install_download", [
        "Lade {name} herunter …",
        "Downloading {name} …",
        "Descargando {name} …",
        "Téléchargement de {name} …",
        "Baixando {name} …",
        "Lade {name} abe …",
    ]),
    ("msg.install_cached", [
        "{name} ist schon heruntergeladen und geprüft",
        "{name} is already downloaded and verified",
        "{name} ya está descargado y verificado",
        "{name} est déjà téléchargé et vérifié",
        "{name} já foi baixado e verificado",
        "{name} isch scho abeglade und prüeft",
    ]),
    ("msg.install_done", [
        "Fertig – {tag} ist installiert",
        "Done – {tag} is installed",
        "Listo – {tag} está instalado",
        "Terminé – {tag} est installé",
        "Pronto – {tag} está instalado",
        "Fertig – {tag} isch installiert",
    ]),
    ("msg.build_without", [
        "Gebaut ohne {branch}",
        "Built without {branch}",
        "Compilado sin {branch}",
        "Compilé sans {branch}",
        "Compilado sem {branch}",
        "Baut ohni {branch}",
    ]),
    ("err.restore_older_kept", [
        "Die vorherige Version ist wiederhergestellt, aber die ältere Sicherung konnte nicht zurückgelegt werden ({e}). Sie bleibt in bin\\previous.old; die nächste Wiederherstellung holt das nach.",
        "The previous version is restored, but the older backup could not be put back ({e}). It stays in bin\\previous.old; the next restore finishes this.",
        "Se restauró la versión anterior, pero la copia de seguridad más antigua no se pudo devolver a su sitio ({e}). Queda en bin\\previous.old; la próxima restauración lo completa.",
        "La version précédente est restaurée, mais l’ancienne sauvegarde n’a pas pu être remise en place ({e}). Elle reste dans bin\\previous.old ; la prochaine restauration s’en charge.",
        "A versão anterior foi restaurada, mas o backup mais antigo não pôde ser devolvido ({e}). Ele fica em bin\\previous.old; a próxima restauração conclui isso.",
        "Di vorherig Version isch wiederhergstellt, aber di älter Sicherig hät nöd chöne zruggleit werde ({e}). Si blibt i bin\\previous.old; s nächscht Wiederherstelle holt das nache.",
    ]),
    ("msg.install_fresh", [
        "Neue Installation in {p}",
        "New install in {p}",
        "Instalación nueva en {p}",
        "Nouvelle installation dans {p}",
        "Nova instalação em {p}",
        "Neui Installation i {p}",
    ]),
    ("msg.install_extract", [
        "Entpacke das Release …",
        "Extracting the release …",
        "Descomprimiendo la versión …",
        "Extraction de la version …",
        "Extraindo o release …",
        "Pack s Release uus …",
    ]),
    ("msg.install_backup", [
        "Sichere die bisherigen Dateien in bin\\previous …",
        "Backing up the current files to bin\\previous …",
        "Guardando una copia de los archivos actuales en bin\\previous …",
        "Sauvegarde des fichiers actuels dans bin\\previous …",
        "Fazendo backup dos arquivos atuais em bin\\previous …",
        "Sichere di bisherige Dateie i bin\\previous …",
    ]),
    ("msg.install_apply", [
        "Installiere die neuen Dateien …",
        "Installing the new files …",
        "Instalando los archivos nuevos …",
        "Installation des nouveaux fichiers …",
        "Instalando os arquivos novos …",
        "Installiere di neue Dateie …",
    ]),
    ("msg.install_restoring", [
        "Fehler – stelle die vorherigen Dateien wieder her …",
        "Error – restoring the previous files …",
        "Error – restaurando los archivos anteriores …",
        "Erreur – restauration des fichiers précédents …",
        "Erro – restaurando os arquivos anteriores …",
        "Fähler – stelle di vorherige Dateie wieder her …",
    ]),
    ("err.build_dirty", [
        "Der Build-Ordner {dir} hat ungesicherte Änderungen oder neue Dateien. Bitte erst committen, stashen oder entfernen; es wurde nichts geändert: {files}",
        "The build folder {dir} has uncommitted changes or untracked files. Commit, stash or remove them first; nothing was changed: {files}",
        "La carpeta de build {dir} tiene cambios sin confirmar o archivos sin seguimiento. Confírmalos, guárdalos con stash o elimínalos primero; no se cambió nada: {files}",
        "Le dossier de build {dir} contient des modifications non validées ou des fichiers non suivis. Validez-les, mettez-les de côté (stash) ou supprimez-les d’abord ; rien n’a été modifié : {files}",
        "A pasta de build {dir} tem alterações não commitadas ou arquivos não rastreados. Faça commit, stash ou remova-os primeiro; nada foi alterado: {files}",
        "De Build-Ordner {dir} hät ungsichereti Änderige oder neui Dateie. Bitte zerscht committe, stashe oder entferne; es isch nüt gänderet worde: {files}",
    ]),
    ("err.build_dirty_lock", [
        "Der Build-Ordner {dir} hat ungesicherte Änderungen, darunter Cargo.lock (cargo schreibt die Datei beim Bauen neu). Bitte erst committen, stashen oder verwerfen (z. B. git checkout -- Cargo.lock); es wurde nichts geändert: {files}",
        "The build folder {dir} has uncommitted changes, among them Cargo.lock (cargo rewrites it while building). Commit, stash or discard them first (e.g. git checkout -- Cargo.lock); nothing was changed: {files}",
        "La carpeta de build {dir} tiene cambios sin confirmar, entre ellos Cargo.lock (cargo lo reescribe al compilar). Confírmalos, guárdalos con stash o descártalos primero (p. ej. git checkout -- Cargo.lock); no se cambió nada: {files}",
        "Le dossier de build {dir} contient des modifications non validées, dont Cargo.lock (cargo le réécrit pendant la compilation). Validez-les, mettez-les de côté (stash) ou annulez-les d’abord (p. ex. git checkout -- Cargo.lock) ; rien n’a été modifié : {files}",
        "A pasta de build {dir} tem alterações não commitadas, entre elas o Cargo.lock (o cargo o reescreve ao compilar). Faça commit, stash ou descarte-as primeiro (por ex. git checkout -- Cargo.lock); nada foi alterado: {files}",
        "De Build-Ordner {dir} hät ungsichereti Änderige, drunder Cargo.lock (cargo schriibt d Datei bim Baue neu). Bitte zerscht committe, stashe oder verwerfe (z. B. git checkout -- Cargo.lock); es isch nüt gänderet worde: {files}",
    ]),
    ("err.build_orphans", [
        "Im Build-Ordner {dir} gibt es Commits, die auf keinem Branch liegen – erst sichern (z. B. git branch <name>)",
        "The build folder {dir} has commits that are on no branch – save them first (e.g. git branch <name>)",
        "La carpeta de build {dir} tiene commits que no están en ninguna rama – guárdalos primero (p. ej. git branch <nombre>)",
        "Le dossier de build {dir} contient des commits qui ne sont sur aucune branche – sauvegardez-les d’abord (p. ex. git branch <nom>)",
        "A pasta de build {dir} tem commits que não estão em nenhum branch – salve-os primeiro (por ex. git branch <nome>)",
        "Im Build-Ordner {dir} git s Commits, wo uf keim Branch lieged – zerscht sichere (z. B. git branch <name>)",
    ]),
    ("msg.build_lock_reset", [
        "Cargo.lock wurde vom letzten Build geändert – setze die Datei zurück",
        "Cargo.lock was changed by the last build – resetting it",
        "Cargo.lock fue modificado por la última compilación – restableciéndolo",
        "Cargo.lock a été modifié par la dernière compilation – réinitialisation",
        "O Cargo.lock foi alterado pela última compilação – restaurando-o",
        "Cargo.lock isch vom letschte Build gänderet worde – setze d Datei zrugg",
    ]),
    ("msg.build_broken_moved", [
        "Der verwaltete Build-Ordner war unvollständig und wurde nach {dir} verschoben; klone neu",
        "The managed build folder was incomplete and was moved to {dir}; cloning again",
        "La carpeta de build administrada estaba incompleta y se movió a {dir}; clonando de nuevo",
        "Le dossier de build géré était incomplet et a été déplacé vers {dir} ; nouveau clonage",
        "A pasta de build gerenciada estava incompleta e foi movida para {dir}; clonando de novo",
        "De verwaltet Build-Ordner isch unvollständig gsi und isch nach {dir} verschobe worde; klone neu",
    ]),
    ("err.build_busy", [
        "Im Build-Ordner {dir} läuft gerade ein Merge, Rebase, Cherry-Pick oder Bisect. Bitte erst abschließen oder abbrechen.",
        "A merge, rebase, cherry-pick or bisect is in progress in the build folder {dir}. Finish or abort it first.",
        "Hay una fusión, un rebase, un cherry-pick o un bisect en curso en la carpeta de build {dir}. Termínalo o cancélalo primero.",
        "Une fusion, un rebase, un cherry-pick ou un bisect est en cours dans le dossier de build {dir}. Terminez-le ou annulez-le d’abord.",
        "Há um merge, rebase, cherry-pick ou bisect em andamento na pasta de build {dir}. Conclua ou cancele primeiro.",
        "Im Build-Ordner {dir} lauft grad en Merge, Rebase, Cherry-Pick oder Bisect. Bitte zerscht fertig mache oder abbräche.",
    ]),
    ("err.build_not_repo", [
        "Der Build-Ordner {dir} ist nicht der oberste Ordner eines git-Arbeitsverzeichnisses",
        "The build folder {dir} is not the top folder of a git work tree",
        "La carpeta de build {dir} no es la carpeta raíz de un árbol de trabajo de git",
        "Le dossier de build {dir} n’est pas le dossier racine d’un arbre de travail git",
        "A pasta de build {dir} não é a pasta raiz de uma árvore de trabalho do git",
        "De Build-Ordner {dir} isch nöd de oberscht Ordner vo me git-Arbeitsverzeichnis",
    ]),
    ("err.branch_invalid", [
        "Ungültiger Branch-Name: {branch}",
        "Invalid branch name: {branch}",
        "Nombre de rama no válido: {branch}",
        "Nom de branche invalide : {branch}",
        "Nome de branch inválido: {branch}",
        "Ungültige Branch-Name: {branch}",
    ]),
    ("err.build_git", [
        "git {step} ist fehlgeschlagen: {e}",
        "git {step} failed: {e}",
        "git {step} falló: {e}",
        "git {step} a échoué : {e}",
        "git {step} falhou: {e}",
        "git {step} hät nöd funktioniert: {e}",
    ]),
    ("err.merge_abort", [
        "Nach dem abgebrochenen Merge von {branch} ist der Build-Ordner nicht sauber: {e}",
        "Aborting the merge of {branch} did not leave the build folder clean: {e}",
        "Al cancelar la fusión de {branch}, la carpeta de build no quedó limpia: {e}",
        "L’annulation de la fusion de {branch} n’a pas laissé le dossier de build propre : {e}",
        "Cancelar o merge de {branch} não deixou a pasta de build limpa: {e}",
        "Nach em abbrochne Merge vo {branch} isch de Build-Ordner nöd suuber: {e}",
    ]),
    ("err.cargo_start", [
        "cargo konnte nicht gestartet werden: {e}",
        "Could not start cargo: {e}",
        "No se pudo iniciar cargo: {e}",
        "Impossible de lancer cargo : {e}",
        "Não foi possível iniciar o cargo: {e}",
        "cargo hät nöd chöne gstartet werde: {e}",
    ]),
    // the build's own failure; `build::cargo_build` adds `err.larp_unchanged` for a plain build
    ("err.cargo_failed", [
        "Der Build ist fehlgeschlagen (cargo-Code {code}).",
        "The build failed (cargo exit code {code}).",
        "La compilación falló (código de salida de cargo {code}).",
        "La compilation a échoué (code de sortie de cargo {code}).",
        "A compilação falhou (código de saída do cargo {code}).",
        "De Build hät nöd funktioniert (cargo-Code {code}).",
    ]),
    // the cancel alone; `build::cancelled_text` adds `err.larp_unchanged`
    ("err.build_cancelled", [
        "Build abgebrochen.",
        "Build cancelled.",
        "Compilación cancelada.",
        "Compilation annulée.",
        "Compilação cancelada.",
        "Build abbroche.",
    ]),
    ("err.larp_unchanged", [
        "Am larp-Ordner wurde nichts geändert.",
        "Nothing in the larp folder was changed.",
        "No se cambió nada en la carpeta de larp.",
        "Rien n’a été modifié dans le dossier larp.",
        "Nada foi alterado na pasta do larp.",
        "Am larp-Ordner isch nüt gänderet worde.",
    ]),
    ("err.build_output_missing", [
        "Das Build-Ergebnis fehlt: {file}",
        "The build output is missing: {file}",
        "Falta el resultado de la compilación: {file}",
        "Le résultat de la compilation est introuvable : {file}",
        "O resultado da compilação está faltando: {file}",
        "S Build-Resultat fehlt: {file}",
    ]),
    ("msg.build_clone", [
        "Klone {repo} in den Build-Ordner (einmalig, dauert etwas) …",
        "Cloning {repo} into the build folder (once, takes a while) …",
        "Clonando {repo} en la carpeta de build (una sola vez, tarda un poco) …",
        "Clonage de {repo} dans le dossier de build (une seule fois, cela prend un moment) …",
        "Clonando {repo} na pasta de build (só uma vez, demora um pouco) …",
        "Klone {repo} in Build-Ordner (eimalig, gaht e Wiili) …",
    ]),
    ("msg.build_fetch", [
        "Hole den neuesten Stand von {branch} …",
        "Fetching the latest {branch} …",
        "Obteniendo lo último de {branch} …",
        "Récupération de la dernière version de {branch} …",
        "Buscando a versão mais recente de {branch} …",
        "Hole de neuscht Stand vo {branch} …",
    ]),
    ("msg.build_extra_merged", [
        "{branch} ist dazugemischt",
        "{branch} merged in",
        "{branch} fusionada",
        "{branch} fusionnée",
        "{branch} mesclada",
        "{branch} isch dezuegmischt",
    ]),
    ("msg.build_extra_included", [
        "{branch} ist schon enthalten",
        "{branch} is already included",
        "{branch} ya está incluida",
        "{branch} est déjà incluse",
        "{branch} já está incluída",
        "{branch} isch scho drin",
    ]),
    ("msg.build_extra_conflict", [
        "Warnung: {branch} passt nicht sauber dazu; gebaut wird ohne diesen Branch",
        "Warning: {branch} does not merge cleanly; building without it",
        "Aviso: {branch} no se fusiona limpiamente; se compila sin ella",
        "Avertissement : {branch} ne fusionne pas proprement ; compilation sans elle",
        "Aviso: {branch} não mescla de forma limpa; compilando sem ela",
        "Warnig: {branch} passt nöd suuber dezue; baut wird ohni dä Branch",
    ]),
    ("msg.build_extra_fetch_failed", [
        "Warnung: {branch} konnte nicht geholt werden ({e}); gebaut wird ohne diesen Branch",
        "Warning: could not fetch {branch} ({e}); building without it",
        "Aviso: no se pudo obtener {branch} ({e}); se compila sin ella",
        "Avertissement : impossible de récupérer {branch} ({e}) ; compilation sans elle",
        "Aviso: não foi possível buscar {branch} ({e}); compilando sem ela",
        "Warnig: {branch} hät nöd chöne gholt werde ({e}); baut wird ohni dä Branch",
    ]),
    ("msg.build_head", [
        "Stand: {commit}",
        "Version: {commit}",
        "Versión: {commit}",
        "Version : {commit}",
        "Versão: {commit}",
        "Stand: {commit}",
    ]),
    ("msg.build_cargo", [
        "Baue larp (dauert ein paar Minuten) …",
        "Building larp (takes a few minutes) …",
        "Compilando larp (tarda unos minutos) …",
        "Compilation de larp (quelques minutes) …",
        "Compilando o larp (leva alguns minutos) …",
        "Baue larp (gaht es paar Minute) …",
    ]),
    ("msg.build_copy", [
        "Kopiere das Ergebnis in den larp-Ordner …",
        "Copying the result into the larp folder …",
        "Copiando el resultado en la carpeta de larp …",
        "Copie du résultat dans le dossier larp …",
        "Copiando o resultado para a pasta do larp …",
        "Kopiere s Resultat in larp-Ordner …",
    ]),
    ("msg.build_done", [
        "Fertig: larp ist jetzt auf {commit}",
        "Done: larp is now at {commit}",
        "Listo: larp está ahora en {commit}",
        "Terminé : larp est maintenant à {commit}",
        "Pronto: o larp agora está em {commit}",
        "Fertig: larp isch jetzt uf {commit}",
    ]),
    ("msg.first_branch_base", [
        "Schritt 1 von 2: Grunddateien aus Release {tag} installieren …",
        "Step 1 of 2: installing the base files from release {tag} …",
        "Paso 1 de 2: instalando los archivos base de la versión {tag} …",
        "Étape 1 sur 2 : installation des fichiers de base de la version {tag} …",
        "Etapa 1 de 2: instalando os arquivos base da versão {tag} …",
        "Schritt 1 vo 2: Grunddateie us em Release {tag} installiere …",
    ]),
    ("msg.first_branch_build", [
        "Schritt 2 von 2: Branch {branch} bauen und darüber installieren …",
        "Step 2 of 2: building the branch {branch} and installing it on top …",
        "Paso 2 de 2: compilando la rama {branch} e instalándola encima …",
        "Étape 2 sur 2 : compilation de la branche {branch} et installation par-dessus …",
        "Etapa 2 de 2: compilando o branch {branch} e instalando por cima …",
        "Schritt 2 vo 2: Branch {branch} baue und drüber installiere …",
    ]),
    ("msg.first_branch_done", [
        "{build} (Grunddateien aus Release {tag})",
        "{build} (base files from release {tag})",
        "{build} (archivos base de la versión {tag})",
        "{build} (fichiers de base de la version {tag})",
        "{build} (arquivos base da versão {tag})",
        "{build} (Grunddateie us em Release {tag})",
    ]),
    ("err.first_branch_failed", [
        "larp ist als Release {tag} installiert, aber der Branch-Build ist fehlgeschlagen; unter „Branch“ kannst du „Bauen & installieren“ erneut starten. Grund: {e}",
        "larp is installed as release {tag}, but the branch build failed; under “Branch” you can start “Build & install” again. Reason: {e}",
        "larp está instalado como versión {tag}, pero la compilación de la rama falló; en «Rama» puedes iniciar «Compilar e instalar» de nuevo. Motivo: {e}",
        "larp est installé en version {tag}, mais la compilation de la branche a échoué ; dans « Branche », vous pouvez relancer « Compiler et installer ». Raison : {e}",
        "O larp está instalado como versão {tag}, mas a compilação do branch falhou; em “Branch” você pode iniciar “Compilar e instalar” de novo. Motivo: {e}",
        "larp isch als Release {tag} installiert, aber de Branch-Build hät nöd funktioniert; under «Branch» chasch «Baue & installiere» nomal starte. Grund: {e}",
    ]),
    ("err.first_branch_cancelled", [
        "larp ist als Release {tag} installiert; der Branch-Build wurde abgebrochen. Unter „Branch“ kannst du „Bauen & installieren“ erneut starten.",
        "larp is installed as release {tag}; the branch build was cancelled. Under “Branch” you can start “Build & install” again.",
        "larp está instalado como versión {tag}; la compilación de la rama se canceló. En «Rama» puedes iniciar «Compilar e instalar» de nuevo.",
        "larp est installé en version {tag} ; la compilation de la branche a été annulée. Dans « Branche », vous pouvez relancer « Compiler et installer ».",
        "O larp está instalado como versão {tag}; a compilação do branch foi cancelada. Em “Branch” você pode iniciar “Compilar e instalar” de novo.",
        "larp isch als Release {tag} installiert; de Branch-Build isch abbroche worde. Under «Branch» chasch «Baue & installiere» nomal starte.",
    ]),
    ("err.no_base_release", [
        "Kein {line}-Release gefunden, aus dem die Grunddateien kommen könnten",
        "No {line} release found to take the base files from",
        "No se encontró ninguna versión {line} de la que tomar los archivos base",
        "Aucune version {line} trouvée pour les fichiers de base",
        "Nenhuma versão {line} encontrada para os arquivos base",
        "Kein {line}-Release gfunde, wo d Grunddateie chönnted her cho",
    ]),
    ("crash.ttdb.title", [
        "Textur-Datenbank fehlt",
        "Missing texture database file",
        "Falta el archivo de base de datos de texturas",
        "Fichier de base de données de textures manquant",
        "Arquivo do banco de dados de texturas ausente",
        "Textur-Datebank fehlt",
    ]),
    ("crash.ttdb.fix", [
        "Im Spielordner fehlt data\\ttdb\\graphics\\ttdb_graphics.ttpf (34.411.776 Bytes); unvollständigen Spielkopien fehlt oft der Ordner graphics. Stelle die Datei aus einer vollständigen Kopie wieder her und prüfe, dass der Spielordner des Launchers auf diese Kopie zeigt.",
        "The game folder lacks data\\ttdb\\graphics\\ttdb_graphics.ttpf (34,411,776 bytes); incomplete game copies often miss the graphics folder. Restore the file from a complete copy and check that the launcher's game folder points to that copy.",
        "En la carpeta del juego falta data\\ttdb\\graphics\\ttdb_graphics.ttpf (34.411.776 bytes); a las copias incompletas les suele faltar la carpeta graphics. Restaura el archivo desde una copia completa y comprueba que la carpeta del juego del launcher apunte a esa copia.",
        "Il manque data\\ttdb\\graphics\\ttdb_graphics.ttpf (34 411 776 octets) dans le dossier du jeu ; les copies incomplètes n’ont souvent pas le dossier graphics. Restaure le fichier depuis une copie complète et vérifie que le dossier du jeu du launcher pointe vers cette copie.",
        "Falta data\\ttdb\\graphics\\ttdb_graphics.ttpf (34.411.776 bytes) na pasta do jogo; cópias incompletas costumam não ter a pasta graphics. Restaure o arquivo de uma cópia completa e verifique se a pasta do jogo no launcher aponta para essa cópia.",
        "Im Spiilordner fehlt data\\ttdb\\graphics\\ttdb_graphics.ttpf (34.411.776 Bytes); unvollständige Spiilkopie fehlt oft de Ordner graphics. Stell d Datei us ere vollständige Kopie wieder her und prüef, dass de Spiilordner vom Launcher uf die Kopie zeigt.",
    ]),
    ("crash.resolution.title", [
        "Auflösung nicht unterstützt (Absturz beim Start)",
        "Output resolution not supported (crash at startup)",
        "Resolución no compatible (fallo al iniciar)",
        "Résolution non prise en charge (plantage au démarrage)",
        "Resolução não suportada (falha ao iniciar)",
        "Uflösig nöd unterstützt (Absturz bim Start)",
    ]),
    ("crash.resolution.fix", [
        "Aktualisiere larp auf einen aktuellen Stand. Bis dahin eine unterstützte Auflösung wählen (2560x1440, 1920x1080, 1664x936, 1280x720, 3440x1440 oder 5120x1440) oder die Auflösung auf default zurücksetzen.",
        "Update larp to a current build. Until then pick a supported resolution (2560x1440, 1920x1080, 1664x936, 1280x720, 3440x1440 or 5120x1440) or set the resolution back to default.",
        "Actualiza larp a una versión reciente. Mientras tanto, elige una resolución compatible (2560x1440, 1920x1080, 1664x936, 1280x720, 3440x1440 o 5120x1440) o vuelve a poner la resolución en default.",
        "Mets larp à jour. En attendant, choisis une résolution prise en charge (2560x1440, 1920x1080, 1664x936, 1280x720, 3440x1440 ou 5120x1440) ou remets la résolution sur default.",
        "Atualize o larp para uma versão recente. Até lá, escolha uma resolução suportada (2560x1440, 1920x1080, 1664x936, 1280x720, 3440x1440 ou 5120x1440) ou volte a resolução para default.",
        "Aktualisier larp uf en aktuelle Stand. Bis dänn e unterstützti Uflösig wähle (2560x1440, 1920x1080, 1664x936, 1280x720, 3440x1440 oder 5120x1440) oder d Uflösig uf default zruggsetze.",
    ]),
    ("crash.series_s_native.title", [
        "Series S kann kein natives 1080p (DLAA)",
        "Series S does not support native 1080p (DLAA)",
        "Series S no admite 1080p nativo (DLAA)",
        "La Series S ne prend pas en charge le 1080p natif (DLAA)",
        "O Series S não suporta 1080p nativo (DLAA)",
        "Series S cha kei natives 1080p (DLAA)",
    ]),
    ("crash.series_s_native.fix", [
        "Stelle den Upscaler-Modus auf Qualität oder Leistung statt Nativ, oder wähle als Konsole Series X.",
        "Set the upscaler mode to quality or performance instead of native, or choose Series X as the console.",
        "Pon el modo del escalador en calidad o rendimiento en lugar de nativo, o elige Series X como consola.",
        "Règle le mode de l’upscaler sur qualité ou performance au lieu de natif, ou choisis la Series X comme console.",
        "Coloque o modo do upscaler em qualidade ou desempenho em vez de nativo, ou escolha o Series X como console.",
        "Stell de Upscaler-Modus uf Qualität oder Leistig statt Nativ, oder wähl als Konsole Series X.",
    ]),
    ("crash.package_mount.title", [
        "Spielarchive konnten nicht geöffnet werden",
        "Game archives could not be opened",
        "No se pudieron abrir los archivos del juego",
        "Impossible d’ouvrir les archives du jeu",
        "Não foi possível abrir os arquivos do jogo",
        "Spiilarchiv händ nöd chöne uftaa werde",
    ]),
    ("crash.package_mount.fix", [
        "appdata0.rpf fehlt, ist beschädigt oder umbenannt (z. B. appdata0 (1).rpf), oder game_scarlett_master.exe liegt nicht im selben Ordner wie die .rpf-Dateien. Lege die exe neben appdata0.rpf und die anderen Archive und wähle den Spielordner neu.",
        "appdata0.rpf is missing, damaged or renamed (e.g. appdata0 (1).rpf), or game_scarlett_master.exe is not in the same folder as the .rpf files. Keep the exe next to appdata0.rpf and the other archives, then pick the game folder again.",
        "Falta appdata0.rpf, está dañado o se ha renombrado (p. ej. appdata0 (1).rpf), o game_scarlett_master.exe no está en la misma carpeta que los archivos .rpf. Deja el exe junto a appdata0.rpf y los demás archivos y vuelve a elegir la carpeta del juego.",
        "appdata0.rpf manque, est endommagé ou renommé (par ex. appdata0 (1).rpf), ou game_scarlett_master.exe n’est pas dans le même dossier que les fichiers .rpf. Place l’exe à côté d’appdata0.rpf et des autres archives, puis choisis à nouveau le dossier du jeu.",
        "appdata0.rpf está ausente, danificado ou renomeado (por ex. appdata0 (1).rpf), ou game_scarlett_master.exe não está na mesma pasta que os arquivos .rpf. Deixe o exe ao lado de appdata0.rpf e dos outros arquivos e escolha a pasta do jogo de novo.",
        "appdata0.rpf fehlt, isch kaputt oder umbenannt (z. B. appdata0 (1).rpf), oder game_scarlett_master.exe isch nöd im gliiche Ordner wie d .rpf-Dateie. Leg d exe näbe appdata0.rpf und di andere Archiv und wähl de Spiilordner neu.",
    ]),
    ("crash.rpf_damaged.title", [
        "Beschädigte Spielarchive",
        "Damaged game archives",
        "Archivos del juego dañados",
        "Archives du jeu endommagées",
        "Arquivos do jogo danificados",
        "Kaputti Spiilarchiv",
    ]),
    ("crash.rpf_damaged.fix", [
        "Eine .rpf-Datei ist abgeschnitten oder mit Nullen gefüllt (oft story000_restofworld.rpf oder levels.rpf nach einem abgebrochenen Kopieren), auch wenn die Größe stimmt. Prüfe die Dateien und kopiere beschädigte erneut aus deiner Originalsicherung.",
        "An .rpf file is truncated or filled with zeros (often story000_restofworld.rpf or levels.rpf after an interrupted copy), even if its size looks right. Check the files and copy damaged ones again from your original backup.",
        "Un archivo .rpf está truncado o lleno de ceros (a menudo story000_restofworld.rpf o levels.rpf tras una copia interrumpida), aunque su tamaño parezca correcto. Comprueba los archivos y vuelve a copiar los dañados desde tu copia de seguridad original.",
        "Un fichier .rpf est tronqué ou rempli de zéros (souvent story000_restofworld.rpf ou levels.rpf après une copie interrompue), même si sa taille semble correcte. Vérifie les fichiers et recopie ceux qui sont endommagés depuis ta sauvegarde d’origine.",
        "Um arquivo .rpf está truncado ou preenchido com zeros (muitas vezes story000_restofworld.rpf ou levels.rpf após uma cópia interrompida), mesmo que o tamanho pareça certo. Verifique os arquivos e copie de novo os danificados do seu backup original.",
        "E .rpf-Datei isch abgschnitte oder mit Nulle gfüllt (oft story000_restofworld.rpf oder levels.rpf nach emene abbrochne Kopiere), au wänn d Grössi stimmt. Prüef d Dateie und kopier kaputti nomal us dinere Originalsicherig.",
    ]),
    ("crash.audio.title", [
        "Keine nutzbare Audioausgabe",
        "No usable audio output",
        "No hay salida de audio utilizable",
        "Aucune sortie audio utilisable",
        "Nenhuma saída de áudio utilizável",
        "Kei bruuchbari Audiousgab",
    ]),
    ("crash.audio.fix", [
        "Das Spiel konnte das Standard-Wiedergabegerät nicht einrichten. Aktualisiere larp (aktuelle Stände laufen ohne Ton weiter). Es kann helfen, beim Standardgerät einmal Raumklang auf Windows Sonic für Kopfhörer zu stellen (Einstellungen > System > Sound) und danach wieder auf Aus.",
        "The game could not set up the default playback device. Update larp (current builds keep running without sound). It may help to set Spatial sound of the default device once to Windows Sonic for Headphones (Settings > System > Sound), then back to Off.",
        "El juego no pudo configurar el dispositivo de reproducción predeterminado. Actualiza larp (las versiones recientes siguen sin sonido). Puede ayudar poner una vez el sonido espacial del dispositivo predeterminado en Windows Sonic para auriculares (Configuración > Sistema > Sonido) y luego volver a Desactivado.",
        "Le jeu n’a pas pu configurer le périphérique de lecture par défaut. Mets larp à jour (les versions récentes continuent sans son). Il peut aider de régler une fois le son spatial du périphérique par défaut sur Windows Sonic pour casque (Paramètres > Système > Son), puis de le remettre sur Désactivé.",
        "O jogo não conseguiu configurar o dispositivo de reprodução padrão. Atualize o larp (versões recentes continuam sem som). Pode ajudar definir uma vez o som espacial do dispositivo padrão como Windows Sonic para fones de ouvido (Configurações > Sistema > Som) e depois voltar para Desativado.",
        "S Spiil hät s Standard-Wiedergabegrät nöd chöne iirichte. Aktualisier larp (aktuelli Ständ laufed ohni Ton wiiter). Es cha hälfe, bim Standardgrät eimal Ruumklang uf Windows Sonic für Kopfhörer z stelle (Einstellungen > System > Sound) und dänach wieder uf Aus.",
    ]),
    ("crash.watchdog.title", [
        "Spiel hing 30 Sekunden",
        "Game hung for 30 seconds",
        "El juego se colgó durante 30 segundos",
        "Le jeu a gelé pendant 30 secondes",
        "O jogo travou por 30 segundos",
        "S Spiil isch 30 Sekunde ghanget",
    ]),
    ("crash.watchdog.fix", [
        "Der Hänger-Wächter des Spiels hat ausgelöst, meist bei der ersten Shader-Kompilierung oder einem Festplatten-Stau. Einfach neu starten: bereits kompilierte Shader bleiben im Cache.",
        "The game's hang watchdog fired, usually during the first shader compilation or a disk stall. Just start again: shaders already compiled stay in the cache.",
        "Saltó el vigilante de bloqueos del juego, normalmente durante la primera compilación de shaders o un atasco del disco. Vuelve a iniciar: los shaders ya compilados se quedan en la caché.",
        "Le chien de garde du jeu s’est déclenché, en général pendant la première compilation des shaders ou un blocage du disque. Relance simplement : les shaders déjà compilés restent dans le cache.",
        "O vigia de travamentos do jogo disparou, geralmente durante a primeira compilação de shaders ou uma lentidão do disco. Basta iniciar de novo: os shaders já compilados ficam no cache.",
        "De Hänger-Wächter vom Spiil hät uusglöst, meistens bi de erschte Shader-Kompilierig oder emene Festplatte-Stau. Eifach neu starte: Shader, wo scho kompiliert sind, bliibed im Cache.",
    ]),
    ("crash.assert.title", [
        "Assertion im Spiel (Haltepunkt)",
        "Game assertion (breakpoint)",
        "Aserción del juego (punto de interrupción)",
        "Assertion du jeu (point d’arrêt)",
        "Asserção do jogo (ponto de interrupção)",
        "Assertion im Spiil (Haltepunkt)",
    ]),
    ("crash.assert.fix", [
        "Schlage den +0x…-Offset am Ende von data\\7952987A\\crashes.log in larps Anleitung zur Fehlersuche nach. Häufig: fehlende ttdb_graphics.ttpf oder eine eigene Auflösung in settings.ini.",
        "Look up the +0x… offset at the end of data\\7952987A\\crashes.log in larp's troubleshooting guide. Common causes: a missing ttdb_graphics.ttpf or a custom resolution in settings.ini.",
        "Busca el desplazamiento +0x… del final de data\\7952987A\\crashes.log en la guía de solución de problemas de larp. Causas habituales: falta ttdb_graphics.ttpf o hay una resolución personalizada en settings.ini.",
        "Cherche le décalage +0x… à la fin de data\\7952987A\\crashes.log dans le guide de dépannage de larp. Causes fréquentes : ttdb_graphics.ttpf manquant ou résolution personnalisée dans settings.ini.",
        "Procure o deslocamento +0x… no fim de data\\7952987A\\crashes.log no guia de solução de problemas do larp. Causas comuns: falta o ttdb_graphics.ttpf ou há uma resolução personalizada no settings.ini.",
        "Lueg de +0x…-Offset am Änd vo data\\7952987A\\crashes.log i de Aaleitig zur Fählersuechi vo larp nache. Hüüfig: fehlendi ttdb_graphics.ttpf oder e eigeti Uflösig i settings.ini.",
    ]),
    ("crash.water_target.title", [
        "Falsche Grafikkarte oder zu wenig Videospeicher (WaterTarget)",
        "Wrong GPU or not enough video memory (WaterTarget)",
        "GPU incorrecta o memoria de vídeo insuficiente (WaterTarget)",
        "Mauvais GPU ou mémoire vidéo insuffisante (WaterTarget)",
        "GPU errada ou memória de vídeo insuficiente (WaterTarget)",
        "Falschi Grafikcharte oder z wenig Videospeicher (WaterTarget)",
    ]),
    ("crash.water_target.fix", [
        "Stelle unter Einstellungen > System > Bildschirm > Grafik die Datei larp\\bin\\larp.exe auf Hohe Leistung (hilft bei Laptops und PCs mit integrierter Grafik). Bei 6–8 GB: Series S wählen und das Streaming-Budget auf 2000 setzen. Auslagerungsdatei vom System verwalten lassen und speicherhungrige Programme schließen.",
        "In Settings > System > Display > Graphics set larp\\bin\\larp.exe to High performance (fixes laptops and PCs with integrated graphics). On 6–8 GB cards choose Series S and set the streaming budget to 2000. Let Windows manage the page file and close VRAM-heavy apps.",
        "En Configuración > Sistema > Pantalla > Gráficos, pon larp\\bin\\larp.exe en Alto rendimiento (soluciona portátiles y PC con gráficos integrados). Con 6–8 GB elige Series S y pon el presupuesto de streaming en 2000. Deja que Windows administre el archivo de paginación y cierra las aplicaciones que usan mucha VRAM.",
        "Dans Paramètres > Système > Écran > Graphiques, règle larp\\bin\\larp.exe sur Performances élevées (corrige les portables et PC à graphiques intégrés). Avec 6–8 Go, choisis la Series S et règle le budget de streaming sur 2000. Laisse Windows gérer le fichier d’échange et ferme les applications gourmandes en VRAM.",
        "Em Configurações > Sistema > Tela > Gráficos, defina larp\\bin\\larp.exe como Alto desempenho (resolve notebooks e PCs com gráficos integrados). Com 6–8 GB escolha o Series S e defina o orçamento de streaming como 2000. Deixe o Windows gerenciar o arquivo de paginação e feche apps que usam muita VRAM.",
        "Stell under Einstellungen > System > Bildschirm > Grafik d Datei larp\\bin\\larp.exe uf Hohe Leistung (hilft bi Laptops und PCs mit integrierter Grafik). Bi 6–8 GB: Series S wähle und s Streaming-Budget uf 2000 setze. D Uslagerigsdatei vom System verwalte lah und speicherhungrigi Programm zuemache.",
    ]),
    ("crash.device_removed.title", [
        "Grafikkarte entfernt (Treiber-Reset)",
        "GPU device removed (driver reset)",
        "Dispositivo GPU eliminado (reinicio del controlador)",
        "Périphérique GPU retiré (réinitialisation du pilote)",
        "Dispositivo GPU removido (reinício do driver)",
        "Grafikcharte entfernt (Treiber-Reset)",
    ]),
    ("crash.device_removed_nvidia.fix", [
        "Meist läuft NVIDIAs 512-MB-Shader-Heap voll. Führe in PowerShell als Administrator im bin-Ordner von larp aus: .\\larp.exe nv-profile --mb 2048 (1024 bei 8-GB-Karten). Aktiviere außerdem Resizable BAR und die hardwarebeschleunigte GPU-Planung.",
        "Usually NVIDIA's 512 MB shader heap fills up. In PowerShell as administrator, in larp's bin folder run: .\\larp.exe nv-profile --mb 2048 (1024 on 8 GB cards). Also enable Resizable BAR and hardware-accelerated GPU scheduling.",
        "Normalmente se llena el heap de shaders de 512 MB de NVIDIA. En PowerShell como administrador, en la carpeta bin de larp, ejecuta: .\\larp.exe nv-profile --mb 2048 (1024 en tarjetas de 8 GB). Activa también Resizable BAR y la programación de GPU acelerada por hardware.",
        "En général, le tas de shaders de 512 Mo de NVIDIA est plein. Dans PowerShell en administrateur, dans le dossier bin de larp, lance : .\\larp.exe nv-profile --mb 2048 (1024 sur les cartes de 8 Go). Active aussi Resizable BAR et la planification GPU à accélération matérielle.",
        "Geralmente o heap de shaders de 512 MB da NVIDIA enche. No PowerShell como administrador, na pasta bin do larp, execute: .\\larp.exe nv-profile --mb 2048 (1024 em placas de 8 GB). Ative também o Resizable BAR e o agendamento de GPU acelerado por hardware.",
        "Meistens lauft de 512-MB-Shader-Heap vo NVIDIA voll. Füehr i PowerShell als Administrator im bin-Ordner vo larp uus: .\\larp.exe nv-profile --mb 2048 (1024 bi 8-GB-Charte). Aktivier usserdem Resizable BAR und di hardwarebeschleunigti GPU-Planig.",
    ]),
    ("crash.heap_small.fix", [
        "Meist läuft NVIDIAs Shader-Heap voll; bei diesem Lauf waren es nur {mb} MB. Beende das Spiel, öffne PowerShell als Administrator und führe den Befehl unten aus. Aktiviere außerdem Resizable BAR und die hardwarebeschleunigte GPU-Planung.",
        "Usually NVIDIA's shader heap fills up; it was only {mb} MB in this run. Close the game, open PowerShell as administrator and run the command below. Also enable Resizable BAR and hardware-accelerated GPU scheduling.",
        "Normalmente se llena el heap de shaders de NVIDIA; en esta partida era de solo {mb} MB. Cierra el juego, abre PowerShell como administrador y ejecuta el comando de abajo. Activa también Resizable BAR y la programación de GPU acelerada por hardware.",
        "En général, le tas de shaders de NVIDIA est plein ; il ne faisait que {mb} Mo pour ce lancement. Ferme le jeu, ouvre PowerShell en administrateur et lance la commande ci-dessous. Active aussi Resizable BAR et la planification GPU à accélération matérielle.",
        "Geralmente o heap de shaders da NVIDIA enche; nesta execução ele tinha só {mb} MB. Feche o jogo, abra o PowerShell como administrador e execute o comando abaixo. Ative também o Resizable BAR e o agendamento de GPU acelerado por hardware.",
        "Meistens lauft de Shader-Heap vo NVIDIA voll; bi dem Lauf sind s nur {mb} MB gsi. Beänd s Spiil, mach PowerShell als Administrator uf und füehr de Befehl unde uus. Aktivier usserdem Resizable BAR und di hardwarebeschleunigti GPU-Planig.",
    ]),
    ("crash.heap_foreign.fix", [
        "Meist läuft NVIDIAs Shader-Heap voll; bei diesem Lauf waren es nur {mb} MB. Beende das Spiel, öffne PowerShell als Administrator und führe den Befehl unten aus. larp.exe gehört im NVIDIA-Treiber schon zum Profil „{profile}“, deshalb der Zusatz --allow-existing-profile: Die Änderung gilt für alle Programme in diesem Profil, und nv-profile --remove nimmt sie nicht zurück (das geht mit NVIDIA Profile Inspector).",
        "Usually NVIDIA's shader heap fills up; it was only {mb} MB in this run. Close the game, open PowerShell as administrator and run the command below. In the NVIDIA driver larp.exe already belongs to the profile \"{profile}\", hence --allow-existing-profile: the change applies to every program in that profile, and nv-profile --remove does not undo it (NVIDIA Profile Inspector does).",
        "Normalmente se llena el heap de shaders de NVIDIA; en esta partida era de solo {mb} MB. Cierra el juego, abre PowerShell como administrador y ejecuta el comando de abajo. En el controlador de NVIDIA, larp.exe ya pertenece al perfil «{profile}», de ahí --allow-existing-profile: el cambio vale para todos los programas de ese perfil y nv-profile --remove no lo deshace (se puede con NVIDIA Profile Inspector).",
        "En général, le tas de shaders de NVIDIA est plein ; il ne faisait que {mb} Mo pour ce lancement. Ferme le jeu, ouvre PowerShell en administrateur et lance la commande ci-dessous. Dans le pilote NVIDIA, larp.exe appartient déjà au profil « {profile} », d’où --allow-existing-profile : le changement vaut pour tous les programmes de ce profil et nv-profile --remove ne l’annule pas (NVIDIA Profile Inspector le peut).",
        "Geralmente o heap de shaders da NVIDIA enche; nesta execução ele tinha só {mb} MB. Feche o jogo, abra o PowerShell como administrador e execute o comando abaixo. No driver da NVIDIA, o larp.exe já pertence ao perfil “{profile}”, por isso --allow-existing-profile: a mudança vale para todos os programas desse perfil e nv-profile --remove não a desfaz (o NVIDIA Profile Inspector consegue).",
        "Meistens lauft de Shader-Heap vo NVIDIA voll; bi dem Lauf sind s nur {mb} MB gsi. Beänd s Spiil, mach PowerShell als Administrator uf und füehr de Befehl unde uus. larp.exe ghört im NVIDIA-Treiber scho zum Profil «{profile}», drum de Zuesatz --allow-existing-profile: D Änderig gilt für alli Programm i dem Profil, und nv-profile --remove nimmt si nöd zrugg (das gaht mit NVIDIA Profile Inspector).",
    ]),
    ("crash.heap_by_path.fix", [
        "Meist läuft NVIDIAs Shader-Heap voll; bei diesem Lauf waren es nur {mb} MB. larps eigener Befehl erreicht das Treiberprofil dieser larp.exe nicht. Suche in NVIDIA Profile Inspector das Profil mit dem Pfad dieser larp.exe und stelle dort den Shader-Heap (0x001ABC0F) auf 2048 MB, bei 8-GB-Karten auf 1024 MB.",
        "Usually NVIDIA's shader heap fills up; it was only {mb} MB in this run. larp's own command does not reach the driver profile of this larp.exe. In NVIDIA Profile Inspector find the profile with this larp.exe's path and set the shader heap (0x001ABC0F) to 2048 MB, or 1024 MB on 8 GB cards.",
        "Normalmente se llena el heap de shaders de NVIDIA; en esta partida era de solo {mb} MB. El comando de larp no llega al perfil del controlador de este larp.exe. En NVIDIA Profile Inspector busca el perfil con la ruta de este larp.exe y pon el heap de shaders (0x001ABC0F) en 2048 MB, o 1024 MB en tarjetas de 8 GB.",
        "En général, le tas de shaders de NVIDIA est plein ; il ne faisait que {mb} Mo pour ce lancement. La commande de larp n’atteint pas le profil du pilote de ce larp.exe. Dans NVIDIA Profile Inspector, cherche le profil avec le chemin de ce larp.exe et règle le tas de shaders (0x001ABC0F) sur 2048 Mo, ou 1024 Mo sur les cartes de 8 Go.",
        "Geralmente o heap de shaders da NVIDIA enche; nesta execução ele tinha só {mb} MB. O comando do larp não alcança o perfil do driver deste larp.exe. No NVIDIA Profile Inspector, procure o perfil com o caminho deste larp.exe e defina o heap de shaders (0x001ABC0F) como 2048 MB, ou 1024 MB em placas de 8 GB.",
        "Meistens lauft de Shader-Heap vo NVIDIA voll; bi dem Lauf sind s nur {mb} MB gsi. De eiget Befehl vo larp erreicht s Treiberprofil vo dere larp.exe nöd. Suech in NVIDIA Profile Inspector s Profil mit em Pfad vo dere larp.exe und stell det de Shader-Heap (0x001ABC0F) uf 2048 MB, bi 8-GB-Charte uf 1024 MB.",
    ]),
    ("crash.heap_enough.fix", [
        "NVIDIAs Shader-Heap war mit {mb} MB schon groß genug und ist hier vermutlich nicht die Ursache. Probiere es ohne Raytracing, mit Series S oder einem kleineren Streaming-Budget. Stürzt es wieder ab, schalte im Debug-Modus D3D12 DRED ein: Dann nennt das Log den letzten Befehl der Grafikkarte.",
        "NVIDIA's shader heap was already large enough at {mb} MB, so it is probably not the cause here. Try it without ray tracing, with Series S or a lower streaming budget. If it crashes again, turn on D3D12 DRED in Debug mode: the log then names the graphics card's last command.",
        "El heap de shaders de NVIDIA ya era suficiente con {mb} MB, así que probablemente no es la causa. Prueba sin trazado de rayos, con Series S o con un presupuesto de streaming menor. Si vuelve a fallar, activa D3D12 DRED en el Modo de depuración: el registro indicará el último comando de la tarjeta gráfica.",
        "Le tas de shaders de NVIDIA était déjà assez grand avec {mb} Mo, ce n’est donc sans doute pas la cause. Essaie sans ray tracing, avec la Series S ou un budget de streaming plus faible. Si le jeu plante encore, active D3D12 DRED dans le Mode débogage : le journal indiquera la dernière commande de la carte graphique.",
        "O heap de shaders da NVIDIA já era grande o bastante com {mb} MB, então provavelmente não é a causa. Tente sem ray tracing, com o Series S ou com um orçamento de streaming menor. Se travar de novo, ative o D3D12 DRED no Modo de depuração: o log mostrará o último comando da placa de vídeo.",
        "De Shader-Heap vo NVIDIA isch mit {mb} MB scho gross gnueg gsi und isch da vermuetlich nöd d Ursach. Probier s ohni Raytracing, mit Series S oder emene chlinere Streaming-Budget. Stürzt s wieder ab, schalt im Debug-Modus D3D12 DRED ii: Dänn nennt s Log de letscht Befehl vo de Grafikcharte.",
    ]),
    ("crash.device_removed.fix", [
        "Wähle Series S, setze das Streaming-Budget auf 2500 (Karten mit 8–12 GB) und lösche den cache-Ordner von larp nach Treiber- oder larp-Updates.",
        "Choose Series S, set the streaming budget to 2500 (8–12 GB cards), and delete larp's cache folder after driver or larp updates.",
        "Elige Series S, pon el presupuesto de streaming en 2500 (tarjetas de 8–12 GB) y borra la carpeta cache de larp tras actualizar el controlador o larp.",
        "Choisis la Series S, règle le budget de streaming sur 2500 (cartes de 8–12 Go) et supprime le dossier cache de larp après une mise à jour du pilote ou de larp.",
        "Escolha o Series S, defina o orçamento de streaming como 2500 (placas de 8–12 GB) e apague a pasta cache do larp após atualizar o driver ou o larp.",
        "Wähl Series S, setz s Streaming-Budget uf 2500 (Charte mit 8–12 GB) und lösch de cache-Ordner vo larp nach Treiber- oder larp-Updates.",
    ]),
    ("crash.device_hung.title", [
        "Grafikkarte hängt",
        "GPU hung",
        "La GPU se colgó",
        "Le GPU s’est bloqué",
        "A GPU travou",
        "Grafikcharte hanget",
    ]),
    ("crash.device_hung.fix", [
        "Wie bei einer entfernten Grafikkarte: bei NVIDIA den Shader-Heap vergrößern (larp.exe nv-profile --mb 2048 als Administrator), sonst Series S und ein kleineres Streaming-Budget wählen. Für einen Fehlerbericht play.log mit dem Grund beilegen.",
        "Treat it like a removed GPU: on NVIDIA raise the shader heap (larp.exe nv-profile --mb 2048 as administrator), otherwise choose Series S and a lower streaming budget. For a bug report, attach play.log with the reason.",
        "Trátalo como una GPU eliminada: en NVIDIA aumenta el heap de shaders (larp.exe nv-profile --mb 2048 como administrador); si no, elige Series S y un presupuesto de streaming menor. Para un informe de errores, adjunta play.log con el motivo.",
        "Traite-le comme un GPU retiré : sur NVIDIA, agrandis le tas de shaders (larp.exe nv-profile --mb 2048 en administrateur), sinon choisis la Series S et un budget de streaming plus faible. Pour un rapport de bug, joins play.log avec la raison.",
        "Trate como uma GPU removida: na NVIDIA aumente o heap de shaders (larp.exe nv-profile --mb 2048 como administrador); caso contrário, escolha o Series S e um orçamento de streaming menor. Para um relatório de erro, anexe o play.log com o motivo.",
        "Wie bi ere entfernte Grafikcharte: bi NVIDIA de Shader-Heap vergrössere (larp.exe nv-profile --mb 2048 als Administrator), susch Series S und es chliners Streaming-Budget wähle. Für en Fählerbricht play.log mit em Grund biilege.",
    ]),
    ("crash.amd_shader.title", [
        "Absturz im AMD-Shader-Compiler (amdxc64.dll)",
        "AMD shader compiler crash (amdxc64.dll)",
        "Fallo del compilador de shaders de AMD (amdxc64.dll)",
        "Plantage du compilateur de shaders AMD (amdxc64.dll)",
        "Falha do compilador de shaders da AMD (amdxc64.dll)",
        "Absturz im AMD-Shader-Compiler (amdxc64.dll)",
    ]),
    ("crash.amd_shader.fix", [
        "Installiere die neueste Vorabversion „AMD Radeon [Test]“ von larp von der Releases-Seite, lösche den ganzen cache-Ordner von larp (unbedingt nötig) und starte dann mit Series S.",
        "Install the newest AMD Radeon [Test] pre-release of larp from the Releases page, delete larp's whole cache folder (required), then start with Series S.",
        "Instala la versión preliminar más reciente AMD Radeon [Test] de larp desde la página Releases, borra toda la carpeta cache de larp (obligatorio) y luego inicia con Series S.",
        "Installe la dernière préversion AMD Radeon [Test] de larp depuis la page Releases, supprime tout le dossier cache de larp (obligatoire), puis lance avec la Series S.",
        "Instale a pré-versão mais recente AMD Radeon [Test] do larp na página Releases, apague a pasta cache inteira do larp (obrigatório) e depois inicie com o Series S.",
        "Installier di neuscht Vorabversion «AMD Radeon [Test]» vo larp vo de Releases-Siite, lösch de ganz cache-Ordner vo larp (unbedingt nötig) und start dänn mit Series S.",
    ]),
    ("crash.no_raytracing.title", [
        "Grafikkarte ohne DirectX-Raytracing",
        "GPU without DirectX ray tracing",
        "GPU sin trazado de rayos de DirectX",
        "GPU sans ray tracing DirectX",
        "GPU sem ray tracing do DirectX",
        "Grafikcharte ohni DirectX-Raytracing",
    ]),
    ("crash.no_raytracing.fix", [
        "larp braucht eine Grafikkarte mit DirectX-Raytracing (GTX 10 und älter werden nicht unterstützt). Mit LARP_ALLOW_NO_RT=1 startet es trotzdem, stürzt aber in 3D-Szenen ab.",
        "larp needs a GPU with DirectX ray tracing (GTX 10 series and older are not supported). LARP_ALLOW_NO_RT=1 starts anyway, but expect crashes in 3D scenes.",
        "larp necesita una GPU con trazado de rayos de DirectX (las GTX 10 y anteriores no son compatibles). Con LARP_ALLOW_NO_RT=1 arranca igualmente, pero se cerrará en escenas 3D.",
        "larp a besoin d’un GPU avec ray tracing DirectX (les GTX 10 et plus anciennes ne sont pas prises en charge). Avec LARP_ALLOW_NO_RT=1, il démarre quand même, mais plantera dans les scènes 3D.",
        "O larp precisa de uma GPU com ray tracing do DirectX (GTX 10 e anteriores não são suportadas). Com LARP_ALLOW_NO_RT=1 ele inicia mesmo assim, mas vai travar em cenas 3D.",
        "larp bruucht e Grafikcharte mit DirectX-Raytracing (GTX 10 und älter werded nöd unterstützt). Mit LARP_ALLOW_NO_RT=1 startet s glich, stürzt aber i 3D-Szene ab.",
    ]),
    ("crash.d3d12_device.title", [
        "Keine nutzbare D3D12-Grafik",
        "No usable D3D12 device",
        "Sin dispositivo D3D12 utilizable",
        "Aucun périphérique D3D12 utilisable",
        "Nenhum dispositivo D3D12 utilizável",
        "Kei bruuchbari D3D12-Grafik",
    ]),
    ("crash.d3d12_device.fix", [
        "larp konnte keine nutzbare D3D12-Grafikkarte erstellen und stoppt vor dem Spielstart. Unter Wine/Proton liefert vkd3d-proton die D3D12-Grafik: prüfe, ob vkd3d-proton, der Vulkan-Treiber und der GPU-Treiber aktuell sind. Auf einem Laptop muss larp die dedizierte Grafikkarte nutzen; die mitgelieferte D3D12Core.dll liefert die Enhanced Barriers.",
        "larp could not create a usable D3D12 device and stops before the game starts. Under Wine/Proton, vkd3d-proton provides the D3D12 device: check that vkd3d-proton, the Vulkan driver and the GPU driver are current. On a laptop, larp must run on the discrete GPU; the bundled D3D12Core.dll provides the enhanced barriers.",
        "larp no pudo crear un dispositivo D3D12 utilizable y se detiene antes de iniciar el juego. Bajo Wine/Proton, vkd3d-proton proporciona el dispositivo D3D12: comprueba que vkd3d-proton, el controlador Vulkan y el controlador de la GPU estén actualizados. En un portátil, larp debe usar la GPU dedicada; la D3D12Core.dll incluida aporta las enhanced barriers.",
        "larp n’a pas pu créer un périphérique D3D12 utilisable et s’arrête avant le démarrage du jeu. Sous Wine/Proton, c’est vkd3d-proton qui fournit le périphérique D3D12 : vérifie que vkd3d-proton, le pilote Vulkan et le pilote GPU sont à jour. Sur un portable, larp doit utiliser le GPU dédié ; la D3D12Core.dll fournie apporte les enhanced barriers.",
        "O larp não conseguiu criar um dispositivo D3D12 utilizável e para antes de o jogo iniciar. Sob Wine/Proton, o vkd3d-proton fornece o dispositivo D3D12: verifique se o vkd3d-proton, o driver Vulkan e o driver da GPU estão atualizados. Em um notebook, o larp deve usar a GPU dedicada; a D3D12Core.dll incluída traz as enhanced barriers.",
        "larp het kei bruuchbari D3D12-Grafikkarte erstelle und stoppt drum vor dem Spielstart. Under Wine/Proton chunt di D3D12-Grafik us vkd3d-proton: prüf, ob vkd3d-proton, de Vulkan-Treiber und de GPU-Treiber aktuell sind. Uem Laptop muss larp di dedizierte Grafikcharte nutze; di mitgelieferti D3D12Core.dll liefert di enhanced barriers.",
    ]),
    ("err.mod_unknown", [
        "Unbekannter Mod: {id}",
        "Unknown mod: {id}",
        "Mod desconocido: {id}",
        "Mod inconnu : {id}",
        "Mod desconhecido: {id}",
        "Unbekannte Mod: {id}",
    ]),
    ("err.mod_nvidia_only", [
        "{name} läuft nur mit NVIDIA-Grafikkarten",
        "{name} only works with NVIDIA graphics cards",
        "{name} solo funciona con tarjetas gráficas NVIDIA",
        "{name} ne fonctionne qu’avec les cartes graphiques NVIDIA",
        "{name} só funciona com placas de vídeo NVIDIA",
        "{name} lauft nur mit NVIDIA-Grafikcharte",
    ]),
    ("err.mod_no_release", [
        "Kein Release von {name} mit der passenden Datei gefunden",
        "No release of {name} with the matching file found",
        "No se encontró ninguna versión de {name} con el archivo adecuado",
        "Aucune version de {name} avec le fichier attendu n’a été trouvée",
        "Nenhum release de {name} com o arquivo certo foi encontrado",
        "Kei Release vo {name} mit de passende Datei gfunde",
    ]),
    ("err.mod_release_not_found", [
        "{name} {tag} ist nicht in der Release-Liste",
        "{name} {tag} is not in the release list",
        "{name} {tag} no está en la lista de versiones",
        "{name} {tag} n’est pas dans la liste des versions",
        "{name} {tag} não está na lista de releases",
        "{name} {tag} isch nöd i de Release-Lischte",
    ]),
    ("err.mod_no_checksum", [
        "Für {name} ist keine Prüfsumme angegeben – ein Mod wird ohne sha256 nicht installiert",
        "There is no checksum for {name} – a mod is not installed without a sha256",
        "No se indica ninguna suma de comprobación para {name} – un mod no se instala sin sha256",
        "Aucune somme de contrôle n’est indiquée pour {name} – un mod n’est pas installé sans sha256",
        "Não há checksum informado para {name} – um mod não é instalado sem sha256",
        "Für {name} isch kei Prüefsumme aagä – en Mod wird ohni sha256 nöd installiert",
    ]),
    ("err.mod_sums", [
        "{name} passt nicht zu SHA256SUMS.txt des Releases – nichts wurde installiert",
        "{name} does not match the release’s SHA256SUMS.txt – nothing was installed",
        "{name} no coincide con el SHA256SUMS.txt de la versión – no se instaló nada",
        "{name} ne correspond pas au SHA256SUMS.txt de la version – rien n’a été installé",
        "{name} não confere com o SHA256SUMS.txt do release – nada foi instalado",
        "{name} passt nöd zu SHA256SUMS.txt vom Release – es isch nüt installiert worde",
    ]),
    ("err.mod_zip_no_dll", [
        "{dll} fehlt im Zip des Mods",
        "{dll} is missing from the mod’s zip",
        "Falta {dll} en el zip del mod",
        "{dll} est absent du zip du mod",
        "{dll} está faltando no zip do mod",
        "{dll} fehlt im Zip vom Mod",
    ]),
    ("err.mod_zip_many", [
        "Das Zip des Mods enthält {dll} mehrfach – unklar, welche Datei gemeint ist",
        "The mod’s zip holds {dll} more than once – unclear which one is meant",
        "El zip del mod contiene {dll} más de una vez – no está claro cuál usar",
        "Le zip du mod contient {dll} plusieurs fois – impossible de savoir lequel utiliser",
        "O zip do mod contém {dll} mais de uma vez – não dá para saber qual usar",
        "S Zip vom Mod hät {dll} mehrmals – unklar, weli Datei gmeint isch",
    ]),
    ("err.mod_too_big", [
        "{dll} im Zip ist ungewöhnlich groß – abgebrochen",
        "{dll} in the zip is unusually large – stopped",
        "{dll} en el zip es inusualmente grande – cancelado",
        "{dll} dans le zip est anormalement gros – arrêté",
        "{dll} no zip é grande demais – cancelado",
        "{dll} im Zip isch ungwöhnlich gross – abbroche",
    ]),
    ("err.mod_foreign_file", [
        "{file} gehört nicht zu diesem Mod (anderer Mod oder von Hand ersetzt) – wird nicht überschrieben. Entferne oder benenne die Datei selbst um, wenn du sie nicht brauchst.",
        "{file} does not belong to this mod (another mod, or replaced by hand) – it is not overwritten. Remove or rename the file yourself if you do not need it.",
        "{file} no pertenece a este mod (otro mod o reemplazado a mano) – no se sobrescribe. Elimina o renombra el archivo tú mismo si no lo necesitas.",
        "{file} n’appartient pas à ce mod (un autre mod, ou remplacé à la main) – il n’est pas écrasé. Supprimez ou renommez le fichier vous-même si vous n’en avez pas besoin.",
        "{file} não pertence a este mod (outro mod ou substituído à mão) – não é sobrescrito. Remova ou renomeie o arquivo você mesmo se não precisar dele.",
        "{file} ghört nöd zu dem Mod (andere Mod oder vo Hand ersetzt) – wird nöd überschribe. Entfern d Datei oder nenn si sälber um, wänn du si nöd bruuchsch.",
    ]),
    ("err.mod_dir", [
        "Der Mod-Ordner ist kein normaler Ordner (Verknüpfung oder Datei): {p}",
        "The mod folder is not a plain folder (a link or a file): {p}",
        "La carpeta del mod no es una carpeta normal (un enlace o un archivo): {p}",
        "Le dossier du mod n’est pas un dossier normal (un lien ou un fichier) : {p}",
        "A pasta do mod não é uma pasta comum (um link ou um arquivo): {p}",
        "De Mod-Ordner isch kein normale Ordner (Verknüpfig oder Datei): {p}",
    ]),
    ("err.mod_not_installed", [
        "{name} ist nicht installiert",
        "{name} is not installed",
        "{name} no está instalado",
        "{name} n’est pas installé",
        "{name} não está instalado",
        "{name} isch nöd installiert",
    ]),
    ("msg.mod_download", [
        "Lade {name} herunter …",
        "Downloading {name} …",
        "Descargando {name} …",
        "Téléchargement de {name} …",
        "Baixando {name} …",
        "Lade {name} abe …",
    ]),
    ("msg.mod_sums_ok", [
        "{name} passt zu SHA256SUMS.txt",
        "{name} matches SHA256SUMS.txt",
        "{name} coincide con SHA256SUMS.txt",
        "{name} correspond à SHA256SUMS.txt",
        "{name} confere com o SHA256SUMS.txt",
        "{name} passt zu SHA256SUMS.txt",
    ]),
    ("msg.mod_extract", [
        "Entnehme {dll} dem Zip und speichere sie als {file}",
        "Taking {dll} from the zip, as {file}",
        "Tomando {dll} del zip, como {file}",
        "Extraction de {dll} du zip, sous le nom {file}",
        "Tirando {dll} do zip, como {file}",
        "Nimm {dll} us em Zip und speichere si als {file}",
    ]),
    ("msg.mod_write", [
        "Schreibe {file}",
        "Writing {file}",
        "Escribiendo {file}",
        "Écriture de {file}",
        "Gravando {file}",
        "Schriibe {file}",
    ]),
    ("msg.mod_backup", [
        "{file} gesichert als {bak}",
        "{file} kept as {bak}",
        "{file} guardado como {bak}",
        "{file} conservé sous {bak}",
        "{file} guardado como {bak}",
        "{file} gsicheret als {bak}",
    ]),
    ("err.mod_manual_delete", [
        "{file} wurde nicht vom Launcher installiert und wird nicht gelöscht. Lösche die Datei selbst, wenn du sie nicht mehr brauchst.",
        "{file} was not installed by the launcher and is not deleted. Delete the file yourself if you no longer need it.",
        "{file} no lo instaló el launcher y no se elimina. Elimina el archivo tú mismo si ya no lo necesitas.",
        "{file} n’a pas été installé par le launcher et n’est pas supprimé. Supprimez le fichier vous-même si vous n’en avez plus besoin.",
        "{file} não foi instalado pelo launcher e não é excluído. Exclua o arquivo você mesmo se não precisar mais dele.",
        "{file} isch nöd vom Launcher installiert worde und wird nöd glöscht. Lösch d Datei sälber, wänn du si nümme bruuchsch.",
    ]),
    ("msg.mod_installed", [
        "{name} {tag} installiert",
        "{name} {tag} installed",
        "{name} {tag} instalado",
        "{name} {tag} installé",
        "{name} {tag} instalado",
        "{name} {tag} installiert",
    ]),
    ("msg.mod_removed", [
        "Gelöscht: {file}",
        "Deleted: {file}",
        "Eliminado: {file}",
        "Supprimé : {file}",
        "Excluído: {file}",
        "Glöscht: {file}",
    ]),
    ("msg.mod_kept", [
        "Behalten: {file} wurde seit der Installation geändert",
        "Kept: {file} was changed since it was installed",
        "Conservado: {file} cambió desde la instalación",
        "Conservé : {file} a été modifié depuis l’installation",
        "Mantido: {file} foi alterado desde a instalação",
        "Bhalte: {file} isch sit de Installation gänderet worde",
    ]),
    ("err.order_too_many", [
        "Mehr als {n} Mod-Dateien lassen sich nicht ordnen",
        "More than {n} mod files cannot be ordered",
        "No se pueden ordenar más de {n} archivos de mods",
        "Impossible d’ordonner plus de {n} fichiers de mods",
        "Não é possível ordenar mais de {n} arquivos de mods",
        "Meh als {n} Mod-Dateie lönd sich nöd ordne",
    ]),
    ("err.order_taken", [
        "{file} gibt es schon – nichts wurde umbenannt",
        "{file} already exists – nothing was renamed",
        "{file} ya existe: no se renombró nada",
        "{file} existe déjà – rien n’a été renommé",
        "{file} já existe – nada foi renomeado",
        "{file} git s scho – es isch nüt umbenannt worde",
    ]),
    ("err.order_rename", [
        "{file} konnte nicht umbenannt werden ({e}) – alle Namen sind wie vorher",
        "Could not rename {file} ({e}) – all names are as before",
        "No se pudo renombrar {file} ({e}): todos los nombres siguen como antes",
        "Impossible de renommer {file} ({e}) – tous les noms sont comme avant",
        "Não foi possível renomear {file} ({e}) – todos os nomes estão como antes",
        "{file} hät nöd chöne umbenannt werde ({e}) – alli Näme sind wie vorher",
    ]),
    ("err.order_fixed", [
        "{file} behält seinen Namen und lässt sich nicht verschieben",
        "{file} keeps its name and cannot be moved",
        "{file} conserva su nombre y no se puede mover",
        "{file} garde son nom et ne peut pas être déplacé",
        "{file} mantém o nome e não pode ser movido",
        "{file} bhaltet sin Name und laht sich nöd verschiebe",
    ]),
    ("err.mod_custom_curated", [
        "{name} steht schon in der Liste oben – installiere es dort.",
        "{name} is already in the list above – install it there.",
        "{name} ya está en la lista de arriba: instálalo allí.",
        "{name} est déjà dans la liste ci-dessus – installez-le là.",
        "{name} já está na lista acima – instale-o lá.",
        "{name} staht scho i de Lischte obe – installier en det.",
    ]),
    ("err.mod_custom_exists", [
        "{repo} ist schon als eigener Mod in der Liste.",
        "{repo} is already in the list as an own mod.",
        "{repo} ya está en la lista como mod propio.",
        "{repo} est déjà dans la liste comme mod personnel.",
        "{repo} já está na lista como mod próprio.",
        "{repo} isch scho als eigete Mod i de Lischte.",
    ]),
    ("err.mod_custom_unknown", [
        "{repo} ist kein eigener Mod in dieser Liste.",
        "{repo} is not an own mod in this list.",
        "{repo} no es un mod propio de esta lista.",
        "{repo} n’est pas un mod personnel de cette liste.",
        "{repo} não é um mod próprio desta lista.",
        "{repo} isch kein eigete Mod i dere Lischte.",
    ]),
    ("err.mod_custom_no_release", [
        "{repo} hat kein Release (Vorabversionen zählen nicht).",
        "{repo} has no release (pre-releases do not count).",
        "{repo} no tiene ninguna versión (las preliminares no cuentan).",
        "{repo} n’a aucune version (les préversions ne comptent pas).",
        "{repo} não tem nenhum release (pré-releases não contam).",
        "{repo} hät kei Release (Vorabversione zelled nöd).",
    ]),
    ("err.mod_custom_no_asset", [
        "Das neueste Release von {repo} ({tag}) hat keine .dll-, .asi- oder .zip-Datei.",
        "The newest release of {repo} ({tag}) has no .dll, .asi or .zip file.",
        "La versión más reciente de {repo} ({tag}) no tiene ningún archivo .dll, .asi ni .zip.",
        "La dernière version de {repo} ({tag}) n’a aucun fichier .dll, .asi ou .zip.",
        "O release mais recente de {repo} ({tag}) não tem nenhum arquivo .dll, .asi ou .zip.",
        "S neuscht Release vo {repo} ({tag}) hät kei .dll-, .asi- oder .zip-Datei.",
    ]),
    ("err.mod_custom_asset_gone", [
        "{asset} ist nicht im Release {tag}.",
        "{asset} is not in release {tag}.",
        "{asset} no está en la versión {tag}.",
        "{asset} n’est pas dans la version {tag}.",
        "{asset} não está no release {tag}.",
        "{asset} isch nöd im Release {tag}.",
    ]),
    ("err.mod_custom_zip_empty", [
        "In der Zip-Datei ist an keiner bekannten Stelle eine .dll- oder .asi-Datei (oberste Ebene, mods-Ordner oder plugins-Ordner). Inhalt: {files}",
        "The zip has no .dll or .asi file in a known place (top level, a mods folder or a plugins folder). Contents: {files}",
        "El zip no tiene ningún archivo .dll ni .asi en un lugar conocido (nivel superior, carpeta mods o carpeta plugins). Contenido: {files}",
        "Le zip n’a aucun fichier .dll ou .asi à un endroit connu (racine, dossier mods ou dossier plugins). Contenu : {files}",
        "O zip não tem nenhum arquivo .dll ou .asi em um lugar conhecido (nível superior, pasta mods ou pasta plugins). Conteúdo: {files}",
        "I de Zip-Datei isch a keinere bekannte Stell e .dll- oder .asi-Datei (oberschti Ebeni, mods-Ordner oder plugins-Ordner). Inhalt: {files}",
    ]),
    ("err.mod_custom_untrusted", [
        "{name} hat keine Prüfsumme und lässt sich nicht prüfen – installiert wird nur, wenn du „Ich vertraue diesem Mod“ ankreuzt.",
        "{name} has no checksum and cannot be checked – it is installed only if you tick “I trust this mod”.",
        "{name} no tiene suma de verificación y no se puede comprobar: solo se instala si marcas «Confío en este mod».",
        "{name} n’a pas de somme de contrôle et ne peut pas être vérifié – il n’est installé que si vous cochez « Je fais confiance à ce mod ».",
        "{name} não tem soma de verificação e não pode ser verificado – só é instalado se você marcar “Confio neste mod”.",
        "{name} hät kei Prüefsumme und laht sich nöd prüefe – installiert wird nur, wänn du «Ich vertrau dem Mod» aachrüüzlisch.",
    ]),
    ("msg.mod_custom_unchecked", [
        "{name} ohne Prüfsumme installiert (du vertraust diesem Mod)",
        "{name} installed without a checksum (you trust this mod)",
        "{name} instalado sin suma de verificación (confías en este mod)",
        "{name} installé sans somme de contrôle (vous faites confiance à ce mod)",
        "{name} instalado sem soma de verificação (você confia neste mod)",
        "{name} ohni Prüefsumme installiert (du vertrausch dem Mod)",
    ]),
    ("err.mod_vise_plugin_no_vise", [
        "Dieser Mod ist ein VISE-Plugin. Installiere zuerst VISE (weiter oben auf dieser Seite).",
        "This mod is a VISE plugin. Install VISE first (further up on this page).",
        "Este mod es un plugin de VISE. Instala primero VISE (más arriba en esta página).",
        "Ce mod est un plugin VISE. Installez d’abord VISE (plus haut sur cette page).",
        "Este mod é um plugin do VISE. Instale primeiro o VISE (mais acima nesta página).",
        "De Mod isch es VISE-Plugin. Installier zerscht VISE (wiiter obe uf dere Siite).",
    ]),
    ("err.mod_custom_kind_changed", [
        "{repo}: Das neue Release installiert an einen anderen Ort als das bisherige (mods\\ bzw. bin\\plugins\\). Lösche den Mod zuerst, dann installiere ihn neu.",
        "{repo}: the new release installs to another place than the installed one (mods\\ or bin\\plugins\\). Delete the mod first, then install it again.",
        "{repo}: la nueva versión se instala en otro lugar que la instalada (mods\\ o bin\\plugins\\). Elimina primero el mod y luego instálalo de nuevo.",
        "{repo} : la nouvelle version s’installe ailleurs que celle installée (mods\\ ou bin\\plugins\\). Supprimez d’abord le mod, puis réinstallez-le.",
        "{repo}: o novo release instala em outro lugar que o instalado (mods\\ ou bin\\plugins\\). Exclua o mod primeiro e depois instale-o de novo.",
        "{repo}: S neu Release installiert anen andere Ort als s bisherig (mods\\ bzw. bin\\plugins\\). Lösch de Mod zerscht, dänn installier en neu.",
    ]),
    ("err.mod_custom_pick", [
        "{repo}: Das Release hat mehrere Dateien. Gib die Adresse oben unter „Eigenen Mod hinzufügen“ noch einmal ein und wähle die Datei.",
        "{repo}: the release has several files. Enter the address under “Add your own mod” again and choose the file.",
        "{repo}: la versión tiene varios archivos. Vuelve a introducir la dirección en «Añadir tu propio mod» y elige el archivo.",
        "{repo} : la version contient plusieurs fichiers. Saisissez à nouveau l’adresse sous « Ajouter votre propre mod » et choisissez le fichier.",
        "{repo}: o release tem vários arquivos. Digite o endereço de novo em “Adicionar seu próprio mod” e escolha o arquivo.",
        "{repo}: S Release hät mehreri Dateie. Gib d Adresse obe under «Eigete Mod dezuefüege» nomal ii und wähl d Datei.",
    ]),
    ("err.mod_plugin_switch", [
        "Das VISE-Plugin lässt sich nicht umschalten: {file} ist schon belegt oder eine Datei des Plugins fehlt.",
        "The VISE plugin cannot be switched: {file} is taken already or a file of the plugin is missing.",
        "No se puede cambiar el plugin de VISE: {file} ya está ocupado o falta un archivo del plugin.",
        "Impossible de basculer le plugin VISE : {file} est déjà pris ou un fichier du plugin manque.",
        "Não é possível alternar o plugin do VISE: {file} já está ocupado ou falta um arquivo do plugin.",
        "S VISE-Plugin laht sich nöd umschalte: {file} isch scho bsetzt oder e Datei vom Plugin fehlt.",
    ]),
    ("msg.mod_vise_plugin", [
        "{name} ist ein VISE-Plugin: der Inhalt seines plugins-Ordners kommt nach bin\\plugins\\",
        "{name} is a VISE plugin: the content of its plugins folder goes to bin\\plugins\\",
        "{name} es un plugin de VISE: el contenido de su carpeta plugins va a bin\\plugins\\",
        "{name} est un plugin VISE : le contenu de son dossier plugins va dans bin\\plugins\\",
        "{name} é um plugin do VISE: o conteúdo da pasta plugins vai para bin\\plugins\\",
        "{name} isch es VISE-Plugin: de Inhalt vo sim plugins-Ordner chunt nach bin\\plugins\\",
    ]),
    ("msg.mod_vise_plugin_skipped", [
        "Nicht installiert (gehört nicht zu den Dateien für das Spiel): {files}",
        "Not installed (not among the files for the game): {files}",
        "No instalado (no forma parte de los archivos para el juego): {files}",
        "Non installé (ne fait pas partie des fichiers pour le jeu) : {files}",
        "Não instalado (não faz parte dos arquivos para o jogo): {files}",
        "Nöd installiert (ghört nöd zu de Dateie für s Spiil): {files}",
    ]),

    ("err.vise_no_release", [
        "Kein passendes VISE-Release gefunden (Bundle-Zip mit SHA256SUMS.txt).",
        "No matching VISE release found (bundle zip with SHA256SUMS.txt).",
        "No se encontró ninguna versión de VISE adecuada (zip del paquete con SHA256SUMS.txt).",
        "Aucune version de VISE adaptée trouvée (zip du paquet avec SHA256SUMS.txt).",
        "Nenhum release adequado do VISE encontrado (zip do pacote com SHA256SUMS.txt).",
        "Kei passends VISE-Release gfunde (Bundle-Zip mit SHA256SUMS.txt).",
    ]),
    ("err.vise_layout", [
        "Das VISE-Paket hat nicht den erwarteten Aufbau (ein Ordner mit vise-bundle.json, SHA256SUMS.txt, xinput1_4.dll und vise_core.dll).",
        "The VISE bundle does not have the expected layout (one folder with vise-bundle.json, SHA256SUMS.txt, xinput1_4.dll and vise_core.dll).",
        "El paquete de VISE no tiene la estructura esperada (una carpeta con vise-bundle.json, SHA256SUMS.txt, xinput1_4.dll y vise_core.dll).",
        "Le paquet VISE n’a pas la structure attendue (un dossier avec vise-bundle.json, SHA256SUMS.txt, xinput1_4.dll et vise_core.dll).",
        "O pacote do VISE não tem a estrutura esperada (uma pasta com vise-bundle.json, SHA256SUMS.txt, xinput1_4.dll e vise_core.dll).",
        "S VISE-Paket hät nöd de erwartet Ufbau (en Ordner mit vise-bundle.json, SHA256SUMS.txt, xinput1_4.dll und vise_core.dll).",
    ]),
    ("err.vise_schema", [
        "Unbekanntes VISE-Paketformat ({schema}) – diese Launcher-Version kann es nicht installieren.",
        "Unknown VISE bundle format ({schema}) – this launcher version cannot install it.",
        "Formato de paquete de VISE desconocido ({schema}): esta versión del launcher no puede instalarlo.",
        "Format de paquet VISE inconnu ({schema}) – cette version du launcher ne peut pas l’installer.",
        "Formato de pacote do VISE desconhecido ({schema}) – esta versão do launcher não pode instalá-lo.",
        "Unbekannts VISE-Paketformat ({schema}) – die Launcher-Version chas nöd installiere.",
    ]),
    ("err.vise_sums", [
        "{file} im VISE-Paket passt nicht zu seiner SHA256SUMS.txt – nichts wurde installiert.",
        "{file} in the VISE bundle does not match its SHA256SUMS.txt – nothing was installed.",
        "{file} del paquete de VISE no coincide con su SHA256SUMS.txt: no se instaló nada.",
        "{file} dans le paquet VISE ne correspond pas à son SHA256SUMS.txt – rien n’a été installé.",
        "{file} no pacote do VISE não confere com seu SHA256SUMS.txt – nada foi instalado.",
        "{file} im VISE-Paket passt nöd zu sinere SHA256SUMS.txt – es isch nüt installiert worde.",
    ]),
    ("err.vise_proxy_foreign", [
        "In bin\\ liegt schon eine xinput1_4.dll, die nicht vom Launcher stammt. Bestätige, dass sie als xinput1_4.dll.pre-vise.bak beiseitegelegt wird.",
        "bin\\ already has an xinput1_4.dll that is not from the launcher. Confirm that it is set aside as xinput1_4.dll.pre-vise.bak.",
        "bin\\ ya tiene un xinput1_4.dll que no es del launcher. Confirma que se aparte como xinput1_4.dll.pre-vise.bak.",
        "bin\\ contient déjà un xinput1_4.dll qui ne vient pas du launcher. Confirmez qu’il soit mis de côté en xinput1_4.dll.pre-vise.bak.",
        "bin\\ já tem um xinput1_4.dll que não é do launcher. Confirme que ele seja guardado como xinput1_4.dll.pre-vise.bak.",
        "I bin\\ hät s scho e xinput1_4.dll, wo nöd vom Launcher chunt. Bestätig, dass si als xinput1_4.dll.pre-vise.bak uf d Siite gleit wird.",
    ]),
    ("err.vise_switch_foreign", [
        "VISE lässt sich nicht einschalten: In bin\\ liegt inzwischen eine andere xinput1_4.dll (nicht von VISE). Verschiebe oder lösche sie zuerst – der Launcher überschreibt sie nicht.",
        "VISE cannot be switched on: bin\\ now has another xinput1_4.dll (not from VISE). Move or delete it first – the launcher does not overwrite it.",
        "No se puede activar VISE: bin\\ tiene ahora otro xinput1_4.dll (no de VISE). Muévelo o elimínalo primero; el launcher no lo sobrescribe.",
        "Impossible d’activer VISE : bin\\ contient maintenant un autre xinput1_4.dll (pas de VISE). Déplacez-le ou supprimez-le d’abord – le launcher ne l’écrase pas.",
        "Não é possível ligar o VISE: bin\\ agora tem outro xinput1_4.dll (não do VISE). Mova ou exclua-o primeiro – o launcher não o sobrescreve.",
        "VISE laht sich nöd iischalte: I bin\\ hät s inzwüsche e anderi xinput1_4.dll (nöd vo VISE). Verschieb oder lösch si zerscht – de Launcher überschriibt si nöd.",
    ]),
    ("err.vise_switch", [
        "VISE lässt sich nicht umschalten: bin\\xinput1_4.dll ist nicht die vom Launcher installierte Datei.",
        "VISE cannot be switched: bin\\xinput1_4.dll is not the file the launcher installed.",
        "No se puede cambiar VISE: bin\\xinput1_4.dll no es el archivo que instaló el launcher.",
        "Impossible de basculer VISE : bin\\xinput1_4.dll n’est pas le fichier installé par le launcher.",
        "Não é possível alternar o VISE: bin\\xinput1_4.dll não é o arquivo que o launcher instalou.",
        "VISE laht sich nöd umschalte: bin\\xinput1_4.dll isch nöd d Datei, wo de Launcher installiert hät.",
    ]),
    ("err.vise_script_exists", [
        "Skript nicht umgeschaltet: {file} gibt es schon. Benenne oder lösche eine der beiden Dateien zuerst – der Launcher überschreibt nichts.",
        "Script not switched: {file} already exists. Rename or delete one of the two files first – the launcher overwrites nothing.",
        "Script no cambiado: {file} ya existe. Renombra o elimina primero uno de los dos archivos; el launcher no sobrescribe nada.",
        "Script non basculé : {file} existe déjà. Renommez ou supprimez d’abord l’un des deux fichiers – le launcher n’écrase rien.",
        "Script não alternado: {file} já existe. Renomeie ou exclua um dos dois arquivos primeiro – o launcher não sobrescreve nada.",
        "Skript nöd umgschaltet: {file} git s scho. Nenn eini vo de beide Dateie um oder lösch si zerscht – de Launcher überschriibt nüt.",
    ]),
    ("err.vise_script_missing", [
        "Skript nicht gefunden: {file}",
        "Script not found: {file}",
        "Script no encontrado: {file}",
        "Script introuvable : {file}",
        "Script não encontrado: {file}",
        "Skript nöd gfunde: {file}",
    ]),
    ("err.vise_script_name", [
        "Kein Skript in bin\\scripts\\: {name}",
        "Not a script in bin\\scripts\\: {name}",
        "No es un script de bin\\scripts\\: {name}",
        "Pas un script de bin\\scripts\\ : {name}",
        "Não é um script de bin\\scripts\\: {name}",
        "Kei Skript i bin\\scripts\\: {name}",
    ]),
    ("msg.vise_proxy_restored", [
        "Vorherige {file} wiederhergestellt",
        "Previous {file} restored",
        "{file} anterior restaurado",
        "{file} précédent restauré",
        "{file} anterior restaurado",
        "Vorherigi {file} wiederhergstellt",
    ]),
    ("msg.mod_deleted", [
        "{name} gelöscht",
        "{name} deleted",
        "{name} eliminado",
        "{name} supprimé",
        "{name} excluído",
        "{name} glöscht",
    ]),
    ("msg.mod_option_on", [
        "menu_style.ini: {key} = 1 gesetzt (F10 → Start → MFG Unlocker), damit larp den Mod lädt",
        "menu_style.ini: set {key} = 1 (F10 → Start → MFG Unlocker), so that larp loads the mod",
        "menu_style.ini: {key} = 1 activado (F10 → Start → MFG Unlocker), para que larp cargue el mod",
        "menu_style.ini : {key} = 1 défini (F10 → Start → MFG Unlocker), pour que larp charge le mod",
        "menu_style.ini: {key} = 1 definido (F10 → Start → MFG Unlocker), para que o larp carregue o mod",
        "menu_style.ini: {key} = 1 gsetzt (F10 → Start → MFG Unlocker), damit larp de Mod ladt",
    ]),
    ("msg.mod_option_was_on", [
        "menu_style.ini: {key} ist schon 1 (F10 → Start → MFG Unlocker)",
        "menu_style.ini: {key} is already 1 (F10 → Start → MFG Unlocker)",
        "menu_style.ini: {key} ya está en 1 (F10 → Start → MFG Unlocker)",
        "menu_style.ini : {key} est déjà sur 1 (F10 → Start → MFG Unlocker)",
        "menu_style.ini: {key} já está em 1 (F10 → Start → MFG Unlocker)",
        "menu_style.ini: {key} isch scho 1 (F10 → Start → MFG Unlocker)",
    ]),
    ("msg.mod_option_not_set", [
        "larp läuft: menu_style.ini {key} wurde nicht gesetzt. Schalte in larp F10 → Start → MFG Unlocker ein, sonst lädt larp den Mod nicht.",
        "larp is running: menu_style.ini {key} was not set. Turn on F10 → Start → MFG Unlocker in larp, or larp does not load the mod.",
        "larp se está ejecutando: no se cambió {key} en menu_style.ini. Activa F10 → Start → MFG Unlocker en larp; si no, larp no carga el mod.",
        "larp est en cours d’exécution : {key} n’a pas été défini dans menu_style.ini. Activez F10 → Start → MFG Unlocker dans larp, sinon larp ne charge pas le mod.",
        "O larp está em execução: {key} não foi definido no menu_style.ini. Ative F10 → Start → MFG Unlocker no larp; senão o larp não carrega o mod.",
        "larp lauft: menu_style.ini {key} isch nöd gsetzt worde. Schalt i larp F10 → Start → MFG Unlocker ii, susch ladt larp de Mod nöd.",
    ]),
    ("msg.mod_mfg_deleted_hint", [
        "Die Option F10 → Start → MFG Unlocker bleibt, wie sie ist. Auf RTX 40/50 arbeitet larps eingebauter Unlocker weiter; auf RTX 20/30 nutzt Frame Generation wieder larps eigenen Weg.",
        "The option F10 → Start → MFG Unlocker stays as it is. On RTX 40/50 larp’s built-in unlocker keeps working; on RTX 20/30 frame generation falls back to larp’s own path.",
        "La opción F10 → Start → MFG Unlocker se queda como está. En RTX 40/50 el desbloqueador integrado de larp sigue funcionando; en RTX 20/30 la generación de fotogramas vuelve a la vía propia de larp.",
        "L’option F10 → Start → MFG Unlocker reste telle quelle. Sur RTX 40/50, le déverrouilleur intégré de larp continue de fonctionner ; sur RTX 20/30, la génération d’images revient à la voie propre de larp.",
        "A opção F10 → Start → MFG Unlocker fica como está. Nas RTX 40/50 o desbloqueador embutido do larp continua funcionando; nas RTX 20/30 a geração de quadros volta ao caminho próprio do larp.",
        "D Option F10 → Start → MFG Unlocker blibt, wie si isch. Uf RTX 40/50 schaffet de iibaut Unlocker vo larp wiiter; uf RTX 20/30 nimmt Frame Generation wieder de eiget Weg vo larp.",
    ]),
    ("err.uninst_link", [
        "{p} ist eine Verknüpfung (Junction oder Symlink) – der Launcher folgt ihr nicht und löscht sie nicht; bitte von Hand prüfen",
        "{p} is a link (junction or symlink) – the launcher does not follow or delete it; please check it by hand",
        "{p} es un enlace (junction o symlink) – el launcher no lo sigue ni lo borra; revísalo a mano",
        "{p} est un lien (jonction ou lien symbolique) – le launcher ne le suit pas et ne le supprime pas ; vérifiez-le à la main",
        "{p} é um link (junction ou symlink) – o launcher não o segue nem o apaga; verifique-o manualmente",
        "{p} isch e Verknüpfig (Junction oder Symlink) – de Launcher folgt ere nöd und löscht si nöd; bitte vo Hand prüefe",
    ]),
    ("err.uninst_protected", [
        "{p} ist ein geschützter Ordner (Laufwerk, Benutzerordner, Windows oder Programme) und wird nicht gelöscht",
        "{p} is a protected folder (drive, user folder, Windows or Program Files) and is not deleted",
        "{p} es una carpeta protegida (unidad, carpeta de usuario, Windows o Archivos de programa) y no se borra",
        "{p} est un dossier protégé (lecteur, dossier utilisateur, Windows ou Programmes) et n’est pas supprimé",
        "{p} é uma pasta protegida (unidade, pasta do usuário, Windows ou Arquivos de Programas) e não é apagada",
        "{p} isch en gschützte Ordner (Laufwerk, Benutzerordner, Windows oder Programme) und wird nöd glöscht",
    ]),
    ("err.uninst_game", [
        "{p} enthält das Spiel oder gehört zum Spielordner – wird nicht gelöscht",
        "{p} contains the game or belongs to the game folder – not deleted",
        "{p} contiene el juego o pertenece a la carpeta del juego – no se borra",
        "{p} contient le jeu ou fait partie du dossier du jeu – pas supprimé",
        "{p} contém o jogo ou faz parte da pasta do jogo – não é apagada",
        "{p} hät s Spiil drin oder ghört zum Spiilordner – wird nöd glöscht",
    ]),
    ("err.uninst_unknown", [
        "{p} wird nicht als larp-Ordner erkannt und deshalb nicht gelöscht",
        "{p} is not recognised as a larp folder, so it is not deleted",
        "{p} no se reconoce como carpeta de larp, así que no se borra",
        "{p} n’est pas reconnu comme dossier larp, il n’est donc pas supprimé",
        "{p} não é reconhecida como pasta do larp, por isso não é apagada",
        "{p} wird nöd als larp-Ordner erkännt und drum nöd glöscht",
    ]),
    ("err.uninst_in_use", [
        "In Benutzung oder kein Zugriff ({e})",
        "In use or access denied ({e})",
        "En uso o acceso denegado ({e})",
        "En cours d’utilisation ou accès refusé ({e})",
        "Em uso ou acesso negado ({e})",
        "In Bruuch oder kein Zuegriff ({e})",
    ]),
    ("err.uninst_remove", [
        "Löschen fehlgeschlagen ({e})",
        "Could not delete ({e})",
        "No se pudo borrar ({e})",
        "Suppression impossible ({e})",
        "Não foi possível apagar ({e})",
        "Lösche hät nöd funktioniert ({e})",
    ]),
    ("err.uninst_verify", [
        "Die Kopie von {file} stimmt nicht mit dem Original überein",
        "The copy of {file} does not match the original",
        "La copia de {file} no coincide con el original",
        "La copie de {file} ne correspond pas à l’original",
        "A cópia de {file} não confere com o original",
        "D Kopie vo {file} stimmt nöd mit em Original überii",
    ]),
    ("err.uninst_saves", [
        "Die Spielstände konnten nicht verschoben werden, deshalb wurde nichts gelöscht: {e}",
        "The saves could not be moved, so nothing was deleted: {e}",
        "No se pudieron mover las partidas guardadas, así que no se borró nada: {e}",
        "Les sauvegardes n’ont pas pu être déplacées, rien n’a donc été supprimé : {e}",
        "Os saves não puderam ser movidos, por isso nada foi apagado: {e}",
        "D Spiilständ händ nöd chöne verschobe werde, drum isch nüt glöscht worde: {e}",
    ]),
    ("err.uninst_saves_kept", [
        "{e} – ein Teil der Spielstände liegt schon in {p}",
        "{e} – some of the saves are already in {p}",
        "{e} – parte de las partidas ya está en {p}",
        "{e} – une partie des sauvegardes se trouve déjà dans {p}",
        "{e} – parte dos saves já está em {p}",
        "{e} – en Teil vo de Spiilständ isch scho i {p}",
    ]),
    ("err.uninst_no_documents", [
        "Der Ordner „Dokumente“ wurde nicht gefunden",
        "The Documents folder was not found",
        "No se encontró la carpeta Documentos",
        "Le dossier Documents est introuvable",
        "A pasta Documentos não foi encontrada",
        "De Ordner «Dokumente» isch nöd gfunde worde",
    ]),
    ("err.uninst_script", [
        "Das Aufräumen nach dem Schließen konnte nicht gestartet werden ({e}) – bitte von Hand löschen",
        "The cleanup after closing could not be started ({e}) – please delete it by hand",
        "No se pudo iniciar la limpieza al cerrar ({e}) – bórralo a mano",
        "Le nettoyage après la fermeture n’a pas pu démarrer ({e}) – supprimez-le à la main",
        "Não foi possível iniciar a limpeza ao fechar ({e}) – apague manualmente",
        "S Ufruume nach em Zuemache hät nöd chöne gstartet werde ({e}) – bitte vo Hand lösche",
    ]),
    ("err.uninst_no_saves", [
        "Es wurden keine Spielstände gesichert",
        "No saves were kept",
        "No se guardó ninguna partida",
        "Aucune sauvegarde n’a été conservée",
        "Nenhum save foi guardado",
        "Es sind kei Spiilständ gsicheret worde",
    ]),
    ("msg.uninst_saves", [
        "Verschiebe die Spielstände nach {p} …",
        "Moving the saves to {p} …",
        "Moviendo las partidas a {p} …",
        "Déplacement des sauvegardes vers {p} …",
        "Movendo os saves para {p} …",
        "Verschiebe d Spiilständ nach {p} …",
    ]),
    ("msg.uninst_saves_done", [
        "Spielstände gesichert in {p}",
        "Saves kept in {p}",
        "Partidas guardadas en {p}",
        "Sauvegardes conservées dans {p}",
        "Saves guardados em {p}",
        "Spiilständ gsicheret i {p}",
    ]),
    ("msg.uninst_removing", [
        "Lösche {p} …",
        "Deleting {p} …",
        "Borrando {p} …",
        "Suppression de {p} …",
        "Apagando {p} …",
        "Lösche {p} …",
    ]),
    ("msg.uninst_removed", [
        "Gelöscht: {p}",
        "Deleted: {p}",
        "Borrado: {p}",
        "Supprimé : {p}",
        "Apagado: {p}",
        "Glöscht: {p}",
    ]),
    ("msg.uninst_failed", [
        "Nicht gelöscht: {p} – {e}",
        "Not deleted: {p} – {e}",
        "No borrado: {p} – {e}",
        "Non supprimé : {p} – {e}",
        "Não apagado: {p} – {e}",
        "Nöd glöscht: {p} – {e}",
    ]),
    ("msg.uninst_later", [
        "Wird gelöscht, sobald der Launcher geschlossen ist: {p}",
        "Deleted once the launcher has closed: {p}",
        "Se borra cuando el launcher se haya cerrado: {p}",
        "Supprimé dès que le launcher est fermé : {p}",
        "Apagado assim que o launcher fechar: {p}",
        "Wird glöscht, sobald de Launcher zue isch: {p}",
    ]),
    ("msg.uninst_kept", [
        "Bleibt: {p} ({e})",
        "Stays: {p} ({e})",
        "Se queda: {p} ({e})",
        "Reste : {p} ({e})",
        "Fica: {p} ({e})",
        "Blibt: {p} ({e})",
    ]),
    ("err.uninst_foreign", [
        "gehört nicht zu larp",
        "not part of larp",
        "no forma parte de larp",
        "ne fait pas partie de larp",
        "não faz parte do larp",
        "ghört nöd zu larp",
    ]),
    ("err.uninst_kept_state", [
        "kann zu einer portablen Einrichtung oder einem anderen Programm gehören; die Einstellungen des Launchers liegen in %APPDATA%\\larp-launcher",
        "may belong to a portable setup or another program; the launcher’s settings are in %APPDATA%\\larp-launcher",
        "puede ser de una instalación portátil o de otro programa; los ajustes del launcher están en %APPDATA%\\larp-launcher",
        "peut appartenir à une installation portable ou à un autre programme ; les réglages du launcher sont dans %APPDATA%\\larp-launcher",
        "pode pertencer a uma instalação portátil ou a outro programa; as configurações do launcher ficam em %APPDATA%\\larp-launcher",
        "chan zu ere portable Iirichtig oder emene andere Programm ghöre; d Iistellige vom Launcher sind i %APPDATA%\\larp-launcher",
    ]),    ("err.backup_no_parts", [
        "Nichts ausgewählt – wähle Einstellungen, Spielstände oder beides",
        "Nothing selected – choose settings, saves or both",
        "No hay nada seleccionado: elige ajustes, partidas o ambos",
        "Rien n’est sélectionné – choisissez les réglages, les sauvegardes ou les deux",
        "Nada selecionado – escolha configurações, saves ou ambos",
        "Nüt usgwählt – wähl Iistellige, Spiilständ oder beides",
    ]),
    ("err.backup_empty", [
        "Nichts zu sichern: Es gibt noch keine Einstellungen und keine Spielstände",
        "Nothing to back up: there are no settings and no saves yet",
        "Nada que guardar: todavía no hay ajustes ni partidas",
        "Rien à sauvegarder : il n’y a encore ni réglages ni sauvegardes",
        "Nada para fazer backup: ainda não há configurações nem saves",
        "Nüt zum Sichere: Es git no kei Iistellige und kei Spiilständ",
    ]),
    ("err.backup_too_big", [
        "Zu groß für eine Sicherung: {name}",
        "Too large for a backup: {name}",
        "Demasiado grande para una copia de seguridad: {name}",
        "Trop volumineux pour une sauvegarde : {name}",
        "Grande demais para um backup: {name}",
        "Z gross für e Sicherig: {name}",
    ]),
    ("err.backup_invalid", [
        "Keine gültige Sicherungsdatei (Zip): {e}",
        "Not a valid backup file (zip): {e}",
        "No es un archivo de copia de seguridad válido (zip): {e}",
        "Ce n’est pas un fichier de sauvegarde valide (zip) : {e}",
        "Não é um arquivo de backup válido (zip): {e}",
        "Kei gültigi Sicherigsdatei (Zip): {e}",
    ]),
    ("err.backup_unsafe", [
        "Unsicherer Eintrag in der Sicherung, nichts wurde geändert: {name}",
        "Unsafe entry in the backup, nothing was changed: {name}",
        "Entrada no segura en la copia de seguridad, no se cambió nada: {name}",
        "Entrée dangereuse dans la sauvegarde, rien n’a été modifié : {name}",
        "Entrada insegura no backup, nada foi alterado: {name}",
        "Unsichere Iitrag i de Sicherig, es isch nüt gänderet worde: {name}",
    ]),
    ("err.backup_no_manifest", [
        "Keine Sicherung des larp Launchers: manifest.json fehlt",
        "Not a larp Launcher backup: manifest.json is missing",
        "No es una copia de seguridad de larp Launcher: falta manifest.json",
        "Ce n’est pas une sauvegarde du larp Launcher : manifest.json manque",
        "Não é um backup do larp Launcher: falta o manifest.json",
        "Kei Sicherig vom larp Launcher: manifest.json fehlt",
    ]),
    ("err.backup_bad_manifest", [
        "manifest.json der Sicherung ist beschädigt: {e}",
        "The backup’s manifest.json is damaged: {e}",
        "El manifest.json de la copia de seguridad está dañado: {e}",
        "Le manifest.json de la sauvegarde est endommagé : {e}",
        "O manifest.json do backup está danificado: {e}",
        "manifest.json vo de Sicherig isch kaputt: {e}",
    ]),
    ("err.backup_format", [
        "Diese Sicherung stammt von einem neueren Launcher (Format {v}) – aktualisiere zuerst den Launcher",
        "This backup comes from a newer launcher (format {v}) – update the launcher first",
        "Esta copia de seguridad es de un launcher más nuevo (formato {v}): actualiza primero el launcher",
        "Cette sauvegarde vient d’un launcher plus récent (format {v}) – mettez d’abord le launcher à jour",
        "Este backup é de um launcher mais novo (formato {v}) – atualize o launcher primeiro",
        "Die Sicherig chunt vo me neuere Launcher (Format {v}) – aktualisier zerscht de Launcher",
    ]),
    ("err.backup_entry", [
        "Unerwartete Datei in der Sicherung, nichts wurde geändert: {name}",
        "Unexpected file in the backup, nothing was changed: {name}",
        "Archivo inesperado en la copia de seguridad, no se cambió nada: {name}",
        "Fichier inattendu dans la sauvegarde, rien n’a été modifié : {name}",
        "Arquivo inesperado no backup, nada foi alterado: {name}",
        "Unerwarteti Datei i de Sicherig, es isch nüt gänderet worde: {name}",
    ]),
    ("err.backup_missing", [
        "Die Sicherung ist unvollständig, es fehlt: {name}",
        "The backup is incomplete, missing: {name}",
        "La copia de seguridad está incompleta, falta: {name}",
        "La sauvegarde est incomplète, il manque : {name}",
        "O backup está incompleto, falta: {name}",
        "D Sicherig isch unvollständig, es fehlt: {name}",
    ]),
    ("err.backup_hash", [
        "Die Sicherung ist beschädigt (Prüfsumme stimmt nicht): {name}",
        "The backup is damaged (checksum does not match): {name}",
        "La copia de seguridad está dañada (la suma de comprobación no coincide): {name}",
        "La sauvegarde est endommagée (somme de contrôle incorrecte) : {name}",
        "O backup está danificado (a soma de verificação não confere): {name}",
        "D Sicherig isch kaputt (Prüefsumme stimmt nöd): {name}",
    ]),
    ("err.backup_link", [
        "Ein Ordner im larp-Ordner ist eine Verknüpfung, dorthin wird nichts geschrieben: {p}",
        "A folder in the larp folder is a link, nothing is written there: {p}",
        "Una carpeta dentro de la carpeta de larp es un enlace, no se escribe nada allí: {p}",
        "Un dossier du dossier larp est un lien, rien n’y est écrit : {p}",
        "Uma pasta dentro da pasta do larp é um link, nada é gravado lá: {p}",
        "En Ordner im larp-Ordner isch e Verknüpfig, det ane wird nüt gschribe: {p}",
    ]),
    ("err.backup_restored", [
        "Import fehlgeschlagen, der vorherige Stand ist wiederhergestellt: {e}. Sicherung davor: {p}",
        "Import failed, the previous state was restored: {e}. Backup from before: {p}",
        "La importación falló, se restauró el estado anterior: {e}. Copia de antes: {p}",
        "L’importation a échoué, l’état précédent a été restauré : {e}. Sauvegarde d’avant : {p}",
        "A importação falhou, o estado anterior foi restaurado: {e}. Backup de antes: {p}",
        "Import hät nöd funktioniert, de vorherig Stand isch wiederhergstellt: {e}. Sicherig dävor: {p}",
    ]),
    ("err.backup_rollback", [
        "Import fehlgeschlagen, und der vorherige Stand ließ sich nicht ganz zurückholen: {e}. Importiere {p}, um ihn wiederherzustellen",
        "Import failed and the previous state could not be fully brought back: {e}. Import {p} to restore it",
        "La importación falló y no se pudo recuperar del todo el estado anterior: {e}. Importa {p} para restaurarlo",
        "L’importation a échoué et l’état précédent n’a pas pu être entièrement rétabli : {e}. Importez {p} pour le restaurer",
        "A importação falhou e o estado anterior não pôde ser totalmente recuperado: {e}. Importe {p} para restaurá-lo",
        "Import hät nöd funktioniert, und de vorherig Stand hät sich nöd ganz zrugghole lah: {e}. Importier {p}, zum en wiederherstelle",
    ]),
    ("err.backup_auto_missing", [
        "Automatische Sicherung übersprungen: Der Ordner {p} ist nicht erreichbar",
        "Automatic backup skipped: the folder {p} is not available",
        "Copia automática omitida: la carpeta {p} no está disponible",
        "Sauvegarde automatique ignorée : le dossier {p} n’est pas accessible",
        "Backup automático ignorado: a pasta {p} não está disponível",
        "Automatischi Sicherig übersprunge: De Ordner {p} isch nöd erreichbar",
    ]),
    ("err.backup_exists", [
        "Die Datei gibt es schon, sie bleibt unverändert: {p}",
        "The file already exists and stays unchanged: {p}",
        "El archivo ya existe y no se modifica: {p}",
        "Le fichier existe déjà et reste inchangé : {p}",
        "O arquivo já existe e não foi alterado: {p}",
        "D Datei git s scho, si blibt unveränderet: {p}",
    ]),
    ("err.backup_auto_busy", [
        "Automatische Sicherung übersprungen: Der Launcher arbeitet gerade im larp-Ordner",
        "Automatic backup skipped: the launcher is busy in the larp folder",
        "Copia automática omitida: el launcher está trabajando en la carpeta de larp",
        "Sauvegarde automatique ignorée : le launcher travaille dans le dossier larp",
        "Backup automático ignorado: o launcher está trabalhando na pasta do larp",
        "Automatischi Sicherig übersprunge: De Launcher schaffet grad im larp-Ordner",
    ]),
    ("err.backup_no_dir", [
        "Wähle zuerst einen Ordner für die automatische Sicherung",
        "Choose a folder for the automatic backup first",
        "Elige primero una carpeta para la copia automática",
        "Choisissez d’abord un dossier pour la sauvegarde automatique",
        "Escolha primeiro uma pasta para o backup automático",
        "Wähl zerscht en Ordner für di automatisch Sicherig",
    ]),
    ("msg.backup_source_skipped", [
        "Die Installationsquelle aus der Sicherung wurde nicht übernommen: {e}",
        "The install source from the backup was not taken over: {e}",
        "No se aplicó el origen de instalación de la copia: {e}",
        "La source d’installation de la sauvegarde n’a pas été reprise : {e}",
        "A fonte de instalação do backup não foi aplicada: {e}",
        "D Installationsquelle us de Sicherig isch nöd übernoh worde: {e}",
    ]),
    ("err.gdrive_unavailable", [
        "Google Drive ist in dieser Version nicht verfügbar",
        "Google Drive is not available in this version",
        "Google Drive no está disponible en esta versión",
        "Google Drive n’est pas disponible dans cette version",
        "O Google Drive não está disponível nesta versão",
        "Google Drive isch i dere Version nöd verfüegbar",
    ]),
    ("err.gdrive_busy", [
        "Die Anmeldung bei Google läuft schon – schau in deinen Browser",
        "The Google sign-in is already running – check your browser",
        "El inicio de sesión con Google ya está en curso: mira tu navegador",
        "La connexion à Google est déjà en cours – regarde ton navigateur",
        "O login no Google já está em andamento – veja o seu navegador",
        "D Aamäldig bi Google lauft scho – lueg i din Browser",
    ]),
    ("err.gdrive_listen", [
        "Die Anmeldung bei Google konnte nicht gestartet werden: {e}",
        "The Google sign-in could not be started: {e}",
        "No se pudo iniciar el inicio de sesión con Google: {e}",
        "Impossible de lancer la connexion à Google : {e}",
        "Não foi possível iniciar o login no Google: {e}",
        "D Aamäldig bi Google hät nöd chöne gstartet werde: {e}",
    ]),
    ("err.gdrive_browser", [
        "Der Browser für die Google-Anmeldung konnte nicht geöffnet werden: {e}",
        "The browser for the Google sign-in could not be opened: {e}",
        "No se pudo abrir el navegador para iniciar sesión con Google: {e}",
        "Impossible d’ouvrir le navigateur pour la connexion à Google : {e}",
        "Não foi possível abrir o navegador para o login no Google: {e}",
        "De Browser für d Google-Aamäldig hät nöd chöne uftaa werde: {e}",
    ]),
    ("err.gdrive_denied", [
        "Die Anmeldung bei Google wurde abgelehnt – es wurde nichts verbunden",
        "The Google sign-in was declined – nothing was connected",
        "Se rechazó el inicio de sesión con Google: no se conectó nada",
        "La connexion à Google a été refusée – rien n’a été connecté",
        "O login no Google foi recusado – nada foi conectado",
        "D Aamäldig bi Google isch abglehnt worde – es isch nüt verbunde worde",
    ]),
    ("err.gdrive_timeout", [
        "Die Anmeldung bei Google hat zu lange gedauert (5 Minuten) – bitte noch einmal versuchen",
        "The Google sign-in took too long (5 minutes) – please try again",
        "El inicio de sesión con Google tardó demasiado (5 minutos): inténtalo de nuevo",
        "La connexion à Google a pris trop de temps (5 minutes) – réessaie",
        "O login no Google demorou demais (5 minutos) – tente de novo",
        "D Aamäldig bi Google hät z lang dauret (5 Minute) – bitte nomal probiere",
    ]),
    ("err.gdrive_cancelled", [
        "Anmeldung bei Google abgebrochen",
        "Google sign-in cancelled",
        "Inicio de sesión con Google cancelado",
        "Connexion à Google annulée",
        "Login no Google cancelado",
        "Aamäldig bi Google abbroche",
    ]),
    ("err.gdrive_no_refresh", [
        "Google hat keine dauerhafte Anmeldung geliefert – bitte abmelden und noch einmal anmelden",
        "Google did not grant a lasting sign-in – please sign out and sign in again",
        "Google no concedió un inicio de sesión duradero: cierra sesión y vuelve a iniciarla",
        "Google n’a pas accordé de connexion durable – déconnecte-toi puis reconnecte-toi",
        "O Google não concedeu um login duradouro – saia e entre de novo",
        "Google hät kei dauerhafti Aamäldig glieferet – bitte abmälde und nomal aamälde",
    ]),
    ("err.gdrive_scope", [
        "Ohne Zugriff auf Google Drive geht es nicht – bitte bei der Anmeldung das Häkchen für Google Drive setzen",
        "It does not work without access to Google Drive – please tick the Google Drive box when signing in",
        "No funciona sin acceso a Google Drive: marca la casilla de Google Drive al iniciar sesión",
        "Impossible sans accès à Google Drive – coche la case Google Drive lors de la connexion",
        "Não funciona sem acesso ao Google Drive – marque a caixa do Google Drive ao entrar",
        "Ohni Zuegriff uf Google Drive gaht s nöd – bitte bi de Aamäldig s Häkli für Google Drive setze",
    ]),
    ("err.gdrive_keyring", [
        "Die Anmeldung konnte nicht im Schlüsselbund (KWallet, GNOME-Schlüsselbund) gespeichert werden: {e}",
        "The sign-in could not be saved in the keyring (KWallet, GNOME Keyring): {e}",
        "No se pudo guardar el inicio de sesión en el depósito de claves (KWallet, GNOME Keyring): {e}",
        "Impossible d’enregistrer la connexion dans le trousseau (KWallet, GNOME Keyring) : {e}",
        "Não foi possível salvar o login no chaveiro (KWallet, GNOME Keyring): {e}",
        "D Aamäldig hät nöd chöne im Schlüsselbund (KWallet, GNOME-Schlüsselbund) gspeicheret werde: {e}",
    ]),
    ("err.gdrive_cred", [
        "Die Anmeldung konnte nicht in der Windows-Anmeldeinformationsverwaltung gespeichert werden: {e}",
        "The sign-in could not be saved in the Windows Credential Manager: {e}",
        "No se pudo guardar el inicio de sesión en el Administrador de credenciales de Windows: {e}",
        "Impossible d’enregistrer la connexion dans le Gestionnaire d’identification de Windows : {e}",
        "Não foi possível salvar o login no Gerenciador de Credenciais do Windows: {e}",
        "D Aamäldig hät nöd chöne i de Windows-Anmeldeinformationsverwaltung gspeicheret werde: {e}",
    ]),
    ("err.gdrive_not_connected", [
        "Nicht mit Google verbunden – bitte zuerst anmelden",
        "Not connected to Google – please sign in first",
        "No conectado a Google: inicia sesión primero",
        "Pas connecté à Google – connecte-toi d’abord",
        "Não conectado ao Google – entre primeiro",
        "Nöd mit Google verbunde – bitte zerscht aamälde",
    ]),
    ("err.gdrive_expired", [
        "Die Google-Anmeldung ist abgelaufen oder wurde widerrufen – bitte neu anmelden",
        "The Google sign-in expired or was revoked – please sign in again",
        "El inicio de sesión con Google caducó o fue revocado: vuelve a iniciar sesión",
        "La connexion à Google a expiré ou a été révoquée – reconnecte-toi",
        "O login no Google expirou ou foi revogado – entre de novo",
        "D Google-Aamäldig isch abgloffe oder widerrüefe worde – bitte neu aamälde",
    ]),
    ("err.gdrive_http", [
        "Google Drive: {e}",
        "Google Drive error: {e}",
        "Error de Google Drive: {e}",
        "Erreur Google Drive : {e}",
        "Erro do Google Drive: {e}",
        "Google Drive: {e}",
    ]),
    ("err.gdrive_not_found", [
        "Diese Sicherung gibt es in Google Drive nicht mehr – bitte die Liste neu laden",
        "This backup is no longer in Google Drive – please reload the list",
        "Esta copia ya no está en Google Drive: vuelve a cargar la lista",
        "Cette sauvegarde n’est plus dans Google Drive – recharge la liste",
        "Este backup não está mais no Google Drive – recarregue a lista",
        "Die Sicherig git s in Google Drive nümme – bitte d Lischte neu lade",
    ]),
    ("msg.gdrive_page_ok", [
        "Angemeldet – du kannst dieses Fenster schließen und zum larp Launcher zurückkehren.",
        "Signed in – you can close this window and return to the larp Launcher.",
        "Sesión iniciada: puedes cerrar esta ventana y volver a larp Launcher.",
        "Connecté – tu peux fermer cette fenêtre et revenir au larp Launcher.",
        "Login feito – você pode fechar esta janela e voltar ao larp Launcher.",
        "Aagmäldet – du chasch das Fänster zuemache und zum larp Launcher zrugg gah.",
    ]),
    ("msg.gdrive_page_fail", [
        "Nicht angemeldet – du kannst dieses Fenster schließen.",
        "Not signed in – you can close this window.",
        "No se inició sesión: puedes cerrar esta ventana.",
        "Non connecté – tu peux fermer cette fenêtre.",
        "Login não feito – você pode fechar esta janela.",
        "Nöd aagmäldet – du chasch das Fänster zuemache.",
    ]),
    ("err.cache_none_chosen", [
        "Kein Cache-Ordner gewählt",
        "No cache folder chosen",
        "No se eligió ninguna carpeta de caché",
        "Aucun dossier de cache choisi",
        "Nenhuma pasta de cache escolhida",
        "Kein Cache-Ordner gwählt",
    ]),
    ("err.cache_empty", [
        "In den gewählten Cache-Ordnern ist nichts zu sichern",
        "There is nothing to back up in the chosen cache folders",
        "No hay nada que guardar en las carpetas de caché elegidas",
        "Il n’y a rien à sauvegarder dans les dossiers de cache choisis",
        "Não há nada para salvar nas pastas de cache escolhidas",
        "I de gwählte Cache-Ordner isch nüt zum Sichere",
    ]),
    ("err.cache_invalid", [
        "Keine gültige Cache-Sicherung: {e}",
        "Not a valid cache backup: {e}",
        "No es una copia de caché válida: {e}",
        "Pas une sauvegarde de cache valide : {e}",
        "Não é um backup de cache válido: {e}",
        "Kei gültigi Cache-Sicherig: {e}",
    ]),
    ("err.cache_format", [
        "Diese Cache-Sicherung hat das Format {v}, das dieser Launcher noch nicht kennt – bitte den Launcher aktualisieren",
        "This cache backup has format {v}, which this launcher does not know yet – please update the launcher",
        "Esta copia de caché tiene el formato {v}, que este launcher aún no conoce: actualiza el launcher",
        "Cette sauvegarde de cache a le format {v}, que ce launcher ne connaît pas encore – mets le launcher à jour",
        "Este backup de cache tem o formato {v}, que este launcher ainda não conhece – atualize o launcher",
        "Die Cache-Sicherig hät s Format {v}, wo dä Launcher no nöd kennt – bitte de Launcher aktualisiere",
    ]),
    ("err.cache_entry", [
        "Unerwarteter Eintrag in der Cache-Sicherung: {name}",
        "Unexpected entry in the cache backup: {name}",
        "Entrada inesperada en la copia de caché: {name}",
        "Entrée inattendue dans la sauvegarde de cache : {name}",
        "Entrada inesperada no backup de cache: {name}",
        "Unerwartete Iitrag i de Cache-Sicherig: {name}",
    ]),
    ("err.cache_crc", [
        "Prüfsumme stimmt nicht (Datei beschädigt?): {name}",
        "Checksum does not match (file damaged?): {name}",
        "La suma de comprobación no coincide (¿archivo dañado?): {name}",
        "La somme de contrôle ne correspond pas (fichier endommagé ?) : {name}",
        "A soma de verificação não confere (arquivo danificado?): {name}",
        "Prüefsumme stimmt nöd (Datei kaputt?): {name}",
    ]),
    ("err.cache_missing", [
        "In der Cache-Sicherung fehlt eine Datei: {name}",
        "A file is missing from the cache backup: {name}",
        "Falta un archivo en la copia de caché: {name}",
        "Il manque un fichier dans la sauvegarde de cache : {name}",
        "Falta um arquivo no backup de cache: {name}",
        "I de Cache-Sicherig fehlt e Datei: {name}",
    ]),
    ("err.cache_space", [
        "Zu wenig freier Speicher auf {p}: {need} nötig (mit 10 % Reserve), {free} frei",
        "Not enough free space on {p}: {need} needed (with 10 % to spare), {free} free",
        "No hay suficiente espacio libre en {p}: se necesitan {need} (con un 10 % de reserva), libres {free}",
        "Pas assez d’espace libre sur {p} : {need} nécessaires (avec 10 % de marge), {free} libres",
        "Espaço livre insuficiente em {p}: {need} necessários (com 10 % de reserva), {free} livres",
        "Z wenig freie Speicher uf {p}: {need} nötig (mit 10 % Reserve), {free} frei",
    ]),
    ("err.cache_cancelled", [
        "Abgebrochen",
        "Cancelled",
        "Cancelado",
        "Annulé",
        "Cancelado",
        "Abbroche",
    ]),
    ("err.cache_link", [
        "{p} ist eine Verknüpfung – der Launcher schreibt nicht hindurch",
        "{p} is a link – the launcher does not write through it",
        "{p} es un enlace: el launcher no escribe a través de él",
        "{p} est un lien – le launcher n’écrit pas à travers",
        "{p} é um link – o launcher não grava através dele",
        "{p} isch e Verknüpfig – de Launcher schriibt nöd dur si dure",
    ]),
    ("err.cache_restored", [
        "Wiederherstellen nicht fertig ({e}) – der bisherige Cache ist wieder da",
        "Restore not finished ({e}) – the previous cache is back",
        "Restauración no terminada ({e}): la caché anterior ha vuelto",
        "Restauration non terminée ({e}) – le cache précédent est revenu",
        "Restauração não concluída ({e}) – o cache anterior voltou",
        "Wiederherstelle nöd fertig ({e}) – de bisherig Cache isch wieder da",
    ]),
    ("err.cache_rollback", [
        "Wiederherstellen fehlgeschlagen ({e}); der bisherige Cache liegt noch in {p}",
        "Restore failed ({e}); the previous cache is still in {p}",
        "La restauración falló ({e}); la caché anterior sigue en {p}",
        "La restauration a échoué ({e}) ; le cache précédent est encore dans {p}",
        "A restauração falhou ({e}); o cache anterior ainda está em {p}",
        "Wiederherstelle hät nöd funktioniert ({e}); de bisherig Cache isch no i {p}",
    ]),
    ("err.cache_drive_too_big", [
        "Nicht in Google Drive hochgeladen – zu groß: {size} (Grenze {limit})",
        "Not uploaded to Google Drive – too large: {size} (limit {limit})",
        "No se subió a Google Drive: demasiado grande, {size} (límite {limit})",
        "Pas envoyé dans Google Drive – trop gros : {size} (limite {limit})",
        "Não enviado ao Google Drive – grande demais: {size} (limite {limit})",
        "Nöd in Google Drive uegladet – z gross: {size} (Gränze {limit})",
    ]),
    ("err.cache_drive_full", [
        "Nicht in Google Drive hochgeladen – zu wenig Platz: {size} nötig, {free} frei",
        "Not uploaded to Google Drive – not enough space: {size} needed, {free} free",
        "No se subió a Google Drive: no hay espacio, se necesitan {size}, libres {free}",
        "Pas envoyé dans Google Drive – pas assez de place : {size} nécessaires, {free} libres",
        "Não enviado ao Google Drive – espaço insuficiente: {size} necessários, {free} livres",
        "Nöd in Google Drive uegladet – z wenig Platz: {size} nötig, {free} frei",
    ]),
    // ---- installations (installs.rs)
    ("inst.name_release", [
        "Release {tag}",
        "larp {tag}",
        "larp {tag}",
        "larp {tag}",
        "larp {tag}",
        "Release {tag}",
    ]),
    ("inst.name_release_any", [
        "Neuestes Release",
        "Latest release",
        "Última versión",
        "Dernière version",
        "Versão mais recente",
        "Neuschts Release",
    ]),
    ("inst.name_extra_one", [
        " + 1 Erweiterung",
        " + 1 extension",
        " + 1 extensión",
        " + 1 extension",
        " + 1 extensão",
        " + 1 Erwiiterig",
    ]),
    ("inst.name_extras", [
        " + {n} Erweiterungen",
        " + {n} extensions",
        " + {n} extensiones",
        " + {n} extensions",
        " + {n} extensões",
        " + {n} Erwiiterige",
    ]),
    ("err.inst_unknown", [
        "Diese Installation gibt es nicht mehr ({id}) – lade die Seite neu",
        "This installation no longer exists ({id}) – reload the page",
        "Esta instalación ya no existe ({id}) – recarga la página",
        "Cette installation n’existe plus ({id}) – rechargez la page",
        "Esta instalação não existe mais ({id}) – recarregue a página",
        "Die Installation git s nümme ({id}) – lad d Siite neu",
    ]),
    ("err.inst_name_empty", [
        "Gib der Installation einen Namen",
        "Give the installation a name",
        "Ponle un nombre a la instalación",
        "Donnez un nom à l’installation",
        "Dê um nome à instalação",
        "Gib de Installation en Name",
    ]),
    ("err.inst_name_long", [
        "Der Name darf höchstens {n} Zeichen lang sein",
        "The name may be at most {n} characters long",
        "El nombre puede tener como máximo {n} caracteres",
        "Le nom ne peut pas dépasser {n} caractères",
        "O nome pode ter no máximo {n} caracteres",
        "De Name darf höchstens {n} Zeiche lang sii",
    ]),
    ("err.inst_name_control", [
        "Der Name darf keine Steuerzeichen enthalten",
        "The name must not contain control characters",
        "El nombre no puede contener caracteres de control",
        "Le nom ne doit pas contenir de caractères de contrôle",
        "O nome não pode conter caracteres de controle",
        "De Name darf kei Steuerzeiche ha",
    ]),
    ("err.inst_dup_dir", [
        "Dieser Ordner gehört schon zur Installation „{name}“: {p}",
        "This folder already belongs to the installation “{name}”: {p}",
        "Esta carpeta ya pertenece a la instalación «{name}»: {p}",
        "Ce dossier appartient déjà à l’installation « {name} » : {p}",
        "Esta pasta já pertence à instalação “{name}”: {p}",
        "De Ordner ghört scho zur Installation «{name}»: {p}",
    ]),
    ("err.inst_last", [
        "Die letzte Installation kann nicht entfernt werden – zum Entfernen von larp dient „Deinstallieren“ auf der System-Seite",
        "The last installation cannot be removed – to remove larp, use “Uninstall” on the System page",
        "La última instalación no se puede quitar – para quitar larp usa «Desinstalar» en la página Sistema",
        "La dernière installation ne peut pas être retirée – pour supprimer larp, utilisez « Désinstaller » sur la page Système",
        "A última instalação não pode ser removida – para remover o larp, use “Desinstalar” na página Sistema",
        "Di letscht Installation cha nöd entfernt werde – zum larp entferne gits «Deinstalliere» uf de System-Siite",
    ]),
    ("err.inst_override", [
        "LARP_LAUNCHER_DIR legt den larp-Ordner fest – Installationen können so nicht gewechselt oder geändert werden",
        "LARP_LAUNCHER_DIR sets the larp folder – installations cannot be switched or changed while it is set",
        "LARP_LAUNCHER_DIR fija la carpeta de larp – mientras esté definida no se pueden cambiar las instalaciones",
        "LARP_LAUNCHER_DIR impose le dossier larp – tant qu’elle est définie, les installations ne peuvent pas être changées",
        "LARP_LAUNCHER_DIR define a pasta do larp – enquanto estiver definida, as instalações não podem ser trocadas",
        "LARP_LAUNCHER_DIR legt de larp-Ordner fescht – Installatione chönd so nöd gwechslet oder gänderet werde",
    ]),
    ("err.inst_not_larp", [
        "{p} wird nicht als larp-Ordner erkannt und deshalb nicht gelöscht – entferne die Installation nur aus der Liste",
        "{p} is not recognised as a larp folder, so it is not deleted – remove the installation from the list only",
        "{p} no se reconoce como carpeta de larp, así que no se borra – quita la instalación solo de la lista",
        "{p} n’est pas reconnu comme dossier larp, il n’est donc pas supprimé – retirez l’installation de la liste seulement",
        "{p} não é reconhecida como pasta do larp, por isso não é apagada – remova a instalação só da lista",
        "{p} wird nöd als larp-Ordner erkännt und drum nöd glöscht – entfern d Installation nur us de Lischte",
    ]),
    ("msg.inst_copied", [
        "{n} Dateien mit Einstellungen und Spielständen übernommen aus {p}",
        "Took over {n} files of settings and saves from {p}",
        "Se copiaron {n} archivos de ajustes y partidas desde {p}",
        "{n} fichiers de paramètres et de sauvegardes repris de {p}",
        "{n} arquivos de configurações e jogos salvos copiados de {p}",
        "{n} Dateie mit Iistellige und Spiilständ übernoh us {p}",
    ]),
    ("err.inst_copy", [
        "Einstellungen und Spielstände aus {p} konnten nicht übernommen werden: {e}",
        "Settings and saves from {p} could not be taken over: {e}",
        "No se pudieron copiar los ajustes y partidas de {p}: {e}",
        "Impossible de reprendre les paramètres et sauvegardes de {p} : {e}",
        "Não foi possível copiar as configurações e jogos salvos de {p}: {e}",
        "Iistellige und Spiilständ us {p} händ nöd chöne übernoh werde: {e}",
    ]),
    ("msg.inst_cache_copying", [
        "Shader- & Pipeline-Cache wird aus {p} kopiert …",
        "Copying the shader & pipeline cache from {p} …",
        "Copiando la caché de shaders y pipelines desde {p} …",
        "Copie du cache de shaders et de pipelines depuis {p} …",
        "Copiando o cache de shaders e pipelines de {p} …",
        "Shader- & Pipeline-Cache wird us {p} kopiert …",
    ]),
    ("msg.inst_cache_copied", [
        "Shader- & Pipeline-Cache übernommen aus {p}: {n} Dateien, {size}",
        "Took over the shader & pipeline cache from {p}: {n} files, {size}",
        "Se copió la caché de shaders y pipelines desde {p}: {n} archivos, {size}",
        "Cache de shaders et de pipelines repris de {p} : {n} fichiers, {size}",
        "Cache de shaders e pipelines copiado de {p}: {n} arquivos, {size}",
        "Shader- & Pipeline-Cache übernoh us {p}: {n} Dateie, {size}",
    ]),
    ("msg.inst_cache_kept", [
        "Die neue Installation hat schon einen Shader- & Pipeline-Cache – aus {p} wurde nichts kopiert",
        "The new installation has a shader & pipeline cache already – nothing was copied from {p}",
        "La nueva instalación ya tiene una caché de shaders y pipelines: no se copió nada de {p}",
        "La nouvelle installation a déjà un cache de shaders et de pipelines – rien n’a été copié de {p}",
        "A nova instalação já tem um cache de shaders e pipelines – nada foi copiado de {p}",
        "Di neu Installation hät scho en Shader- & Pipeline-Cache – us {p} isch nüt kopiert worde",
    ]),
    ("msg.inst_cache_skip_driver", [
        "Shader- & Pipeline-Cache nicht kopiert: er wurde mit Treiber {from} erstellt, dieser PC hat {to} – larp würde ihn nicht verwenden",
        "Shader & pipeline cache not copied: it was made with driver {from}, this PC has {to} – larp would not use it",
        "No se copió la caché de shaders y pipelines: se creó con el controlador {from} y este PC tiene {to}; larp no la usaría",
        "Cache de shaders et de pipelines non copié : il a été créé avec le pilote {from}, ce PC a {to} – larp ne l’utiliserait pas",
        "Cache de shaders e pipelines não copiado: foi criado com o driver {from}, este PC tem {to} – o larp não o usaria",
        "Shader- & Pipeline-Cache nöd kopiert: er isch mit Treiber {from} erstellt worde, dä PC hät {to} – larp würd en nöd bruuche",
    ]),
    ("msg.inst_cache_skip_larp", [
        "Shader- & Pipeline-Cache nicht kopiert: er gehört zu larp {from}, die neue Installation hat {to} – die Versionen teilen den Cache nicht, der erste Start baut ihn neu auf",
        "Shader & pipeline cache not copied: it belongs to larp {from}, the new installation has {to} – these versions do not share the cache, the first start builds it again",
        "No se copió la caché de shaders y pipelines: pertenece a larp {from} y la nueva instalación tiene {to}; estas versiones no comparten la caché, el primer inicio la vuelve a generar",
        "Cache de shaders et de pipelines non copié : il appartient à larp {from}, la nouvelle installation a {to} – ces versions ne partagent pas le cache, le premier lancement le reconstruit",
        "Cache de shaders e pipelines não copiado: pertence ao larp {from}, a nova instalação tem {to} – essas versões não compartilham o cache, o primeiro início o recria",
        "Shader- & Pipeline-Cache nöd kopiert: er ghört zu larp {from}, di neu Installation hät {to} – d Versione teiled de Cache nöd, de erscht Start baut en neu uf",
    ]),
    ("msg.inst_cache_unknown", [
        "unbekannt",
        "unknown",
        "desconocido",
        "inconnu",
        "desconhecido",
        "unbekannt",
    ]),
    ("err.inst_cache_copy", [
        "Shader- & Pipeline-Cache aus {p} konnte nicht kopiert werden: {e} – nichts halb Kopiertes bleibt zurück, der erste Start baut ihn neu auf",
        "The shader & pipeline cache from {p} could not be copied: {e} – nothing half-copied is left behind, the first start builds it again",
        "No se pudo copiar la caché de shaders y pipelines de {p}: {e}; no queda nada copiado a medias, el primer inicio la vuelve a generar",
        "Impossible de copier le cache de shaders et de pipelines de {p} : {e} – rien de copié à moitié ne reste, le premier lancement le reconstruit",
        "Não foi possível copiar o cache de shaders e pipelines de {p}: {e} – nada copiado pela metade fica para trás, o primeiro início o recria",
        "Shader- & Pipeline-Cache us {p} hät nöd chöne kopiert werde: {e} – es blibt nüt halb Kopierts zrugg, de erscht Start baut en neu uf",
    ]),
    ("err.dbg_no_session", [
        "Noch keine Debug-Sitzung – Debug-Modus einschalten und mit PLAY starten",
        "No debug session yet – switch debug mode on and start with PLAY",
        "Aún no hay sesión de depuración: activa el modo de depuración e inicia con PLAY",
        "Pas encore de session de débogage – active le mode débogage et lance avec PLAY",
        "Ainda não há sessão de depuração – ative o modo de depuração e inicie com PLAY",
        "No kei Debug-Sitzig – Debug-Modus iischalte und mit PLAY starte",
    ]),
    ("err.dbg_bundle", [
        "Debug-Paket konnte nicht geschrieben werden: {e}",
        "Could not write the debug package: {e}",
        "No se pudo escribir el paquete de depuración: {e}",
        "Impossible d’écrire le paquet de débogage : {e}",
        "Não foi possível gravar o pacote de depuração: {e}",
        "S Debug-Paket hät nöd chöne gschribe werde: {e}",
    ]),
    ("err.diag_no_log", [
        "Noch keine Sitzung: play.log fehlt – zuerst mit PLAY spielen",
        "No session yet: play.log is missing – play with PLAY first",
        "Aún no hay sesión: falta play.log; juega primero con PLAY",
        "Pas encore de session : play.log manque – joue d’abord avec PLAY",
        "Ainda não há sessão: falta o play.log – jogue primeiro com PLAY",
        "No kei Sitzig: play.log fehlt – zerscht mit PLAY spiele",
    ]),
    ("err.diag_export", [
        "Diagnose-Zip konnte nicht geschrieben werden: {e}",
        "Could not write the diagnostics zip: {e}",
        "No se pudo escribir el zip de diagnóstico: {e}",
        "Impossible d’écrire le zip de diagnostic : {e}",
        "Não foi possível gravar o zip de diagnóstico: {e}",
        "S Diagnose-Zip hät nöd chöne gschribe werde: {e}",
    ]),
    ("err.pm_missing", [
        "PresentMon fehlt oder wurde verändert – Frame-Zeit-Aufzeichnung aus- und wieder einschalten",
        "PresentMon is missing or was changed – switch frame-time recording off and on again",
        "Falta PresentMon o fue modificado: desactiva y vuelve a activar la grabación de tiempos de fotograma",
        "PresentMon manque ou a été modifié – désactive puis réactive l’enregistrement des temps d’image",
        "O PresentMon falta ou foi alterado – desative e ative de novo a gravação dos tempos de quadro",
        "PresentMon fehlt oder isch veränderet worde – Frame-Ziit-Ufzeichnig ab- und wieder iischalte",
    ]),
    ("err.pm_hash", [
        "PresentMon-Download abgelehnt: die Prüfsumme (SHA-256) stimmt nicht – nichts wurde gespeichert",
        "PresentMon download refused: its checksum (SHA-256) does not match – nothing was saved",
        "Descarga de PresentMon rechazada: la suma de comprobación (SHA-256) no coincide; no se guardó nada",
        "Téléchargement de PresentMon refusé : la somme de contrôle (SHA-256) ne correspond pas – rien n’a été enregistré",
        "Download do PresentMon recusado: a soma de verificação (SHA-256) não confere – nada foi salvo",
        "PresentMon-Download abglehnt: d Prüefsumme (SHA-256) stimmt nöd – es isch nüt gspeicheret worde",
    ]),
    ("err.pm_download", [
        "PresentMon konnte nicht geladen werden: {e}",
        "Could not download PresentMon: {e}",
        "No se pudo descargar PresentMon: {e}",
        "Impossible de télécharger PresentMon : {e}",
        "Não foi possível baixar o PresentMon: {e}",
        "PresentMon hät nöd chöne glade werde: {e}",
    ]),
    ("err.issue_not_official", [
        "Nur für das offizielle Repository (larpcity/larp) – die Quelle dieses larp-Ordners ist {repo}",
        "Only for the official repository (larpcity/larp) – this larp folder's source is {repo}",
        "Solo para el repositorio oficial (larpcity/larp): el origen de esta carpeta de larp es {repo}",
        "Uniquement pour le dépôt officiel (larpcity/larp) – la source de ce dossier larp est {repo}",
        "Somente para o repositório oficial (larpcity/larp) – a origem desta pasta do larp é {repo}",
        "Nur für s offiziell Repository (larpcity/larp) – d Quelle vo dem larp-Ordner isch {repo}",
    ]),
    ("ai.none_enabled", [
        "Kein KI-Assistent eingeschaltet – unter System → KI-Assistenten einen verwenden",
        "No AI assistant switched on – turn one on under System → AI assistants",
        "Ningún asistente de IA activado: activa uno en Sistema → Asistentes de IA",
        "Aucun assistant IA activé – active-en un dans Système → Assistants IA",
        "Nenhum assistente de IA ativado – ative um em Sistema → Assistentes de IA",
        "Kein KI-Assistent iigschaltet – under System → KI-Assistente eine bruuche",
    ]),
    ("ai.not_found", [
        "{name} wurde auf diesem PC nicht gefunden",
        "{name} was not found on this PC",
        "No se encontró {name} en este PC",
        "{name} est introuvable sur ce PC",
        "{name} não foi encontrado neste PC",
        "{name} isch uf dem PC nöd gfunde worde",
    ]),
    ("ai.help_failed", [
        "{name} antwortet nicht auf --help – ist es richtig installiert?",
        "{name} does not answer --help – is it installed correctly?",
        "{name} no responde a --help: ¿está bien instalado?",
        "{name} ne répond pas à --help – est-il bien installé ?",
        "{name} não responde a --help – está instalado corretamente?",
        "{name} antwortet nöd uf --help – isch es richtig installiert?",
    ]),
    ("ai.flags_unknown", [
        "Diese Version von {name} kennt die nötigen Schalter für einen schreibgeschützten Lauf nicht ({flags}) – bitte {name} aktualisieren",
        "This version of {name} lacks the switches needed for a read-only run ({flags}) – please update {name}",
        "Esta versión de {name} no tiene las opciones necesarias para una ejecución de solo lectura ({flags}): actualiza {name}",
        "Cette version de {name} n’a pas les options nécessaires pour une exécution en lecture seule ({flags}) – mets {name} à jour",
        "Esta versão de {name} não tem as opções necessárias para uma execução somente leitura ({flags}) – atualize o {name}",
        "Die Version vo {name} kennt di nötige Schalter für en schriibgschützte Lauf nöd ({flags}) – bitte {name} aktualisiere",
    ]),
    ("ai.busy", [
        "Es läuft schon eine KI-Analyse",
        "An AI analysis is already running",
        "Ya hay un análisis de IA en curso",
        "Une analyse IA est déjà en cours",
        "Já há uma análise de IA em andamento",
        "Es lauft scho e KI-Analyse",
    ]),
    ("ai.spawn_failed", [
        "KI-Assistent konnte nicht gestartet werden: {e}",
        "Could not start the AI assistant: {e}",
        "No se pudo iniciar el asistente de IA: {e}",
        "Impossible de démarrer l’assistant IA : {e}",
        "Não foi possível iniciar o assistente de IA: {e}",
        "De KI-Assistent hät nöd chöne gstartet werde: {e}",
    ]),
    ("ai.cancelled", [
        "KI-Analyse abgebrochen",
        "AI analysis cancelled",
        "Análisis de IA cancelado",
        "Analyse IA annulée",
        "Análise de IA cancelada",
        "KI-Analyse abbroche",
    ]),
    ("ai.timeout", [
        "KI-Analyse nach {min} Minuten abgebrochen",
        "AI analysis stopped after {min} minutes",
        "Análisis de IA detenido tras {min} minutos",
        "Analyse IA arrêtée après {min} minutes",
        "Análise de IA interrompida após {min} minutos",
        "KI-Analyse nach {min} Minute abbroche",
    ]),
    ("ai.exit_code", [
        "{name} wurde mit Code {code} beendet – ist es angemeldet? (einmal im Terminal starten)",
        "{name} ended with code {code} – is it signed in? (start it once in a terminal)",
        "{name} terminó con el código {code}: ¿has iniciado sesión? (ábrelo una vez en una terminal)",
        "{name} s’est terminé avec le code {code} – es-tu connecté ? (lance-le une fois dans un terminal)",
        "{name} terminou com o código {code} – você está conectado? (abra-o uma vez em um terminal)",
        "{name} isch mit Code {code} beändet worde – isch es aagmäldet? (eimal im Terminal starte)",
    ]),
    ("ai.no_answer", [
        "Der KI-Assistent hat keine Antwort geliefert",
        "The AI assistant gave no answer",
        "El asistente de IA no dio respuesta",
        "L’assistant IA n’a donné aucune réponse",
        "O assistente de IA não deu resposta",
        "De KI-Assistent hät kei Antwort glieferet",
    ]),
    ("ai.failed", [
        "Die KI-Analyse ist fehlgeschlagen",
        "The AI analysis failed",
        "El análisis de IA falló",
        "L’analyse IA a échoué",
        "A análise de IA falhou",
        "D KI-Analyse hät nöd funktioniert",
    ]),
    ("ai.no_play_log", [
        "Noch kein play.log – erst einmal spielen",
        "No play.log yet – play once first",
        "Aún no hay play.log: juega una vez primero",
        "Pas encore de play.log – joue d’abord une fois",
        "Ainda não há play.log – jogue uma vez primeiro",
        "No kei play.log – zerscht eimal spiele",
    ]),
    ("aifix.drop_unknown", [
        "unbekannte Einstellung",
        "unknown setting",
        "ajuste desconocido",
        "réglage inconnu",
        "configuração desconhecida",
        "unbekannti Iistellig",
    ]),
    ("aifix.drop_locked", [
        "darf nicht von der KI geändert werden (freier Text, Pfad oder erst nach dem ersten Start)",
        "may not be changed by the AI (free text, a path, or only after the first start)",
        "la IA no puede cambiarlo (texto libre, una ruta o solo tras el primer inicio)",
        "l’IA ne peut pas le modifier (texte libre, chemin ou seulement après le premier lancement)",
        "a IA não pode alterá-la (texto livre, caminho ou só após a primeira inicialização)",
        "darf nöd vo de KI gänderet werde (freie Text, Pfad oder erscht nach em erschte Start)",
    ]),
    ("aifix.drop_unchanged", [
        "hat diesen Wert schon",
        "already has this value",
        "ya tiene este valor",
        "a déjà cette valeur",
        "já tem esse valor",
        "hät dä Wert scho",
    ]),
    ("aifix.drop_duplicate", [
        "doppelt vorgeschlagen",
        "proposed twice",
        "propuesto dos veces",
        "proposé deux fois",
        "proposta duas vezes",
        "doppelt vorgschlage",
    ]),
    ("aifix.drop_too_many", [
        "mehr als {n} Änderungen",
        "more than {n} changes",
        "más de {n} cambios",
        "plus de {n} modifications",
        "mais de {n} alterações",
        "meh als {n} Änderige",
    ]),
    ("aifix.drop_item", [
        "Eintrag ohne Schlüssel oder Wert",
        "entry without a key or value",
        "entrada sin clave o valor",
        "entrée sans clé ni valeur",
        "entrada sem chave ou valor",
        "Iitrag ohni Schlüssel oder Wert",
    ]),
    ("aifix.bad_json", [
        "Der Block mit den vorgeschlagenen Änderungen ist kein gültiges JSON ({e}) – nichts übernommen",
        "The block of proposed changes is not valid JSON ({e}) – nothing taken",
        "El bloque de cambios propuestos no es JSON válido ({e}): no se tomó nada",
        "Le bloc des modifications proposées n’est pas du JSON valide ({e}) – rien n’a été repris",
        "O bloco de alterações propostas não é um JSON válido ({e}) – nada foi aproveitado",
        "De Block mit de vorgschlagne Änderige isch kei gültigs JSON ({e}) – nüt übernoh",
    ]),
];

/// The code itself if it is a supported language, else None.
pub fn supported(lang: &str) -> Option<&'static str> {
    LANGS.iter().copied().find(|l| *l == lang)
}

fn index(lang: &str) -> usize {
    LANGS.iter().position(|l| *l == lang).unwrap_or_else(|| LANGS.iter().position(|l| *l == FALLBACK).expect("fallback is a language"))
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
        assert_eq!(tr("xx", "err.nothing_to_restore"), "There is no previous version to restore");
        assert_eq!(tr("", "err.nothing_to_restore"), tr("en", "err.nothing_to_restore"));
        assert_eq!(tr("de", "no.such.key"), "no.such.key");
        assert_eq!(supported("pt-BR"), Some("pt-BR"));
        assert_eq!(supported("de-CH"), Some("de-CH"));
        assert_eq!(supported("pt"), None);
    }

    #[test]
    fn trf_replaces_placeholders_once() {
        assert_eq!(trf("de", "err.game_exit_code", &[("code", "3")]), "Spiel beendet mit Code 3");
        assert_eq!(trf("en", "err.dir_not_found", &[("p", "C:\\{p}")]), "Folder not found: C:\\{p}");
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

    /// The `{name}` placeholders of every UI text, per language.
    fn ui_placeholders() -> BTreeMap<String, BTreeMap<String, BTreeSet<String>>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        let mut out: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines() {
            if let Some(cur) = &current {
                let t = line.trim();
                if t == "}," || t == "}" {
                    current = None;
                } else if let Some(rest) = line.strip_prefix("    \"") {
                    let end = rest.find('"').unwrap();
                    let (key, value) = (&rest[..end], &rest[end + 1..]);
                    let mut names = BTreeSet::new();
                    let mut v = value;
                    while let Some(open) = v.find('{') {
                        let tail = &v[open + 1..];
                        match tail.find('}') {
                            Some(close) if tail[..close].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => {
                                names.insert(tail[..close].to_string());
                                v = &tail[close + 1..];
                            }
                            _ => v = tail,
                        }
                    }
                    out.get_mut(cur).unwrap().insert(key.to_string(), names);
                }
            } else if let Some(head) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(": {")) {
                let lang = head.trim_matches('"');
                if LANGS.contains(&lang) {
                    out.insert(lang.to_string(), BTreeMap::new());
                    current = Some(lang.to_string());
                }
            }
        }
        out
    }

    #[test]
    fn ui_placeholders_match_across_languages() {
        let all = ui_placeholders();
        let de = &all["de"];
        assert!(de.values().filter(|p| !p.is_empty()).count() > 5, "too few placeholders parsed");
        for lang in LANGS {
            for (key, names) in de {
                assert_eq!(all[lang].get(key), Some(names), "{lang}: placeholders of {key}");
            }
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
        // literals in every UI script and page (besides i18n.js) that look like keys of a
        // known group
        let groups: BTreeSet<_> = en.iter().map(|k| k.split('.').next().unwrap()).collect();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut files: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            // larp-settings-i18n.js is generated data (larp's texts), no launcher code
            .filter(|f| (f.ends_with(".js") || f.ends_with(".html")) && f != "i18n.js" && f != LARP_TEXTS_FILE)
            .collect();
        files.sort();
        assert!(files.len() >= 2 && files.contains(&"app.js".to_string()), "{files:?}");
        for file in &files {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                let Some((group, tail)) = lit.split_once('.') else { continue };
                let keyish = !tail.is_empty() && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                // a script's own name (index.html loads crash.js) is no key
                if keyish && groups.contains(group) && !files.iter().any(|f| f == lit) {
                    assert!(en.contains(lit), "{file}: unknown key {lit}");
                }
            }
        }
    }

    /// The Source card, the banner and the job panel (ui/source.js): every key the script
    /// names exists in all six languages (the scan above checks English only), and no key is
    /// built from a template string, which no scan could see.
    #[test]
    fn ui_source_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let src = std::fs::read_to_string(root.join("source.js")).unwrap();
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for (pos, _) in src.match_indices('"') {
            let rest = &src[pos + 1..];
            let Some(end) = rest.find('"') else { continue };
            let lit = &rest[..end];
            let keyish = ["src.", "job.", "banner.", "update."].iter().any(|p| lit.starts_with(p) && lit.len() > p.len())
                && lit.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_');
            if keyish {
                for lang in LANGS {
                    assert!(ui[lang].contains(&lit.to_string()), "{lang}: source.js uses unknown key {lit}");
                }
                used.insert(lit);
            }
        }
        assert!(used.len() > 40, "only {} keys found in source.js", used.len());
        for (i, _) in src.match_indices("t(`").chain(src.match_indices("setI18n(")) {
            let call = &src[i..src[i..].find(')').map_or(src.len(), |e| i + e)];
            assert!(!call.contains('`'), "source.js builds a key from a template: {call}");
        }
    }

    /// The Mods card (ui/mods.js) and its start-card switch: every key the script and the page
    /// name exists in all six languages, and no key is built from a template string.
    #[test]
    fn ui_mods_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for file in ["mods.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                // a script's own name (index.html loads mods.js) is no key
                let keyish = ["mods.", "job.mod_", "play.no_mods"].iter().any(|p| lit.starts_with(p))
                    && lit != "mods.js"
                    && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                if keyish {
                    for lang in LANGS {
                        assert!(ui[lang].contains(&lit.to_string()), "{lang}: {file} uses unknown key {lit}");
                    }
                    used.insert(lit.to_string());
                }
            }
            if file == "mods.js" {
                for (i, _) in src.match_indices("t(`").chain(src.match_indices("setI18n(")) {
                    let call = &src[i..src[i..].find(')').map_or(src.len(), |e| i + e)];
                    assert!(!call.contains('`'), "mods.js builds a key from a template: {call}");
                }
            }
        }
        assert!(used.len() > 30, "only {} keys found", used.len());
        for key in ["mods.warning", "play.no_mods", "mods.badge_experimental", "mods.badge_nvidia", "mods.status_manual"] {
            assert!(used.contains(key), "{key} not used");
        }
        // the description keys come from the catalog (mods::CATALOG)
        for m in crate::mods::CATALOG {
            for lang in LANGS {
                assert!(ui[lang].contains(&m.desc_key.to_string()), "{lang}: {}", m.desc_key);
            }
        }
        // mods.js is loaded after source.js (its job panel) and before app.js
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("source.js") < at("mods.js") && at("mods.js") < at("app.js"));
    }

    /// The installations list, its dialogs and the Start page's selector (ui/installs.js,
    /// index.html): every `inst.` key they use exists in all six languages, no key is built
    /// from a template, and installs.js loads after source.js and before app.js.
    #[test]
    fn ui_installs_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for file in ["installs.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                if lit.starts_with("inst.") && lit.len() > 5 && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_') {
                    used.insert(lit.to_string());
                }
            }
            if file == "installs.js" {
                for (i, _) in src.match_indices("t(`").chain(src.match_indices("setI18n(")) {
                    let call = &src[i..src[i..].find(')').map_or(src.len(), |e| i + e)];
                    assert!(!call.contains('`'), "installs.js builds a key from a template: {call}");
                }
            }
        }
        assert!(used.len() > 40, "only {} keys found", used.len());
        for key in &used {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: unknown key {key}");
            }
        }
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("source.js") < at("installs.js") && at("installs.js") < at("app.js"));
    }

    /// The backup card and its import dialog (ui/backup.js, index.html): every `backup.` key
    /// they use exists in all six languages, also the ones built from a save's status.
    #[test]
    fn ui_backup_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for file in ["backup.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                let keyish = lit.starts_with("backup.")
                    && lit != "backup.js"
                    && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                if keyish {
                    used.insert(lit.to_string());
                }
            }
        }
        // `backup.unit_${status}`: backup.rs UnitStatus
        for s in ["added", "replaced", "same"] {
            used.insert(format!("backup.unit_{s}"));
        }
        assert!(used.len() > 30, "only {} keys found", used.len());
        for key in &used {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: unknown key {key}");
            }
        }
        // backup.js is loaded before app.js, which calls its init
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("backup.js") < at("app.js"));
    }

    /// The backup status (ui/backup.js `bkAge`, `bkStale`, `bkStatus`, `bkNewest`): the age in
    /// minutes, hours and days; green until a week, then amber; without a backup the text says
    /// whether Google Drive is not connected yet; a Drive backup newer than the remembered one
    /// wins. Runs under node; skipped where node is not installed.
    #[test]
    fn backup_status_by_age() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { bkAge, bkStale, bkStatus, bkNewest, BK_STALE_SEC } = require(process.argv[1]);
const out = [];
out.push([5, 59, 60, 3599, 3600, 7200, 86399, 86400, 9 * 86400, -3].map((s) => bkAge(s).join("")).join(","));
const now = 1000000000;
const at = (ago, kind = "file") => ({ at: now - ago, kind });
out.push([bkStale(null, now), bkStale(at(BK_STALE_SEC), now), bkStale(at(BK_STALE_SEC + 1), now)].join(","));
const s = (n, d) => { const r = bkStatus(n, now, d); return `${r.level}:${r.key}:${r.age ? r.age.join("") : "-"}:${r.kind || "-"}`; };
out.push(s(at(7200, "drive"), null));
out.push(s(at(8 * 86400, "folder"), { available: true, connected: false }));
out.push(s(null, { available: true, connected: false }));
out.push(s(null, { available: true, connected: true }));
out.push(s(null, { available: false, connected: false }));
const iso = (t) => new Date(t * 1000).toISOString();
const n1 = bkNewest({ at: now - 100, kind: "folder" }, [{ name: "x.zip", createdTime: iso(now - 50) }, { name: "y.zip", createdTime: iso(now - 500) }]);
const n2 = bkNewest({ at: now - 10, kind: "file" }, [{ name: "x.zip", createdTime: iso(now - 50) }]);
const n3 = bkNewest(null, [{ name: "bad.zip" }]);
const n4 = bkNewest({ at: 0, kind: "file" }, []);
out.push(`${n1.kind}${now - n1.at},${n2.kind}${now - n2.at},${n3},${n4}`);
console.log(out.join("\n"));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("backup.js")).output() else {
            eprintln!("node not found: backup_status test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        let got = String::from_utf8_lossy(&res.stdout).replace("\r\n", "\n");
        assert_eq!(
            got.trim(),
            "0now,0now,1minute,59minute,1hour,2hour,23hour,1day,9day,0now\n\
             true,false,true\n\
             ok:backup.chip_ok:2hour:drive\n\
             warn:backup.chip_old:8day:folder\n\
             warn:backup.chip_no_drive:-:-\n\
             warn:backup.chip_none:-:-\n\
             warn:backup.chip_none:-:-\n\
             drive50,file10,null,null"
        );
    }

    /// "☕ Unterstützen" in the sidebar and the line on the Backup page: their texts exist in all
    /// six languages and both open the fixed page through `open_support_link` (no URL in the UI).
    #[test]
    fn ui_support_link() {
        let ui = ui_keys();
        for key in ["support.button", "support.title", "support.line", "support.coffee"] {
            for lang in LANGS {
                assert!(ui[lang].contains(&key.to_string()), "{lang}: {key}");
            }
        }
        let html = ui_file("index.html");
        let side = &html[html.find("<aside class=\"sidebar\">").unwrap()..html.find("</aside>").unwrap()];
        assert!(side.contains("id=\"side-support\"") && side.contains("data-i18n=\"support.button\""));
        let page = &html[html.find("<div id=\"page-backup\"").unwrap()..html.find("<div id=\"page-system\"").unwrap()];
        assert!(page.contains("id=\"bk-support\"") && page.contains("data-i18n=\"support.line\""));
        let js = ui_file("backup.js");
        assert!(js.contains("invoke(\"open_support_link\")"));
        for f in ["index.html", "backup.js", "app.js", "nav.js"] {
            assert!(!ui_file(f).contains("buymeacoffee"), "{f}: the URL stays in the backend");
        }
    }

    /// The sidebar menu (ui/nav.js): one page container per menu id, every menu button opens a
    /// page that exists, the pages hold the cards they are meant to, and the menu's and pages'
    /// texts exist in all six languages.
    #[test]
    fn ui_menu_pages_exist() {
        const PAGES: [&str; 8] = ["start", "source", "mods", "settings", "controls", "backup", "system", "logs"];
        let html = ui_file("index.html");
        let nav = ui_file("nav.js");
        let ui = ui_keys();
        // the containers, in menu order
        let page_at = |id: &str| {
            let tag = format!(
                "data-page=\"{id}\">
      <header class=\"page-head\">"
            );
            assert_eq!(html.matches(&tag).count(), 1, "page container {id}");
            html.find(&format!("<div id=\"page-{id}\" class=\"page")).unwrap_or_else(|| panic!("page-{id}"))
        };
        let starts: Vec<usize> = PAGES.iter().map(|id| page_at(id)).collect();
        assert!(starts.windows(2).all(|w| w[0] < w[1]), "pages out of order");
        for id in PAGES {
            assert!(html.contains(&format!("<h1 id=\"page-{id}-title\" tabindex=\"-1\" data-i18n=\"page.{id}.title\">")), "title of {id}");
            assert!(html.contains(&format!("data-i18n=\"page.{id}.sub\"")), "subtitle of {id}");
        }
        // every menu button targets an existing page, and every page has one button
        let menu = &html[html.find("<nav id=\"side-nav\"").expect("menu")..html.find("</nav>").unwrap()];
        let targets: Vec<&str> = menu
            .match_indices("class=\"nav-item\" data-page=\"")
            .map(|(i, m)| {
                let rest = &menu[i + m.len()..];
                &rest[..rest.find('"').unwrap()]
            })
            .collect();
        assert_eq!(targets, PAGES, "menu buttons");
        for id in PAGES {
            assert!(menu.contains(&format!("data-i18n=\"nav.{id}\"")), "label of {id}");
            assert!(nav.contains(&format!("\"{id}\"")), "nav.js knows {id}");
        }
        // the cards are on their pages; the banner stays above all pages
        let page_of = |card: &str| {
            let at = html.find(card).unwrap_or_else(|| panic!("{card}"));
            PAGES.iter().zip(&starts).filter(|(_, s)| **s < at).map(|(id, _)| *id).next_back()
        };
        assert_eq!(page_of("<section id=\"banner\""), None);
        for (card, page) in [
            ("<section id=\"game-card\"", "start"),
            ("<section id=\"crash-panel\"", "start"),
            ("<section class=\"card hero\">", "start"),
            ("<button id=\"crash-link\"", "start"),
            ("<section id=\"source-card\"", "source"),
            ("<section id=\"mods-card\"", "mods"),
            ("<section id=\"controls-card\"", "controls"),
            ("<p id=\"controls-none\"", "controls"),
            ("<button id=\"rec-btn\"", "settings"),
            ("<div id=\"display-grid\"", "settings"),
            ("<input id=\"search\"", "settings"),
            ("<section id=\"syscheck\"", "system"),
            ("<div id=\"backup\"", "backup"),
            ("<section id=\"gdrive\"", "backup"),
            ("<section id=\"cache-bk\"", "backup"),
            ("<button id=\"bk-chip\"", "start"),
        ] {
            assert_eq!(page_of(card), Some(page), "{card}");
        }
        assert!(html.find("</main>").unwrap() < html.find("<div id=\"savebar\"").unwrap(), "save bar outside the pages");
        // a skip link before the menu leads to the content
        assert!(html.find("id=\"skip-link\"").unwrap() < html.find("<aside class=\"sidebar\">").unwrap(), "skip link first");
        // the header bar is gone: the language picker is in the sidebar
        assert!(!html.contains("class=\"top\""));
        let side = &html[html.find("<aside class=\"sidebar\">").unwrap()..html.find("</aside>").unwrap()];
        for id in ["lang-picker", "build", "launcher-version"] {
            assert!(side.contains(&format!("id=\"{id}\"")), "{id} in the sidebar");
        }
        // the texts, in every language
        let mut keys: Vec<String> = ["nav.label", "nav.needs_install", "nav.badge_update", "nav.skip"].map(String::from).to_vec();
        for id in PAGES {
            keys.extend([format!("nav.{id}"), format!("page.{id}.title"), format!("page.{id}.sub")]);
        }
        for key in &keys {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: {key}");
            }
        }
        // nav.js is loaded before app.js, whose init() starts the menu
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("source.js") < at("nav.js") && at("nav.js") < at("app.js"));
    }

    // ---- ui/larp-settings-i18n.js (generated by tools/import-larp-locales.py) ----

    const LARP_TEXTS_FILE: &str = "larp-settings-i18n.js";

    fn ui_file(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name);
        // CRLF from a Windows checkout (core.autocrlf) must not change what the tests see.
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
    }

    /// The JSON value assigned to `window.<name>` in the generated file.
    /// The language of larp's own texts for a UI language: larp has no regional locale, so Swiss
    /// German reads the German ones (as `larpLang` in app.js does).
    fn larp_lang(lang: &str) -> &str {
        if lang == "de-CH" {
            "de"
        } else {
            lang
        }
    }

    #[test]
    fn swiss_german_reads_larps_german_texts() {
        assert_eq!(larp_lang("de-CH"), "de");
        assert_eq!(larp_lang("pt-BR"), "pt-BR");
        assert!(larp_value("LARP_SETTING_TEXT").get("de-CH").is_none(), "larp has de-CH now: drop larp_lang");
        assert!(ui_file("app.js").contains("const larpLang = "));
    }

    fn larp_value(name: &str) -> serde_json::Value {
        let text = ui_file(LARP_TEXTS_FILE);
        let start = format!("window.{name} = ");
        let at = text.find(&start).unwrap_or_else(|| panic!("{name} missing")) + start.len();
        serde_json::Deserializer::from_str(&text[at..]).into_iter::<serde_json::Value>().next().unwrap().unwrap()
    }

    /// Every key of larp v1.2.3's default settings.ini that larp translates (by its current or
    /// its renamed key) has a label and a line in all six languages; at most 5 keys lack a
    /// translation altogether.
    #[test]
    fn larp_setting_texts_cover_fixture() {
        let ini = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");
        let parsed = crate::ini::parse(ini);
        let keys: Vec<&str> = parsed.iter().map(|s| s.key.as_str()).collect();
        assert!(keys.len() > 100, "only {} keys parsed", keys.len());
        let texts = larp_value("LARP_SETTING_TEXT");
        let renamed = larp_value("LARP_RENAMED_KEYS");
        let current = |k: &str| renamed.get(k).and_then(|v| v.as_str()).unwrap_or(k).to_string();
        let mut missing = Vec::new();
        for key in &keys {
            let k = current(key);
            if texts["en"].get(&k).is_none() {
                missing.push(key.to_string());
                continue;
            }
            for lang in LANGS {
                let e = &texts[larp_lang(lang)][&k];
                for part in ["label", "about"] {
                    let t = e[part].as_str().unwrap_or("");
                    assert!(!t.trim().is_empty(), "{lang}: {key} has no {part}");
                }
            }
        }
        assert!(missing.len() <= 5, "keys without larp translation: {missing:?}");
        // German is German
        assert_ne!(texts["de"]["reflex"]["about"], texts["en"]["reflex"]["about"]);
    }

    /// Every key of the default settings.ini has a label and a line in every UI language, from
    /// larp's table (by its current or renamed key) or from the launcher's supplement
    /// (ui/setting-texts-extra.js); larp's own text is never the one missing.
    #[test]
    fn every_setting_has_text_in_every_language() {
        let ini = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");
        let parsed = crate::ini::parse(ini);
        let texts = larp_value("LARP_SETTING_TEXT");
        let renamed = larp_value("LARP_RENAMED_KEYS");
        let extra_src = ui_file("setting-texts-extra.js");
        let start = "window.LARP_EXTRA_TEXT = ";
        let at = extra_src.find(start).expect("LARP_EXTRA_TEXT") + start.len();
        let extra: serde_json::Value = serde_json::Deserializer::from_str(&extra_src[at..]).into_iter().next().unwrap().unwrap();
        let text = |v: &serde_json::Value, part: &str| v[part].as_str().unwrap_or("").trim().to_string();
        let mut seen = std::collections::BTreeSet::new();
        for s in &parsed {
            if !seen.insert(s.key.clone()) {
                continue;
            }
            let k = renamed.get(&s.key).and_then(|v| v.as_str()).unwrap_or(&s.key).to_string();
            for lang in LANGS {
                for part in ["label", "about"] {
                    let larp = text(&texts[larp_lang(lang)][&k], part);
                    let own = text(&extra[lang][&s.key], part);
                    assert!(!larp.is_empty() || !own.is_empty(), "{lang}: {} has no {part}", s.key);
                }
            }
        }
        // the supplement fills gaps only: no key of it is one larp already has
        for key in extra["en"].as_object().unwrap().keys() {
            let k = renamed.get(key).and_then(|v| v.as_str()).unwrap_or(key);
            assert!(texts["en"].get(k).is_none(), "{key} is in larp's table, drop it from the supplement");
        }
        // German supplement is German
        assert_ne!(extra["de"]["pipeline_cache_dir"]["about"], extra["en"]["pipeline_cache_dir"]["about"]);
    }

    #[test]
    fn larp_setting_texts_header_names_commit() {
        let text = ui_file(LARP_TEXTS_FILE);
        let head: String = text.lines().take(12).collect::<Vec<_>>().join("\n");
        assert!(head.contains("GENERATED by tools/import-larp-locales.py"), "{head}");
        let at = head.find("// larp commit: ").expect("commit line") + "// larp commit: ".len();
        let commit: String = head[at..].chars().take_while(|c| !c.is_whitespace()).collect();
        assert!(commit.len() >= 7 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "commit {commit:?}");
        // no date: a rerun against the same larp gives the same file
        assert!(!head.contains("imported"), "{head}");
        // what larp does with its own options at default: present, game fields as null
        let d = larp_value("LARP_SETTING_DEFAULTS");
        assert_eq!(d["reflex"], "on");
        assert_eq!(d["upscaler_mode"], "performance");
        assert!(d["resolution"].is_null() && d["water_lighting_quality"].is_null());
    }

    /// The upscaler mode's render-size hint texts exist in every language and keep their
    /// placeholders.
    #[test]
    fn render_size_keys_exist() {
        let ui = ui_keys();
        for key in ["render.hint", "render.hint_off", "render.monitor", "render.no_fill", "render.no_fill_near"] {
            for lang in LANGS {
                assert!(ui[lang].iter().any(|k| k == key), "{lang}: {key}");
            }
        }
        let text = ui_file("i18n.js");
        let lines = |key: &str| -> Vec<&str> { text.lines().filter(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).collect() };
        assert_eq!(lines("render.hint").len(), LANGS.len());
        assert!(lines("render.hint").iter().all(|l| l.contains("{size}") && l.contains("{out}")));
        assert!(lines("render.hint_off").iter().all(|l| l.contains("{size}")));
    }

    /// `renderSize` of ui/rendersize.js (each side to the nearest multiple of 16) gives larp's
    /// sizes. Runs the file under node; skipped where node is not installed.
    #[test]
    fn render_size_matches_larp() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { UPSCALER_SCALE: S, OWN_UPSCALER_SCALE, renderSize, parseResolution } = require(process.argv[1]);
const out = [];
const sz = (w, h, m) => renderSize(w, h, S[m]).join("x");
out.push(sz(5120, 1440, "quality"), sz(5120, 1440, "balanced"), sz(5120, 1440, "performance"));
out.push(sz(5120, 1440, "ultra performance"), sz(5120, 1440, "native"), sz(3840, 2160, "quality"));
out.push(renderSize(5120, 1440, OWN_UPSCALER_SCALE).join("x"));
out.push(String(parseResolution("default")), String(parseResolution("5120x1440")), String(parseResolution("")));
console.log(out.join(" "));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("rendersize.js")).output() else {
            eprintln!("node not found: render_size test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(
            String::from_utf8_lossy(&res.stdout).trim(),
            "3408x960 2976x832 2560x720 1712x480 5120x1440 2560x1440 3408x960 null 5120,1440 null"
        );
    }

    /// `screenFit` of ui/rendersize.js: which screens get a note about black bars. Runs under node.
    #[test]
    fn screen_fit_notes_the_screens_without_a_size() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { screenFit } = require(process.argv[1]);
const c = ["default", "5120x1440", "3440x1440", "3840x2160", "2560x1440", "1920x1080"];
const f = (w, h, picked = "default", choices = c) => {
  const r = screenFit(w, h, choices, picked);
  return r ? String(r.near) : "fits";
};
console.log([f(2560, 1440), f(1366, 768), f(3440, 1440), f(2560, 1080), f(3840, 1600), f(3840, 1600, "3440x1440"),
  f(3840, 1080), f(1920, 1200), f(1280, 1024), f(1280, 1024, "default", ["default"])].join(" "));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("rendersize.js")).output() else {
            eprintln!("node not found: screen_fit test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(String::from_utf8_lossy(&res.stdout).trim(), "fits fits fits 3440x1440 3440x1440 fits 5120x1440 null null fits");
    }

    /// `aspectLabel` of ui/rendersize.js names the ratio of a resolution. Runs under node.
    #[test]
    fn aspect_label_names_ratios() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { aspectLabel } = require(process.argv[1]);
const sizes = [[1920,1080],[1280,720],[3840,2160],[2560,1080],[3440,1440],[3840,1600],[5120,1440],[3840,1080],[1920,1200],[1280,1024],[1024,768],[1366,768],[1360,768],[1500,1000],[2560,1081],[1000,425],[2350,999],[0,5]];
console.log(sizes.map(([w,h]) => aspectLabel(w,h)).join(" "));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("rendersize.js")).output() else {
            eprintln!("node not found: aspect_label test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(
            String::from_utf8_lossy(&res.stdout).trim(),
            "16:9 16:9 16:9 21:9 21:9 21:9 32:9 32:9 16:10 5:4 4:3 16:9 16:9 3:2 2.37:1 40:17 2.35:1"
        );
    }

    /// A long game value in the "Spiel" pill ("Game: 3840x2160 …") wraps inside the pill instead
    /// of being cut off with an ellipsis, and its tooltip says it whole.
    #[test]
    fn long_game_values_are_never_cut_off() {
        let css = ui_file("style.css");
        let rule = |sel: &str| -> String {
            let at = css.find(&format!("\n{sel} {{")).unwrap_or_else(|| panic!("{sel}"));
            css[at..at + css[at..].find('}').unwrap()].to_string()
        };
        let text = rule(".game-pill-text");
        assert!(!text.contains("ellipsis") && !text.contains("overflow: hidden") && text.contains("white-space: normal"), "{text}");
        let pill = rule(".game-pill");
        assert!(pill.contains("min-height: 22px") && !pill.contains("text-overflow"), "{pill}");
        let app = ui_file("app.js");
        let f = &app[app.find("function renderGameBadge(").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        assert!(f.contains("b.title = "), "the pill's tooltip names the whole value");
    }

    /// English choice words start with a capital, like most of the launcher's own choices
    /// ("Default", "Borderless", "Off", "Automatic"); larp's lower-case menu words get one in
    /// choiceText (the generated file stays as larp has it).
    #[test]
    fn english_choice_words_start_with_a_capital() {
        let text = ui_file("i18n.js");
        let en = &text[text.find("\n  en: {").unwrap()..text.find("\n  es: {").unwrap()];
        let value = |key: &str| -> String {
            let line = en.lines().find(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).unwrap_or_else(|| panic!("{key}"));
            line.split_once(": \"").unwrap().1.to_string()
        };
        let keys = [
            "val.default",
            "val.off",
            "val.on",
            "val.auto",
            "val.borderless",
            "val.windowed",
            "val.centered",
            "val.screen_edges",
            "val.pad",
            "val.mnk",
            "val.keys",
            "ctl.center.on",
            "ctl.center.auto",
            "ctl.center.off",
            "input.auto",
            "src.line_auto",
            "backup.gdrive_keep_all",
        ];
        for key in keys {
            assert!(value(key).starts_with(|c: char| c.is_ascii_uppercase()), "{key}: {}", value(key));
        }
        let app = ui_file("app.js");
        let f = &app[app.find("function choiceText(").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        assert!(f.contains("currentLang === \"en\"") && f.contains("toUpperCase()"), "{f}");
    }

    /// The texts of the title's own values (the "Spiel" pill) exist in every language: the note
    /// follows the pill ("Spiel = Wert des Spiels, …"), the "Standard (Wert des Spiels)" note
    /// names the pill's word, the out-of-list texts take the value, and the old ◆ mark is gone.
    #[test]
    fn title_value_keys_exist() {
        let ui = ui_keys();
        let keys = [
            "field.title_value_help",
            "field.game_value_note",
            "field.game_mark",
            "field.game_mark_is",
            "val.game_unlisted",
            "val.game_above",
        ];
        for key in keys {
            for lang in LANGS {
                assert!(ui[lang].iter().any(|k| k == key), "{lang}: {key}");
            }
        }
        let text = ui_file("i18n.js");
        let lines = |key: &str| -> Vec<&str> { text.lines().filter(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).collect() };
        let value = |line: &str| -> String {
            let v = line.split_once(": \"").expect("a string value").1.trim_end();
            v.trim_end_matches(',').trim_end_matches('"').to_string()
        };
        for key in keys.iter().chain(&["field.game_default_note"]) {
            assert_eq!(lines(key).len(), LANGS.len(), "{key}");
        }
        assert!(lines("field.game_value_note").iter().all(|l| value(l).starts_with("= ")));
        for (mark, note) in lines("field.game_mark").iter().zip(lines("field.game_default_note")) {
            assert!(value(note).contains(&value(mark)), "{note}");
        }
        for key in ["field.game_mark_is", "val.game_unlisted", "val.game_above"] {
            assert!(lines(key).iter().all(|l| l.contains("{value}")), "{key}");
        }
        assert!(lines("val.game_above").iter().all(|l| l.contains("{max}")));
        for file in ["i18n.js", "app.js", "titlevalue.js", "index.html", "style.css"] {
            assert!(!ui_file(file).contains('◆'), "{file}");
        }
        assert!(!ui_file("app.js").contains("GAME_MARK"));
        let html = ui_file("index.html");
        let tv = html.find("<script src=\"titlevalue.js\"></script>").expect("titlevalue.js loaded");
        assert!(tv < html.find("<script src=\"app.js\"></script>").unwrap());
    }

    /// ui/titlevalue.js: which choice a game field at default shows (the title's own value, marked
    /// by the "Spiel" pill), what the selection writes, when the value goes into the default
    /// choice's text instead and when that text can say "above ultra". Runs the file under node; skipped where node is not installed.
    #[test]
    fn title_value_logic() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const T = require(process.argv[1]);
const q = ["default", "low", "medium", "high", "ultra"];
const out = [];
const tc = T.titleChoice(q, "high");
out.push(tc, T.titleChoice(q, "HIGH"), T.titleChoice(q, "16"), T.titleChoice(q, null), T.titleChoice(q, "default"));
// no "default" choice: nothing stands for it
out.push(T.titleChoice(["low", "high"], "high"));
out.push(T.offeredChoices(q, tc).join("/"), T.offeredChoices(q, null).join("/"));
// at default the game's value is selected and gets the pill; picking it again keeps default
out.push(T.selectValue("default", tc), T.showsGameValue("default", q, "high"), T.pendingValue("high", tc));
// another choice is written as it is, and is not the game's value
out.push(T.pendingValue("ultra", tc), T.showsGameValue("ultra", q, "high"), T.selectValue("ultra", tc));
// without a title value everything is as before
out.push(T.selectValue("default", null), T.pendingValue("default", null), T.showsGameValue("default", q, null));
// the pill also marks a value that is no choice, and a free-text field's value; not "default"
out.push(T.showsGameValue("default", q, "4"), T.showsGameValue("default", [], "16"), T.showsGameValue("default", q, "Default"));
// a value that is no choice goes into the default text; a choice does not
out.push(T.titleInDefault(["default", "0", "1", "2"], "1"), T.titleInDefault(q, "16"), T.titleInDefault([], " 0.5 "), T.titleInDefault(q, null));
out.push(T.titleChoice(["default", "off", "quality", "ultra performance"], "ultra performance"));
// a whole number past larp's quality scale is "above ultra"; anything else is just not listed
out.push(T.aboveChoice(q, "4"), T.aboveChoice(q, "3"), T.aboveChoice(["default", "LOW", "Medium", "high", "Ultra"], "7"));
out.push(T.aboveChoice(["default", "off", "on"], "4"), T.aboveChoice(q, "4.5"), T.aboveChoice(q, null), T.aboveChoice(["low", "high"], "9"));
console.log(out.map(String).join("|"));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("titlevalue.js")).output() else {
            eprintln!("node not found: title_value test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(
            String::from_utf8_lossy(&res.stdout).trim(),
            concat!(
                "high|high|null|null|null|null|low/medium/high/ultra|default/low/medium/high/ultra|high|true|default|ultra|false|ultra|",
                "default|default|false|true|true|false|null|16|0.5|null|ultra performance|ultra|null|Ultra|null|null|null|null"
            )
        );
    }

    /// The reset, "all to default", "Standard (…)" and log-note keys exist in every language,
    /// and every default text of larp's own options that is a word has a translation in app.js.
    #[test]
    fn reset_and_default_keys_exist() {
        let ui = ui_keys();
        for key in [
            "field.reset",
            "field.game_default_help",
            "val.default_is",
            "val.default_game",
            "settings.reset_all",
            "settings.reset_all_title",
            "settings.reset_all_one",
            "settings.reset_all_many",
            "settings.reset_all_ok",
            "settings.reset_all_none",
            "def.dlss_or_fsr",
            "def.display_peak",
            "field.reset_named",
            "settings.reset_all_named",
            "field.game_default_note",
            "job.raw_note",
        ] {
            for lang in LANGS {
                assert!(ui[lang].iter().any(|k| k == key), "{lang}: {key}");
            }
        }
        let app = ui_file("app.js");
        let choices = larp_value("LARP_CHOICE_TEXT");
        let d = larp_value("LARP_SETTING_DEFAULTS");
        for (key, v) in d.as_object().unwrap() {
            let Some(v) = v.as_str() else { continue };
            // numbers and units ("0.0 EV", "100%") only get the decimal separator
            if !v.bytes().any(|b| b.is_ascii_lowercase()) {
                continue;
            }
            let quoted = format!("\"{v}\": \"");
            let bare = format!("  {v}: \"");
            let larp = LANGS.iter().all(|l| choices[larp_lang(l)].get(v).and_then(|t| t.as_str()).is_some_and(|t| !t.is_empty()));
            assert!(
                app.contains(&quoted) || app.contains(&bare) || larp,
                "default of {key} ({v}) has no text in app.js or larp's choice texts"
            );
        }
    }

    /// Every choice word of the v1.2.3 settings.ini that larp translates (`menu.choice.*`) has a
    /// text in all six languages, and the common quality words are among them, in German too.
    #[test]
    fn larp_choice_texts_cover_fixture_choices() {
        let ini = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");
        let parsed = crate::ini::parse(ini);
        let choices = larp_value("LARP_CHOICE_TEXT");
        let words: BTreeSet<&str> = parsed.iter().flat_map(|s| s.choices.iter().map(String::as_str)).filter(|w| *w != "default").collect();
        let mut translated = 0;
        for w in &words {
            if choices["en"].get(*w).is_none() {
                continue; // a number, a size, a name: shown as it is
            }
            translated += 1;
            for lang in LANGS {
                let t = choices[larp_lang(lang)].get(*w).and_then(|v| v.as_str()).unwrap_or("");
                assert!(!t.trim().is_empty(), "{lang}: no text for choice {w:?}");
            }
        }
        for w in ["low", "medium", "high", "ultra", "performance", "ultra performance", "boost", "full"] {
            assert!(words.contains(w), "fixture lacks {w}");
            assert!(choices["de"].get(w).is_some(), "de: {w}");
        }
        assert!(translated >= 15, "only {translated} choice words translated");
        assert_ne!(choices["de"]["low"], choices["en"]["low"]);
    }

    /// The game-default sentence is said once (a note per section and the default choice's
    /// tooltip), not appended to every field's help line, so it is neither cut off nor searched.
    #[test]
    fn game_default_sentence_not_in_help_lines() {
        let app = ui_file("app.js");
        let start = app.find("function fieldText(id)").expect("fieldText");
        let body = &app[start..start + app[start..].find("\n}\n").unwrap()];
        assert!(!body.contains("game_default"), "fieldText appends the game sentence:\n{body}");
        assert!(app.contains("\"field.game_default_note\""), "section note");
        assert!(ui_file("index.html").contains("data-i18n=\"field.game_default_note\""), "display card note");
    }

    /// The start options sit under the Play button as switches, and the ones that are on show
    /// on the button: every key exists in all six languages, and app.js keeps them in sync.
    #[test]
    fn play_start_options_keys_exist() {
        let ui = ui_keys();
        let html = ui_file("index.html");
        for key in ["play.opts_label", "play.sub_no_mods", "play.sub_intro", "play.no_mods", "opt.intro"] {
            for lang in LANGS {
                assert!(ui[lang].contains(&key.to_string()), "{lang}: {key}");
            }
            assert!(html.contains(&format!("data-i18n=\"{key}\"")), "index.html: {key}");
        }
        let play = html.find("<button id=\"play\"").expect("play button");
        let opts = html.find("class=\"start-opts\"").expect("start options");
        assert!(play < opts && opts < html.find("id=\"run-status\"").unwrap(), "options right under Play");
        for id in ["intro", "no-mods"] {
            assert!(html.contains(&format!("<input id=\"{id}\" type=\"checkbox\" role=\"switch\">")), "{id} switch");
        }
        let app = ui_file("app.js");
        assert!(app.contains("setI18n($(\"play-label\")"), "the label span keeps the subtitle");
        assert!(app.matches("renderPlaySub()").count() >= 3, "subtitle follows the switches");
    }

    /// index.html loads larp's texts before app.js, which reads them.
    #[test]
    fn index_loads_larp_texts_before_app() {
        let html = ui_file("index.html");
        let larp = html.find(&format!("<script src=\"{LARP_TEXTS_FILE}\"></script>")).expect("larp texts loaded");
        let app = html.find("<script src=\"app.js\"></script>").expect("app.js loaded");
        assert!(larp < app);
    }

    /// The custom dropdown (cselect.js) loads after i18n.js and before app.js, which enhances
    /// the settings selects with it; the recommended mark is an orange sparkle there, so no
    /// option text carries the "✦" text mark any more.
    #[test]
    fn custom_select_loaded_and_no_text_sparkle() {
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} loaded"));
        assert!(at("i18n.js") < at("cselect.js") && at("cselect.js") < at("app.js"), "cselect.js between i18n.js and app.js");
        assert!(ui_file("app.js").matches("cselect(sel)").count() >= 2, "settings selects enhanced");
        assert!(ui_file("recommend.js").contains("o.dataset.rec = \"1\""), "recommended choice marked by data-rec");
        for file in ["recommend.js", "app.js", "index.html", "cselect.js", "controls.js"] {
            assert!(!ui_file(file).contains('✦'), "{file}: no ✦ text mark in option texts");
        }
        let ui = ui_keys();
        for lang in LANGS {
            for key in ["cselect.search", "cselect.no_match"] {
                assert!(ui[lang].contains(&key.to_string()), "{lang}: {key}");
            }
        }
    }

    /// All UI scripts share one global scope (plain <script> tags): a top-level name declared
    /// in two files makes the second file fail to load as a whole.
    #[test]
    fn ui_scripts_declare_each_global_once() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut seen: std::collections::BTreeMap<String, String> = Default::default();
        let mut files: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|f| f.ends_with(".js"))
            .collect();
        files.sort();
        for file in files {
            let src = std::fs::read_to_string(root.join(&file)).unwrap();
            for line in src.lines() {
                let l = line.strip_prefix("async ").unwrap_or(line);
                let Some(rest) = ["const ", "let ", "var ", "function ", "class "].iter().find_map(|k| l.strip_prefix(k)) else { continue };
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
                if name.is_empty() {
                    continue;
                }
                if let Some(first) = seen.insert(name.clone(), file.clone()) {
                    panic!("global `{name}` declared in {first} and {file}");
                }
            }
        }
    }
}
