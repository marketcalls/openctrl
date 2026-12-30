#!/usr/bin/env bash
# Builds the programs of a release into a folder, together with the licenses of everything in them and what they need to
# understand speech.
# Usage: build-programs.sh 0.1.0 folder
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: build-programs.sh 0.1.0 folder}
folder=${2:?usage: build-programs.sh 0.1.0 folder}

case "$(uname -s)" in
  Darwin)
    target=aarch64-apple-darwin end=
    export MACOSX_DEPLOYMENT_TARGET=14.0 # the same as in bundle-macos.sh
    ;;
  MINGW*)
    target=x86_64-pc-windows-msvc end=.exe
    export RUSTFLAGS="-C target-feature=+crt-static" # or it would not start without extra files from Microsoft
    ;;
  *) echo "error: there are no packages for this system yet"; exit 1 ;;
esac
found=$(cargo pkgid --package openctrl | tr -d '\r' | sed -E 's/.*[#@]//')
[ "$found" = "$version" ] || { echo "error: this is $found and not $version"; exit 1; }

rm -rf "$folder"
mkdir -p "$folder"
bash scripts/licenses.sh "$target" "$folder/THIRD-PARTY.txt"
SHERPA_ONNX_LIB_DIR=$(bash scripts/tool.sh engine)
export SHERPA_ONNX_LIB_DIR
cargo build --release --locked --package openctrl --package openctrl-agent --features openctrl/engine
for program in openctrl openctrl-agent; do
  bash scripts/for-people.sh "target/release/$program$end"
  cp "target/release/$program$end" "$folder/"
done
bash scripts/pack-speech.sh "$(bash scripts/tool.sh speech)" "$folder/speech"
