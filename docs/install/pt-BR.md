# Instalar o larp Launcher

[English](README.md) · [Deutsch](de.md) · [Español](es.md) · [Français](fr.md) · **Português (Brasil)**

Do download à primeira execução, no Windows e no Linux. Os nomes dos botões estão como o app mostra em português; o menu de idiomas fica embaixo, à esquerda.

[Windows 10 e 11](#windows) · [Linux](#linux) · [Configurar o larp](#setup)

## Do que você precisa

- Sua própria cópia legal do jogo, como uma pasta que contém `game_scarlett_master.exe`. Nem o larp nem o launcher contêm ou baixam arquivos do jogo.
- Uma placa de vídeo com pelo menos 6 GB de memória e driver atualizado. O que combina com a sua placa está no [guia de configuração](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/setup-and-quickstart.md) do larp (em inglês).
- Espaço para o larp e o cache de shaders: conte com cerca de 10 GB além do jogo, de preferência em um SSD.

<a id="windows"></a>

## Windows 10 e 11

1. Baixe o [`larp-launcher.exe`](https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher.exe). É um único arquivo portátil, sem instalador; coloque-o em uma pasta própria, por exemplo `C:\larp Launcher`.
2. Abra o arquivo. Se o Windows SmartScreen avisar sobre um fornecedor desconhecido (o arquivo ainda não é assinado), clique em **Mais informações** e depois em **Executar assim mesmo**.
3. Continue em [Configurar o larp](#setup).

Para verificar o download antes, execute isto no PowerShell, na pasta de downloads, e compare o resultado com o arquivo `.sha256` da [página da versão](https://github.com/jonathansigg/larp-launcher/releases/latest):

```powershell
Get-FileHash .\larp-launcher.exe -Algorithm SHA256
```

Se a janela ficar vazia, instale o [runtime WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) da Microsoft. As versões atuais do Windows já o têm.

## Linux

Lá o larp também é um programa de Windows e roda pelo Proton. O launcher cuida disso, mas alguns pacotes precisam ser instalados antes. Você precisa de um sistema desktop de 64 bits, por exemplo Ubuntu 24.04, Debian 12, Fedora 43 ou um Arch atual, ou mais novo.

### 1. Instalar os pacotes

**Arch, CachyOS, EndeavourOS, Manjaro** (o `umu-launcher` está no repositório `multilib`, que precisa estar ativado):

```bash
sudo pacman -S --needed webkit2gtk-4.1 umu-launcher winetricks cabextract libsecret
```

**Fedora:** baixe o `.rpm` do umu-launcher para a sua versão do Fedora na [página de versões](https://github.com/Open-Wine-Components/umu-launcher/releases/latest) dele e, na pasta de downloads:

```bash
sudo dnf install webkit2gtk4.1 winetricks cabextract libsecret
sudo dnf install ./umu-launcher-*.rpm
```

**Debian, Ubuntu, Linux Mint:** baixe os dois arquivos `.deb` do umu-launcher para a sua versão (`umu-launcher_…_all` e `python3-umu-launcher_…_amd64`) na [página de versões](https://github.com/Open-Wine-Components/umu-launcher/releases/latest) dele e, na pasta de downloads:

```bash
sudo apt install libwebkit2gtk-4.1-0 winetricks cabextract libsecret-tools
sudo apt install ./python3-umu-launcher_*.deb ./umu-launcher_*.deb
```

### 2. Instalar o Proton

No Steam, abra **Biblioteca → Ferramentas** e instale o **Proton Experimental**. O [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom/releases) 11-16 ou mais novo também serve; extraia-o em `~/.local/share/Steam/compatibilitytools.d`.

### 3. Baixar o launcher

Em uma pasta da sua escolha, em um sistema de arquivos do Linux (não NTFS):

```bash
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz
curl -LO https://github.com/jonathansigg/larp-launcher/releases/latest/download/larp-launcher-linux-x86_64.tar.gz.sha256
sha256sum -c larp-launcher-linux-x86_64.tar.gz.sha256
tar -xzf larp-launcher-linux-x86_64.tar.gz
./larp-launcher
```

A terceira linha precisa dizer `OK` (ou `SUCESSO`). Depois continue em [Configurar o larp](#setup).

<a id="setup"></a>

## Configurar o larp

1. Abra **Origem**, deixe **Versão publicada** selecionada e clique em **Instalar**. O launcher escolhe a versão para o seu sistema e a sua placa de vídeo e verifica o download.
2. Em **Início**, escolha a **Pasta do jogo**, se o launcher não a tiver encontrado sozinho.
3. Opcional: **Configurações recomendadas** sugere valores que combinam com o seu PC. Em **Sistema**, o cartão **Runtimes** mostra se todos os arquivos gráficos estão completos.
4. Clique na seta ao lado de **JOGAR** e escolha **Preparar e jogar**. O larp cria os shaders, o que pode levar de 10 a 60 minutos na primeira vez, e depois o jogo inicia sozinho. Só **JOGAR** também funciona.

No Linux, a primeira execução também configura o Proton. Isso leva alguns minutos a mais, e enquanto isso parece que nada acontece.

## Atualizar

- **larp e mods:** **Procurar atualizações**, embaixo, à esquerda. Seus saves, configurações e mods são mantidos, e **Restaurar a versão anterior** em **Origem** volta atrás.
- **O próprio launcher** se atualiza quando você concorda, no Windows e no Linux. No Linux, substitua à mão uma única vez um launcher até a 0.6.0: feche-o, baixe o novo arquivo compactado e substitua o arquivo `larp-launcher`.

## Remover

- **Windows:** **Sistema → Desinstalar o larp …** mostra o que será excluído e antes guarda seus saves em um lugar seguro.
- **Linux:** ainda não há desinstalador. Exclua a pasta do larp (`~/Games/Larp` ou `~/Larp`), `~/.cache/larp` e `~/.config/larp-launcher`. **Seus saves ficam em `~/.local/share/larp/data`**; faça uma cópia antes de excluir isso.

## Se algo não funcionar

- **JOGAR está cinza:** o larp ainda não está instalado ou falta a pasta do jogo; a linha abaixo do botão diz qual dos dois.
- **Falta o `larp.exe`:** provavelmente um antivírus o removeu. Clique em **Reparar o larp** em **Origem** e adicione a pasta do larp às exceções do antivírus.
- **Linux, “umu-run is required” ou “no Steam Proton installation found”:** falta concluir a etapa 1 ou 2 acima.
- **Linux, sem HDR:** requer o KDE Plasma com Wayland. Ative o HDR da tela principal nas configurações do sistema e também em *Gráficos e tela* no launcher. O log mostra então `swap chain: HDR10`.
- **Linux, a janela não abre:** inicie `./larp-launcher` em um terminal; ele diz qual biblioteca está faltando.
- **O jogo trava ou fecha:** a página inicial mostra o código de saída e as causas conhecidas. Há mais no [guia de problemas](https://git.larpcity.xyz/larpcity/larp/src/branch/main/docs/troubleshooting-and-crashes.md) do larp (em inglês).
- Ainda com problemas? [Abra uma issue](https://github.com/jonathansigg/larp-launcher/issues).
