# Builds the launcher in release mode and assembles the runnable bundle in dist/:
#   dist/ArtCraftStudio.exe
#   dist/apps/<id>/<id>.exe   (fetched by fetch-apps.ps1)
#   dist/LICENSES/*
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

$dist = Join-Path $root "dist"
# Never populate a fresh launcher with apps or remove existing installations.
New-Item -ItemType Directory -Force (Join-Path $dist "apps") | Out-Null

Push-Location (Join-Path $root "launcher")
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally { Pop-Location }

$targetExe = Join-Path $dist "ArtCraftStudio.exe"
$srcExe = Join-Path $root "launcher\target\release\ArtCraftStudio.exe"
try {
    Copy-Item $srcExe $dist -Force
} catch {
    $oldExe = Join-Path $dist "ArtCraftStudio.exe.old"
    if (Test-Path $oldExe) { Remove-Item $oldExe -Force -ErrorAction SilentlyContinue }
    Move-Item $targetExe $oldExe -Force
    Copy-Item $srcExe $dist -Force
}

# License notices (Apache-2.0 / MIT require shipping LICENSE + NOTICE files)
$lic = Join-Path $dist "LICENSES"
New-Item -ItemType Directory -Force $lic | Out-Null
Get-ChildItem (Join-Path $dist "apps") -Directory | ForEach-Object {
    $files = Get-ChildItem $_.FullName -File | Where-Object { $_.Name -match '^(LICENSE|NOTICE|COPYING)' }
    foreach ($f in $files) { Copy-Item $f.FullName (Join-Path $lic "$($_.Name)-$($f.Name)") -Force }
}
$rootLicenses = Join-Path $root "licenses"
if (Test-Path $rootLicenses) {
    Get-ChildItem $rootLicenses -File | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $lic $_.Name) -Force
    }
    $hopLic = Join-Path $rootLicenses "hop-LICENSE"
    $hopDir = Join-Path $dist "apps\hop"
    if ((Test-Path $hopLic) -and (Test-Path $hopDir)) {
        Copy-Item $hopLic (Join-Path $hopDir "LICENSE") -Force
    }
    # ScreenToGif publishes its license separately from the single-file portable ZIP.
    $screenDir = Join-Path $dist "apps\screentogif"
    if (Test-Path (Join-Path $screenDir "ScreenToGif.exe")) {
        Copy-Item (Join-Path $rootLicenses "screentogif-LICENSE.txt") (Join-Path $screenDir "LICENSE.txt") -Force
    }
}
foreach ($doc in @("LICENSE", "THIRD_PARTY_NOTICES.md")) {
    $docPath = Join-Path $root $doc
    if (Test-Path $docPath) { Copy-Item $docPath $dist -Force }
}
$distScripts = Join-Path $dist "scripts"
New-Item -ItemType Directory -Force $distScripts | Out-Null
Get-ChildItem (Join-Path $root "scripts") -File | ForEach-Object {
    Copy-Item $_.FullName $distScripts -Force
}
Copy-Item (Join-Path $root "registry.json") $dist -Force
Copy-Item (Join-Path $root "version.json") $dist -Force

# App-specific save directories are created by the launcher after installation.
New-Item -ItemType Directory -Force (Join-Path $dist "SavedFiles") | Out-Null

$oldExe = Join-Path $dist "ArtCraftStudio.exe.old"
if (Test-Path $oldExe) { Remove-Item $oldExe -Force -ErrorAction SilentlyContinue }

Write-Host "Bundle ready: $dist\ArtCraftStudio.exe"
