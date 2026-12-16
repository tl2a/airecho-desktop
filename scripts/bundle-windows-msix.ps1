param(
    [string] $PackageDirectory = "",
    [string] $OutputDirectory = "",
    [string] $ContentDirectoryRoot = ""
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $repoRoot

$cargoToml = Get-Content (Join-Path $repoRoot "Cargo.toml") -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"(?<major>\d+)\.(?<minor>\d+)\.(?<patch>\d+)"\s*$') {
    throw "Cargo.toml version must be a three-part numeric version."
}
$version = "$($Matches['major']).$($Matches['minor']).$($Matches['patch']).0"

if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $repoRoot "dist"
}
if ([string]::IsNullOrWhiteSpace($PackageDirectory)) {
    $PackageDirectory = Join-Path $repoRoot "dist\msix-packages"
}
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null

$sdkBin = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Windows Kits\10\bin"
$makeAppx = Get-ChildItem -Path $sdkBin -Filter "MakeAppx.exe" -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\x64\\MakeAppx\.exe$' } |
    Sort-Object FullName -Descending |
    Select-Object -First 1
if (-not $makeAppx) {
    throw "MakeAppx.exe was not found. Install the Windows 10/11 SDK."
}

$PackageDirectory = [System.IO.Path]::GetFullPath($PackageDirectory)
New-Item -ItemType Directory -Force -Path $PackageDirectory | Out-Null
if (-not [string]::IsNullOrWhiteSpace($ContentDirectoryRoot)) {
    $ContentDirectoryRoot = (Resolve-Path $ContentDirectoryRoot).Path
    foreach ($architecture in @("x64", "arm64")) {
        $content = Join-Path $ContentDirectoryRoot "windows-msix-content-$architecture"
        if (-not (Test-Path -LiteralPath (Join-Path $content "AppxManifest.xml") -PathType Leaf)) {
            throw "MSIX content is missing for $architecture."
        }
        $package = Join-Path $PackageDirectory "AirEcho_Desktop-$version-$architecture.msix"
        & $makeAppx.FullName pack /v /o /h SHA256 /d $content /p $package
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $package -PathType Leaf)) {
            throw "MakeAppx failed to create the $architecture package."
        }
    }
}

$PackageDirectory = (Resolve-Path $PackageDirectory).Path
$packages = @(
    (Join-Path $PackageDirectory "AirEcho_Desktop-$version-x64.msix"),
    (Join-Path $PackageDirectory "AirEcho_Desktop-$version-arm64.msix")
)
foreach ($package in $packages) {
    if (-not (Test-Path -LiteralPath $package -PathType Leaf)) {
        throw "Expected architecture package is missing: $package"
    }
}

$bundle = Join-Path $OutputDirectory "AirEcho_Desktop-$version.msixbundle"
Write-Output "==> Bundling x64 and ARM64 MSIX packages"
& $makeAppx.FullName bundle /v /o /bv $version /d $PackageDirectory /p $bundle
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $bundle -PathType Leaf)) {
    throw "MakeAppx failed to create the architecture bundle."
}

Write-Output "Created unsigned MSIX bundle: $bundle"
