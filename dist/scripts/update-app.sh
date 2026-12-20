#!/bin/sh
# In-place Replacement Updater for ArtCraft apps on macOS / Linux

APP_ID="$1"
REPO_URL="$2"
DEST_DIR="$3"
SUITE_REPO="${4:-gochujangs33-dot/Craft-Studio}"
TARGET_VER="${5:-}"
# suite: the version the user published in the suite's version.json (default).
# upstream: the original repository's release; the suite repo is not consulted.
SOURCE="${6:-suite}"

if [ -z "$APP_ID" ] || [ -z "$DEST_DIR" ]; then
    echo "Usage: update-app.sh <AppId> <RepoUrl> <DestDir> [SuiteRepo] [TargetVersion] [suite|upstream]"
    exit 1
fi
if [ "$SOURCE" = "upstream" ]; then
    SUITE_REPO=""
fi

echo "PROGRESS:5:업데이트 정보 확인 중..."

# Ensure destination directory is writable, fallback to user Application Support if needed
if [ -n "$HOME" ]; then
    USER_APP_DIR="${HOME}/Library/Application Support/ArtCraftStudio/apps/${APP_ID}"
    if [ ! -w "$DEST_DIR" ] && [ ! -w "$(dirname "$DEST_DIR")" ]; then
        mkdir -p "$USER_APP_DIR" 2>/dev/null || true
        if [ -w "$USER_APP_DIR" ]; then
            DEST_DIR="$USER_APP_DIR"
        fi
    fi
fi
mkdir -p "$DEST_DIR" 2>/dev/null || true

# Private, unpredictable work directories: mktemp -d always creates a fresh mode-0700
# directory (independent of umask, so installed files keep their normal permissions).
# Fixed names under the shared /tmp let another local user pre-create them and swap the
# files that get installed or restored.
TMP_BASE="${TMPDIR:-/tmp}"
TMP_DIR=$(mktemp -d "${TMP_BASE%/}/ArtCraft_Update_${APP_ID}.XXXXXX") || {
    echo "ERROR: 임시 폴더를 만들 수 없습니다." >&2
    exit 3
}
trap 'rm -rf "$TMP_DIR"' EXIT

DOWNLOAD_URL=""
LATEST_TAG="${TARGET_VER:-latest}"

# Tier 0: Direct manifest version.json lookup from raw.githubusercontent.com (Immune to API rate limits!)
VJSON=""
if [ -n "$SUITE_REPO" ] && [ -z "$TARGET_VER" ]; then
    VJSON=$(curl -L -s --max-time 10 -A "ArtCraftStudio-Updater" "https://raw.githubusercontent.com/${SUITE_REPO}/main/version.json" 2>/dev/null || true)
fi
APP_VER=""
if [ -n "$TARGET_VER" ]; then
    APP_VER="$TARGET_VER"
    LATEST_TAG="$TARGET_VER"
elif [ -n "$VJSON" ]; then
    APP_VER=$(echo "$VJSON" | grep -A 5 "\"${APP_ID}\":" | grep -o '"version": *"[^"]*"' | head -n 1 | sed -E 's/.*"([^"]+)".*/\1/' || true)
    if [ -n "$APP_VER" ]; then
        LATEST_TAG="$APP_VER"
    fi
fi

M_ARCH=$(uname -m 2>/dev/null || echo "arm64")
case "$M_ARCH" in
    arm64|aarch64) HOP_ARCH=arm64; SE_ARCH=ARM64; ARCH_MATCH='arm64|aarch64' ;;
    *) HOP_ARCH=x64; SE_ARCH=x64; ARCH_MATCH='x64|x86_64' ;;
esac

if [ -n "$APP_VER" ]; then
    REPO_PATH=$(echo "$REPO_URL" | sed 's|^https://github.com/||')
    
    case "$APP_ID" in
        hop) PRIMARY_DMG="HOP-macos-$HOP_ARCH.dmg" ;;
        subtitleedit) PRIMARY_DMG="SubtitleEdit-macOS-$SE_ARCH.dmg" ;;
        *) PRIMARY_DMG="${APP_ID}-${APP_VER}-macos-universal.dmg" ;;
    esac
    # POSIX sh only (the launcher runs this with `sh`, which is not always bash): no arrays.
    # Probe with a 1-byte range request instead of starting a full multi-hundred-MB download.
    for cand in \
        "https://github.com/${REPO_PATH}/releases/download/v${APP_VER}/${PRIMARY_DMG}" \
        "https://github.com/${REPO_PATH}/releases/download/v${APP_VER}/${APP_ID}-${APP_VER}-macos-${M_ARCH}.dmg" \
        "https://github.com/${REPO_PATH}/releases/download/v${APP_VER}/${APP_ID}-macos-universal.dmg" \
        "https://github.com/${REPO_PATH}/releases/download/v${APP_VER}/${APP_ID}-macos-${M_ARCH}.dmg" \
        "https://github.com/${REPO_PATH}/releases/download/${APP_VER}/${APP_ID}-${APP_VER}-macos-universal.dmg" \
        "https://github.com/${REPO_PATH}/releases/download/${APP_VER}/${APP_ID}-${APP_VER}-macos-${M_ARCH}.dmg" \
        "https://github.com/${REPO_PATH}/releases/latest/download/${APP_ID}-macos-universal.dmg" \
        "https://github.com/${REPO_PATH}/releases/latest/download/${APP_ID}-macos-${M_ARCH}.dmg"
    do
        HTTP_CODE=$(curl -s -r 0-0 -o /dev/null -w "%{http_code}" -L --max-time 8 "$cand" 2>/dev/null || true)
        if [ "$HTTP_CODE" = "200" ] || [ "$HTTP_CODE" = "206" ]; then
            DOWNLOAD_URL="$cand"
            echo "PROGRESS:15:매니페스트 기반 직접 다운로드 채널 연결: v${LATEST_TAG}"
            break
        fi
    done
