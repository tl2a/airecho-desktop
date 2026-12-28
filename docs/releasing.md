# Releasing

Release binaries are built by [`.github/workflows/release.yml`](../.github/workflows/release.yml):

| Platform | File | Built on | GTK from |
|---|---|---|---|
| macOS, Apple Silicon | `AirEcho_Desktop-<version>-arm64.dmg` | `macos-15` | Homebrew (bottles) |
| macOS, Intel | `AirEcho_Desktop-<version>-x86_64.dmg` | `macos-15-intel` | MacPorts, `gtk4 +quartz` |
| Linux, ARM | `AirEcho_Desktop-<version>-aarch64.AppImage` | `ubuntu-24.04-arm`, `ubuntu:26.04` container | Ubuntu 26.04 |
| Linux, x86_64 | `AirEcho_Desktop-<version>-x86_64.AppImage` | `ubuntu-24.04`, `ubuntu:26.04` container | Ubuntu 26.04 |
| Ubuntu, x86_64 | `AirEcho_Desktop-<version>-amd64.deb` | `ubuntu-24.04`, `ubuntu:26.04` container | Ubuntu 26.04+ |
| Fedora, x86_64 | `AirEcho_Desktop-<version>-x86_64.rpm` | `ubuntu-24.04`, `fedora:45` container | Fedora 45+ |
| Windows, x86_64 | `AirEcho_Desktop-<version>-x86_64-setup.exe` | `windows-2022` | MSYS2 UCRT64 |
| Windows, ARM64 | `AirEcho_Desktop-<version>-arm64-setup.exe` | `windows-11-arm` | MSYS2 CLANGARM64 |

## How to release

1. Bump `version` in `Cargo.toml` (and `meson.build`) in your pull request.
2. Merge it into `main`.

Every push to `main` builds all release artifacts. The release `v<version>` is created only
if it doesn't exist yet. The binaries go in with a `SHA256SUMS` file, the notes from
[`.github/release-notes.md`](../.github/release-notes.md) and GitHub's generated
changelog. Merging without a version bump still builds everything (to catch packaging
breakage), and the files are available as artifacts on the workflow run. It can also be
started by hand (*Actions → Release → Run workflow*).

## What's in a release

