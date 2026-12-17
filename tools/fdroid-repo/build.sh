#!/usr/bin/env bash
# Builds Price Tracker's own F-Droid repository from release APKs, ready to publish on GitHub Pages.
# Run by hand from .github/workflows/fdroid-repo.yml. Since 0.21.0 (17 Dec 2026) it only carries the Moved notice
# and 0.1.0: Price Tracker is in the Plenty Apps repo now.
#
# Needs (environment):
#   FDROID_KEYSTORE      the repo's signing keystore (PKCS12), base64
#   FDROID_KEYSTORE_PASS its password
#   APK_DIR              folder with the APKs to list (one per version)
#   SITE_DIR             where to write the website (index.html, repo/)
#   REPO_URL             the repo's address, e.g. https://pricetracker.plentysoftware.org/repo
#   APP_ID               optional, default org.plentysoftware.pricetracker
#
# Needs fdroidserver (pip install fdroidserver segno) and Java (keytool).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP_ID="${APP_ID:-org.plentysoftware.pricetracker}"
ALIAS="pricetrackerrepo"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"

mkdir -p repo metadata "metadata/$APP_ID"
cp "$APK_DIR"/*.apk repo/
# fdroid copies this into repo/icons/ itself.
cp "$ROOT/docs/icon-512.png" icon.png
cp "$ROOT/tools/fdroid-repo/app.yml" "metadata/$APP_ID.yml"
# Store listing: the same text, screenshots and changelogs as the main F-Droid recipe.
cp -r "$ROOT/fastlane/metadata/android/en-US" "metadata/$APP_ID/en-US"
# Moved (17 Dec 2026): the listing says where Price Tracker lives now.
MOVED="Price Tracker has moved to the Plenty Apps repo. Add https://apps.plentysoftware.org/repo (fingerprint DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87) in F-Droid and it updates from there, keeping everything; then remove this repo. This repo gets no new versions and will be removed in January 2027."
printf '%s' "Moved: get Price Tracker from the Plenty Apps repo" > "metadata/$APP_ID/en-US/short_description.txt"
{ printf '%s\n\n' "$MOVED"; cat "$ROOT/fastlane/metadata/android/en-US/full_description.txt" 2>/dev/null || true; } > "metadata/$APP_ID/en-US/full_description.txt"

printf '%s' "$FDROID_KEYSTORE" | base64 -d > keystore.p12
umask 077
cat > config.yml <<EOF
repo_url: $REPO_URL
repo_name: Price Tracker (moved to Plenty Apps)
repo_description: >-
  MOVED: Price Tracker is now in the Plenty Apps repo, https://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87 .
  Add that repo in F-Droid and Price Tracker updates from there, keeping everything (same app, same key);
  then remove this one. This repo gets no new versions and will be removed in January 2027.
repo_icon: icon.png
archive_older: 0
keystore: keystore.p12
repo_keyalias: $ALIAS
keystorepass: "$FDROID_KEYSTORE_PASS"
keypass: "$FDROID_KEYSTORE_PASS"
keydname: CN=Price Tracker F-Droid repo, O=Plenty Software, C=AU
EOF
# apksigner comes from the Android SDK (GitHub's runners have one) or from PATH.
if [ -n "${ANDROID_HOME:-}" ]; then echo "sdk_path: $ANDROID_HOME" >> config.yml; fi

fdroid update --pretty --use-date-from-apk

FINGERPRINT="$(keytool -list -v -keystore keystore.p12 -storetype PKCS12 -storepass "$FDROID_KEYSTORE_PASS" -alias "$ALIAS" 2>/dev/null \
  | sed -n 's/.*SHA256: *//p' | head -1 | tr -d ': ' | tr 'A-F' 'a-f')"
if [ -z "$FINGERPRINT" ]; then
  echo "Couldn't read the repo key's fingerprint" >&2
  exit 1
fi

mkdir -p "$SITE_DIR"
cp -r repo "$SITE_DIR/repo"
ADD_URL="$REPO_URL?fingerprint=$FINGERPRINT"
# Android's own link format, which phone browsers hand to F-Droid (a bare fdroidrepos:// link is often
# ignored); with no F-Droid installed it stays on this page.
SITE_URL="${REPO_URL%/repo}/"
APP_URL="intent://${REPO_URL#https://}?fingerprint=$FINGERPRINT#Intent;scheme=fdroidrepos;S.browser_fallback_url=$(python3 -c 'import sys,urllib.parse;print(urllib.parse.quote(sys.argv[1],safe=""))' "$SITE_URL");end"
python3 - "$SITE_DIR" "$ADD_URL" "$APP_URL" "$FINGERPRINT" "$ROOT" <<'PY'
import html, sys
import segno
site, add_url, app_url, fp, root = sys.argv[1:]
segno.make(add_url, error='m').save(f'{site}/repo-qr.svg', scale=8, border=4)
fp_spaced = ' '.join(fp[i:i + 4] for i in range(0, len(fp), 4))
page = open(f'{root}/tools/fdroid-repo/index.html').read()
for k, v in {'ADD_URL': add_url, 'APP_URL': app_url, 'FINGERPRINT': fp_spaced}.items():
    page = page.replace('{{' + k + '}}', html.escape(v))
open(f'{site}/index.html', 'w').write(page)
PY
cp "$ROOT/docs/icon-512.png" "$SITE_DIR/icon.png"
echo "F-Droid repo ready in $SITE_DIR"
echo "Add it with: $ADD_URL"
