#!/bin/sh
# Builds larp Launcher and installs it for the current user (Linux).
# Run it again after "git pull" to update. PREFIX changes the target (default ~/.local).
set -eu

cd "$(dirname "$0")"

if [ "$(uname -s)" != Linux ]; then
    echo "This script is for Linux only. See README.md for building on Windows." >&2
    exit 1
fi
if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found. Install Rust first: https://rustup.rs" >&2
    exit 1
fi

prefix="${PREFIX:-$HOME/.local}"
bin="$prefix/bin/larp-launcher"
icon="$prefix/share/icons/larp-launcher.png"
entry="$prefix/share/applications/larp-launcher.desktop"

cargo build --release --locked

install -Dm755 "${CARGO_TARGET_DIR:-target}/release/larp-launcher" "$bin"
install -Dm644 icons/icon.png "$icon"
mkdir -p "$prefix/share/applications"
cat >"$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=larp Launcher
Exec="$bin"
Icon=$icon
Categories=Game;
Terminal=false
DESKTOP

echo "Installed: $bin"
echo "Menu entry: $entry"
for tool in umu-run winetricks; do
    command -v "$tool" >/dev/null 2>&1 || echo "Note: $tool is missing; it is needed to play (docs/install/README.md#linux)."
done