fi

# 1. Check user suite repo releases
if [ -z "$DOWNLOAD_URL" ] && [ -n "$SUITE_REPO" ]; then
    SUITE_JSON=$(curl -L -s --max-time 15 -A "ArtCraftStudio-Updater" "https://api.github.com/repos/${SUITE_REPO}/releases/latest" 2>/dev/null || true)
    APP_PKG=$(echo "$SUITE_JSON" | grep -o '"browser_download_url": *"[^"]*"' | sed -E 's/.*"([^"]+)".*/\1/' | grep -iE "${APP_ID}.*(macos|darwin).*\.dmg" | head -n 1 || true)
    if [ -z "$APP_PKG" ]; then
        APP_PKG=$(echo "$SUITE_JSON" | grep -o '"browser_download_url": *"[^"]*"' | sed -E 's/.*"([^"]+)".*/\1/' | grep -iE "${APP_ID}.*(macos|darwin|universal).*\.(zip|dmg|tar\.gz)" | head -n 1 || true)
    fi
    DOWNLOAD_URL="$APP_PKG"
fi

# 2. Fallback to upstream repository releases
if [ -z "$DOWNLOAD_URL" ] && [ -n "$REPO_URL" ]; then
    REPO_PATH=$(echo "$REPO_URL" | sed 's|^https://github.com/||')
    UPSTREAM_JSON=$(curl -L -s --max-time 15 -A "ArtCraftStudio-Updater" "https://api.github.com/repos/${REPO_PATH}/releases/latest" 2>/dev/null || true)
    LATEST_TAG=$(echo "$UPSTREAM_JSON" | grep -o '"tag_name": *"[^"]*"' | head -n 1 | sed -E 's/.*"v?([^"]*)".*/\1/')
    
    # Exclude CLI archives and disk images for the other CPU.
    URLS=$(echo "$UPSTREAM_JSON" | grep -o '"browser_download_url": *"[^"]*"' | sed -E 's/.*"([^"]+)".*/\1/' | grep -iv -- '-cli-' || true)
    APP_PKG=$(echo "$URLS" | grep -iE "(macos|darwin).*($ARCH_MATCH|universal).*\.dmg$" | head -n 1 || true)
    if [ -z "$APP_PKG" ]; then
        APP_PKG=$(echo "$URLS" | grep -iE "(macos|darwin).*($ARCH_MATCH|universal).*\.(zip|tar\.gz)$" | head -n 1 || true)
    fi
    DOWNLOAD_URL="$APP_PKG"
fi

if [ -z "$DOWNLOAD_URL" ]; then
    echo "ERROR: GitHub에서 ${APP_ID} macOS 릴리스 패키지를 찾을 수 없습니다." >&2
    exit 2
fi

echo "PROGRESS:20:다운로드 서버 연결 중..."
ARCHIVE_PATH="${TMP_DIR}/package.archive"

# Download using curl
echo "PROGRESS:25:다운로드 중..."
if ! curl -fL --max-time 300 -A "ArtCraftStudio-Updater" "$DOWNLOAD_URL" -o "$ARCHIVE_PATH" || [ ! -s "$ARCHIVE_PATH" ]; then
    echo "ERROR: 패키지 다운로드 실패" >&2
    exit 3
fi
echo "PROGRESS:75:다운로드 완료"

echo "PROGRESS:80:압축 파일 해제 중..."
EXTRACT_DIR="${TMP_DIR}/extracted"
mkdir -p "$EXTRACT_DIR"

if echo "$DOWNLOAD_URL" | grep -qi '\.zip$'; then
    unzip -q -o "$ARCHIVE_PATH" -d "$EXTRACT_DIR" || exit 3
elif echo "$DOWNLOAD_URL" | grep -qi '\.tar\.gz$'; then
    tar -xzf "$ARCHIVE_PATH" -C "$EXTRACT_DIR" || exit 3
