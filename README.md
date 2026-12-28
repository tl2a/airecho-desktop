<p align="center">
  <img src="docs/assets/logo.svg" alt="AirEcho logo" width="160">
</p>

<h1 align="center">AirEcho</h1>

AirEcho is a small background app that **sends and receives files and text with
[croc](https://github.com/schollz/croc)** — without you having to type a `croc` command
every time. Leave it running in the system tray: copy text on one machine and paste it on
the other; right-click files and choose *Send with AirEcho*. Received files land in
`~/Downloads/AirEcho`, received text goes straight to your clipboard.

It is a GNOME-style app (GTK 4 + libadwaita, written in Rust) for **Linux** and **macOS**;
it can also be built natively on **Windows** from source. Windows installers bundle the
GTK runtime and add *Send with AirEcho* to File Explorer.

<p align="center">
  <img src="docs/assets/app.png" alt="AirEcho running on the Home tab" width="600">
</p>

## What it does

- **Receives automatically.** While AirEcho is on, it keeps asking croc for incoming
  transfers using a code you agree on with the sender.
- **Files** are saved to `~/Downloads/AirEcho`. A file that already exists is never
  overwritten — the new one is saved as `name (1).ext`.
- **Text** (`croc send --text …`) is copied to the clipboard.
- **Sends what you copy.** Copy text anywhere and AirEcho sends it (switch off in Advanced →
  *Send Copied Text*). Copies that password managers mark as private are never sent.
- **Sends files** from the right-click menu: Finder → *Share… → AirEcho*
  ([turn it on once](docs/sending.md#the-macos-share-menu)), *Send with AirEcho* (Services /
  Quick Actions) or *Open With → AirEcho*; on Linux, use the installed file-manager action;
  on Windows, use File Explorer → *Send with AirEcho*. Advanced → *Send Files…* is also
  available.
- **Lives in the tray / menu bar.** Closing the window hides it; the tray icon turns
  green while AirEcho is on. Tray menu: *Enable AirEcho* / *Disable AirEcho*,
  *Settings*, *Quit*.
- **Header menu.** Open *About* for project links, credits, acknowledgements,
  and legal information, or choose *Quit* to terminate the app.
- **Linux file-manager integration.** Open the top-right **⋮** menu → *Install File Manager
  Integration* → choose Nautilus, Nemo, Dolphin, or Thunar. This adds *Send with AirEcho* to
  that file manager's context menu.
- **Notifies you** when files or text arrive, and when AirEcho is switched on.
- **Three ways to find the sender:**

  | Mode | Use when | Checks every |
  |---|---|---|
  | **Local Network** (default) | Sender is on the same network. Optionally give the sender's IP — needed where automatic discovery doesn't work (e.g. on macOS) | 3 s |
  | **Own Relay** | You run your own `croc relay` | 10 s |
  | **Public Relay** | Sender is anywhere on the internet | 30 s |

  Why polling and why these intervals: see [docs/receiver.md](docs/receiver.md).

## Sending to AirEcho

Another AirEcho with the same code just works. From plain croc:

On the other machine, use the same code AirEcho listens for (Advanced → Receive Code):

```sh
CROC_SECRET=<your-code> croc send photo.jpg            # a file (or several, or a folder)
CROC_SECRET=<your-code> croc send --text "hello"       # text → lands on the clipboard
```

croc requires the code in the `CROC_SECRET` environment variable on Linux/macOS. AirEcho
tries croc-compatible multicast discovery in Local mode; if it fails, set a **Sender IP**.
Don't use `--no-local` on the sender — AirEcho connects to the small relay croc starts
there (usually port 9009).

## Sending from AirEcho

AirEcho sends with the same code and mode it receives with, e.g. in Local mode:

```sh
CROC_SECRET=<your-code> croc --local send --text "<what you copied>"
```

Receiving pauses while sending (with one shared code AirEcho would otherwise receive its
own transfer) and resumes afterwards. Text nobody picks up within 30 s is dropped; newer
copied text replaces older text that is still waiting. Details:
[docs/sending.md](docs/sending.md).

## Download

Ready-made builds are on the [Releases](https://github.com/tl2a/airecho-desktop/releases)
page: a `.dmg` for macOS 15+ (Apple Silicon and Intel) and an `.AppImage` for Linux
(ARM and x86_64; needs glibc 2.43+, e.g. Ubuntu 26.04 / Fedora 44), plus `.deb` packages
for Ubuntu 26.04+ and `.rpm` packages for Fedora 45+. The native packages use the system
GTK/libadwaita libraries. Windows x86_64 and ARM64 installers are also published; they
bundle GTK and register the File Explorer context-menu action for the current user.
Transfers use [croc](https://github.com/schollz/croc): if it isn't installed, AirEcho offers
to download the latest release for your platform the first time it starts. The macOS app isn't notarized: allow it once in *System Settings
→ Privacy & Security*. Details and how releases are made:
[docs/releasing.md](docs/releasing.md).

## Requirements (building)

| | Linux | macOS | Windows |
|---|---|---|---|
| Rust (2024 edition) | ✓ | ✓ | GNU / GNU-LLVM targets |
| GTK ≥ 4.22, libadwaita ≥ 1.9 | distro packages (GNOME 50 era) | MacPorts | MSYS2 UCRT64 / CLANGARM64 |
| `blueprint-compiler`, `glib-compile-resources`, `pkg-config` | ✓ | MacPorts | MSYS2 UCRT64 / CLANGARM64 |
| [croc](https://github.com/schollz/croc) (optional; downloaded on first start if not on `PATH` or in `/usr/local/bin`, `/opt/homebrew/bin`, `/opt/local/bin`, `~/.local/bin`, `~/go/bin`) | ✓ | ✓ | `croc.exe` |
| Adwaita icon theme | usually installed | `sudo port install adwaita-icon-theme` | MSYS2 UCRT64 / CLANGARM64 |
| Tray icon on GNOME Shell | *AppIndicator and KStatusNotifierItem Support* extension | — | — |
| `wl-clipboard` (optional, Wayland) | lets AirEcho set the clipboard while unfocused | — | — |
| `nautilus-python` (optional) | *Send with AirEcho* in GNOME Files | — | — |

The GTK/libadwaita minimums come from the crate feature flags (`gnome_50`, `v1_9`), which
are checked at build time. Check yours with
`pkg-config --modversion gtk4 libadwaita-1`.

> **macOS:** install the GTK stack from **one** package manager. Mixing Homebrew and
> MacPorts libraries makes the app crash at startup — see
> [docs/development.md](docs/development.md#macos-one-glib-only).

## Build and run

### Linux

```sh
# Fedora:         sudo dnf install gtk4-devel libadwaita-devel blueprint-compiler glib2-devel
# Debian/Ubuntu:  sudo apt install libgtk-4-dev libadwaita-1-dev blueprint-compiler libglib2.0-dev-bin
./dev-install.sh      # once: .desktop file, tray icon, and "Send with AirEcho" menus
cargo run
```

### macOS

```sh
sudo port install gtk4 libadwaita blueprint-compiler adwaita-icon-theme pkgconfig
cargo build
./dev-install.sh      # once: creates and registers "~/Applications/AirEcho.app"
cargo run             # runs AirEcho from that app bundle (notifications, Finder menu)
```

On the first start macOS asks to allow notifications; AirEcho then appears in
System Settings → Notifications.

### Windows

Install MSYS2 and use its **UCRT64** environment for x86_64 builds. Install the native GTK
build tools and libraries from an MSYS2 UCRT64 terminal:

```sh
pacman -Syu
pacman -S --needed mingw-w64-ucrt-x86_64-gcc mingw-w64-ucrt-x86_64-gtk4 \
  mingw-w64-ucrt-x86_64-libadwaita mingw-w64-ucrt-x86_64-blueprint-compiler \
  mingw-w64-ucrt-x86_64-glib2 mingw-w64-ucrt-x86_64-pkgconf \
  mingw-w64-ucrt-x86_64-adwaita-icon-theme
```

Use the `x86_64-pc-windows-gnu` Rust target. In PowerShell, set the MSYS2 UCRT64 paths
(adjust `$msys` if MSYS2 is installed elsewhere), then build:

```powershell
$msys = "$env:LOCALAPPDATA\msys64\ucrt64"
$env:PATH = "$msys\bin;$env:PATH"
$env:PKG_CONFIG_PATH = "$msys\lib\pkgconfig;$msys\share\pkgconfig"
$env:CC = "$msys\bin\gcc.exe"
$env:AR = "$msys\bin\ar.exe"
cargo build
```

To build and test the complete x86_64 installer locally (requires MSYS2 UCRT64 and Inno
Setup 6), run this from the repository root in PowerShell:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\build-windows-installer.ps1
```

The script builds the app, bundles its GTK runtime, runs a startup smoke test, and creates
`dist\AirEcho_Desktop-<version>-x86_64-setup.exe`.

To create an unsigned Store-submission MSIX locally, run the script on a Windows machine
with the matching MSYS2 environment and Windows SDK installed:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\build-windows-msix.ps1 -Architecture x64
```

Use `-Architecture arm64` on a native Windows ARM64 machine with MSYS2 CLANGARM64. The
matching Rust target must be installed (`x86_64-pc-windows-gnu` or
`aarch64-pc-windows-gnullvm`). The script reads the Partner Center identity fields from
`.env.local`; the manually triggered GitHub workflow uses repository variables instead.
See [docs/releasing.md](docs/releasing.md) for setup and Store submission details. Once both
architecture packages are available in `dist\msix-packages`, create the multi-architecture
bundle with:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\bundle-windows-msix.ps1
```

For a temporary File Explorer integration with the installed Store package, run the
install script:

```powershell
irm https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu.ps1 | iex
```

Remove it before uninstalling the Store package:

```powershell
irm https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu-remove.ps1 | iex
```

These commands execute the downloaded scripts immediately; use them only if you trust the
repository and its current contents. To inspect the install script first:

```powershell
$uri = "https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu.ps1"
$scriptPath = Join-Path $env:TEMP "windows-msix-context-menu.ps1"
irm $uri | Set-Content -LiteralPath $scriptPath -Encoding UTF8
notepad.exe $scriptPath
```

After inspection, run it without arguments:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $scriptPath
```

For inspected removal, download and run the separate remove script:

```powershell
$removeScriptPath = Join-Path $env:TEMP "windows-msix-context-menu-remove.ps1"
irm "https://raw.githubusercontent.com/tl2a/airecho-desktop/main/scripts/windows-msix-context-menu-remove.ps1" |
    Set-Content -LiteralPath $removeScriptPath -Encoding UTF8
notepad.exe $removeScriptPath
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $removeScriptPath
```

This opt-in registry workaround does not modify the MSIX and is not the package-managed
context-menu extension described in [docs/releasing.md](docs/releasing.md).
The helper uses the Store package's square logo for the menu icon and removes its per-user
icon copy when the remove script is run.

To confirm the package family name (PFN) of a generated MSIX or bundle, point the
verification script at the package file:

```powershell
$package = Get-ChildItem .\dist\msix-packages\*.msix | Select-Object -First 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\get-windows-msix-pfn.ps1 `
    -PackagePath $package.FullName
```

Use the path to a specific `.msix` or `.msixbundle` to check that exact package. The script
reads its identity manifest and asks Windows to calculate the PFN; the package does not
need to be installed.

To keep these settings for future PowerShell windows, run this once (adjust `$msys` if
MSYS2 is installed elsewhere):

```powershell
$msys = "$env:LOCALAPPDATA\msys64\ucrt64"
$bin = "$msys\bin"
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$entries = @($userPath -split ";" | Where-Object { $_ })
if ($entries -notcontains $bin) {
    $entries += $bin
    [Environment]::SetEnvironmentVariable("Path", ($entries -join ";"), "User")
}
[Environment]::SetEnvironmentVariable("PKG_CONFIG_PATH", "$msys\lib\pkgconfig;$msys\share\pkgconfig", "User")
[Environment]::SetEnvironmentVariable("CC", "$bin\gcc.exe", "User")
[Environment]::SetEnvironmentVariable("AR", "$bin\ar.exe", "User")
```

Open a new PowerShell window for the changes to take effect. Keep UCRT64 `bin` on `PATH`
when running the x86_64 build so GTK's DLLs can be loaded. AirEcho offers to download
`croc.exe` on first start if it is not on `PATH`.

For a native ARM64 build, use a Windows ARM64 machine or runner with MSYS2's **CLANGARM64**
environment and the matching `mingw-w64-clang-aarch64-*` GTK packages. Build with the
`aarch64-pc-windows-gnullvm` Rust target. The CI release workflow builds both architectures.

### Meson (install / packaging)

```sh
meson setup builddir
ninja -C builddir
ninja -C builddir install
```

`cargo build` alone is enough for development — `build.rs` compiles the Blueprint UI and
resources itself.

### Tests

```sh
cargo test                                    # unit tests
cargo test -- --ignored --test-threads=1      # end-to-end tests with real croc processes
```

Debug the receiver with `AIRECHO_DEBUG=1 cargo run` (the legacy `KOPICO_DEBUG=1` is
also accepted). This logs every croc run, but never the code, password, or received text.

More: [docs/development.md](docs/development.md).

## Libraries

| Crate | Why |
|---|---|
| `gtk4` 0.11 + `libadwaita` 0.9 | UI toolkit and GNOME widgets. Versions move in lockstep (libadwaita 0.9 is built on gtk4 0.11) |
| `tray-icon` 0.26 (`ksni` backend) | Tray / menu bar icon. Its default Linux backend loads GTK 3, which can't run next to GTK 4 |
| `async-channel` | Delivers events from the background croc thread to the UI without polling |
| `dirs-next` | Finds the Downloads and home folders |
| `notify-rust` (macOS) | Notifications through Apple's `UNUserNotificationCenter` |
| `objc2`, `objc2-app-kit`, `objc2-foundation` (macOS) | Clipboard (`NSPasteboard`: write received text, watch copies) and the Finder *Send with AirEcho* Service |

Linux notifications use GTK's own `gio::Notification`; no extra crate.

## Platform constraints and decisions

The short version — each one is explained in
[docs/platform-decisions.md](docs/platform-decisions.md):

| Constraint | Decision |
|---|---|
| croc can't wait for a sender; each run finds one or exits | Run croc in a loop; intervals per mode, 60 s back-off when a relay rate-limits |
| Public croc relays allow ~30 joins/min | Public mode checks every 30 s; **Local** is the default |
| croc's LAN discovery fails on some machines (seen on macOS) | AirEcho probes croc's multicast announcement and connects directly; optional **Sender IP** override |
| `tray-icon`'s default Linux backend uses GTK 3 | Use the `ksni` (D-Bus) backend |
| GLib has no macOS notification backend | Linux: `gio::Notification`; macOS: `notify-rust` |
| macOS notifications require a signed app bundle | `cargo run` runs AirEcho from an ad-hoc-signed `AirEcho.app` |
| GNOME only shows notifications for apps with a `.desktop` file | `dev-install.sh` installs one; Meson installs it |
| GTK's clipboard copies nothing on macOS | Write to `NSPasteboard` directly |
| Wayland may refuse clipboard writes from an unfocused app | Use `wl-copy` when available, GTK otherwise |
| Two GLib copies in one process crash GTK | One package manager for the GTK stack on macOS |
| Sending and receiving use one croc code | Pause receiving while sending; never interrupt an incoming transfer |
| Two AirEcho instances would bounce copied text back and forth | Don't send text that was just received or sent |
| macOS has no clipboard-change event | Check the pasteboard every 500 ms |
| GNOME/Wayland clipboard notifications are limited for native Wayland clients | Prefer XWayland for AirEcho; if XWayland is unavailable, copies are noticed only while its window is focused |
| A Finder *Share* entry needs a separate sandboxed Share Extension, off until the user enables it | Ship a small one that opens the files with AirEcho; keep the *Services* item, which works right away |

## Known limitations

- **Settings are not saved yet** — receive code, relay mode, sender IP etc. reset when the
  app restarts.
- **The default receive code is in the source code.** Anyone who knows it and can reach
  you (or your relay) can send you files. Change it in Advanced, or in `src/main.rs`.
- Clicking a notification on macOS does nothing yet (on Linux it opens the window).
- Copied text is passed to croc as a command-line argument, so other users on the same
  machine could see it in the process list while it is being sent.
- On GNOME (Wayland), AirEcho prefers XWayland for background clipboard change events. If
  XWayland is unavailable, GTK falls back to Wayland, where copies are only noticed while
  AirEcho's window is focused. An explicit `GDK_BACKEND` setting is respected.
- The Linux file-manager *Send with AirEcho* actions are not tested on every file manager.
- macOS release builds would need a real Apple Developer signature instead of the ad-hoc
  development one.

## Project layout

```
src/main.rs           app setup, actions (= app state), window, clipboard
src/transfers.rs      coordinates receiving and sending (one croc code)
src/receiver.rs       croc receive loop (background thread)
src/sender.rs         croc send (text, files)
src/croc_names.rs     send files under names croc accepts (e.g. macOS screenshots)
src/clipboard.rs      write received text, watch copied text
src/macos_services.rs Finder "Send with AirEcho" (macOS Services)
src/macos_bundle.rs   release .app: points GTK at its bundled data
src/tray.rs           tray icon and menu
src/notification.rs   system notifications (Linux: gio, macOS: notify-rust)
data/ui/window.blp    UI (Blueprint)
data/style.css        app CSS
data/macos/           macOS bundle metadata (Info.plist: Services, Open With; AppIcon.icns)
data/macos/share-extension/  "AirEcho" in the macOS Share menu
data/icons/           app icon (SVG)
data/linux/           File-manager integrations ("Send with AirEcho")
scripts/macos-app.sh  builds, signs and runs AirEcho.app (macOS `cargo run` runner)
scripts/build-*.sh    release packaging: .dmg (macOS), .AppImage (Linux)
.github/workflows/    release workflow (also builds Linux .deb and .rpm packages)
dev-install.sh        registers the dev build for notifications (Linux and macOS)
docs/                 deeper documentation
```

## Documentation

- [docs/development.md](docs/development.md) — setup, running, debugging, testing, troubleshooting
- [docs/architecture.md](docs/architecture.md) — how the app is put together
- [docs/receiver.md](docs/receiver.md) — the croc receive loop and croc's behaviour it relies on
- [docs/sending.md](docs/sending.md) — sending copied text and files, and how it fits with receiving
- [docs/platform-decisions.md](docs/platform-decisions.md) — platform constraints and the decisions taken
- [docs/releasing.md](docs/releasing.md) — release builds (.dmg, .AppImage, .deb, .rpm) and the GitHub workflow
- [docs/linux-package-testing.md](docs/linux-package-testing.md) — test Linux package installation in Docker or Podman containers
- [docs/gtk4-libadwaita-patterns.md](docs/gtk4-libadwaita-patterns.md) — GTK 4 / libadwaita coding patterns used here
- [docs/privacy.md](docs/privacy.md) — what AirEcho handles and how its transfer features work
- [SECURITY.md](SECURITY.md) — supported versions and vulnerability reporting
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — expectations for participating in the project

## License

GPL-3.0-or-later (as declared in `meson.build`).
