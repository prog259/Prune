# Installs a harmless test application for Prune.
# Everything lives under HKCU and the current user's profile, so no real
# application or machine-wide setting is touched.
$ErrorActionPreference = 'Stop'

$name = 'Prune Test App'
$keyName = 'PruneTestApp'
$root = Join-Path $env:LOCALAPPDATA "Programs\$keyName"
$roaming = Join-Path $env:APPDATA $keyName
$local = Join-Path $env:LOCALAPPDATA $keyName
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$keyName"
$vendorKey = "HKCU:\Software\$keyName"
$startMenu = [Environment]::GetFolderPath('Programs')
$shortcut = Join-Path $startMenu "$name.lnk"

foreach ($dir in @($root, $roaming, $local)) {
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
}
Set-Content -Path (Join-Path $root 'app.txt') -Value 'Pretend program files' -Encoding ASCII
Set-Content -Path (Join-Path $root 'readme.txt') -Value 'A document a person might care about' -Encoding ASCII
Set-Content -Path (Join-Path $roaming 'settings.ini') -Value 'theme=dark' -Encoding ASCII
Set-Content -Path (Join-Path $local 'cache.bin') -Value 'pretend cache' -Encoding ASCII

# Deliberately sloppy uninstaller: it removes only the program folder and its
# own uninstall entry, leaving data, a settings key and a shortcut behind.
$uninstaller = Join-Path $root 'uninstall.cmd'
@'
@echo off
cd /d "%TEMP%"
rmdir /s /q "%LOCALAPPDATA%\Programs\PruneTestApp" 2>nul
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PruneTestApp" /f >nul 2>&1
exit /b 0
'@ | Set-Content -Path $uninstaller -Encoding ASCII

New-Item -Path $uninstallKey -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name DisplayName -Value $name -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name DisplayVersion -Value '1.0.0' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name Publisher -Value 'Prune Test Publisher' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name InstallLocation -Value $root -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name UninstallString -Value ('"' + $uninstaller + '"') -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name EstimatedSize -Value 12 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name InstallDate -Value (Get-Date -Format 'yyyyMMdd') -PropertyType String -Force | Out-Null

New-Item -Path $vendorKey -Force | Out-Null
New-ItemProperty -Path $vendorKey -Name License -Value 'TEST-1234' -PropertyType String -Force | Out-Null

$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut($shortcut)
$link.TargetPath = (Join-Path $root 'app.txt')
$link.Description = $name
$link.Save()

Write-Output "installed $name at $root"
