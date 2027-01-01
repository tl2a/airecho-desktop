## Downloads

| Operating System | ARM / Apple Silicon | Intel / AMD |
|---|---|---|
| **macOS 15 or later** | `AirEcho_Desktop-*-arm64.dmg` | `AirEcho_Desktop-*-x86_64.dmg` |
| **Linux** (glibc 2.43 or later, e.g. Ubuntu 26.04, Fedora 44) | `AirEcho_Desktop-*-aarch64.AppImage` | `AirEcho_Desktop-*-x86_64.AppImage` |
| **Windows** | `AirEcho_Desktop-*-arm64-setup.exe` | `AirEcho_Desktop-*-x86_64-setup.exe` |

**croc:** AirEcho uses [croc](https://github.com/schollz/croc) to send and receive. If it isn't installed, AirEcho downloads it on first start (internet connection needed once).

**Windows:** the per-user installer bundles GTK's runtime and adds *Send with AirEcho* to File Explorer. On Windows 11 the context-menu command may be under *Show more options*.

**macOS:** the app is not notarized. Drag it to Applications; on first launch macOS blocks it. Open **System Settings → Privacy & Security** and click **Open Anyway** (or run `xattr -dr com.apple.quarantine "/Applications/AirEcho.app"`). The very first start takes a little longer while macOS checks the bundled libraries.

To get **AirEcho** in the Share menu, follow the page shown on first start, or turn it on in **System Settings → General → Login Items & Extensions → Sharing**.

**Linux:** `chmod +x AirEcho_Desktop-*.AppImage` and run it. The *Send with AirEcho* file-manager entries aren't part of the AppImage.

Checksums: `SHA256SUMS`.
