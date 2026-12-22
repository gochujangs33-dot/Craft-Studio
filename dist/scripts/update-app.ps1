# In-place Replacement Updater for ArtCraft apps
param(
    [Parameter(Mandatory=$true)]
    [string]$AppId,

    [Parameter(Mandatory=$true)]
    [string]$RepoUrl,

    [Parameter(Mandatory=$true)]
    [string]$DestDir,

    [string]$Arch = "x64",

    [string]$SuiteRepo = "gochujangs33-dot/Craft-Studio",

    # suite: the version the user published in the suite's version.json (default).
    # upstream: the original repository's latest release; the suite repo is not consulted.
    [ValidateSet("suite", "upstream")]
    [string]$Source = "suite"
)
$useSuite = ($Source -eq "suite")

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# The launcher parses PROGRESS lines from stdout as UTF-8; without this, Korean text is
# emitted in the OEM code page (CP949) and the launcher cannot read it.
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
$OutputEncoding = [System.Text.Encoding]::UTF8

# Enable TLS 1.2. Certificates are always verified: this script downloads executables, so
# accepting any certificate would let a network attacker swap them. curl.exe and .NET both use
# the Windows certificate store, so corporate / Zscaler roots installed there keep working.
[System.Net.ServicePointManager]::SecurityProtocol = [System.Net.SecurityProtocolType]::Tls12

# Returns $true if the URL is reachable, fetching only the first byte instead of the whole asset.
function Test-RemoteAsset([string]$Url) {
    $code = & curl.exe -s -L -r 0-0 -w "%{http_code}" "$Url" -o NUL --max-time 8
    return ($code -eq "200" -or $code -eq "206")
}

function Get-RemoteJson([string]$Url) {
    # 1. Try curl.exe first (uses the Windows certificate store)
    $tmpJson = Join-Path $env:TEMP ("artcraft_net_" + [System.Guid]::NewGuid().ToString("N") + ".json")
    try {
        & curl.exe -L -s --max-time 15 -A "ArtCraftStudio-Updater" "$Url" -o "$tmpJson"
        if ($LASTEXITCODE -eq 0 -and (Test-Path $tmpJson)) {
            $raw = Get-Content $tmpJson -Raw -Encoding UTF8 -ErrorAction SilentlyContinue
            if ($raw -and ($raw.Trim().StartsWith("{") -or $raw.Trim().StartsWith("["))) {
                $obj = $raw | ConvertFrom-Json -ErrorAction SilentlyContinue
                if ($obj) {
                    Remove-Item $tmpJson -Force -ErrorAction SilentlyContinue
                    return $obj
                }
            }
        }
    } catch {}
    finally {
        if (Test-Path $tmpJson) { Remove-Item $tmpJson -Force -ErrorAction SilentlyContinue }
    }

    # 2. Fallback to Invoke-RestMethod with TLS 1.2
    try {
        return (Invoke-RestMethod $Url -Headers @{ "User-Agent" = "ArtCraftStudio-Updater" } -TimeoutSec 15)
    } catch {
        return $null
    }
}

Write-Output "PROGRESS:5:업데이트 정보 확인 중..."

# Make sure destination exists
if (-not (Test-Path $DestDir)) {
    New-Item -ItemType Directory -Force $DestDir | Out-Null
}

$asset = $null
$downloadUrl = ""
$latestTag = "latest"
$zipName = ""
$expectedBytes = 0
$expectedDigest = ""

$repoPath = ($RepoUrl -replace '^https://github.com/', '')
Import-Module (Join-Path $PSScriptRoot "WindowsPackages.psm1") -Force

# Tier 0: Direct version.json manifest lookup from raw.githubusercontent.com (Immune to API rate limits!)
if (-not $downloadUrl -and $useSuite) {
    $vjson = Get-RemoteJson "https://raw.githubusercontent.com/$SuiteRepo/main/version.json"
    $bundled = $null
    $manifestPath = Join-Path $PSScriptRoot "version.json"
    if (Test-Path -LiteralPath $manifestPath) {
        $bundled = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
    }
    $vinfo = Select-ArtCraftManifestEntry $bundled.apps.$AppId $vjson.apps.$AppId
    if ($vinfo.version -and $vinfo.asset) {
        $tagCandidate = $vinfo.version
        $assetCandidate = $vinfo.asset
        
        $candUrls = @(
            "https://github.com/$repoPath/releases/download/v$tagCandidate/$assetCandidate",
            "https://github.com/$repoPath/releases/download/$tagCandidate/$assetCandidate",
            "https://github.com/$SuiteRepo/releases/download/v$tagCandidate/$assetCandidate",
            "https://github.com/$SuiteRepo/releases/download/$tagCandidate/$assetCandidate"
        )
        foreach ($u in $candUrls) {
            if (Test-RemoteAsset $u) {
                $downloadUrl = $u
                $latestTag = $tagCandidate
                $zipName = $assetCandidate
                Write-Output "PROGRESS:15:매니페스트 기반 직접 다운로드 채널 연결: $zipName (v$latestTag)"
                break
            }
        }
    }
}

