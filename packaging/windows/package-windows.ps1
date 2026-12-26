<#
.SYNOPSIS
  Package LibreCrate for Windows: portable zip + NSIS installer.

.EXAMPLE
  .\packaging\windows\package-windows.ps1 `
    -GuiExe vault-native\target\release\librecrate-gui.exe `
    -CliExe vault-native\target\release\librecrate.exe `
    -Version 0.7.0 `
    -OutDir out\releases
#>
param(
    [Parameter(Mandatory = $true)][string]$GuiExe,
    [string]$CliExe = "",
    [string]$Version = "0.7.0",
    [string]$OutDir = "",
    [string]$Makensis = ""
)

$ErrorActionPreference = "Stop"

$scriptDir = $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $scriptDir "..\..")).Path
$guiPath = (Resolve-Path $GuiExe).Path
if (-not (Test-Path $guiPath)) {
    throw "GUI executable not found: $guiPath"
}

$hasCli = 0
$cliPath = ""
if ($CliExe -ne "") {
    $cliPath = (Resolve-Path $CliExe).Path
    if (-not (Test-Path $cliPath)) {
        throw "CLI executable not found: $cliPath"
    }
    $hasCli = 1
}

if ($OutDir -eq "") {
    $OutDir = Join-Path $repoRoot "out\releases"
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path

$stage = Join-Path $OutDir "stage-windows"
if (Test-Path $stage) {
    Remove-Item -Recurse -Force $stage
}
New-Item -ItemType Directory -Force -Path $stage | Out-Null

Copy-Item $guiPath (Join-Path $stage "librecrate-gui.exe")
if ($hasCli -eq 1) {
    Copy-Item $cliPath (Join-Path $stage "librecrate.exe")
}
Copy-Item (Join-Path $repoRoot "LICENSE") $stage
Copy-Item (Join-Path $repoRoot "README.md") $stage

$cliLine = ""
if ($hasCli -eq 1) {
    $cliLine = "  librecrate.exe      CLI with interactive REPL"
}

@"
LibreCrate v$Version — Windows (x86_64)

Portable usage:
  Run librecrate-gui.exe directly. No installation or administrator rights needed.
  The vault is stored under %LOCALAPPDATA%\librecrate\vault (config under
  %APPDATA%\librecrate\config.toml) unless you choose another location
  on the first-run screen.

Included:
  librecrate-gui.exe  Desktop GUI (Iced)
$cliLine
  LICENSE             AGPL-3.0-only
  README.md           Documentation

Notes:
  - Drag-and-drop works natively on Windows.
  - Backups are compatible with LibreCrate on Linux, macOS, and Android.
  - This build is unsigned; Windows SmartScreen may show a warning on first run.
"@ | Set-Content -Encoding UTF8 (Join-Path $stage "INSTALL.txt")

$zip = Join-Path $OutDir "librecrate-windows-x86_64.zip"
if (Test-Path $zip) {
    Remove-Item -Force $zip
}
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip

# Locate makensis (preinstalled on GitHub windows-latest runners).
if ($Makensis -eq "") {
    $candidates = @(
        (Get-Command makensis -ErrorAction SilentlyContinue).Source,
        "$env:ProgramFiles (x86)\NSIS\makensis.exe",
        "$env:ProgramFiles\NSIS\makensis.exe"
    )
    $Makensis = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}

$installer = ""
if ($Makensis -and (Test-Path $Makensis)) {
    $installer = Join-Path $OutDir "librecrate-$Version-setup.exe"
    if (Test-Path $installer) {
        Remove-Item -Force $installer
    }
    $nsi = Join-Path $scriptDir "librecrate.nsi"
    # Do not embed quotes inside /D values: PowerShell quotes the whole
    # argument when needed, and NSIS would otherwise keep the inner quotes
    # literally in the define (breaking OutFile/File).
    & $Makensis `
        "/DVERSION=$Version" `
        "/DGUI_EXE=$guiPath" `
        "/DHAS_CLI=$hasCli" `
        "/DCLI_EXE=$cliPath" `
        "/DOUTFILE=$installer" `
        $nsi
    if ($LASTEXITCODE -ne 0) {
        throw "makensis failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Warning "makensis not found; skipping NSIS installer (portable zip only)."
}

Remove-Item -Recurse -Force $stage

Write-Host "Portable zip: $zip"
if ($installer -ne "") {
    Write-Host "Installer:    $installer"
}
