#!/usr/bin/env bash
# Test data for the Screens check (plenty-apps' tools/screens.py runs this after first open, each pass, with adb on hand
# and PLENTY_PKG set): sample things to watch, then a walk through the screens screens.py doesn't open by itself.
set -u
pkg="${PLENTY_PKG:?}"
here="$(cd "$(dirname "$0")" && pwd)"
adb shell am force-stop "$pkg"
python3 "$here/seed_things.py" | adb exec-in "run-as $pkg sh -c 'mkdir -p files && cat > files/things.json'"
echo "sample things: $?"
python3 "$here/seed_walk.py" "$pkg"
echo "walkthrough: done"
