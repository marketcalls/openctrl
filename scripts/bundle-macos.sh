#!/usr/bin/env bash
# Puts the built programs into an app and signs it. dev-app.sh and package-macos.sh use it.
# Usage: bundle-macos.sh openctrl.app identifier name version certificate [folder with the programs]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
app=${1:?where} identifier=${2:?identifier} name=${3:?name} version=${4:?version} certificate=${5:?certificate}
programs=${6:-target/release}

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$programs/openctrl" "$programs/openctrl-agent" "$app/Contents/MacOS/"
cp assets/logo/openctrl.icns LICENSE "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" << TEXT
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>$identifier</string>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleExecutable</key><string>openctrl</string>
  <key>CFBundleIconFile</key><string>openctrl</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
</dict>
</plist>
TEXT

# From the inside out, because the signature of the app covers the helper in it. A certificate from Apple also needs the time
# from Apple's clock.
options=(--force --options runtime --sign "$certificate")
[[ $certificate == "Developer ID"* ]] && options+=(--timestamp)
codesign "${options[@]}" --identifier "$identifier.agent" "$app/Contents/MacOS/openctrl-agent"
codesign "${options[@]}" "$app"
codesign --verify --strict --deep "$app"
