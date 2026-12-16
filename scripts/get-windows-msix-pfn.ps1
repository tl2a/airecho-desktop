param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string] $PackagePath
)

$ErrorActionPreference = "Stop"

$packageFile = Get-Item -LiteralPath $PackagePath -ErrorAction Stop
if ($packageFile.PSIsContainer) {
    throw "PackagePath must point to an MSIX package or bundle file."
}
$PackagePath = $packageFile.FullName
Add-Type -AssemblyName System.IO.Compression.FileSystem

$archive = [System.IO.Compression.ZipFile]::OpenRead($PackagePath)
try {
    $manifestEntry = $archive.Entries |
        Where-Object {
            $entryPath = $_.FullName.Replace("\", "/")
            $entryPath -ieq "AppxManifest.xml" -or
                $entryPath -ieq "AppxMetadata/AppxBundleManifest.xml"
        } |
        Select-Object -First 1
    if (-not $manifestEntry) {
        throw "The package does not contain an AppX or MSIX identity manifest."
    }

    $stream = $manifestEntry.Open()
    try {
        $manifest = New-Object System.Xml.XmlDocument
        $manifest.Load($stream)
    } finally {
        $stream.Dispose()
    }
} finally {
    $archive.Dispose()
}

$identity = $manifest.DocumentElement.SelectSingleNode("./*[local-name()='Identity']")
if (-not $identity) {
    throw "The package identity manifest does not contain an identity element."
}
$name = $identity.GetAttribute("Name")
$publisher = $identity.GetAttribute("Publisher")
if ([string]::IsNullOrWhiteSpace($name) -or [string]::IsNullOrWhiteSpace($publisher)) {
    throw "The package identity is missing its name or publisher."
}

if (-not ("AirEchoMsixPfnNative" -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[StructLayout(LayoutKind.Sequential, Pack = 4)]
public struct AirEchoMsixPackageId {
    public uint reserved;
    public uint processorArchitecture;
    public ulong version;
    public IntPtr name;
    public IntPtr publisher;
    public IntPtr resourceId;
    public IntPtr publisherId;
}

public static class AirEchoMsixPfnNative {
    [DllImport("kernel32.dll", EntryPoint = "PackageFamilyNameFromId")]
    private static extern int Compute(
        ref AirEchoMsixPackageId packageId,
        ref uint length,
        IntPtr familyName);

    public static string FromIdentity(string name, string publisher) {
        AirEchoMsixPackageId packageId = new AirEchoMsixPackageId();
        packageId.name = Marshal.StringToHGlobalUni(name);
        packageId.publisher = Marshal.StringToHGlobalUni(publisher);
        try {
            uint length = 0;
            int status = Compute(ref packageId, ref length, IntPtr.Zero);
            if (status != 122 || length == 0) {
                throw new InvalidOperationException(
                    "Windows could not determine the package-family-name buffer size: " + status);
            }

            IntPtr buffer = Marshal.AllocHGlobal(checked((int)length * 2));
            try {
                status = Compute(ref packageId, ref length, buffer);
                if (status != 0) {
                    throw new InvalidOperationException(
                        "Windows could not compute the package family name: " + status);
                }
                return Marshal.PtrToStringUni(buffer);
            } finally {
                Marshal.FreeHGlobal(buffer);
            }
        } finally {
            Marshal.FreeHGlobal(packageId.name);
            Marshal.FreeHGlobal(packageId.publisher);
        }
    }
}
'@
}

[AirEchoMsixPfnNative]::FromIdentity($name, $publisher)
