# Installing the larp Launcher

**English** · [Deutsch](de.md) · [Español](es.md) · [Français](fr.md) · [Português (Brasil)](pt-BR.md)

From the download to the first start, on Windows and on Linux. Button names are written as the app shows them in English; the language menu is at the bottom left.

[Windows 10 and 11](#windows) · [Linux](#linux) · [Setting up larp](#setup)

## What you need

- Your own legal copy of the game, as a folder with `game_scarlett_master.exe` in it. Neither larp nor the launcher contains or downloads game files.
- A graphics card with at least 6 GB of memory and a current driver. What suits your card is in larp's [setup guide](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/setup-and-quickstart.md).
- Free space for larp and its shader cache: plan for about 10 GB besides the game, best on an SSD.

<a id="windows"></a>

## Windows 10 and 11

1. Download [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe). It is one portable file without an installer; put it in a folder of its own, for example `C:\larp Launcher`.
2. Start it. If Windows SmartScreen warns about an unknown publisher (the file is not signed yet), click **More info**, then **Run anyway**.
3. Go on with [Setting up larp](#setup).

To check the download first, run this in PowerShell in the download folder and compare the result with the `.sha256` file on the [release page](https://github.com/jonathansigg/larp-launcher/releases/latest):

```powershell
Get-FileHash .\larp-launcher.exe -Algorithm SHA256
```

If the window stays empty, install Microsoft's [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Current Windows versions already have it.

## Linux

larp is a Windows program there too and runs through Proton. The launcher takes care of that, but a few packages have to be installed first. You need a 64-bit desktop system, for example Ubuntu 24.04, Debian 12, Fedora 43 or a current Arch, or newer.

### 1. Install the packages

**Arch, CachyOS, EndeavourOS, Manjaro** (`umu-launcher` is in the `multilib` repository, which has to be enabled):

```bash
sudo pacman -S --needed webkit2gtk-4.1 umu-launcher winetricks cabextract libsecret
```

**Fedora:** download the `.rpm` of umu-launcher for your Fedora version from its [release page](https://github.com/Open-Wine-Components/umu-launcher/releases/latest), then in the download folder:

```bash
sudo dnf install webkit2gtk4.1 winetricks cabextract libsecret
sudo dnf install ./umu-launcher-*.rpm
```

**Debian, Ubuntu, Linux Mint:** download the two `.deb` files of umu-launcher for your version (`umu-launcher_…_all` and `python3-umu-launcher_…_amd64`) from its [release page](https://github.com/Open-Wine-Components/umu-launcher/releases/latest), then in the download folder:

```bash
sudo apt install libwebkit2gtk-4.1-0 winetricks cabextract libsecret-tools
sudo apt install ./python3-umu-launcher_*.deb ./umu-launcher_*.deb
```

### 2. Install Proton

In Steam, open **Library → Tools** and install **Proton Experimental**. [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom/releases) 11-16 or newer works too; unpack it into `~/.local/share/Steam/compatibilitytools.d`.

### 3. Get the launcher

In a folder of your choice on a Linux file system (not NTFS):

```bash
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz.sha256
sha256sum -c larp-launcher-linux-x86_64.tar.gz.sha256
tar -xzf larp-launcher-linux-x86_64.tar.gz
./larp-launcher
```

The third line has to say `OK`. Then go on with [Setting up larp](#setup).

<a id="setup"></a>

## Setting up larp

1. Open **Source**, leave **Release** selected and click **Install**. The launcher picks the build for your system and graphics card and checks the download.
2. On **Start**, choose your **Game folder**, if the launcher has not found it by itself.
3. Optional: **Recommended settings** suggests values that suit your PC. On **System**, the **Runtimes** card shows whether all graphics files are complete.
4. Click the arrow beside **PLAY** and choose **Prepare and play**. larp makes the shaders, which can take 10 to 60 minutes the first time, and then the game starts by itself. **PLAY** alone works too.

On Linux, the first start also sets up Proton. This takes a few minutes more, and nothing seems to happen meanwhile.

## Updating

- **larp and mods:** **Check for updates** at the bottom left. Your saves, settings and mods stay, and **Restore previous version** on **Source** goes back.
- **The launcher itself** updates itself when you agree, on Windows and Linux. On Linux, replace a launcher up to 0.6.0 by hand once: close it, download the new archive and replace the file `larp-launcher`.

## Removing it

- **Windows:** **System → Uninstall larp …** lists what will go and moves your saves to a safe place first.
- **Linux:** there is no uninstaller yet. Delete the larp folder (`~/Games/Larp` or `~/Larp`), `~/.cache/larp` and `~/.config/larp-launcher`. **Your saves are in `~/.local/share/larp/data`**; make a backup before you delete that.

## If something does not work

- **PLAY is greyed out:** larp is not installed yet or the game folder is missing; the line below the button says which.
- **`larp.exe` is missing:** a virus scanner has probably removed it. Click **Repair larp** on **Source** and add the larp folder to the scanner's exceptions.
- **Linux, "umu-run is required" or "no Steam Proton installation found":** steps 1 and 2 above are not complete.
- **Linux, no HDR:** this needs KDE Plasma with Wayland. Switch HDR on for your main screen in the system settings, and in the launcher under *Graphics & display*. The log then says `swap chain: HDR10`.
- **Linux, the window does not open:** start `./larp-launcher` in a terminal; it names a missing library.
- **The game crashes:** the Start page shows the exit code and known causes. More is in larp's [troubleshooting guide](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/troubleshooting-and-crashes.md).
- Still stuck? [Open an issue](https://github.com/jonathansigg/larp-launcher/issues).
