#!/usr/bin/env bash
# Builds what a release offers for Windows, into dist/: the setup that people download, and the file for updates.
# Usage: package-windows.sh 0.1.0 [folder with the finished programs]
#
# The setup has no signature yet, so Windows warns people about it. docs/releasing.md says what they see.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: package-windows.sh 0.1.0}
work=target/package/windows
programs=${2:-target/package/programs}
[ -n "${2:-}" ] || bash scripts/build-programs.sh "$version" "$programs"

setup=dist/openctrl-$version-windows-x64-setup.exe
update=dist/openctrl-update-$version-windows-x64.tar.gz
rm -rf "$work" "$setup" "$update"
mkdir -p "$work/openctrl" dist
for program in openctrl.exe openctrl-agent.exe; do
  if grep -aqiE 'vcruntime[0-9]+\.dll|msvcp[0-9]+\.dll' "$programs/$program"; then
    echo "error: $program needs extra files from Microsoft"
    exit 1
  fi
  cp "$programs/$program" "$work/openctrl/"
done
cp LICENSE "$work/openctrl/LICENSE.txt"
cp "$programs/THIRD-PARTY.txt" "$work/openctrl/"
bash scripts/pack-speech.sh "$programs/speech" "$work/openctrl/speech"
bash scripts/pack-update.sh "$work/openctrl" "$update"

windows() { if command -v cygpath > /dev/null; then cygpath -w "$1"; else echo "$1"; fi; }
compiler=${ISCC:-$(bash scripts/tool.sh inno-setup)}
MSYS2_ARG_CONV_EXCL='*' "$compiler" /Q "/DVersion=$version" "/DPrograms=$(windows "$PWD/$work/openctrl")" \
  "/DOut=$(windows "$PWD/dist")" "$(windows "$PWD/packaging/windows/setup.iss")"
ls -l dist
