#!/usr/bin/env bash
# Puts the built programs into an app and signs it. dev-app.sh and package-macos.sh use it.
# Usage: bundle-macos.sh openctrl.app identifier name version certificate [folder with the programs]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
app=${1:?where} identifier=${2:?identifier} name=${3:?name} version=${4:?version} certificate=${5:?certificate}
programs=${6:-target/release}
# A finished folder has it, because nothing gets compiled where a release is signed.
speech=$programs/speech
[ -n "${6:-}" ] || speech=$(bash scripts/tool.sh speech)

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$programs/openctrl" "$programs/openctrl-agent" "$app/Contents/MacOS/"
cp assets/logo/openctrl.icns LICENSE "$app/Contents/Resources/"
# Only for a release. A build for trying something out does not leave this computer.
[ ! -f "$programs/THIRD-PARTY.txt" ] || cp "$programs/THIRD-PARTY.txt" "$app/Contents/Resources/"
bash scripts/pack-speech.sh "$speech" "$app/Contents/Resources/speech"
chmod +x "$app/Contents/MacOS/"* # it gets lost on the way from one computer of CI to the next
microphone="openctrl listens only while you hold the speech key, while its bar shows that it listens, and while you record your \
voice. Your words are recognized on this computer unless you choose a service for that, and their sound is not kept. Only a \
recording that you start yourself is kept, on this computer."
camera="openctrl turns the camera on only while you record a video with it. The video stays on this computer."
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
  <key>NSMicrophoneUsageDescription</key>
  <string>$microphone</string>
  <key>NSCameraUsageDescription</key>
  <string>$camera</string>
  <key>NSCameraUseContinuityCameraDeviceType</key><true/>
  <key>NSDesktopFolderUsageDescription</key>
  <string>openctrl saves the screenshots there that you ask for.</string>
  <key>NSDocumentsFolderUsageDescription</key>
  <string>openctrl saves the presentations there that you ask for.</string>
  <key>NSAppleEventsUsageDescription</key>
  <string>openctrl uses this only when you ask for something that needs it, such as dark mode.</string>
</dict>
</plist>
TEXT

# From the inside out, because the signature of the app covers the helper in it. A certificate from Apple also needs the time
# from Apple's clock.
options=(--force --options runtime --sign "$certificate")
[[ $certificate == "Developer ID"* ]] && options+=(--timestamp)
codesign "${options[@]}" --identifier "$identifier.agent" "$app/Contents/MacOS/openctrl-agent"
codesign "${options[@]}" --entitlements packaging/macos/entitlements.plist "$app"
codesign --verify --strict --deep "$app"
