#!/usr/bin/env bash
# Builds target/openctrl-dev.app and signs it with your own development certificate, so that macOS remembers the permissions
# you gave after the next build. For developing only, not for releases.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
certificate="openctrl development"
app=target/openctrl-dev.app

if ! security find-identity -p codesigning | grep -qF "\"$certificate\""; then
  cat << TEXT
There is no certificate named "$certificate" yet. Make one, once:
  1. Open Keychain Access. In the menu: Keychain Access, Certificate Assistant, Create a Certificate.
  2. Name: $certificate
     Identity Type: Self-Signed Root
     Certificate Type: Code Signing
  3. Create, then run this script again.
TEXT
  exit 1
fi

cargo build --release --package openctrl
version=$(cargo pkgid --package openctrl | sed -E 's/.*[#@]//')
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/openctrl "$app/Contents/MacOS/openctrl"
cat > "$app/Contents/Info.plist" << TEXT
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>io.github.marketcalls.openctrl.dev</string>
  <key>CFBundleName</key><string>openctrl (development)</string>
  <key>CFBundleExecutable</key><string>openctrl</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
</dict>
</plist>
TEXT
codesign --force --sign "$certificate" --options runtime "$app"
codesign --verify --strict "$app"
echo "Built and signed $app"
echo "Start it with 'open', not directly: otherwise macOS asks about your terminal instead of openctrl. For example:"
echo "  open -n -W --stdout /tmp/openctrl.txt $app --args --permissions; cat /tmp/openctrl.txt"
