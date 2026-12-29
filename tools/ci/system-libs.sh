#!/usr/bin/env bash
# What the Linux CI jobs need from apt. GitHub's images bring most of it; a self-hosted
# runner's image may bring much less, so everything the jobs use is named here.
set -euo pipefail
sudo=""
if [ "$(id -u)" -ne 0 ]; then sudo="sudo"; fi
pkgs=(libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev)
if [ "${RUNNER_ENVIRONMENT:-}" != github-hosted ]; then
  pkgs+=(build-essential pkg-config curl ca-certificates git xz-utils python3 python3-pil shellcheck)
fi
$sudo apt-get update
$sudo apt-get install -y "${pkgs[@]}"