# Tier 1: Direct repository releases (Prioritize user-specified / upstream repository $repoPath)
if (-not $downloadUrl -and $repoPath) {
    $rel = Get-RemoteJson "https://api.github.com/repos/$repoPath/releases/latest"
    if ($rel -and $rel.assets) {
        $latestTag = ($rel.tag_name -replace '^v', '')
        $asset = Select-ArtCraftWindowsAsset $rel.assets $AppId $latestTag $Arch
        if ($vinfo.version -and ($latestTag -as [version]) -lt ($vinfo.version -as [version])) {
            throw "Release $latestTag is older than the requested version $($vinfo.version)"
        }
        if ($asset) {
            Write-Output "PROGRESS:15:저장소 릴리스 패키지 발견: $($asset.name) (v$latestTag)"
            $downloadUrl = $asset.browser_download_url
            $zipName = $asset.name
            $expectedBytes = if ($asset.size) { [int64]$asset.size } else { 0 }
            $expectedDigest = $asset.digest
        }
    }
}

# Tier 2: Suite repository releases (if available)
if (-not $downloadUrl -and $SuiteRepo -and $useSuite) {
    $suiteRel = Get-RemoteJson "https://api.github.com/repos/$SuiteRepo/releases/latest"
    if ($suiteRel -and $suiteRel.assets) {
        $suiteAsset = $suiteRel.assets | Where-Object { 
            $_.name -like "$AppId-*.zip" -or $_.name -like "$AppId.zip" -or $_.name -like "$AppId-windows*.zip" -or $_.name -like "$AppId*.exe"
        } | Select-Object -First 1

        if ($suiteAsset) {
            Write-Output "PROGRESS:15:스위트 릴리스 패키지 발견: $($suiteAsset.name)"
            $downloadUrl = $suiteAsset.browser_download_url
            $zipName = $suiteAsset.name
            $expectedBytes = if ($suiteAsset.size) { [int64]$suiteAsset.size } else { 0 }
            $expectedDigest = $suiteAsset.digest
            if ($suiteAsset.name -match "$AppId-([0-9\.]+)") {
                $latestTag = $matches[1]
            } else {
                $latestTag = ($suiteRel.tag_name -replace '^v', '')
            }
        }
    }
}

# Tier 3: Direct standard asset probe fallbacks (bypasses rate limit if API returned 403)
if (-not $downloadUrl) {
    $fallbackAssets = @(
        "$AppId-windows-$Arch-portable.zip",
        "$AppId-windows-x64-portable.zip",
        "$AppId-windows.zip",
        "$AppId-windows-x64.exe"
    )
    $probeRepos = @($repoPath, $(if ($useSuite) { $SuiteRepo })) | Where-Object { $_ } | Select-Object -Unique
    foreach ($r in $probeRepos) {
        foreach ($fa in $fallbackAssets) {
            $testUrl = "https://github.com/$r/releases/latest/download/$fa"
            if (Test-RemoteAsset $testUrl) {
                $downloadUrl = $testUrl
                $zipName = $fa
                Write-Output "PROGRESS:15:직접 자산 프로브 연결 성공: $zipName"
                break
            }
        }
        if ($downloadUrl) { break }
    }
}

if (-not $downloadUrl) {
    [Console]::Error.WriteLine("GitHub에서 $AppId 릴리스 패키지 다운로드 URL을 찾을 수 없습니다.")
    exit 2
}

