#!/bin/sh
# Offline regression test for architecture and asset names. Stop before the real DMG step.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export TMPDIR="$WORK"
check_asset() {
    arch=$1
    id=$2
    version=$3
    expected=$4
    mkdir -p "$WORK/apps/$id"
    # The installer probes the URL with curl, then downloads it with a second call.
    # Supply a positive probe and reject the simulated download so nothing is mounted.
    (
        uname() { echo "$arch"; }
        curl() {
            case "$*" in
                *' -r 0-0 '*)
                    for arg in "$@"; do
                        case "$arg" in https://*) printf '%s\n' "$arg" > "$WORK/url" ;; esac
                    done
                    echo 206 ;;
                *) return 1 ;;
            esac
        }
        set -- "$id" "https://github.com/owner/$id" "$WORK/apps/$id" suite "$version" upstream
        . "$ROOT/scripts/update-app.sh"
    ) >/dev/null 2>&1 && return 1 || code=$?
    test "$code" -eq 3
    test "$(cat "$WORK/url")" = "https://github.com/owner/$id/releases/download/v$version/$expected"
}
check_asset arm64 subtitleedit 5.5.0 SubtitleEdit-macOS-ARM64.dmg
check_asset x86_64 subtitleedit 5.5.0 SubtitleEdit-macOS-x64.dmg
check_asset arm64 hop 0.5.6 HOP-macos-arm64.dmg
check_asset x86_64 hop 0.5.6 HOP-macos-x64.dmg
# All current cross-platform upgrades must select the pinned universal build.
python3 - "$ROOT/tests/stable-apps.json" > "$WORK/targets" <<'PY'
import json,sys
for app, item in json.load(open(sys.argv[1])).items():
    if 'macos' in item and 'intel' not in item:
        print(app, item['version'])
PY
test -s "$WORK/targets"
while read -r id version; do
    for cpu in arm64 x86_64; do
        check_asset "$cpu" "$id" "$version" "$id-$version-macos-universal.dmg"
    done
done < "$WORK/targets"
echo "macOS asset selection passed"