**croc is not bundled.** AirEcho uses an installed croc if it finds one
(`receiver::find_croc`), and otherwise downloads the latest release on first start
(`src/croc_install.rs`, [receiver.md](receiver.md#getting-croc)).

### Linux native packages

- The `.deb` and `.rpm` install the executable to `/usr/bin`, the application desktop file
  to `/usr/share/applications`, and the app/status icons to the hicolor icon theme. Cargo
  package metadata configures both package generators; the release workflow builds with
  `cargo-deb` and `cargo-generate-rpm`.
- These packages use the host's GTK 4 and libadwaita instead of bundling them. The Cargo
  feature flags require GTK ≥ 4.22 and libadwaita ≥ 1.9, so the current builds target
  Ubuntu 26.04+ and Fedora 45+ respectively. Older releases do not provide the required
  libraries.
- The `.deb` declares shared-library dependencies automatically and requires the GTK and
  libadwaita package versions above. RPM shared-library requirements are discovered during
  package generation and minimum GTK/libadwaita package versions are also declared.
- `croc` is not a package dependency, because it is not consistently available under the
  same package name in both distributions. AirEcho downloads it on first start if missing.
- For local install tests without changing the host system, see
  [Testing Linux packages in containers](linux-package-testing.md).

### Windows installer

- x86_64 is built for `x86_64-pc-windows-gnu` with GTK 4 and libadwaita from MSYS2 UCRT64.
- ARM64 is built on a native ARM runner for `aarch64-pc-windows-gnullvm` with GTK 4 and
  libadwaita from MSYS2 CLANGARM64.
- `scripts/package-windows.ps1` copies the executable's transitive runtime DLLs, GTK's
  runtime data, and the SVG image loader into a relocatable app directory. The Inno Setup
  installer installs per-user without administrator privileges; users do not need MSYS2.
- The installer registers *Send with AirEcho* for files and folders in the current user's
  Explorer context menu and removes that registration on uninstall. On Windows 11 the
  legacy static verb may be under *Show more options*.
- Start Menu and desktop shortcuts carry the app's `AppUserModelID`, which Windows uses to
  associate toast notifications with AirEcho and its executable icon.
- Windows builds use the GUI subsystem and suppress console windows for background `croc`
  processes.
- `croc.exe` is not bundled; AirEcho downloads it on first start if it is missing.
- Both Windows jobs upload their installer as a workflow artifact on every run and include
  it in new GitHub releases.

### Microsoft Store MSIX bundle

The separate [`windows-msix.yml`](../.github/workflows/windows-msix.yml) workflow runs only
when manually started from *Actions → Windows MSIX bundle → Run workflow*. It builds
architecture-specific unsigned `.msix` packages on x64 and ARM64 Windows runners, then
combines them into `AirEcho_Desktop-<version>.msixbundle`. It does not run on push and does
not modify or replace the existing EXE installers.

Before running it, add these **repository variables** under *Settings → Secrets and
variables → Actions → Variables* using the matching values from Partner Center:

| Variable | Partner Center manifest value |
|---|---|
| `MSIX_IDENTITY_NAME` | Package/Identity/Name |
| `MSIX_PUBLISHER` | Package/Identity/Publisher |
| `MSIX_PUBLISHER_DISPLAY_NAME` | Package/Properties/PublisherDisplayName |

These are package identity fields, not signing credentials. Locally,
`scripts/build-windows-msix.ps1 -Architecture x64` (or `arm64` on a native Windows ARM64
machine) reads the same fields from the untracked `.env.local`. After placing both
architecture packages in `dist\msix-packages`, run `scripts/bundle-windows-msix.ps1` to
create the multi-architecture bundle locally. Both local and CI builds need the matching
MSYS2 GTK environment and Windows SDK `MakeAppx.exe`.

To confirm the package family name (PFN) of an `.msix` package or `.msixbundle`, run
`scripts/get-windows-msix-pfn.ps1 -PackagePath <path-to-package>` in PowerShell. It reads
the identity manifest and uses the Windows package identity API, so the package does not
need to be installed. The x64 and ARM64 packages should report the same PFN when built with
the same identity.

#### Temporary File Explorer integration

For a temporary Store-user workaround, install the menu with:

```powershell
irm https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu.ps1 | iex
```

Remove the menu before uninstalling the Store package:

```powershell
irm https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu-remove.ps1 | iex
```

These commands execute the downloaded script immediately; use them only if you trust the
repository and its current contents. To inspect the install script first, download it:

```powershell
$uri = "https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu.ps1"
$scriptPath = Join-Path $env:TEMP "windows-msix-context-menu.ps1"
irm $uri | Set-Content -LiteralPath $scriptPath -Encoding UTF8
notepad.exe $scriptPath
```

After inspecting it, run the install script without arguments:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $scriptPath
```

The remove helper can also be downloaded and inspected before running:

```powershell
$removeScriptPath = Join-Path $env:TEMP "windows-msix-context-menu-remove.ps1"
irm "https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu-remove.ps1" |
    Set-Content -LiteralPath $removeScriptPath -Encoding UTF8
notepad.exe $removeScriptPath
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $removeScriptPath
```

The helper registers the same per-user static Explorer verb as the Inno installer and
activates the installed MSIX by its AppUserModelID. It does not change or rebuild the
package. It uses the package's square logo for the menu icon and removes its per-user icon
copy when unregistered. This is an opt-in registry workaround, not a package-managed
extension; the eventual integrated solution should use the MSIX `FileExplorerContextMenus`
extension and a COM `IExplorerCommand` handler.

The output is unsigned for Partner Center submission; the Store signs the package after
certification. Packages intended for sideloading or distribution outside the Store need to
be signed separately. The current Inno installer’s File Explorer context-menu registration
is not included in the MSIX package and needs a separate packaged-app integration.

### macOS `.dmg` — `scripts/build-macos-dmg.sh`

- `AirEcho.app` with GTK, libadwaita and every library they need in
  `Contents/Frameworks` (copied and relinked by `dylibbundler`), plus GTK's data in
  `Contents/Resources`: GSettings schemas, the Adwaita icon theme (the UI's symbolic icons),
  and the gdk-pixbuf SVG loader.
- **Libraries are referenced as `@rpath/<name>`**, with the executable's rpath set to
  `Contents/Frameworks`. The longer `@executable_path/../Frameworks/<name>` doesn't fit in
  some libraries' headers (MacPorts' librsvg has no padding). The script fails if any
  reference to `/opt/homebrew`, `/opt/local` or `/usr/local` remains.
- **`src/macos_bundle.rs`** runs first thing in `main`. When `Contents/Resources/share`
  exists, it points GTK at the bundle (`XDG_DATA_DIRS`, `GSETTINGS_SCHEMA_DIR`,
  `GTK_DATA_PREFIX`, …). It also writes gdk-pixbuf's `loaders.cache` with the app's real
  path to `~/Library/Caches/in.tl2a.airEcho/`, because that file needs absolute
  paths. Dev builds (`cargo run`) have no bundled data and are unaffected.
- **Ad-hoc signed, not notarized** (that needs a paid Apple Developer account). Downloaded
  copies are quarantined: users confirm the first launch in *System Settings → Privacy &
  Security → Open Anyway*. Notifications work (ad-hoc signing is enough).
- Finder's *Send with AirEcho* Service and *Open With → AirEcho* are declared in the app
  bundle's `Info.plist`. Launch Services registers the app on first launch; if the Service
  does not appear afterward, check System Settings → Keyboard → Keyboard Shortcuts → Services
  → Files and Folders.
- The Share menu entry is `Contents/PlugIns/ShareExtension.appex`, built and signed by
  `scripts/macos-share-extension.sh` before the app itself is signed. Don't sign the app with
  `codesign --deep --force`: that drops the extension's sandbox entitlement and macOS won't
  load it. Users enable it in System Settings → General → Login Items & Extensions → Sharing.
- **Minimum macOS** = the build machine's major version (`LSMinimumSystemVersion` is set
  from `sw_vers`): Homebrew bottles and MacPorts builds target the OS they're built on. On
  the `macos-15` runners that's macOS 15.
- The **first launch takes ~25 s** while macOS checks the ~60 newly signed libraries
  (measured on macOS 26, Intel); after that it starts in ~2 s.
- **Why two package managers:** Homebrew only has Quartz GTK bottles for Apple Silicon
  (Intel macOS is unsupported there). MacPorts' binary packages are `+x11`, useless for a
  native app, so on Intel `gtk4 +quartz` is built from source. That build takes a while,
  so `/opt/local` is cached (`macports-<runner>-gtk4-libadwaita-vN`; bump `vN` to
  rebuild).

### Linux `.AppImage` — `scripts/build-appimage.sh`

- Built in an `ubuntu:26.04` container, the first LTS with GNOME 50 (GTK 4.22,
  libadwaita 1.9). The AppImage needs **glibc ≥ 2.43** on the user's system (Ubuntu
  26.04, Fedora 44 or newer).
- `linuxdeploy` + `linuxdeploy-plugin-gtk` bundle GTK, libadwaita, GSettings schemas,
  pixbuf loaders and the IBus input-method module (with its libraries and an rpath). The
  Adwaita icon theme is copied too, because not every desktop has it. Libraries every
  desktop has (glibc, libGL, X11/Wayland, fontconfig, harfbuzz, fribidi, …) are left to
  the system, per AppImage's exclude list.
- The AppImage runtime is downloaded explicitly with retries and passed to the output
  plugin, so transient upstream runtime download failures do not abort packaging.
- The GTK plugin's runtime hook forces `GDK_BACKEND=x11` and `GTK_THEME=Adwaita:light`
  (workarounds for GTK 3). Both are removed: the first loses Wayland, the second breaks
  libadwaita's dark mode and accent colours.
- File-manager entries are not installed automatically by an AppImage. Users can opt in to
  an integration for Nautilus, Nemo, Dolphin, or Thunar from AirEcho's header menu; Nautilus
  additionally requires the system `nautilus-python` package. For Flatpak Dolphin, AirEcho
  registers the service menu in Dolphin's private data directory and launches AirEcho through
  `flatpak-spawn --host`.

## Building locally

```sh
# macOS (Homebrew or MacPorts GTK stack + dylibbundler, see the script header)
scripts/build-macos-dmg.sh                    # → dist/AirEcho_Desktop-<version>-<arch>.dmg

# Windows x86_64 installer (MSYS2 UCRT64 GTK stack + GNU Rust target)
cargo build --release --target x86_64-pc-windows-gnu

# Windows ARM64 installer (MSYS2 CLANGARM64 GTK stack + GNU-LLVM Rust target)
cargo build --release --target aarch64-pc-windows-gnullvm

# Package a built executable and compile the Inno Setup installer (run from PowerShell)
scripts/package-windows.ps1 -Msys2Root "$env:LOCALAPPDATA\msys64" `
    -Environment ucrt64 -Executable "target\x86_64-pc-windows-gnu\release\airecho.exe" `
    -OutputDirectory "target\windows-bundle-x86_64"
$output = Join-Path $PWD "dist"
New-Item -ItemType Directory -Force $output | Out-Null
ISCC.exe /DAppVersion=0.6.0 /DAppArch=x86_64 `
    "/DBundleDir=$((Resolve-Path 'target\windows-bundle-x86_64').Path)" `
    "/DOutputDir=$output" scripts\windows-installer.iss

# Linux AppImage, in Docker (any host OS; the image's architecture is the AppImage's)
docker run --rm -v "$PWD":/src -w /src -e CARGO_TARGET_DIR=/src/target/linux \
    ubuntu:26.04 scripts/build-appimage.sh --install-deps

# Ubuntu .deb (run on Ubuntu/Debian with dpkg-dev installed for dependency detection)
cargo install cargo-deb --version 3.8.0 --locked
cargo build --release --locked
cargo deb --no-build

# Fedora .rpm
cargo install cargo-generate-rpm --version 0.21.1 --locked
cargo build --release --locked
cargo generate-rpm
```

`CARGO_TARGET_DIR` keeps the container's build apart from your own `target/`.
The `.deb` generator uses `dpkg-shlibdeps` to discover shared-library dependencies, so build
it on Debian/Ubuntu with `dpkg-dev` installed. RPM dependency scanning uses the Fedora RPM
toolchain; the generated packages are also checked in their respective CI images.

### Verified locally

- **x86_64 AppImage:** built in Docker and started in a clean `ubuntu:26.04` container
  without GTK or libadwaita (only the desktop baseline from the exclude list, under Xvfb).
  The window rendered with icons and styling.
- **x86_64 RPM:** built and inspected on Fedora 45; installation testing is left to the
  local Fedora user and CI.
- **x86_64 `.dmg`** (MacPorts): every library loaded from the bundle (`DYLD_PRINT_LIBRARIES`),
  no GTK warnings.
- **Not run before CI:** the Homebrew (arm64) build and the aarch64 AppImage.
