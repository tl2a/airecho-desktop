param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("x64", "arm64")]
    [string] $Architecture,

    [string] $Msys2Root = (Join-Path $env:LOCALAPPDATA "msys64"),
    [string] $OutputDirectory = "",
    [switch] $StageOnly
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $repoRoot

function Read-LocalIdentity {
    param([string] $Path)

    $values = @{}
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $values
    }

    foreach ($line in Get-Content -LiteralPath $Path) {
        if ($line -match '^\s*(?<key>[^#=\s][^=]*?)\s*=\s*(?<value>.*?)\s*$') {
            $key = $Matches["key"].Trim()
            $value = $Matches["value"].Trim()
            if ($value.Length -ge 2 -and
                (($value.StartsWith('"') -and $value.EndsWith('"')) -or
                 ($value.StartsWith("'") -and $value.EndsWith("'")))) {
                $value = $value.Substring(1, $value.Length - 2)
            }
            $values[$key] = $value
        }
    }
    return $values
}

$localIdentity = Read-LocalIdentity (Join-Path $repoRoot ".env.local")
$identityName = $env:MSIX_IDENTITY_NAME
if ([string]::IsNullOrWhiteSpace($identityName)) {
    $identityName = $localIdentity["Package/Identity/Name"]
}
$publisher = $env:MSIX_PUBLISHER
if ([string]::IsNullOrWhiteSpace($publisher)) {
    $publisher = $localIdentity["Package/Identity/Publisher"]
}
$publisherDisplayName = $env:MSIX_PUBLISHER_DISPLAY_NAME
if ([string]::IsNullOrWhiteSpace($publisherDisplayName)) {
    $publisherDisplayName = $localIdentity["Package/Properties/PublisherDisplayName"]
}

if ([string]::IsNullOrWhiteSpace($identityName) -or
    [string]::IsNullOrWhiteSpace($publisher) -or
    [string]::IsNullOrWhiteSpace($publisherDisplayName)) {
    throw "MSIX identity is incomplete. Set MSIX_IDENTITY_NAME, MSIX_PUBLISHER, and MSIX_PUBLISHER_DISPLAY_NAME, or provide the Partner Center identity keys in .env.local."
}
if ($identityName -notmatch '^[A-Za-z0-9.]+$') {
    throw "MSIX package identity name has an invalid format."
}

$cargoToml = Get-Content (Join-Path $repoRoot "Cargo.toml") -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"(?<major>\d+)\.(?<minor>\d+)\.(?<patch>\d+)"\s*$') {
    throw "Cargo.toml version must be a three-part numeric version for MSIX packaging."
}
$version = "$($Matches['major']).$($Matches['minor']).$($Matches['patch']).0"

if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $repoRoot "dist\msix-packages"
}
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$Msys2Root = (Resolve-Path $Msys2Root).Path

if ($Architecture -eq "x64") {
    $environment = "ucrt64"
    $target = "x86_64-pc-windows-gnu"
} else {
    $environment = "clangarm64"
    $target = "aarch64-pc-windows-gnullvm"
}

$prefix = Join-Path $Msys2Root $environment
$bin = Join-Path $prefix "bin"
foreach ($required in @(
    (Join-Path $bin "rsvg-convert.exe"),
    (Join-Path $bin "pkg-config.exe")
)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw "Required MSYS2 packaging tool is missing: $required"
    }
}

$env:PATH = "$bin;$(Join-Path $Msys2Root 'usr\bin');$env:PATH"
$env:PKG_CONFIG_PATH = "$prefix\lib\pkgconfig;$prefix\share\pkgconfig"
$env:PKG_CONFIG = Join-Path $bin "pkg-config.exe"
$env:PKG_CONFIG_ALLOW_CROSS = "1"
if ($Architecture -eq "x64") {
    $env:CC_x86_64_pc_windows_gnu = Join-Path $bin "gcc.exe"
    $env:AR_x86_64_pc_windows_gnu = Join-Path $bin "ar.exe"
} else {
    $env:CC = Join-Path $bin "clang.exe"
    $env:AR = Join-Path $bin "llvm-ar.exe"
    $env:CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER = Join-Path $bin "clang.exe"
}

Write-Output "==> Building AirEcho ($target)"
& cargo build --release --locked --target $target
if ($LASTEXITCODE -ne 0) {
    throw "Cargo build failed with exit code $LASTEXITCODE"
}

$runtime = Join-Path $repoRoot "target\windows-msix-runtime-$Architecture"
& (Join-Path $PSScriptRoot "package-windows.ps1") `
    -Msys2Root $Msys2Root `
    -Environment $environment `
    -Executable "target\$target\release\airecho.exe" `
    -OutputDirectory $runtime
