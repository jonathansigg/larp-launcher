# Den larp Launcher installieren

[English](README.md) · **Deutsch** · [Español](es.md) · [Français](fr.md) · [Português (Brasil)](pt-BR.md)

Vom Download bis zum ersten Start, für Windows und Linux. Die Namen der Knöpfe stehen hier so, wie die App sie auf Deutsch zeigt; das Sprachmenü ist unten links.

[Windows 10 und 11](#windows) · [Linux](#linux) · [larp einrichten](#setup)

## Was du brauchst

- Deine eigene, legale Kopie des Spiels als Ordner, in dem `game_scarlett_master.exe` liegt. Weder larp noch der Launcher enthalten oder laden Spieldateien.
- Eine Grafikkarte mit mindestens 6 GB Speicher und aktuellem Treiber. Was zu deiner Karte passt, steht in larps [Einrichtungsanleitung](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/setup-and-quickstart.md) (englisch).
- Platz für larp und seinen Shader-Cache: Rechne mit etwa 10 GB zusätzlich zum Spiel, am besten auf einer SSD.

<a id="windows"></a>

## Windows 10 und 11

1. Lade [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe) herunter. Es ist eine einzelne portable Datei ohne Installer; leg sie in einen eigenen Ordner, zum Beispiel `C:\larp Launcher`.
2. Starte sie. Warnt Windows SmartScreen vor einem unbekannten Herausgeber (die Datei ist noch nicht signiert), klicke auf **Weitere Informationen** und dann auf **Trotzdem ausführen**.
3. Weiter geht es mit [larp einrichten](#setup).

Willst du den Download vorher prüfen, führe das in PowerShell im Download-Ordner aus und vergleiche das Ergebnis mit der `.sha256`-Datei auf der [Release-Seite](https://github.com/jonathansigg/larp-launcher/releases/latest):

```powershell
Get-FileHash .\larp-launcher.exe -Algorithm SHA256
```

Bleibt das Fenster leer, installiere Microsofts [WebView2-Laufzeit](https://developer.microsoft.com/microsoft-edge/webview2/). Aktuelle Windows-Versionen haben sie schon.

## Linux

larp ist auch dort ein Windows-Programm und läuft über Proton. Darum kümmert sich der Launcher, aber ein paar Pakete müssen vorher installiert sein. Du brauchst ein 64-Bit-Desktopsystem, zum Beispiel Ubuntu 24.04, Debian 12, Fedora 43 oder ein aktuelles Arch, oder neuer.

### 1. Pakete installieren

**Arch, CachyOS, EndeavourOS, Manjaro** (`umu-launcher` liegt im Repository `multilib`, das eingeschaltet sein muss):

```bash
sudo pacman -S --needed webkit2gtk-4.1 umu-launcher winetricks cabextract libsecret
```

**Fedora:** Lade das `.rpm` von umu-launcher für deine Fedora-Version von dessen [Release-Seite](https://github.com/Open-Wine-Components/umu-launcher/releases/latest), dann im Download-Ordner:

```bash
sudo dnf install webkit2gtk4.1 winetricks cabextract libsecret
sudo dnf install ./umu-launcher-*.rpm
```

**Debian, Ubuntu, Linux Mint:** Lade die beiden `.deb`-Dateien von umu-launcher für deine Version (`umu-launcher_…_all` und `python3-umu-launcher_…_amd64`) von dessen [Release-Seite](https://github.com/Open-Wine-Components/umu-launcher/releases/latest), dann im Download-Ordner:

```bash
sudo apt install libwebkit2gtk-4.1-0 winetricks cabextract libsecret-tools
sudo apt install ./python3-umu-launcher_*.deb ./umu-launcher_*.deb
```

### 2. Proton installieren

Öffne in Steam **Bibliothek → Tools** und installiere **Proton Experimental**. [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom/releases) ab 11-16 geht auch; entpacke es nach `~/.local/share/Steam/compatibilitytools.d`.

### 3. Den Launcher holen

In einem Ordner deiner Wahl auf einem Linux-Dateisystem (nicht NTFS):

```bash
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz.sha256
sha256sum -c larp-launcher-linux-x86_64.tar.gz.sha256
tar -xzf larp-launcher-linux-x86_64.tar.gz
./larp-launcher
```

Die dritte Zeile muss `OK` melden. Weiter geht es mit [larp einrichten](#setup).

<a id="setup"></a>

## larp einrichten

1. Öffne **Engine**, lass **Release** ausgewählt und klicke auf **Installieren**. Der Launcher nimmt die Version für dein System und deine Grafikkarte und prüft den Download.
2. Wähle auf **Start** deinen **Spielordner**, falls der Launcher ihn nicht selbst gefunden hat.
3. Wenn du magst: **Empfohlene Einstellungen** schlägt Werte vor, die zu deinem PC passen. Auf **System** zeigt die Karte **Runtimes**, ob alle Grafik-Dateien vollständig sind.
4. Klicke auf den Pfeil neben **SPIELEN** und wähle **Vorbereiten & spielen**. larp erstellt die Shader, was beim ersten Mal 10 bis 60 Minuten dauern kann, und danach startet das Spiel von selbst. **SPIELEN** allein geht auch.

Unter Linux richtet der erste Start auch Proton ein. Das dauert ein paar Minuten länger, und währenddessen scheint nichts zu passieren.

## Aktualisieren

- **larp und Mods:** **Nach Updates suchen** unten links. Spielstände, Einstellungen und Mods bleiben erhalten, und **Vorherige Version wiederherstellen** auf **Engine** führt zurück.
- **Der Launcher selbst** aktualisiert sich, wenn du zustimmst, unter Windows und Linux. Unter Linux ersetzt du einen Launcher bis 0.6.0 einmal von Hand: Schließe ihn, lade das neue Archiv und ersetze die Datei `larp-launcher`.

## Entfernen

- **Windows:** **System → larp deinstallieren …** zeigt, was gelöscht wird, und bringt deine Spielstände vorher in Sicherheit.
- **Linux:** Einen Deinstaller gibt es noch nicht. Lösche den larp-Ordner (`~/Games/Larp` oder `~/Larp`), `~/.cache/larp` und `~/.config/larp-launcher`. **Deine Spielstände liegen in `~/.local/share/larp/data`**; sichere sie, bevor du das löschst.

## Wenn etwas nicht klappt

- **SPIELEN ist grau:** larp ist noch nicht installiert oder der Spielordner fehlt; die Zeile unter dem Knopf sagt, was von beidem.
- **`larp.exe` fehlt:** Wahrscheinlich hat ein Virenscanner sie entfernt. Klicke auf **Engine** auf **larp reparieren** und nimm den larp-Ordner in die Ausnahmen des Scanners auf.
- **Linux, „umu-run is required“ oder „no Steam Proton installation found“:** Schritt 1 oder 2 oben fehlt noch.
- **Linux, kein HDR:** Das braucht KDE Plasma mit Wayland. Schalte HDR für deinen Hauptbildschirm in den Systemeinstellungen ein und im Launcher unter *Grafik & Anzeige*. Im Log steht dann `swap chain: HDR10`.
- **Linux, das Fenster öffnet sich nicht:** Starte `./larp-launcher` in einem Terminal; dort steht, welche Bibliothek fehlt.
- **Das Spiel stürzt ab:** Die Startseite zeigt den Fehlercode und bekannte Ursachen. Mehr steht in larps [Hilfe zu Abstürzen](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/troubleshooting-and-crashes.md) (englisch).
- Kommst du nicht weiter? [Schreib ein Issue](https://github.com/jonathansigg/larp-launcher/issues).
