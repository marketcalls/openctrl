#!/usr/bin/env bash
# Builds what a release offers for the Mac, into dist/: the installer that people download, and the file for updates.
# Usage: package-macos.sh 0.1.0
#
# For an app that opens normally on every Mac, set SIGN_AS to the name of a "Developer ID Application" certificate in the
# keychain, and NOTARY_PROFILE to what "xcrun notarytool store-credentials" was given. Without them the app is only good for
# trying out: macOS blocks it at first.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: package-macos.sh 0.1.0}
work=target/package
app=$work/openctrl.app
installer=dist/openctrl-$version-macos-arm64.dmg
update=dist/openctrl-update-$version-macos-arm64.tar.gz

cargo build --release --locked --package openctrl --package openctrl-agent
[ "$(cargo pkgid --package openctrl | sed -E 's/.*[#@]//')" = "$version" ] || { echo "error: this is not $version"; exit 1; }
rm -rf "$work" "$installer" "$update"
mkdir -p "$work" dist
bash scripts/bundle-macos.sh "$app" io.github.marketcalls.openctrl openctrl "$version" "${SIGN_AS:--}"

# Apple looks at the app and hands out a ticket for it. With the ticket attached, it also opens without internet.
if [ -n "${NOTARY_PROFILE:-}" ]; then
  ditto -c -k --keepParent "$app" "$work/openctrl.zip"
  xcrun notarytool submit "$work/openctrl.zip" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$app"
fi

# Plain files and folders only, because the update refuses everything else. And nothing about the computer that built it.
COPYFILE_DISABLE=1 tar --format ustar --no-xattrs --uid 0 --gid 0 --uname "" --gname "" -czf "$update" -C "$work" openctrl.app

mkdir "$work/window"
cp -R "$app" "$work/window/"
ln -s /Applications "$work/window/Applications"
hdiutil create -quiet -volname openctrl -srcfolder "$work/window" -format ULFO "$installer"
if [ -n "${NOTARY_PROFILE:-}" ]; then
  codesign --sign "$SIGN_AS" --timestamp "$installer"
  xcrun notarytool submit "$installer" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$installer"
fi
ls -l dist
