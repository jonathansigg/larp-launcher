#!/usr/bin/env bash
# Build the larp-more-better setup tools for Linux from upstream source (GPL-3.0-or-later).
# Usage: build-tools.sh <out dir> [release tag]
set -euo pipefail

repo=https://github.com/larp-more-better/larp-more-better
libdeflate=tools/larp-baker/vendor/libdeflate
tools=(larp-convert scarlett-gut larp-baker)

if (($# < 1 || $# > 2)) || [[ -z $1 || $1 == -* ]]; then
    echo "usage: ${0##*/} <out dir> [release tag, default v0.9.1]" >&2
    exit 2
fi
out=$1
tag=${2:-v0.9.1}

for need in git cargo cc; do
    command -v "$need" >/dev/null || { echo "missing: $need" >&2; exit 1; }
done
git ls-remote --exit-code --tags "$repo" "refs/tags/$tag" >/dev/null ||
    { echo "cannot find tag $tag at $repo" >&2; exit 1; }

mkdir -p -- "$out/tools"
out=$(cd -- "$out" && pwd)
src=$(mktemp -d "$out/src.XXXXXX")
git -c advice.detachedHead=false clone --depth 1 --branch "$tag" "$repo" "$src"
git -C "$src" submodule update --init --depth 1 -- "$libdeflate"

# Run cargo inside the clone so that upstream's rust-toolchain.toml applies.
cd -- "$src"
for tool in "${tools[@]}"; do
    cargo build --release --locked --manifest-path "tools/$tool/Cargo.toml" --target-dir "$src/target/$tool"
    cp -- "$src/target/$tool/release/$tool" "$out/tools/"
done

echo "Tools of $tag are in $out/tools"
echo "Source and build files are in $src (safe to delete)"
