param(
    [string] $Msys2Root = (Join-Path $env:LOCALAPPDATA "msys64"),
    [string] $OutputDirectory = ""
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $repoRoot

if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $repoRoot "dist"
}
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
$Msys2Root = (Resolve-Path $Msys2Root).Path

$cargoToml = Get-Content (Join-Path $repoRoot "Cargo.toml") -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"(?<version>[^"]+)"') {
    throw "Could not read the package version from Cargo.toml"
}
$version = $Matches["version"]

$msys = Join-Path $Msys2Root "ucrt64"
$bin = Join-Path $msys "bin"
foreach ($required in @(
    (Join-Path $bin "gcc.exe"),
    (Join-Path $bin "ar.exe"),
    (Join-Path $bin "pkg-config.exe")
)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw "Required MSYS2 UCRT64 tool is missing: $required"
    }
}

$env:PATH = "$bin;$env:PATH"
$env:PKG_CONFIG_PATH = "$msys\lib\pkgconfig;$msys\share\pkgconfig"
$env:PKG_CONFIG = Join-Path $bin "pkg-config.exe"
$env:CC_x86_64_pc_windows_gnu = Join-Path $bin "gcc.exe"
$env:AR_x86_64_pc_windows_gnu = Join-Path $bin "ar.exe"
$env:PKG_CONFIG_ALLOW_CROSS = "1"

$target = "x86_64-pc-windows-gnu"
Write-Output "==> Building AirEcho $version ($target)"
& cargo build --release --locked --target $target
if ($LASTEXITCODE -ne 0) {
    throw "Cargo build failed with exit code $LASTEXITCODE"
}

$bundle = Join-Path $repoRoot "target\windows-bundle-x86_64"
$exe = Join-Path "target" "$target\release\airecho.exe"
Write-Output "==> Packaging GTK runtime"
& (Join-Path $PSScriptRoot "package-windows.ps1") `
    -Msys2Root $Msys2Root `
    -Environment ucrt64 `
    -Executable $exe `
    -OutputDirectory $bundle
if ($LASTEXITCODE -ne 0) {
    throw "Windows runtime packaging failed with exit code $LASTEXITCODE"
}

$iscc = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Inno Setup 6\ISCC.exe"
if (-not (Test-Path -LiteralPath $iscc -PathType Leaf)) {
    $isccCommand = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($isccCommand) {
        $iscc = $isccCommand.Source
    } else {
        throw "Inno Setup 6 compiler not found: $iscc"
    }
}

New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$installerScript = Join-Path $PSScriptRoot "windows-installer.iss"
Write-Output "==> Compiling installer"
& $iscc `
    "/DAppVersion=$version" `
    "/DAppArch=x86_64" `
    "/DBundleDir=$bundle" `
    "/DOutputDir=$OutputDirectory" `
    $installerScript
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup compilation failed with exit code $LASTEXITCODE"
}

$installer = Join-Path $OutputDirectory "AirEcho_Desktop-$version-x86_64-setup.exe"
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
    throw "Inno Setup succeeded but the expected installer was not created: $installer"
}
Write-Output "Built installer: $installer"
