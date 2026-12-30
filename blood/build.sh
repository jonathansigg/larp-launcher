#!/usr/bin/env bash
# Build or test the launcher with the functions ported to Blood (README.md). Needs blood 0.0.26 and
# clang 16 or newer on PATH, beside what the launcher needs; on Windows Git Bash and Python.
#
#   build.sh OUT        the program: OUT/larp-launcher-blood (.exe on Windows)
#   build.sh test       Blood's own tests, then the launcher's tests with Blood as a library (Linux;
#                       on Windows Blood's own tests only). More arguments go to `cargo test`.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
export BLOOD_CPU=x86-64 # no AVX2 needed, so that every PC can run it
case $(uname -s) in Linux) windows= ;; *) windows=1 ;; esac

if [[ ${1:?usage: build.sh OUT | test} == test ]]; then
    shift
    cd "$here"
    blood check
    blood test
    if [[ $windows ]]; then exit; fi
    lib=$(mktemp -d)
    trap 'rm -rf "$lib"' EXIT
    blood build door --emit cdylib -o "$lib/liblarp_blood.so"
    cd "$root"
    LARP_BLOOD_LIB=$lib/liblarp_blood.so cargo test --locked --features blood "$@"
    exit
fi

mkdir -p "$1"
out=$(cd "$1" && pwd)
gate1=$root/spike/blood/gate1
# the launcher as a static library, from a copy of the repository
LARP_FEATURES=blood "$gate1/launcher/lib.sh" "$out/app"

# a copy as well: the library, the icon and the version are put into the package
ws=$out/ws
rm -rf "$ws"
mkdir "$ws"
cp -R "$here/workspace.blood" "$here/larp" "$here/launcher" "$here/door" "$ws/"
mkdir "$ws/launcher/lib"
cp "$root/icons/icon.ico" "$ws/launcher/"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
sed "s/version: \"0.0.0\"/version: \"$version\"/" "$here/launcher/package.blood" > "$ws/launcher/package.blood"
cd "$ws"
if [[ $windows ]]; then
    mv "$out/app/larpapp.lib" launcher/lib/
    blood build launcher.main -o larp-launcher-blood.exe
    python -I "$gate1/put_manifest.py" larp-launcher-blood.exe "$gate1/launcher/app.manifest"
    mv larp-launcher-blood.exe "$out/"
else
    mv "$out/app/liblarpapp.a" launcher/lib/
    blood build launcher.main -o larp-launcher-blood
    mv larp-launcher-blood "$out/"
fi
ls -l "$out"/larp-launcher-blood*
