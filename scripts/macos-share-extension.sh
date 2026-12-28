#!/usr/bin/env bash
# macos-share-extension.sh <path/to/AirEcho.app> — build the Share menu entry
# (data/macos/share-extension/) into Contents/PlugIns/ShareExtension.appex and ad-hoc sign it.
#
# Used by macos-app.sh and build-macos-dmg.sh. Run it after the app's Info.plist is final
# and before the app itself is signed (the app's signature covers the extension).
# Needs only clang from the Xcode Command Line Tools.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$REPO_ROOT/data/macos/share-extension"
APP="${1:?usage: $0 <path/to/AirEcho.app>}"
APPEX="$APP/Contents/PlugIns/ShareExtension.appex"
PLIST="$APPEX/Contents/Info.plist"

rm -rf "$APPEX"
mkdir -p "$APPEX/Contents/MacOS" "$APPEX/Contents/Resources"
cp "$SRC/Info.plist" "$PLIST"
cp "$REPO_ROOT/data/macos/AppIcon.icns" "$APPEX/Contents/Resources/AppIcon.icns"
for key in CFBundleShortVersionString CFBundleVersion LSMinimumSystemVersion; do
    value="$(/usr/libexec/PlistBuddy -c "Print :$key" "$APP/Contents/Info.plist")"
    /usr/libexec/PlistBuddy -c "Set :$key $value" "$PLIST"
done
min_macos="$(/usr/libexec/PlistBuddy -c "Print :LSMinimumSystemVersion" "$PLIST")"

# Extensions have no main(): the system framework's NSExtensionMain is the entry point
xcrun clang -fobjc-arc -fapplication-extension -O2 -Wall -Werror \
    -mmacosx-version-min="$min_macos" -framework Cocoa -Wl,-e,_NSExtensionMain \
    "$SRC/ShareExtension.m" -o "$APPEX/Contents/MacOS/ShareExtension"

codesign --force --sign - --entitlements "$SRC/ShareExtension.entitlements" "$APPEX"
