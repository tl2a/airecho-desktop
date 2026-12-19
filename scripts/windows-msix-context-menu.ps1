$ErrorActionPreference = "Stop"

$verbKey = "Registry::HKEY_CURRENT_USER\Software\Classes\AllFilesystemObjects\shell\AirEcho.Send"
$packageName = "ArpanBiswas.AirEcho"
$supportDirectory = Join-Path ([Environment]::GetFolderPath("LocalApplicationData")) "AirEcho"
$helperPath = Join-Path $supportDirectory "windows-msix-send.ps1"
$powershellPath = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"

$helperScript = @'
param(
    [Parameter(Mandatory = $true)]
    [string] $Path
)

$ErrorActionPreference = "Stop"

try {
    $package = Get-AppxPackage -Name "ArpanBiswas.AirEcho" |
        Select-Object -First 1
    if (-not $package) {
        throw "The AirEcho Microsoft Store package is not installed for the current user."
    }

    [xml] $manifest = Get-AppxPackageManifest -Package $package.PackageFullName
    $application = $manifest.SelectSingleNode(
        "/*[local-name()='Package']/*[local-name()='Applications']/*[local-name()='Application']")
    if (-not $application) {
        throw "Could not find the AirEcho application entry in its package manifest."
    }

    $appUserModelId = "$($package.PackageFamilyName)!$($application.GetAttribute('Id'))"
    if (-not ("AirEchoMsixActivation" -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

[ComImport]
[Guid("2e941141-7f97-4756-ba1d-9decde894a3d")]
[InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IApplicationActivationManager {
    [PreserveSig]
    int ActivateApplication(
        [MarshalAs(UnmanagedType.LPWStr)] string appUserModelId,
        [MarshalAs(UnmanagedType.LPWStr)] string arguments,
        uint options,
        out uint processId);
}

public static class AirEchoMsixActivation {
    public static void Launch(string appUserModelId, string arguments) {
        Type type = Type.GetTypeFromCLSID(
            new Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C"));
        object instance = Activator.CreateInstance(type);
        try {
            uint processId;
            int result = ((IApplicationActivationManager)instance)
                .ActivateApplication(appUserModelId, arguments, 0, out processId);
            Marshal.ThrowExceptionForHR(result);
        } finally {
            Marshal.ReleaseComObject(instance);
        }
    }
}
"@
    }

    [AirEchoMsixActivation]::Launch($appUserModelId, "`"$Path`"")
} catch {
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.MessageBox]::Show(
        "AirEcho could not send this item.`r`n`r`n$($_.Exception.Message)",
        "AirEcho",
        [System.Windows.Forms.MessageBoxButtons]::OK,
        [System.Windows.Forms.MessageBoxIcon]::Error) | Out-Null
    exit 1
}
'@

$package = Get-AppxPackage -Name $packageName | Select-Object -First 1
if (-not $package) {
    throw "The AirEcho Microsoft Store package is not installed for the current user."
}

$iconSource = Join-Path $package.InstallLocation "Assets\Square44x44Logo.png"
if (-not (Test-Path -LiteralPath $iconSource -PathType Leaf)) {
    throw "AirEcho's packaged context-menu icon is missing: $iconSource"
}
$png = [System.IO.File]::ReadAllBytes($iconSource)
if ($png.Length -lt 24 -or $png[0] -ne 137 -or $png[1] -ne 80 -or
    $png[2] -ne 78 -or $png[3] -ne 71) {
    throw "AirEcho's packaged context-menu icon is not a valid PNG."
}
$width = ([uint32]$png[16] -shl 24) -bor ([uint32]$png[17] -shl 16) -bor
    ([uint32]$png[18] -shl 8) -bor [uint32]$png[19]
$height = ([uint32]$png[20] -shl 24) -bor ([uint32]$png[21] -shl 16) -bor
    ([uint32]$png[22] -shl 8) -bor [uint32]$png[23]
if ($width -lt 1 -or $width -gt 256 -or $height -lt 1 -or $height -gt 256) {
    throw "AirEcho's packaged icon has unsupported dimensions: ${width}x${height}"
}

New-Item -ItemType Directory -Path $supportDirectory -Force | Out-Null
Set-Content -LiteralPath $helperPath -Value $helperScript -Encoding UTF8
$iconPath = Join-Path $supportDirectory "AirEcho.ico"
$stream = [System.IO.File]::Open(
    $iconPath, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write)
try {
    $writer = New-Object System.IO.BinaryWriter($stream)
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]1)
    $writer.Write([byte]$(if ($width -eq 256) { 0 } else { $width }))
    $writer.Write([byte]$(if ($height -eq 256) { 0 } else { $height }))
    $writer.Write([byte]0)
    $writer.Write([byte]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]$png.Length)
    $writer.Write([uint32]22)
    $writer.Write($png)
    $writer.Dispose()
} finally {
    $stream.Dispose()
}

New-Item -Path $verbKey -Force | Out-Null
Set-Item -Path $verbKey -Value "Send with AirEcho"
New-ItemProperty -Path $verbKey -Name "Icon" -Value $iconPath `
    -PropertyType String -Force | Out-Null
New-ItemProperty -Path $verbKey -Name "MultiSelectModel" -Value "Document" `
    -PropertyType String -Force | Out-Null

$commandKey = Join-Path $verbKey "command"
New-Item -Path $commandKey -Force | Out-Null
$command = "`"$powershellPath`" -NoLogo -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$helperPath`" `"%1`""
Set-Item -Path $commandKey -Value $command

Write-Output "Registered Send with AirEcho for the current Windows user."
