# Instalar larp Launcher

[English](README.md) · [Deutsch](de.md) · **Español** · [Français](fr.md) · [Português (Brasil)](pt-BR.md)

De la descarga al primer inicio, en Windows y en Linux. Los nombres de los botones aparecen como los muestra la app en español; el menú de idioma está abajo a la izquierda.

[Windows 10 y 11](#windows) · [Linux](#linux) · [Configurar larp](#setup)

## Qué necesitas

- Tu propia copia legal del juego, como carpeta que contenga `game_scarlett_master.exe`. Ni larp ni el launcher contienen o descargan archivos del juego.
- Una tarjeta gráfica con al menos 6 GB de memoria y un controlador actual. Lo que conviene a tu tarjeta está en la [guía de configuración](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/setup-and-quickstart.md) de larp (en inglés).
- Espacio para larp y su caché de shaders: calcula unos 10 GB además del juego, mejor en un SSD.

<a id="windows"></a>

## Windows 10 y 11

1. Descarga [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe). Es un único archivo portátil sin instalador; ponlo en una carpeta propia, por ejemplo `C:\larp Launcher`.
2. Ábrelo. Si Windows SmartScreen avisa de un editor desconocido (el archivo aún no está firmado), haz clic en **Más información** y luego en **Ejecutar de todas formas**.
3. Sigue con [Configurar larp](#setup).

Para comprobar antes la descarga, ejecuta esto en PowerShell en la carpeta de descargas y compara el resultado con el archivo `.sha256` de la [página de la versión](https://github.com/jonathansigg/larp-launcher/releases/latest):

```powershell
Get-FileHash .\larp-launcher.exe -Algorithm SHA256
```

Si la ventana queda vacía, instala el [runtime WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) de Microsoft. Las versiones actuales de Windows ya lo traen.

## Linux

larp también es allí un programa de Windows y funciona mediante Proton. El launcher se encarga de ello, pero antes hay que instalar algunos paquetes. Necesitas un sistema de escritorio de 64 bits, por ejemplo Ubuntu 24.04, Debian 12, Fedora 43 o un Arch actual, o más nuevo.

### 1. Instalar los paquetes

**Arch, CachyOS, EndeavourOS, Manjaro** (`umu-launcher` está en el repositorio `multilib`, que debe estar activado):

```bash
sudo pacman -S --needed webkit2gtk-4.1 umu-launcher winetricks cabextract libsecret
```

**Fedora:** descarga el `.rpm` de umu-launcher para tu versión de Fedora desde su [página de versiones](https://github.com/Open-Wine-Components/umu-launcher/releases/latest) y, en la carpeta de descargas:

```bash
sudo dnf install webkit2gtk4.1 winetricks cabextract libsecret
sudo dnf install ./umu-launcher-*.rpm
```

**Debian, Ubuntu, Linux Mint:** descarga los dos archivos `.deb` de umu-launcher para tu versión (`umu-launcher_…_all` y `python3-umu-launcher_…_amd64`) desde su [página de versiones](https://github.com/Open-Wine-Components/umu-launcher/releases/latest) y, en la carpeta de descargas:

```bash
sudo apt install libwebkit2gtk-4.1-0 winetricks cabextract libsecret-tools
sudo apt install ./python3-umu-launcher_*.deb ./umu-launcher_*.deb
```

### 2. Instalar Proton

En Steam, abre **Biblioteca → Herramientas** e instala **Proton Experimental**. También sirve [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom/releases) 11-16 o posterior; descomprímelo en `~/.local/share/Steam/compatibilitytools.d`.

### 3. Obtener el launcher

En una carpeta de tu elección en un sistema de archivos de Linux (no NTFS):

```bash
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz.sha256
sha256sum -c larp-launcher-linux-x86_64.tar.gz.sha256
tar -xzf larp-launcher-linux-x86_64.tar.gz
./larp-launcher
```

La tercera línea debe decir `OK` (o `La suma coincide`). Después sigue con [Configurar larp](#setup).

<a id="setup"></a>

## Configurar larp

1. Abre **Origen**, deja seleccionada **Versión publicada** y haz clic en **Instalar**. El launcher elige la versión para tu sistema y tu tarjeta gráfica y comprueba la descarga.
2. En **Inicio**, elige la **Carpeta del juego** si el launcher no la ha encontrado solo.
3. Opcional: **Ajustes recomendados** propone valores adecuados para tu PC. En **Sistema**, la tarjeta **Runtimes** muestra si están todos los archivos gráficos.
4. Haz clic en la flecha junto a **JUGAR** y elige **Preparar y jugar**. larp crea los shaders, lo que la primera vez puede tardar de 10 a 60 minutos, y después el juego se inicia solo. También puedes usar solo **JUGAR**.

En Linux, el primer inicio también configura Proton. Tarda unos minutos más y mientras tanto parece que no pasa nada.

## Actualizar

- **larp y los mods:** **Buscar actualizaciones**, abajo a la izquierda. Tus partidas, ajustes y mods se conservan, y **Restaurar la versión anterior** en **Origen** permite volver atrás.
- **El propio launcher** se actualiza solo cuando aceptas, en Windows y Linux. En Linux, sustituye una vez a mano un launcher hasta la 0.6.0: ciérralo, descarga el archivo nuevo y sustituye el fichero `larp-launcher`.

## Desinstalar

- **Windows:** **Sistema → Desinstalar larp …** muestra lo que se borrará y antes pone a salvo tus partidas.
- **Linux:** todavía no hay desinstalador. Borra la carpeta de larp (`~/Games/Larp` o `~/Larp`), `~/.cache/larp` y `~/.config/larp-launcher`. **Tus partidas están en `~/.local/share/larp/data`**; haz una copia antes de borrar eso.

## Si algo no funciona

- **JUGAR está en gris:** larp aún no está instalado o falta la carpeta del juego; la línea bajo el botón dice cuál de las dos cosas.
- **Falta `larp.exe`:** probablemente lo ha quitado un antivirus. Haz clic en **Reparar larp** en **Origen** y añade la carpeta de larp a las excepciones del antivirus.
- **Linux, «umu-run is required» o «no Steam Proton installation found»:** falta completar el paso 1 o el 2.
- **Linux, sin HDR:** requiere KDE Plasma con Wayland. Activa el HDR de tu pantalla principal en las preferencias del sistema y también en *Gráficos y pantalla* del launcher. El registro muestra entonces `swap chain: HDR10`.
- **Linux, la ventana no se abre:** inicia `./larp-launcher` en una terminal; indicará qué biblioteca falta.
- **El juego se cierra:** la página de inicio muestra el código de salida y las causas conocidas. Hay más en la [guía de problemas](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/troubleshooting-and-crashes.md) de larp (en inglés).
- ¿Sigues atascado? [Abre un issue](https://github.com/jonathansigg/larp-launcher/issues).
