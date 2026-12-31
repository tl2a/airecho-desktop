# Platform constraints and decisions

The constraints we ran into on Linux and macOS, and what we decided. Each entry: the
constraint, the decision, and why — so a future change can tell whether the reason still
holds.

- [UI toolkit and crate versions](#ui-toolkit-and-crate-versions)
- [System tray](#system-tray)
- [Notifications](#notifications)
  - [Linux](#linux-notifications)
  - [macOS](#macos-notifications)
- [Clipboard](#clipboard)
- [Receiving with croc](#receiving-with-croc)
- [Sending](#sending)
  - [Watching copied text](#watching-copied-text)
  - [Sending files from the file manager](#sending-files-from-the-file-manager)
- [macOS: GTK libraries](#macos-gtk-libraries)
- [Windows](#windows)
- [Open questions](#open-questions)

## UI toolkit and crate versions

**Constraint.** The Rust bindings `gtk4` and `libadwaita` are released together; each
libadwaita version is built against exactly one gtk4 version. Only one copy of a native
library may be linked, so mismatched versions don't build
(`gtk4-sys … conflicts with a previous package which links to gtk-4`).

**Decision.** `gtk4 0.11` + `libadwaita 0.9`, always bumped together. `gio`/`glib` are used
through `gtk4::gio` / `gtk4::glib`, never added as separate crates (a separate version is a
second, incompatible copy of the bindings).

**Feature flags** (`gnome_50`, `v1_9`) set the minimum *system* GTK 4.22 / libadwaita 1.9
and are checked at build time. They can be lowered for older distributions as long as the
code doesn't use newer APIs.

## System tray

**Constraint.** `tray-icon`'s default Linux backend (`libappindicator`) loads **GTK 3**. GTK 3
and GTK 4 cannot be loaded in the same process.

**Decision.** `tray-icon` with `default-features = false, features = ["ksni"]` — the
StatusNotifierItem D-Bus backend, no GTK. The feature has no effect on macOS.

Consequences:

- ksni delivers menu clicks on its own thread. Menu item ids are action names; the handler
  only forwards the id to the GTK thread (`glib::idle_add_once`) and activates `app.<id>`.
- GNOME Shell shows tray icons only with the *AppIndicator and KStatusNotifierItem Support*
  extension; KDE and most other desktops show them natively.
- Linux uses a theme-named symbolic icon while disabled, allowing the StatusNotifier host to
  render it in the desktop's foreground color; the enabled state stays green. Theme-aware
  rendering depends on the desktop's StatusNotifier host and icon-theme support.
- macOS: the off-state icon is a **template image** (the menu bar recolours it for
  light/dark). Template images are always monochrome, so the green "on" icon is set as a
  normal image.
- Tray support can be switched off (Advanced). Without the tray, the close button really
  quits — the app can never end up hidden with no way back.

## Notifications

GLib's `gio::Notification` is the GNOME way, but GLib has **no macOS backend** in the
MacPorts/Homebrew builds — notifications sent through it on macOS silently disappear. So
there are two backends behind one API in `src/notification.rs`.

### Linux notifications

**Decision.** `gio::Notification` + `app.send_notification()`. Clicking one opens the
window.

**Constraint.** GNOME Shell only shows notifications for an app it has a `.desktop` file
for. `dev-install.sh` installs one for development (with `Exec=` patched to the debug
binary); Meson installs it for real installs.

### macOS notifications

**Decision.** `notify-rust` with the `preview-macos-un` feature, i.e. Apple's current
`UNUserNotificationCenter` — not the deprecated `NSUserNotificationCenter`.

We first used notify-rust's default (deprecated) API. It never asks for permission, so
AirEcho never appeared in System Settings → Notifications, and macOS 26 had no reason to show
its notifications. The current API fixes both, but has requirements (all verified on
macOS 26.7):

| Requirement | What happens otherwise | How we meet it |
|---|---|---|
| Run from inside an **`.app` bundle** with a bundle id | `NoBundleIdentifier` | `cargo run` starts AirEcho from `~/Applications/AirEcho.app` |
| The bundle is **signed** | permission is refused without a prompt | ad-hoc signature (`codesign --sign -`), no Apple account needed |
| Bundle id known to LaunchServices | no proper attribution | `lsregister -f` |
| Permission requested | not listed in Settings | `notification::init()` calls `request_auth` at startup |

`scripts/macos-app.sh` does the bundle work and is the `cargo run` runner on macOS
(`.cargo/config.toml`). Permission is tied to the bundle id and survives rebuilds.

**Constraint.** notify-rust's blocking calls (`show()`, `request_auth_blocking()`) need the
main thread to idle inside `NSRunLoop`. GTK's main loop idles in GLib's poll instead, so
they fail with `Mainthread not running`. **Decision:** use the async calls (`show_async()`,
`request_auth()`) as futures on the GTK main loop; the request itself is sent from
notify-rust's worker thread.

Not done yet: reacting to a click on a macOS notification; a real Developer ID signature
for distribution.

## Clipboard

**Constraint (macOS).** GTK 4.22's macOS clipboard passes MIME types where AppKit expects
UTIs (`'text/plain;charset=utf-8' is not a valid UTI string`) and copies nothing.
**Decision:** write to `NSPasteboard` directly via `objc2-app-kit` (already in the build
through tray-icon). The text stays on the clipboard after AirEcho quits.

**Constraint (Linux/Wayland).** Compositors may ignore clipboard writes from an app without
keyboard focus — exactly AirEcho's situation while it sits in the tray. **Decision:** on
Wayland use `wl-copy` (from `wl-clipboard`), whose data-control protocol can set the
clipboard without focus where supported; fall back to GTK's clipboard otherwise. On X11
GTK's clipboard is used; AirEcho owns the content while it runs.

Received text replaces the current clipboard without asking.

## Receiving with croc

Details in [receiver.md](receiver.md). The decisions in short:

| Constraint | Decision |
|---|---|
| croc's receiver can't wait for a sender | run croc in a loop on a background thread |
| public relays admit ~30 joins/min | poll every 30 s there; 60 s back-off on rate limit; **Local** is the default |
| a relay receiver waits forever | end a run after 8 s / 25 s — but only before a sender is found |
| croc prints progress on stderr and never names received files reliably | detect phases on stderr; diff the output folder; `--rename` so nothing is overwritten |
| croc LAN discovery fails on some machines (seen on macOS) | probe croc's multicast announcement and connect via `--ip`; retain optional manual Sender IP override |
| codes can't be passed as arguments | `CROC_SECRET` (and `CROC_PASS` for relay passwords) |
| background thread → UI | `async-channel` + `glib::spawn_future_local`; never poll from `idle_add` (it spins a CPU core) |

On macOS, AirEcho uses the accessory activation policy while its window is not active, so
the background tray app does not remain in the Dock. Presenting the window switches back
to regular activation policy.

## Sending

Details in [sending.md](sending.md).

**Constraint.** AirEcho sends and receives with the same croc code; a running receive loop
would pick up AirEcho's own `croc send`. **Decision:** stop receiving before each send (but
wait for an incoming transfer to finish first), one send at a time, resume afterwards.

**Constraint.** Two AirEcho instances with one code turn a copy into an endless ping-pong (receive →
clipboard → "copy" → send back). **Decision:** never send text equal to the last text
received or sent.

**Constraint.** croc copies the code to the clipboard by default — the clipboard watcher
would send it. **Decision:** always `--disable-clipboard`.

**Constraint.** A killed `croc send --text` leaves the text in `croc-stdin-*` in its working
directory. **Decision:** run croc in a private owner-only folder and delete those files
before and after every send.

**Constraint.** croc only takes text as a command-line argument (`--text`). **Decision:**
accept it, cap text at 64 KB; note that local users can see it in the process list during
the send.

**Constraint.** Automatically sending every copy would also send passwords. **Decision:**
skip copies marked private by password managers, and make *Send Copied Text* a switch.

### Watching copied text

| Platform | Constraint | Decision |
|---|---|---|
| macOS | No clipboard-change event exists | Check `NSPasteboard.changeCount` every 500 ms (cheap; what clipboard managers do) |
| Linux X11 | — | GDK `changed` signal |
| Linux Wayland | GNOME Mutter does not offer data-control for background clipboard watching | On GNOME Wayland, prefer GDK's X11 backend through XWayland (`GDK_BACKEND=x11,wayland`) unless the user set `GDK_BACKEND`; other sessions keep GTK's normal backend selection. If XWayland is unavailable, GDK falls back to Wayland, where GNOME only reports copies while AirEcho is focused |

### Sending files from the file manager

**macOS.** The Finder *Share* menu only lists *Share Extensions*: a separate sandboxed
`.appex` embedded in the app, which macOS leaves off until the user enables it.
**Decision:** ship one (`data/macos/share-extension/`) that only opens the shared files with
its containing app through `NSWorkspace`. It is a single Objective-C file built with `clang`
(no Xcode project), and ad-hoc signing is enough. There is deliberately no custom URL scheme
or App Group: a web page could call a URL scheme to send files, and App Groups are tied to a
developer team. AirEcho only explains the switch
and opens System Settings; it doesn't flip it with `pluginkit -e use`, because macOS leaves
that choice to the user. Also keep a **Service**, because it works without enabling anything:
`NSServices` in Info.plist plus a provider object (`src/macos_services.rs`)
puts *Send with AirEcho* in Finder's right-click *Quick Actions / Services* menu, and
`CFBundleDocumentTypes` (`public.item`, rank *Alternate*) for *Open With → AirEcho*.
GTK's macOS backend delivers LaunchServices "open" requests to `GApplication::open` in the
**running** process, so all three end in the same code. Verified on macOS 26 with
`open -a` and `NSPerformService`.

**macOS: no single-instance via GApplication.** GApplication finds a running instance over
D-Bus, which macOS doesn't have; `airecho <files>` on macOS starts a second AirEcho.
Files must therefore come through LaunchServices (Finder), which targets the running app.

**Linux.** No standard "send" menu across file managers. **Decision:** the `.desktop` file
takes files (`Exec=airecho %F`) for *Open With*, plus *Send with AirEcho* entries for
Nautilus (a `nautilus-python` extension), Dolphin (a KDE service menu), Nemo (an action),
and Thunar (a custom action), installed by `dev-install.sh`. They run
`airecho <files>`; GApplication (`HANDLES_OPEN`) forwards them to the running
instance over D-Bus.

## macOS: GTK libraries

**Constraint.** If the build links some GTK/GLib libraries from Homebrew and others from
MacPorts, two GLib copies end up in one process and GTK crashes at startup (`type
'(null)'`, `handle > 0`).

**Decision.** The development setup uses **MacPorts only** for the GTK stack. Don't put
Homebrew's `pkgconfig` folders in `PKG_CONFIG_PATH`; verify with `otool -L`. See
[development.md](development.md#macos-one-glib-only).

## Windows

**Build.** x86_64 uses MSYS2 UCRT64 GTK 4 and libadwaita packages with Rust's
`x86_64-pc-windows-gnu` target. ARM64 builds run on a native Windows ARM runner with the
MSYS2 CLANGARM64 packages and Rust's `aarch64-pc-windows-gnullvm` target.
`build.rs` searches Windows `PATH` entries, handles `.exe` tools, and runs MSYS2's
Python-based `blueprint-compiler` with UTF-8 input enabled. `croc.exe` must also be on
`PATH` when AirEcho runs. The tray uses `tray-icon`'s native Windows backend.

The x86_64 Windows build is verified locally; ARM64 is built by CI. Release installers
bundle GTK's runtime DLLs and data, install per-user, and add an Explorer static verb for
files and folders. `croc.exe` remains external. On Windows 11 the static verb may appear
under *Show more options*.

**Notifications.** Windows sends native toast notifications through `notify-rust` with the
same AppUserModelID as the Start Menu shortcut. GIO's `GApplication` notification API is
not used on Windows.

**Single instance and Explorer handoff.** Windows does not provide the D-Bus forwarding
that GApplication uses on Linux. The Explorer verb uses the `Document` selection model and
passes each selected path with `%1`; a per-session mutex elects the primary process, and
subsequent launches forward their file paths over a local named pipe. The primary process
sends forwarded files through the same transfer queue as other file-open requests.

**Croc paths.** Rust canonical paths on Windows include the `\\?\` extended-length prefix.
Croc can list such files but fails to read their contents, so `croc_names::prepare` removes
the prefix from drive-letter and UNC paths before sending.

## Release packaging

Details: [releasing.md](releasing.md).

- **GTK ≥ 4.22 / libadwaita ≥ 1.9 decides the build systems.** Linux AppImages are built
  on Ubuntu 26.04 (the first LTS with GNOME 50), so they need glibc ≥ 2.43. macOS
  arm64 uses Homebrew bottles; macOS Intel uses MacPorts with `gtk4 +quartz` built from
  source, because Homebrew has no Intel GTK bottles and MacPorts' binaries are `+x11`.
  The `.dmg` needs the macOS version it was built on (15).
- **Self-contained bundles, croc excluded.** GTK, libadwaita and their data ship inside
  the `.app`, AppImage, and Windows installers. croc is downloaded on first start
  if it isn't installed.
- **Latest croc, not a pinned version.** Users get croc's fixes without an AirEcho release,
  but AirEcho parses croc's output, so a new croc can break it. Run the end-to-end tests
  against new croc releases (last checked: 11.7.5). The checksum comes from the same GitHub
  release as the archive: it detects damaged downloads, not a compromised release.
- **croc updates only on request.** Advanced → *croc* → *Update*, and only for the croc AirEcho
  downloaded: an installed one belongs to the user or their package manager. Not automatic,
  because a new croc can break AirEcho's parsing.
- **Ubuntu/Fedora native packages.** `.deb` and `.rpm` packages use the system GTK and
  libadwaita libraries, and declare their minimum versions. They are built on Ubuntu 26.04
  and Fedora 45, matching the GTK 4.22 / libadwaita 1.9 crate requirements.
- **macOS:** libraries referenced via `@rpath` (fits every library's header);
  `src/macos_bundle.rs` points GTK at the bundled data. Ad-hoc signed, not notarized.
- **Linux:** `linuxdeploy-plugin-gtk`'s forced `GDK_BACKEND=x11` and
  `GTK_THEME=Adwaita:light` are removed (they break Wayland and libadwaita's styling).

## Open questions

- **Saving settings.** GSettings (GNOME standard, needs a schema install) or a small config
  file in the user's config folder.
- **Default receive code** is compiled in. A per-install random code would be safer, but
  only makes sense once settings are saved.
