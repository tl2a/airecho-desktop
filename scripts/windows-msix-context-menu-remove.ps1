$ErrorActionPreference = "Stop"

$verbKey = "Registry::HKEY_CURRENT_USER\Software\Classes\AllFilesystemObjects\shell\AirEcho.Send"
$supportDirectory = Join-Path ([Environment]::GetFolderPath("LocalApplicationData")) "AirEcho"
$helperPath = Join-Path $supportDirectory "windows-msix-send.ps1"
$iconPath = Join-Path $supportDirectory "AirEcho.ico"

if (Test-Path -LiteralPath $verbKey) {
    Remove-Item -LiteralPath $verbKey -Recurse -Force
}
if (Test-Path -LiteralPath $helperPath) {
    Remove-Item -LiteralPath $helperPath -Force
}
if (Test-Path -LiteralPath $iconPath) {
    Remove-Item -LiteralPath $iconPath -Force
}
if ((Test-Path -LiteralPath $supportDirectory) -and
    -not (Get-ChildItem -LiteralPath $supportDirectory -Force | Select-Object -First 1)) {
    Remove-Item -LiteralPath $supportDirectory -Force
}

Write-Output "Removed Send with AirEcho for the current Windows user."
