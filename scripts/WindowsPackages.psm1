# Exact GUI packages for projects that publish other tools or installers in the same release.
function Get-ArtCraftPortableName([string]$AppId, [string]$Version, [string]$Arch) {
    switch ($AppId) {
        "subtitleedit" { "SubtitleEdit-Windows-$Arch.zip" }
        "screentogif"  { "ScreenToGif.$Version.Portable.$Arch.zip" }
    }
}

function Select-ArtCraftWindowsAsset([object[]]$Assets, [string]$AppId, [string]$Version, [string]$Arch) {
    $exactName = Get-ArtCraftPortableName $AppId $Version $Arch
    if ($exactName) {
        $asset = $Assets | Where-Object { $_.name -eq $exactName } | Select-Object -First 1
        if (-not $asset) { throw "No matching Windows portable package: $exactName" }
        return $asset
    }

    foreach ($pattern in @("*-windows-$Arch-portable.zip", "*windows*.zip", "*windows*$Arch*.exe", "*windows*.exe", "*.exe")) {
        $asset = $Assets | Where-Object { $_.name -like $pattern } | Select-Object -First 1
        if ($asset) { return $asset }
    }
}

# Keep the version and filename paired. A stale manifest on main must not
# downgrade an app shipped by a newer launcher, even on a fresh installation.
function Select-ArtCraftManifestEntry($Bundled, $Remote) {
    if (-not $Bundled.version -or -not $Bundled.asset) { return $Remote }
    if (-not $Remote.version -or -not $Remote.asset) { return $Bundled }
    $localVersion = $Bundled.version.TrimStart('v') -as [version]
    $remoteVersion = $Remote.version.TrimStart('v') -as [version]
    if ($remoteVersion -and $remoteVersion -gt $localVersion) { return $Remote }
    return $Bundled
}

Export-ModuleMember -Function Get-ArtCraftPortableName, Select-ArtCraftWindowsAsset, Select-ArtCraftManifestEntry
