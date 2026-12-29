#!/bin/bash
# Run on a clean macOS runner with an isolated home and no preinstalled Craft apps.
set -euo pipefail
release="${1:-release}"
tmp="$(mktemp -d)"
pid=""
cleanup() {
    if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi
    if [ -d "$tmp/volume" ]; then hdiutil detach "$tmp/volume" -quiet || return; fi
    rm -rf "$tmp"
}
trap cleanup EXIT
dmg="$release/ArtCraftStudio-macos.dmg"
hdiutil verify "$dmg"
hdiutil attach -readonly -nobrowse -mountpoint "$tmp/volume" "$dmg"
cp -R "$tmp/volume/ArtCraftStudio.app" "$tmp/"
app="$tmp/ArtCraftStudio.app"
binary="$app/Contents/MacOS/ArtCraftStudio"
unzip -q "$release/ArtCraftStudio-macos-universal.zip" -d "$tmp/unzipped"
unzip -q "$release/ArtCraftStudio-macos-launcher.zip" -d "$tmp/updater"
cmp "$binary" "$tmp/unzipped/ArtCraftStudio.app/Contents/MacOS/ArtCraftStudio"
cmp "$binary" "$tmp/updater/ArtCraftStudio"
for bundle in "$app" "$tmp/unzipped/ArtCraftStudio.app"; do
    codesign --verify --deep --strict "$bundle"
    plutil -lint "$bundle/Contents/Info.plist"
    test ! -e "$bundle/Contents/Resources/apps"
    test ! -e "$bundle/Contents/Resources/SavedFiles"
    test ! -e "$bundle/Contents/Resources/custom_apps"
    test -s "$bundle/Contents/Resources/LICENSES/cardcraft-LICENSE"
    test -s "$bundle/Contents/Resources/LICENSES/cardcraft-NOTICE"
    test -s "$bundle/Contents/Resources/LICENSES/photocraft-LICENSE-MIT"
    test -s "$bundle/Contents/Resources/LICENSES/screentogif-LICENSE.txt"
done
lipo "$binary" -verify_arch arm64 x86_64
export HOME="$tmp/test-home"
mkdir -p "$HOME/Documents"
log="$HOME/Library/Application Support/ArtCraftStudio/logs/launcher.log"
"$binary" >"$tmp/stdout" 2>&1 &
pid=$!
for ((i=0; i<40; i++)); do
    if [ -s "$log" ]; then break; fi
    if ! kill -0 "$pid" 2>/dev/null; then break; fi
    sleep 0.5
done
if ! grep -q "launcher started;.*total apps = 23" "$log"; then
    cat "$tmp/stdout"
    exit 1
fi
sleep 3
kill -0 "$pid"
test ! -e "$HOME/Library/Application Support/ArtCraftStudio/apps/photocraft"
codesign --verify --deep --strict "$app"
echo "Verified DMG, universal ZIP, updater, clean launcher startup and 23 apps on $(uname -m)."