if ($LASTEXITCODE -ne 0) {
    throw "Windows runtime packaging failed with exit code $LASTEXITCODE"
}

$content = Join-Path $repoRoot "target\windows-msix-content-$Architecture"
$targetRoot = [System.IO.Path]::GetFullPath((Join-Path $repoRoot "target")).TrimEnd("\") + "\"
if (-not [System.IO.Path]::GetFullPath($content).StartsWith(
        $targetRoot, [StringComparison]::OrdinalIgnoreCase)) {
    throw "MSIX content directory must be inside target: $targetRoot"
}
if (Test-Path -LiteralPath $content) {
    Remove-Item -LiteralPath $content -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $content | Out-Null
Get-ChildItem -LiteralPath $runtime -Force |
    Copy-Item -Destination $content -Recurse -Force

$assets = Join-Path $content "Assets"
New-Item -ItemType Directory -Force -Path $assets | Out-Null
$icon = Join-Path $repoRoot "data\icons\in.tl2a.airEcho.svg"
foreach ($size in @(44, 50, 150)) {
    $assetName = switch ($size) {
        44 { "Square44x44Logo.png" }
        50 { "StoreLogo.png" }
        150 { "Square150x150Logo.png" }
    }
    $assetPath = Join-Path $assets $assetName
    & (Join-Path $bin "rsvg-convert.exe") `
        --width $size --height $size --output $assetPath $icon
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $assetPath -PathType Leaf)) {
        throw "Failed to generate the MSIX $size-pixel logo."
    }
}

$manifestPath = Join-Path $content "AppxManifest.xml"
[xml] $manifest = @'
<?xml version="1.0" encoding="utf-8"?>
<Package
  xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
  xmlns:desktop="http://schemas.microsoft.com/appx/manifest/desktop/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap3 uap10 desktop rescap">
  <Identity Name="" Publisher="" Version="" ProcessorArchitecture="" />
  <Properties>
    <DisplayName>AirEcho</DisplayName>
    <PublisherDisplayName />
    <Description>Send and receive files and text with AirEcho.</Description>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Resources>
    <Resource Language="en-us" />
  </Resources>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
  <Applications>
    <Application Id="AirEcho" Executable="AirEcho.exe"
      uap10:RuntimeBehavior="packagedClassicApp"
      uap10:TrustLevel="mediumIL">
      <uap:VisualElements DisplayName="AirEcho"
        Description="Send and receive files and text with AirEcho."
        Square150x150Logo="Assets\Square150x150Logo.png"
        Square44x44Logo="Assets\Square44x44Logo.png"
        BackgroundColor="transparent" />
      <Extensions>
        <uap3:Extension Category="windows.appExecutionAlias"
          Executable="AirEcho.exe"
          EntryPoint="Windows.FullTrustApplication">
          <uap3:AppExecutionAlias>
            <desktop:ExecutionAlias Alias="AirEcho.Send.exe" />
          </uap3:AppExecutionAlias>
        </uap3:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
'@

$ns = New-Object System.Xml.XmlNamespaceManager($manifest.NameTable)
$ns.AddNamespace("appx", "http://schemas.microsoft.com/appx/manifest/foundation/windows10")
$identity = $manifest.SelectSingleNode("/appx:Package/appx:Identity", $ns)
$identity.SetAttribute("Name", $identityName)
$identity.SetAttribute("Publisher", $publisher)
$identity.SetAttribute("Version", $version)
$identity.SetAttribute("ProcessorArchitecture", $Architecture)
$manifest.SelectSingleNode("/appx:Package/appx:Properties/appx:PublisherDisplayName", $ns).InnerText =
    $publisherDisplayName
$manifest.Save($manifestPath)

if ($StageOnly) {
    Write-Output "Staged MSIX content ($Architecture): $content"
    return
}

$sdkBin = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Windows Kits\10\bin"
$makeAppx = Get-ChildItem -Path $sdkBin -Filter "MakeAppx.exe" -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\x64\\MakeAppx\.exe$' } |
    Sort-Object FullName -Descending |
    Select-Object -First 1
if (-not $makeAppx) {
    throw "MakeAppx.exe was not found. Install the Windows 10/11 SDK."
}

$packagePath = Join-Path $OutputDirectory "AirEcho_Desktop-$version-$Architecture.msix"
Write-Output "==> Creating unsigned MSIX ($Architecture)"
& $makeAppx.FullName pack /v /o /h SHA256 /d $content /p $packagePath
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $packagePath -PathType Leaf)) {
    throw "MakeAppx failed to create the $Architecture package."
}

Write-Output "Created unsigned MSIX: $packagePath"
