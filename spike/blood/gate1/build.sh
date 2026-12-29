#!/usr/bin/env bash
# Build the programs for gate 1 on Windows (Git Bash, blood 0.0.26 and clang on PATH, Microsoft's
# C++ tools and SDK, Python). Usage: build.sh OUT   The programs end up in OUT/exe:
#   larp-launcher-gate1.exe      today's launcher under a Blood `main`
#   larp-launcher-gate1-old.exe  the same with version 0.0.1, so that it offers an update
#   blood-webview2.exe           a Blood window with WebView2
#   blood-fetch.exe              the spike's download, for the certificate test
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
export BLOOD_CPU=x86-64 # no AVX2 needed, as a release would do it

ws=$out/ws exe=$out/exe
rm -rf "$ws" "$exe"
mkdir -p "$ws" "$exe"
cp -R "$here/workspace.blood" "$here/launcher" "$here/webview" "$here/../fetch" "$ws/"
mkdir "$ws/launcher/lib" "$ws/webview/lib"
cp "$root/icons/icon.ico" "$ws/launcher/"
cp "$root/icons/icon.ico" "$ws/webview/"
cd "$ws"

launcher() { # version, name
    "$here/launcher/lib.sh" "$out/app" "$1"
    mv "$out/app/larpapp.lib" launcher/lib/
    sed "s/version: \"0.0.0\"/version: \"$1\"/" "$here/launcher/package.blood" > launcher/package.blood
    blood build launcher.main -o "$2"
    python -I "$here/put_manifest.py" "$2" launcher/app.manifest
    mv "$2" "$exe/"
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
launcher "$version" larp-launcher-gate1.exe
launcher 0.0.1 larp-launcher-gate1-old.exe

# Microsoft's static loader, the one the launcher's Rust crates link; cargo has it by now
loader=$(sed -n '/^name = "webview2-com-sys"/{n;s/version = "\(.*\)"/\1/p}' "$root/Cargo.lock" | tr -d '\r')
cp "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"webview2-com-sys-$loader/x64/WebView2LoaderStatic.lib" webview/lib/
blood build webview.main -o blood-webview2.exe
blood build fetch.main -o blood-fetch.exe
mv blood-webview2.exe blood-fetch.exe "$exe/"
ls -l "$exe"
