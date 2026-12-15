# Offline checks for the asset names used by both the launcher and fetch-apps.ps1.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Import-Module (Join-Path $root "scripts\WindowsPackages.psm1") -Force
$versions = (Get-Content (Join-Path $root "version.json") -Encoding UTF8 -Raw | ConvertFrom-Json).apps

foreach ($id in @("subtitleedit", "screentogif")) {
    $version = $versions.$id.version
    $expected = $versions.$id.asset
    $alternatives = @(
        @{ name = "SeConv-Windows-x64.zip" }
        @{ name = "SubtitleEdit-Windows-ARM64.zip" }
        @{ name = "SubtitleEdit-Windows-x64-Setup.exe" }
        @{ name = "ScreenToGif.$version.Light.Portable.x64.zip" }
        @{ name = "ScreenToGif.$version.Portable.x86.zip" }
    )
    $assets = $alternatives + @{ name = $expected }
    $selected = Select-ArtCraftWindowsAsset $assets $id $version "x64"
    if ($selected.name -cne $expected) { throw "Wrong GUI package selected for $id" }
    $rejected = $false
    try {
        $null = Select-ArtCraftWindowsAsset $alternatives $id $version "x64"
    } catch {
        if ($_.Exception.Message -notlike "No matching Windows portable package:*") { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw "Unexpected fallback package for $id" }
}

$craft = @(
    @{ name = "photocraft-1.0-windows-arm64-portable.zip" }
    @{ name = "photocraft-1.0-windows-x64-portable.zip" }
)
$selected = Select-ArtCraftWindowsAsset $craft "photocraft" "1.0" "x64"
if ($selected.name -ne $craft[1].name) { throw "Standard Craft package selection failed" }
$new = @{ version = "0.65.0"; asset = "solidcraft-0.65.0.zip" }
$old = @{ version = "0.63.0"; asset = "solidcraft-0.63.0.zip" }
foreach ($pair in @(@($new, $old), @($old, $new), @($null, $new), @($new, $null))) {
    $preferred = Select-ArtCraftManifestEntry $pair[0] $pair[1]
    if ($preferred.asset -ne $new.asset -or $preferred.version -ne $new.version) {
        throw "Inconsistent version or package name"
    }
}
Write-Host "Windows package selection and manifest precedence passed"
