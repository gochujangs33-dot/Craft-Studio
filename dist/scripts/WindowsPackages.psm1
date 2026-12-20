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

# Reject empty or truncated executables before changing the live installation.
function Test-ArtCraftWindowsExecutable([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $false }
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($Path))
    try {
        $stream = $reader.BaseStream
        if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d) { return $false }
        $stream.Position = 60
        $offset = $reader.ReadInt32()
        if ($offset -lt 64 -or $offset -gt $stream.Length - 24) { return $false }
        $stream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550) { return $false }
        $stream.Position = $offset + 6
        $sections = $reader.ReadUInt16()
        $stream.Position = $offset + 20
        $table = $offset + 24 + $reader.ReadUInt16()
        if ($sections -lt 1 -or $table + 40 * $sections -gt $stream.Length) { return $false }
        for ($index = 0; $index -lt $sections; $index++) {
            $stream.Position = $table + 40 * $index + 16
            $length = [long]$reader.ReadUInt32()
            $start = [long]$reader.ReadUInt32()
            if ($start + $length -gt $stream.Length) { return $false }
        }
        return $true
    } finally { $reader.Dispose() }
}

Export-ModuleMember -Function Get-ArtCraftPortableName, Select-ArtCraftWindowsAsset, Select-ArtCraftManifestEntry, Test-ArtCraftWindowsExecutable