$job = [Guid]::NewGuid().ToString("N")
$tempDir = Join-Path $env:TEMP "ArtCraft_Update_$job"
New-Item -ItemType Directory -Path $tempDir | Out-Null
try {

    if (-not $zipName) {
        $zipName = "$AppId-$latestTag-windows-x64-portable.zip"
    }
    $zipPath = Join-Path $tempDir $zipName

    # Check local staged release assets first for instant testing
    $scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
    $localAssets = @(
        (Join-Path $scriptDir "..\release\upload_assets\$zipName"),
        (Join-Path $scriptDir "upload_assets\$zipName"),
        (Join-Path (Get-Location) "release\upload_assets\$zipName")
    )
    $foundLocal = $null
    foreach ($la in $localAssets) {
        if (Test-Path $la) { $foundLocal = $la; break }
    }

    if ($foundLocal) {
        Write-Output "PROGRESS:25:로컬 패키지 복사 중..."
        Copy-Item $foundLocal -Destination $zipPath -Force
        Write-Output "PROGRESS:75:다운로드 완료"
    } else {
        Write-Output "PROGRESS:20:다운로드 서버 연결 중..."
        $downloadOk = $false

        # Method 1: curl.exe in background with live progress tracking
        try {
            $pinfo = New-Object System.Diagnostics.ProcessStartInfo
            $pinfo.FileName = "curl.exe"
            $pinfo.Arguments = "-L --fail --max-time 300 -A ArtCraftStudio-Updater `"$downloadUrl`" -o `"$zipPath`""
            $pinfo.WindowStyle = [System.Diagnostics.ProcessWindowStyle]::Hidden
            $pinfo.CreateNoWindow = $true
            $pinfo.UseShellExecute = $false
            $proc = [System.Diagnostics.Process]::Start($pinfo)

            $lastReport = 20
            while (-not $proc.HasExited) {
                Start-Sleep -Milliseconds 350
                if (Test-Path $zipPath) {
                    $curLen = (Get-Item $zipPath).Length
                    if ($expectedBytes -gt 0) {
                        $pct = [math]::Floor(20 + ($curLen / $expectedBytes) * 55)
                    } else {
                        $mb = $curLen / 1MB
                        $pct = [math]::Min(72, [math]::Floor(20 + $mb * 4))
                    }
                    if ($pct -gt $lastReport) {
                        $lastReport = $pct
                        $mbGot = [math]::Round($curLen / 1MB, 1)
                        if ($expectedBytes -gt 0) {
                            $mbTot = [math]::Round($expectedBytes / 1MB, 1)
                            Write-Output "PROGRESS:${pct}:다운로드 중 ($mbGot MB / $mbTot MB)"
                        } else {
                            Write-Output "PROGRESS:${pct}:다운로드 중 ($mbGot MB)"
                        }
                    }
                }
            }
            $proc.WaitForExit()
            if ($proc.ExitCode -eq 0 -and (Test-Path $zipPath) -and (Get-Item $zipPath).Length -gt 1000) {
                $downloadOk = $true
                Write-Output "PROGRESS:75:다운로드 완료"
            }
        } catch {}

        # Method 2: Fallback to .NET WebClient
        if (-not $downloadOk) {
            Write-Output "PROGRESS:35:대체 다운로드 채널 연결 중..."
            try {
                $wc = New-Object System.Net.WebClient
                $wc.Headers.Add("User-Agent", "ArtCraftStudio-Updater")
                $wc.DownloadFile($downloadUrl, $zipPath)
                if ((Test-Path $zipPath) -and (Get-Item $zipPath).Length -gt 1000) {
                    $downloadOk = $true
                    Write-Output "PROGRESS:75:다운로드 완료"
                }
            } catch {
                Write-Error "다운로드 실패: $_"
                exit 3
            }
        }
    }

    if ($expectedBytes -gt 0 -and (Get-Item -LiteralPath $zipPath).Length -ne $expectedBytes) {
        throw "Incomplete download for $AppId"
    }
    if ($expectedDigest -like "sha256:*") {
        $sha = [System.Security.Cryptography.SHA256]::Create()
        $stream = [System.IO.File]::OpenRead($zipPath)
        try {
            $hash = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace("-", "")
            if ("sha256:$hash" -ne $expectedDigest) { throw "SHA256 mismatch for $AppId" }
        } finally {
            $stream.Dispose()
            $sha.Dispose()
        }
    }
    Write-Output "PROGRESS:80:프로그램 패키지 준비 중..."
    $extractDir = Join-Path $tempDir "extracted"
    New-Item -ItemType Directory -Force $extractDir | Out-Null
    if ($zipPath -match '\.exe$') {
        if ($AppId -eq "hop" -or $zipName -match 'setup|install') {
            Write-Output "PROGRESS:82:포터블 무설치 패키지 자동 압축 해제 중..."
            $installProc = Start-Process -FilePath $zipPath -ArgumentList "/S /D=$extractDir" -Wait -PassThru -NoNewWindow
            Start-Sleep -Seconds 1
            if (Test-Path (Join-Path $extractDir "uninstall.exe")) {
                Remove-Item (Join-Path $extractDir "uninstall.exe") -Force -ErrorAction SilentlyContinue
            }
            $realExe = Get-ChildItem -Path $extractDir -Filter "*.exe" | Where-Object { $_.Name -notmatch 'uninst|setup|crash|update' } | Select-Object -First 1
            if ($installProc.ExitCode -ne 0 -or -not $realExe) {
                throw "Could not extract $AppId"
            }
            if ($realExe.Name -ne "$AppId.exe") {
                Copy-Item $realExe.FullName (Join-Path $extractDir "$AppId.exe") -Force
            }
        } else {
            Copy-Item $zipPath (Join-Path $extractDir "$AppId.exe") -Force
        }
    } else {
        # Use the overload shared by Windows PowerShell 5.1 and PowerShell 7.
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [System.IO.Compression.ZipFile]::ExtractToDirectory($zipPath, $extractDir)
    }

    # Flatten if single subfolder exists inside zip
    $items = Get-ChildItem $extractDir
    $sourceDir = $extractDir
    if ($items.Count -eq 1 -and $items[0].PSIsContainer) {
        $sourceDir = $items[0].FullName
    }

    if (-not (Test-ArtCraftWindowsExecutable (Join-Path $sourceDir "$AppId.exe"))) {
        throw "Missing or incomplete $AppId.exe in downloaded package"
    }
    Write-Output "PROGRESS:88:교체 준비 중..."
    # Running copies of the app are never killed (that would discard unsaved work, including
    # instances started outside the launcher). A file locked by a running process is renamed
    # instead (Windows allows renaming an exe in use) and the new file takes its place: open
    # windows keep working and the new version starts next time.
    $stamp = Get-Date -Format "yyyyMMddHHmmss"
    # Leftovers from earlier updates whose process has since exited can go now.
    Get-ChildItem $DestDir -Recurse -File -Force -Filter "*.old-*" -ErrorAction SilentlyContinue |
        Remove-Item -Force -ErrorAction SilentlyContinue

    function Copy-InPlace([string]$From, [string]$To) {
        $parent = Split-Path $To -Parent
        if (-not (Test-Path -LiteralPath $parent)) { New-Item -ItemType Directory -Force $parent | Out-Null }
        try {
            Copy-Item -LiteralPath $From -Destination $To -Force -ErrorAction Stop
        } catch {
            if (-not (Test-Path -LiteralPath $To)) { throw }
            Move-Item -LiteralPath $To -Destination "$To.old-$stamp" -Force -ErrorAction Stop
            Copy-Item -LiteralPath $From -Destination $To -Force -ErrorAction Stop
        }
    }

    function Copy-TreeInPlace([string]$FromDir, [string]$ToDir) {
        $root = (Resolve-Path -LiteralPath $FromDir).Path.TrimEnd('')
        Get-ChildItem -LiteralPath $root -Recurse -File -Force | ForEach-Object {
            Copy-InPlace $_.FullName (Join-Path $ToDir $_.FullName.Substring($root.Length + 1))
        }
    }

    Write-Output "PROGRESS:92:기존 바이너리 임시 안전 백업 중..."
    $bakDir = Join-Path $env:TEMP "ArtCraft_Backup_$job"
    New-Item -ItemType Directory -Path $bakDir | Out-Null
    try {
        if (Test-Path $DestDir) {
            Get-ChildItem $DestDir -Force | ForEach-Object {
                Copy-Item $_.FullName -Destination $bakDir -Recurse -Force -ErrorAction Stop
            }
        }
    } catch {
        # Without a complete backup a failed replacement could not be rolled back: stop before
        # touching the installed files.
        Remove-Item $bakDir -Recurse -Force -ErrorAction SilentlyContinue
        [Console]::Error.WriteLine("백업에 실패해 업데이트를 중단했습니다. 설치된 파일은 그대로입니다: $_")
        exit 5
    }

    Write-Output "PROGRESS:95:최신 프로그램 동일 위치 안전 교체 (In-place)..."
    try {
        Copy-TreeInPlace $sourceDir $DestDir
        # Update version stamp
        Set-Content (Join-Path $DestDir ".version") $latestTag -NoNewline
        # Clean up backup on success
        Remove-Item $bakDir -Recurse -Force -ErrorAction SilentlyContinue
    } catch {
        $replaceError = $_
        Write-Output "PROGRESS:95:교체 오류 발생! 이전 버전으로 롤백 중..."
        try {
            Copy-TreeInPlace $bakDir $DestDir
            Remove-Item -LiteralPath $bakDir -Recurse -Force -ErrorAction SilentlyContinue
            [Console]::Error.WriteLine("교체에 실패해 이전 버전으로 되돌렸습니다: $replaceError")
        } catch {
            [Console]::Error.WriteLine("교체에 실패했고 롤백도 완료하지 못했습니다. 백업 위치: $bakDir ($replaceError / $_)")
        }
        exit 4
    }

} finally {
    # Keep an unrecovered backup separate. Downloads and extracted files are disposable.
    Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Output "PROGRESS:100:v$latestTag 교체 완료"
exit 0
