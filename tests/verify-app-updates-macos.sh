#!/bin/bash
# Verification-branch smoke test for pinned stable releases on Apple Silicon and Intel.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
pid=""
cleanup() {
    if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi
    rm -rf "$work"
}
trap cleanup EXIT
export HOME="$work/home"
mkdir -p "$HOME/Documents" "$work/apps" "$work/SavedFiles"
verify_app() {
    local id="$1" version="$2" digest="$3"
    local repo dir app actual exe binary log
    repo="$(python3 -c 'import json,sys; print(next(a["repo"] for a in json.load(open(sys.argv[1]))["apps"] if a["id"]==sys.argv[2]))' "$ROOT/registry.json" "$id")"
    test "$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["apps"][sys.argv[2]]["version"])' "$ROOT/version.json" "$id")" = "$version"
    dir="$work/apps/$id"
    mkdir -p "$dir" "$work/SavedFiles/$id"
    echo keep > "$dir/user-setting.txt"
    echo keep > "$work/SavedFiles/$id/project.txt"
    # Use the launcher's installer. Check the downloaded DMG against the GitHub
    # release digest before the installer is allowed to mount the image.
    (
        set +u
        set +e
        curl() {
            command curl --retry 3 --retry-delay 3 "$@" || return 1
            if [ -n "${ARCHIVE_PATH:-}" ] && [ -f "$ARCHIVE_PATH" ]; then
                echo "$digest  $ARCHIVE_PATH" | shasum -a 256 -c - || return 1
                touch "$work/$id.checked"
            fi
        }
        set -- "$id" "$repo" "$dir" gochujangs33-dot/Craft-Studio "$version" upstream
        . "$ROOT/scripts/update-app.sh"
    )
    test -f "$work/$id.checked"
    test "$(cat "$dir/.version")" = "$version"
    app="$(find "$dir" -type d -name '*.app' -prune -print | head -n 1)"
    actual="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
    echo "$id bundle=$app version=$actual target=$version"
    case "${actual#v}" in
        "$version"|"$version.0") ;;
        *) return 1 ;;
    esac
    codesign --verify --deep "$app"
    exe="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")"
    binary="$app/Contents/MacOS/$exe"
    if [ "$id" = subtitleedit ]; then
        lipo "$binary" -verify_arch "$(uname -m)"
    else
        lipo "$binary" -verify_arch arm64 x86_64
    fi
    log="$work/$id.log"
    (cd "$work/SavedFiles/$id" && exec "$binary") > "$log" 2>&1 &
    pid=$!
    sleep 6
    if ! kill -0 "$pid" 2>/dev/null; then
        tail -n 10 "$log"
        pid=""
        return 1
    fi
    kill "$pid"
    for _ in {1..10}; do
        if ! kill -0 "$pid" 2>/dev/null; then break; fi
        sleep 1
    done
    if kill -0 "$pid" 2>/dev/null; then kill -KILL "$pid"; fi
    wait "$pid" || true
    pid=""
    test "$(cat "$dir/user-setting.txt")" = keep
    test "$(cat "$work/SavedFiles/$id/project.txt")" = keep
    echo "Installed size $(du -sk "$app" | cut -f1) KiB"
    echo "PASS $id $version $(uname -m) digest, install, bundle, signature, startup and data retention"
}
python3 - "$ROOT/tests/stable-apps.json" > "$work/targets" <<'PY'
import json,sys
for app, item in json.load(open(sys.argv[1])).items():
    if 'macos' in item:
        print(app, item['version'], item['macos'], item.get('intel', ''))
PY
test -s "$work/targets"
failures=0
while read -r app_id tag sha intel_sha; do
    if [ "$(uname -m)" = x86_64 ] && [ -n "$intel_sha" ]; then sha="$intel_sha"; fi
    echo "Checking $app_id $tag"
    set +e
    (set -e; verify_app "$app_id" "$tag" "$sha")
    rc=$?
    set -e
    if [ "$rc" -ne 0 ]; then
        echo "::error::Verification failed for $app_id $tag, exit $rc"
        failures=$((failures + 1))
    fi
done < "$work/targets"
test "$failures" -eq 0
