# Removes every trace the test fixture may have left, including quarantined
# copies. Safe to run repeatedly.
$ErrorActionPreference = 'SilentlyContinue'

$keyName = 'PruneTestApp'
$paths = @(
    (Join-Path $env:LOCALAPPDATA "Programs\$keyName"),
    (Join-Path $env:APPDATA $keyName),
    (Join-Path $env:LOCALAPPDATA $keyName),
    (Join-Path ([Environment]::GetFolderPath('Programs')) 'Prune Test App.lnk')
)
foreach ($p in $paths) {
    Remove-Item -LiteralPath $p -Recurse -Force
}
Remove-Item -LiteralPath "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$keyName" -Recurse -Force
Remove-Item -LiteralPath "HKCU:\Software\$keyName" -Recurse -Force

# Remove only journals and quarantine entries that belong to the fixture.
$data = Join-Path $env:LOCALAPPDATA 'Prune'
$journal = Join-Path $data 'journal'
if (Test-Path $journal) {
    Get-ChildItem $journal -Filter '*.json' | ForEach-Object {
        if ((Get-Content $_.FullName -Raw) -match 'Prune Test App') {
            $id = $_.BaseName
            Remove-Item -LiteralPath (Join-Path (Join-Path $data 'quarantine') $id) -Recurse -Force
            Remove-Item -LiteralPath $_.FullName -Force
        }
    }
}
Write-Output 'fixture removed'
