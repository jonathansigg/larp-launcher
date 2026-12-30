#!/usr/bin/env bash
# Open the program under the X display given (xvfb-run), in temporary folders, and check that its
# window comes and stays. Usage: open-check.sh PROGRAM [SCREENSHOT.png]
# larp in the temporary folder is made up from the fixtures.
set -euo pipefail

program=$(realpath "$1") shot=${2:+$(realpath -m "$2")}
root=$(cd "$(dirname "$0")/.." && pwd)
dir=$(mktemp -d)
trap 'kill "${pid:-}" 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "$dir"' EXIT
mkdir -p "$dir"/{home,config,cache,run,data/larp/data/7952987A} "$dir/larp"/{bin,logs}
chmod 700 "$dir/run"
touch "$dir/larp/bin/larp.exe"
cp "$root/tests/fixtures/settings-v1.2.3.ini" "$dir/data/larp/data/7952987A/settings.ini"
cp "$root/tests/fixtures/play-perf-sample.log" "$dir/larp/logs/play.log"

# no session bus: it would start the desktop portal, which stays and mounts a folder in "run"
env -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS="unix:path=$dir/none" GDK_BACKEND=x11 HOME="$dir/home" XDG_CONFIG_HOME="$dir/config" \
    XDG_DATA_HOME="$dir/data" XDG_CACHE_HOME="$dir/cache" XDG_RUNTIME_DIR="$dir/run" LARP_LAUNCHER_DIR="$dir/larp" \
    "$program" > "$dir/log.txt" 2>&1 &
pid=$!
alive() { kill -0 "$pid" 2>/dev/null || { echo "the launcher ended:"; cat "$dir/log.txt"; exit 1; }; }
for _ in {1..60}; do
    alive
    if window=$(xdotool search --onlyvisible --name '^larp Launcher'); then break; fi
    sleep 1
done
if [[ -z ${window:-} ]]; then echo "no window after a minute"; cat "$dir/log.txt"; exit 1; fi
echo "window: $(xdotool getwindowname "${window%%$'\n'*}")"
sleep 15 # the page loads
alive
if [[ $shot ]]; then import -window root "$shot"; fi
cat "$dir/log.txt"
if grep -q "Blood gave no answer" "$dir/log.txt"; then exit 1; fi
