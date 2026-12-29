# Downloads the official Windows portable builds of every Craft app listed in
# registry.json from GitHub Releases (storytold/*) and extracts them into dist/apps/<id>/.
param(
    [string]$Arch = "x64",
    [switch]$Force,
    [string]$App = ""
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# Enable TLS 1.2
[System.Net.ServicePointManager]::SecurityProtocol = [System.Net.SecurityProtocolType]::Tls12

$root     = if ($PSScriptRoot) { Split-Path $PSScriptRoot -Parent } else { (Get-Location).Path }
$regPath  = Join-Path $root "registry.json"
$registry = Get-Content $regPath -Raw -Encoding UTF8 | ConvertFrom-Json
$appsDir  = Join-Path $root "dist\apps"
$vjsonPath = Join-Path $root "version.json"
New-Item -ItemType Directory -Force $appsDir | Out-Null

Import-Module (Join-Path $PSScriptRoot "WindowsPackages.psm1") -Force
$updatedVersions = @{}
$updatedAssets = @{}

foreach ($entry in $registry.apps) {
    $id   = $entry.id
    if ($id -in @("aicraft", "cinemacraft", "cardcraft") -or $entry.web_app -or ($App -and $id -ne $App)) { continue }
    $dest = Join-Path $appsDir $id

    $repo = ($entry.repo -replace '^https://github.com/', '')
    
    # 1. Direct redirect inspection (Bypasses GitHub API rate limits completely)
    $latestTag = ""
    $effUrl = & curl.exe -s -I -L -o NUL -w "%{url_effective}" "https://github.com/$repo/releases/latest"
    if ($effUrl -match '/tag/(v?[0-9\.]+)') {
        $latestTag = ($Matches[1] -replace '^v', '')
    }

    # Fallback to API if redirect inspection failed
    if (-not $latestTag) {
        $tmp = Join-Path $env:TEMP ("gh_fetch_" + [System.Guid]::NewGuid().ToString("N") + ".json")
        & curl.exe -s -L -H "User-Agent: ArtCraftStudio" "https://api.github.com/repos/$repo/releases/latest" -o $tmp
        if (Test-Path $tmp) {
            $raw = Get-Content $tmp -Raw -Encoding UTF8
            $rel = $raw | ConvertFrom-Json
            if ($rel -and $rel.tag_name) {
                $latestTag = ($rel.tag_name -replace '^v', '')
            }
            Remove-Item $tmp -Force -ErrorAction SilentlyContinue
        }
    }

    if (-not $latestTag) {
        Write-Warning "[skip] $id could not resolve latest version from $repo"
        continue
    }

    $verFile = Join-Path $dest ".version"
    $currentVer = if (Test-Path $verFile) { (Get-Content $verFile -Raw).Trim() } else { "" }

    # Use the same validated, temporary download and in-place replacement as the GUI.
    $exe = if ($entry.exe) { $entry.exe } else { "$id.exe" }
    if (-not $Force -and $currentVer -eq $latestTag -and (Test-ArtCraftWindowsExecutable (Join-Path $dest $exe))) {
        Write-Host "[skip] $id is already at latest v$latestTag"
    } else {
        & (Join-Path $PSScriptRoot "update-app.ps1") -AppId $id -RepoUrl $entry.repo -DestDir $dest -Arch $Arch -Source upstream
        if ($LASTEXITCODE -ne 0) { throw "Failed to install $id" }
    }
    $installed = (Get-Content -LiteralPath $verFile -Raw).Trim()
    $updatedVersions[$id] = $installed
    $assetName = Get-ArtCraftPortableName $id $installed $Arch
    if ($assetName) { $updatedAssets[$id] = $assetName }
}

# Update version.json with latest versions
if ($updatedVersions.Count -gt 0 -and (Test-Path $vjsonPath)) {
    try {
        $vjson = Get-Content $vjsonPath -Raw -Encoding UTF8 | ConvertFrom-Json
        $vjson.updated_at = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        foreach ($prop in $vjson.apps.PSObject.Properties) {
            if ($updatedVersions.ContainsKey($prop.Name)) {
                $prop.Value.version = $updatedVersions[$prop.Name]
                if ($updatedAssets.ContainsKey($prop.Name)) {
                    $prop.Value.asset = $updatedAssets[$prop.Name]
                } elseif ($prop.Name -eq "hop") {
                    $prop.Value.asset = "HOP-windows-$Arch.exe"
                } else {
                    $prop.Value.asset = "$($prop.Name)-$($updatedVersions[$prop.Name])-windows-$Arch-portable.zip"
                }
            }
        }
        [IO.File]::WriteAllText($vjsonPath, ($vjson | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
        Write-Host "[ ok ] Updated version.json" -ForegroundColor Green
    } catch { throw "Could not update version.json: $_" }
}
