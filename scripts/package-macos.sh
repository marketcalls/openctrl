#!/usr/bin/env bash
# Builds what a release offers for the Mac, into dist/: the installer that people download, and the file for updates.
# Usage: package-macos.sh 0.1.0 [folder with the finished programs]
#
# For an app that opens normally on every Mac, set SIGN_AS to the name of a "Developer ID Application" certificate in the
# keychain, and for Apple's check either NOTARY_PROFILE to what "xcrun notarytool store-credentials" was given, or NOTARY_KEY to
# the file with a key for it, NOTARY_KEY_ID and NOTARY_ISSUER. Without them the app is only good for trying out: macOS blocks
# it at first.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: package-macos.sh 0.1.0}
work=target/package/macos
programs=${2:-target/package/programs}
app=$work/openctrl.app
installer=dist/openctrl-$version-macos-arm64.dmg
update=dist/openctrl-update-$version-macos-arm64.tar.gz

checked_by_apple=()
if [ -n "${NOTARY_KEY:-}" ]; then
  checked_by_apple=(--key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER")
elif [ -n "${NOTARY_PROFILE:-}" ]; then
  checked_by_apple=(--keychain-profile "$NOTARY_PROFILE")
fi
if [ ${#checked_by_apple[@]} -gt 0 ] && [[ ${SIGN_AS:-} != "Developer ID Application"* ]]; then
  echo "error: Apple only checks an app that is signed with a Developer ID Application certificate"
  exit 1
fi
# With Apple's ticket attached, the file also opens without internet.
notarize() {
  xcrun notarytool submit "$1" "${checked_by_apple[@]}" --wait
  xcrun stapler staple "$2"
}

[ -n "${2:-}" ] || bash scripts/build-programs.sh "$version" "$programs"
[ -s "$programs/THIRD-PARTY.txt" ] || { echo "error: the licenses of the parts are missing in $programs"; exit 1; }
rm -rf "$work" "$installer" "$update"
mkdir -p "$work/window" dist
bash scripts/bundle-macos.sh "$app" io.github.marketcalls.openctrl openctrl "$version" "${SIGN_AS:--}" "$programs"
if [ ${#checked_by_apple[@]} -gt 0 ]; then
  ditto -c -k --keepParent "$app" "$work/openctrl.zip"
  notarize "$work/openctrl.zip" "$app"
fi
bash scripts/pack-update.sh "$app" "$update"

cp -R "$app" "$work/window/"
ln -s /Applications "$work/window/Applications"
hdiutil create -quiet -volname openctrl -srcfolder "$work/window" -format ULFO "$installer"
if [ ${#checked_by_apple[@]} -gt 0 ]; then
  codesign --sign "$SIGN_AS" --timestamp "$installer"
  notarize "$installer" "$installer"
  spctl --assess --type execute "$app" # what macOS does when a person opens it
  spctl --assess --type open --context context:primary-signature "$installer"
fi
ls -l dist
