# Installer larp Launcher

[English](README.md) · [Deutsch](de.md) · [Español](es.md) · **Français** · [Português (Brasil)](pt-BR.md)

Du téléchargement au premier lancement, sous Windows et sous Linux. Les noms des boutons sont ceux que l’application affiche en français ; le menu des langues est en bas à gauche.

[Windows 10 et 11](#windows) · [Linux](#linux) · [Configurer larp](#setup)

## Ce qu’il vous faut

- Votre propre copie légale du jeu, sous forme de dossier contenant `game_scarlett_master.exe`. Ni larp ni le launcher ne contiennent ou ne téléchargent de fichiers du jeu.
- Une carte graphique avec au moins 6 Go de mémoire et un pilote à jour. Ce qui convient à votre carte se trouve dans le [guide d’installation](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/setup-and-quickstart.md) de larp (en anglais).
- De la place pour larp et son cache de shaders : prévoyez environ 10 Go en plus du jeu, de préférence sur un SSD.

<a id="windows"></a>

## Windows 10 et 11

1. Téléchargez [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe). C’est un seul fichier portable, sans installateur ; placez-le dans un dossier à lui, par exemple `C:\larp Launcher`.
2. Lancez-le. Si Windows SmartScreen signale un éditeur inconnu (le fichier n’est pas encore signé), cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Continuez avec [Configurer larp](#setup).

Pour vérifier d’abord le téléchargement, exécutez ceci dans PowerShell, dans le dossier de téléchargement, et comparez le résultat au fichier `.sha256` de la [page de la version](https://github.com/jonathansigg/larp-launcher/releases/latest) :

```powershell
Get-FileHash .\larp-launcher.exe -Algorithm SHA256
```

Si la fenêtre reste vide, installez le [runtime WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) de Microsoft. Les versions actuelles de Windows l’ont déjà.

## Linux

Là aussi, larp est un programme Windows et fonctionne avec Proton. Le launcher s’en occupe, mais quelques paquets doivent d’abord être installés. Il vous faut un système de bureau 64 bits, par exemple Ubuntu 24.04, Debian 12, Fedora 43 ou une Arch à jour, ou plus récent.

### 1. Installer les paquets

**Arch, CachyOS, EndeavourOS, Manjaro** (`umu-launcher` se trouve dans le dépôt `multilib`, qui doit être activé) :

```bash
sudo pacman -S --needed webkit2gtk-4.1 umu-launcher winetricks cabextract libsecret
```

**Fedora :** téléchargez le `.rpm` d’umu-launcher pour votre version de Fedora sur sa [page des versions](https://github.com/Open-Wine-Components/umu-launcher/releases/latest), puis, dans le dossier de téléchargement :

```bash
sudo dnf install webkit2gtk4.1 winetricks cabextract libsecret
sudo dnf install ./umu-launcher-*.rpm
```

**Debian, Ubuntu, Linux Mint :** téléchargez les deux fichiers `.deb` d’umu-launcher pour votre version (`umu-launcher_…_all` et `python3-umu-launcher_…_amd64`) sur sa [page des versions](https://github.com/Open-Wine-Components/umu-launcher/releases/latest), puis, dans le dossier de téléchargement :

```bash
sudo apt install libwebkit2gtk-4.1-0 winetricks cabextract libsecret-tools
sudo apt install ./python3-umu-launcher_*.deb ./umu-launcher_*.deb
```

### 2. Installer Proton

Dans Steam, ouvrez **Bibliothèque → Outils** et installez **Proton Experimental**. [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom/releases) 11-16 ou plus récent convient aussi ; décompressez-le dans `~/.local/share/Steam/compatibilitytools.d`.

### 3. Récupérer le launcher

Dans un dossier de votre choix, sur un système de fichiers Linux (pas NTFS) :

```bash
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz.sha256
sha256sum -c larp-launcher-linux-x86_64.tar.gz.sha256
tar -xzf larp-launcher-linux-x86_64.tar.gz
./larp-launcher
```

La troisième ligne doit indiquer `OK` (ou `Réussi`). Continuez ensuite avec [Configurer larp](#setup).

<a id="setup"></a>

## Configurer larp

1. Ouvrez **Source**, laissez **Version publiée** sélectionné et cliquez sur **Installer**. Le launcher choisit la version adaptée à votre système et à votre carte graphique et vérifie le téléchargement.
2. Dans **Accueil**, choisissez le **Dossier du jeu** si le launcher ne l’a pas trouvé tout seul.
3. Facultatif : **Réglages recommandés** propose des valeurs adaptées à votre PC. Dans **Système**, la carte **Runtimes** indique si tous les fichiers graphiques sont là.
4. Cliquez sur la flèche à côté de **JOUER** et choisissez **Préparer et jouer**. larp crée les shaders, ce qui peut prendre de 10 à 60 minutes la première fois, puis le jeu se lance tout seul. **JOUER** seul fonctionne aussi.

Sous Linux, le premier lancement configure aussi Proton. Cela prend quelques minutes de plus, pendant lesquelles rien ne semble se passer.

## Mettre à jour

- **larp et les mods :** **Rechercher des mises à jour**, en bas à gauche. Vos sauvegardes, réglages et mods sont conservés, et **Restaurer la version précédente** dans **Source** permet de revenir en arrière.
- **Le launcher lui-même** se met à jour quand vous acceptez, sous Windows et Linux. Sous Linux, remplacez une fois à la main un launcher jusqu’à la 0.6.0 : fermez-le, téléchargez la nouvelle archive et remplacez le fichier `larp-launcher`.

## Désinstaller

- **Windows :** **Système → Désinstaller larp …** montre ce qui sera supprimé et met d’abord vos sauvegardes à l’abri.
- **Linux :** il n’y a pas encore de désinstallateur. Supprimez le dossier de larp (`~/Games/Larp` ou `~/Larp`), `~/.cache/larp` et `~/.config/larp-launcher`. **Vos sauvegardes se trouvent dans `~/.local/share/larp/data`** ; copiez-les avant de supprimer ce dossier.

## En cas de problème

- **JOUER est grisé :** larp n’est pas encore installé ou le dossier du jeu manque ; la ligne sous le bouton le précise.
- **`larp.exe` manque :** un antivirus l’a probablement supprimé. Cliquez sur **Réparer larp** dans **Source** et ajoutez le dossier de larp aux exceptions de l’antivirus.
- **Linux, « umu-run is required » ou « no Steam Proton installation found » :** l’étape 1 ou 2 ci-dessus n’est pas terminée.
- **Linux, pas de HDR :** il faut KDE Plasma avec Wayland. Activez le HDR de votre écran principal dans la configuration du système, ainsi que dans *Graphismes et affichage* du launcher. Le journal affiche alors `swap chain: HDR10`.
- **Linux, la fenêtre ne s’ouvre pas :** lancez `./larp-launcher` dans un terminal ; il indique la bibliothèque manquante.
- **Le jeu plante :** la page d’accueil affiche le code de sortie et les causes connues. Vous en trouverez plus dans le [guide de dépannage](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/troubleshooting-and-crashes.md) de larp (en anglais).
- Toujours bloqué ? [Ouvrez une issue](https://github.com/jonathansigg/larp-launcher/issues).
