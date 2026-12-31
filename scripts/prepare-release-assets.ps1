# Prepares all release assets for uploading to https://github.com/gochujangs33-dot/Craft-Studio/releases
param([switch]$NoExplorer)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$releaseDir = Join-Path $root "release"
$uploadDir  = Join-Path $releaseDir "launcher-assets"

New-Item -ItemType Directory -Force $uploadDir | Out-Null

Write-Host "Preparing release assets for GitHub Releases..."

# 1. Launcher-only assets: the launcher's in-app self-update downloads exactly these names
#    (ArtCraftStudio.exe on Windows, ArtCraftStudio-macos-launcher.zip on macOS). The release
#    tag must be newer than the version in launcher/Cargo.toml of the installed launcher.
python (Join-Path $PSScriptRoot "package.py")
if ($LASTEXITCODE -ne 0) { throw "Launcher packaging failed" }
$launcherExe = Join-Path $releaseDir "ArtCraftStudio.exe"
if (Test-Path $launcherExe) {
    Copy-Item $launcherExe (Join-Path $uploadDir "ArtCraftStudio.exe") -Force
    Write-Host "[OK] Copied ArtCraftStudio.exe"
} else {
    Write-Warning "dist\ArtCraftStudio.exe not found: Windows launchers will not self-update to this release."
}
$macLauncher = Join-Path $releaseDir "ArtCraftStudio-macos-launcher.zip"
if (Test-Path $macLauncher) {
    Copy-Item $macLauncher (Join-Path $uploadDir "ArtCraftStudio-macos-launcher.zip") -Force
    Write-Host "[OK] Copied ArtCraftStudio-macos-launcher.zip"
} else {
    Write-Warning "ArtCraftStudio-macos-launcher.zip not found (run scripts/build-macos.sh on a Mac): Mac launchers will not self-update to this release."
}

# 2. Launcher-only portable ZIP
$launcherZip = Join-Path $releaseDir "ArtCraftStudio-portable-x64.zip"
if (Test-Path $launcherZip) {
    Copy-Item $launcherZip (Join-Path $uploadDir "ArtCraftStudio-portable-x64.zip") -Force
    Write-Host "[OK] Copied ArtCraftStudio-portable-x64.zip"
} else {
    Write-Warning "ArtCraftStudio-portable-x64.zip not found. Run scripts/package.ps1 first."
}

# 3. Keep the launcher version, per-app asset names and timestamp from the bundle.
$manifest = Join-Path $root "dist\version.json"
Copy-Item -LiteralPath $manifest -Destination (Join-Path $uploadDir "version.json") -Force
Write-Host "[OK] Copied version.json"

Write-Host ""
Write-Host "=========================================================="
Write-Host " All release assets are ready in: $uploadDir"
Write-Host " Upload these files to: https://github.com/gochujangs33-dot/Craft-Studio/releases"
Write-Host "=========================================================="
if (-not $NoExplorer) { explorer.exe $uploadDir }
