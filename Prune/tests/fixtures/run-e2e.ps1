# End-to-end test for Prune against the harmless fixture application.
# Run from the repository root:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tests/fixtures/run-e2e.ps1
param(
    [string]$Exe = (Join-Path (Get-Location) 'target\debug\prune.exe')
)

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$failures = 0

function Check($label, $condition) {
    if ($condition) {
        Write-Output "PASS  $label"
    } else {
        Write-Output "FAIL  $label"
        $script:failures++
    }
}

if (-not (Test-Path $Exe)) {
    throw "Prune binary not found: $Exe"
}

$root = Join-Path $env:LOCALAPPDATA 'Programs\PruneTestApp'
$roaming = Join-Path $env:APPDATA 'PruneTestApp'
$local = Join-Path $env:LOCALAPPDATA 'PruneTestApp'
$vendorKey = 'HKCU:\Software\PruneTestApp'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Prune Test App.lnk'

& (Join-Path $here 'remove-testapp.ps1') | Out-Null
& (Join-Path $here 'install-testapp.ps1') | Out-Null

try {
    $list = & $Exe --list
    Check 'the fixture appears in the program list' ($list -match 'Prune Test App')

    $scan = (& $Exe --scan 'Prune Test App' | Out-String)
    Check 'scan finds the roaming data folder' ($scan -match [regex]::Escape($roaming))
    Check 'scan finds the local data folder' ($scan -match [regex]::Escape($local))
    Check 'scan finds the vendor registry key' ($scan -match 'Software\\PruneTestApp')
    Check 'scan explains its evidence' ($scan -match 'reason:')
    Check 'name-only matches are never auto-selected' ($scan -match "similar name")

    $uninstall = (& $Exe --uninstall 'Prune Test App' --yes | Out-String)
    Check 'uninstall completed' ($LASTEXITCODE -eq 0)
    Check 'leftovers were removed' ($uninstall -match 'Done\.')
    Check 'the program folder is gone' (-not (Test-Path $root))
    Check 'the stale uninstall entry is gone' (-not (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PruneTestApp'))
    Check 'the data folder was moved' (-not (Test-Path $roaming))
    Check 'the vendor key was moved' (-not (Test-Path $vendorKey))

    $id = $null
    if ($uninstall -match 'Operation id: (\S+)') { $id = $Matches[1] }
    Check 'an operation id was reported' ($id -ne $null)

    if ($id) {
        $history = & $Exe --history
        Check 'history records the operation' ($history -match [regex]::Escape($id))

        $restore = & $Exe --restore $id
        Check 'restore succeeded' ($LASTEXITCODE -eq 0)
        Check 'the data folder came back' (Test-Path (Join-Path $roaming 'settings.ini'))
        Check 'the vendor key came back' (Test-Path $vendorKey)
        Check 'the shortcut came back' (Test-Path $shortcut)

        $purge = & $Exe --purge $id
        Check 'purge succeeded' ($LASTEXITCODE -eq 0)
    }

    & (Join-Path $here 'remove-testapp.ps1') | Out-Null
    Check 'cleanup removed the fixture data folder' (-not (Test-Path $roaming))
    Check 'cleanup removed the vendor key' (-not (Test-Path $vendorKey))
}
finally {
    & (Join-Path $here 'remove-testapp.ps1') | Out-Null
}

Write-Output ''
if ($failures -eq 0) {
    Write-Output 'E2E RESULT: all checks passed'
    exit 0
}
Write-Output "E2E RESULT: $failures check(s) failed"
exit 1
