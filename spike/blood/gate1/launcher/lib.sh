#!/usr/bin/env bash
# Build today's launcher as a Rust static library that a Blood `main` can link.
# Usage: lib.sh OUT [VERSION] [TARGET]   OUT gets larpapp.lib (Windows) or liblarpapp.a
# LARP_FEATURES names the Cargo features to turn on; blood/build.sh sets it for the pilot.
# It works on a copy of the repository in OUT/src; the app's own Cargo.toml and sources stay as
# they are. VERSION replaces the launcher's version there. The Rust release profile is the app's.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)
version=${2:-} target=${3:-}

rm -rf "$out/src"
mkdir "$out/src"
(cd "$root" && git ls-files -z | tar --null -T - -cf -) | tar -xf - -C "$out/src"
cd "$out/src"
old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [[ -n $version ]]; then
    sed -i "0,/^version = \"$old\"/s//version = \"$version\"/" Cargo.toml
    sed -i "/^name = \"larp-launcher\"/{n;s/\"$old\"/\"$version\"/}" Cargo.lock
fi
sed -i 's/^edition = .*/&\nautobins = false\n\n[lib]\nname = "larpapp"\npath = "src\/main.rs"\ncrate-type = ["staticlib"]/' Cargo.toml
cp "$here/host.rs" src/blood_host.rs
sed -i '0,/^mod /s//mod blood_host;\nmod /' src/main.rs

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$out/target}
# the list of system libraries it prints is what package.blood must name
cargo rustc --locked --release --lib ${target:+--target "$target"} ${LARP_FEATURES:+--features "$LARP_FEATURES"} -- --print native-static-libs
for lib in larpapp.lib liblarpapp.a; do
    if [[ -f $CARGO_TARGET_DIR/${target:+$target/}release/$lib ]]; then
        cp "$CARGO_TARGET_DIR/${target:+$target/}release/$lib" "$out/"
    fi
done
