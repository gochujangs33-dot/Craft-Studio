# Exercise only the checksum-pinned x64 packages. Never run an installed user copy.
param([string]$ArchiveDirectory)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$versions = (Get-Content -LiteralPath "$root/version.json" -Raw -Encoding UTF8 | ConvertFrom-Json).apps
$catalog = (Get-Content -LiteralPath "$root/registry.json" -Raw -Encoding UTF8 | ConvertFrom-Json).apps
$pins = Get-Content -LiteralPath "$PSScriptRoot/stable-apps.json" -Raw -Encoding UTF8 | ConvertFrom-Json
Import-Module "$root/scripts/WindowsPackages.psm1" -Force
Add-Type -AssemblyName System.IO.Compression.FileSystem
$work = Join-Path ([IO.Path]::GetTempPath()) ('ArtCraft-Smoke-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$profileDir = Join-Path $work 'profile'
$env:USERPROFILE = $env:HOME = $profileDir
$env:APPDATA = Join-Path $profileDir 'AppData/Roaming'
$env:LOCALAPPDATA = Join-Path $profileDir 'AppData/Local'
New-Item -ItemType Directory -Path $env:APPDATA,$env:LOCALAPPDATA,"$profileDir/Documents","$profileDir/Pictures" | Out-Null
$failed = @()
foreach ($item in $pins.PSObject.Properties) {
    $id = $item.Name
    $v = $versions.$id
    $pin = $item.Value
    $entry = $catalog | Where-Object id -eq $id
    if ($v.version -ne $pin.version -or !$entry.repo -or $id -notmatch '^[a-z]+$') { throw "Invalid pin $id" }
    $asset = $v.asset
    $expected = if ($id -eq 'screentogif') { "ScreenToGif.$($pin.version).Portable.x64.zip" } else { "$id-$($pin.version)-windows-x64-portable.zip" }
    if ($asset -cne $expected) { throw "Incorrect asset $asset" }
    $tag = if ($id -eq 'screentogif') { $pin.version } else { 'v' + $pin.version }
    $proc = $null
    try {
        if ($ArchiveDirectory) {
            $zip = Join-Path $ArchiveDirectory $asset
        } else {
            $zip = Join-Path $work $asset
            & curl.exe -fLsS --retry 3 --max-time 420 --proto '=https' --proto-redir '=https' -o $zip "$($entry.repo)/releases/download/$tag/$asset"
            if ($LASTEXITCODE) { throw "Download failed: $id" }
        }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash -ne $pin.windows) { throw "Hash mismatch: $id" }
        $dir = Join-Path $work $id
        [IO.Compression.ZipFile]::ExtractToDirectory($zip,$dir)
        $file = Get-ChildItem -LiteralPath $dir -File -Recurse -Filter "$id.exe"
        if (@($file).Count -ne 1 -or !(Test-ArtCraftWindowsExecutable $file.FullName)) { throw "Invalid GUI: $id" }
        $cwd = Join-Path $work "SavedFiles/$id"
        New-Item -ItemType Directory -Path $cwd | Out-Null
        Set-Content -LiteralPath "$cwd/retained.txt" -Value 'keep' -NoNewline
        $processPath = $file.FullName
        $proc = Start-Process -FilePath $processPath -WorkingDirectory $cwd -PassThru -WindowStyle Hidden -RedirectStandardError "$work/$id.err" -RedirectStandardOutput "$work/$id.out"
        # A GPU fallback may start another instance and then exit successfully.
        # Follow only the same executable in this run's unique extraction folder.
        $restarts = 0
        while ($proc.WaitForExit(8000)) {
            if ($proc.ExitCode -ne 0 -or $restarts -ge 4) {
                throw "$id quit too early. Exit code $($proc.ExitCode)"
            }
            $replacement = $null
            for ($attempt = 0; $attempt -lt 10 -and !$replacement; $attempt++) {
                Start-Sleep -Milliseconds 250
                $replacement = Get-Process -Name $id -ErrorAction SilentlyContinue |
                    Where-Object { $_.Id -ne $proc.Id -and $_.Path -eq $processPath } |
                    Select-Object -First 1
            }
            if (!$replacement) { throw "$id exited without a replacement process" }
            $proc.Dispose()
            $proc = $replacement
            $restarts++
            Write-Output "Checking $id after graphics restart $restarts"
        }
        if ((Get-Content -LiteralPath "$cwd/retained.txt" -Raw) -ne 'keep') { throw 'Working directory modified' }
        Write-Output "PASS $id $($pin.version) Windows x64 SHA256, PE, GUI process alive after 8 seconds"
    } catch {
        $failed += $id
        Write-Warning $_.Exception.Message
        if (Test-Path -LiteralPath "$work/$id.err") { Get-Content -LiteralPath "$work/$id.err" -Tail 6 }
    } finally {
        if ($proc) {
            if (!$proc.HasExited) {
                $null = $proc.CloseMainWindow()
                if (!$proc.WaitForExit(4000)) { $proc.Kill(); $proc.WaitForExit() }
            }
            $proc.Dispose()
            Get-Process -Name $id -ErrorAction SilentlyContinue |
                Where-Object { $_.Path -eq $processPath } |
                ForEach-Object { if (!$_.HasExited) { $_.Kill(); $_.WaitForExit() } }
        }
    }
}
Write-Output "Smoke-test folder: $work"
if ($failed.Count) { throw ('Failed: ' + ($failed -join ', ')) }