elif echo "$DOWNLOAD_URL" | grep -qi '\.dmg$'; then
    # Mount DMG and copy application bundle
    MOUNT_POINT="${TMP_DIR}/dmg_mount"
    mkdir -p "$MOUNT_POINT"
    hdiutil attach "$ARCHIVE_PATH" -mountpoint "$MOUNT_POINT" -nobrowse -noautoopen -quiet || exit 3
    copied=0
    cp -R "$MOUNT_POINT"/*.app "$EXTRACT_DIR"/ && copied=1
    hdiutil detach "$MOUNT_POINT" -force -quiet 2>/dev/null || true
    [ "$copied" = 1 ] || exit 3
fi

if [ "$(uname -s)" = Darwin ]; then
    # A directory named *.app is insufficient. Verify its actual entry point before replacement.
    bundle=$(find "$EXTRACT_DIR" -type d -name '*.app' -prune -print | head -n 1)
    [ -n "$bundle" ] || { echo "No macOS app in package." >&2; exit 3; }
    executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$bundle/Contents/Info.plist") || exit 3
    case "$executable" in ""|*/*) echo "Invalid app executable name." >&2; exit 3 ;; esac
    binary="$bundle/Contents/MacOS/$executable"
    if [ ! -s "$binary" ] || [ ! -x "$binary" ] || ! lipo "$binary" -verify_arch "$M_ARCH"; then
        echo "Missing or incompatible macOS executable for $M_ARCH." >&2
        exit 3
    fi
fi

echo "PROGRESS:90:기존 앱 안전 백업 중..."
BACKUP_DIR=$(mktemp -d "${TMP_BASE%/}/ArtCraft_Backup_${APP_ID}.XXXXXX") || {
    echo "백업 폴더를 만들 수 없어 업데이트를 중단했습니다. 설치된 파일은 그대로입니다." >&2
    exit 5
}
if [ -d "$DEST_DIR" ] && [ -n "$(ls -A "$DEST_DIR" 2>/dev/null)" ]; then
    # Without a complete backup a failed replacement could not be rolled back: stop first.
    if ! cp -R "$DEST_DIR"/. "$BACKUP_DIR"/; then
        rm -rf "$BACKUP_DIR" 2>/dev/null || true
        echo "백업에 실패해 업데이트를 중단했습니다. 설치된 파일은 그대로입니다." >&2
        exit 5
    fi
fi

echo "PROGRESS:95:최신 프로그램 동일 위치 안전 교체..."
SOURCE_DIR="$EXTRACT_DIR"
# If single directory inside and NOT a .app bundle, flatten
SUB_ITEM=$(find "$EXTRACT_DIR" -mindepth 1 -maxdepth 1 2>/dev/null | head -n 1)
SUB_COUNT=$(find "$EXTRACT_DIR" -mindepth 1 -maxdepth 1 2>/dev/null | wc -l | tr -d ' ')
if [ "$SUB_COUNT" = "1" ] && [ -d "$SUB_ITEM" ] && ! echo "$SUB_ITEM" | grep -qi '\.app$'; then
    SOURCE_DIR="$SUB_ITEM"
fi

mkdir -p "$DEST_DIR" 2>/dev/null || true
# Clean old .app bundle to prevent directory nesting collision
rm -rf "$DEST_DIR"/*.app 2>/dev/null || true
if ! cp -R "$SOURCE_DIR"/. "$DEST_DIR"/; then
    echo "PROGRESS:95:교체 오류 발생! 이전 버전으로 롤백 중..."
    if cp -R "$BACKUP_DIR"/. "$DEST_DIR"/; then
        echo "교체에 실패해 이전 버전으로 되돌렸습니다." >&2
    else
        echo "교체에 실패했고 롤백도 완료하지 못했습니다. 백업 위치: $BACKUP_DIR" >&2
    fi
    exit 4
fi

# Remove quarantine attributes and grant execute permissions
xattr -cr "$DEST_DIR" 2>/dev/null || true
xattr -dr com.apple.quarantine "$DEST_DIR" 2>/dev/null || true


# Re-sign app bundles with ad-hoc signature so macOS Gatekeeper and AMFI allow instant launch without crashing
if command -v codesign >/dev/null 2>&1; then
    for app_item in "$DEST_DIR"/*.app "$DEST_DIR"/*/*.app; do
        if [ -d "$app_item" ] && ! codesign --verify --deep "$app_item" 2>/dev/null; then
            codesign --force --deep --sign - "$app_item" 2>/dev/null || true
        fi
    done
fi

if [ -n "$LATEST_TAG" ] && [ "$LATEST_TAG" != "latest" ]; then
    printf "%s" "$LATEST_TAG" > "${DEST_DIR}/.version"
fi

# Cleanup
rm -rf "$TMP_DIR" 2>/dev/null || true
rm -rf "$BACKUP_DIR" 2>/dev/null || true

echo "PROGRESS:100:v${LATEST_TAG} 교체 완료"
exit 0
