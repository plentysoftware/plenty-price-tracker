#!/usr/bin/env bash
# Sample things for the Screens check (made-up names and prices), with adb on hand.
#
#   screens_seed.sh <package> before   first open as a new person sees it (a picture in out/shots), then the sample
#                                      things written as 0.1.0 kept them (files/things.json), so the Rust app takes
#                                      them over at its next start: Watching, Archive, Shops and the rest have
#                                      something in them when Plenty Core's tools/screens.py goes through them
#   screens_seed.sh <package> walk     after screens.py: a thing's page, Add something to watch, and (on the normal
#                                      phone) real shops' pages shared from the browser (seed_walk.py)
# PLENTY_SCREEN_VARIANT: the screen being checked (normal, dark...); first open's picture and the walk are the normal
# phone's only.
set -eu
pkg="${1:?the package of the app}"
step="${2:?before or walk}"
here="$(cd "$(dirname "$0")" && pwd)"
# The made-up person already answered "Allow screenshots in this app?" with Allow, so the pictures (first open's too)
# are not black (until then the app hides itself from screenshots).
allow_screenshots() {
  printf '%s\n' "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>" '<map>' \
    '    <boolean name="plenty_screenshots_asked" value="true" />' \
    '    <boolean name="plenty_secure_screen" value="false" />' '</map>' |
    adb exec-in "run-as $pkg sh -c 'mkdir -p shared_prefs && cat > shared_prefs/Prefs.xml'"
  echo "screenshots allowed: $?"
}
case "$step" in
  before)
    allow_screenshots
    # on the normal phone only: the other screens are set up by screens.py itself, after this
    if [ "${PLENTY_SCREEN_VARIANT:-normal}" = normal ]; then
      mkdir -p out/shots
      adb shell am force-stop "$pkg"
      adb shell monkey -p "$pkg" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
      sleep 8
      # a clean picture: the shade closed, and the emulator's "Pixel Launcher isn't responding" waited out
      python3 "$here/seed_walk.py" "$pkg" clean
      adb exec-out screencap -p > out/shots/000-first-open.png
      adb shell am force-stop "$pkg"
    fi
    # what that first start kept goes, so the takeover runs again with the sample things
    adb shell "run-as $pkg sh -c 'rm -rf files/rust files/rust.spare'"
    python3 "$here/seed_things.py" | adb exec-in "run-as $pkg sh -c 'mkdir -p files && cat > files/things.json'"
    echo "sample things: $?"
    # again: first open may have kept its own settings over the made-up person's
    allow_screenshots
    ;;
  walk)
    [ "${PLENTY_SCREEN_VARIANT:-normal}" = normal ] || exit 0
    PLENTY_PKG="$pkg" python3 "$here/seed_walk.py" "$pkg"
    echo "walkthrough: done"
    ;;
  *)
    echo "before or walk"
    exit 2
    ;;
esac
