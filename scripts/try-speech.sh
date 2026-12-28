#!/usr/bin/env bash
# Installs a finished package and shows that the program in it recognizes speech: the voice of the system reads a sentence into
# a file, and the installed openctrl has to understand it. Loads a model of 463 MB. For a try of the workflow "Release". Do not
# run it on your own computer: it replaces openctrl and removes it. Usage: try-speech.sh 0.1.0
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: try-speech.sh 0.1.0}
[ "${CI:-}" = true ] || { echo "error: this replaces and removes openctrl, so it only runs in CI"; exit 1; }
work=$(mktemp -d)

case "$(uname -s)" in
  Darwin)
    end=
    mkdir "$work/window"
    hdiutil attach -quiet -nobrowse -mountpoint "$work/window" "dist/openctrl-$version-macos-arm64.dmg"
    cp -R "$work/window/openctrl.app" /Applications/
    hdiutil detach -quiet "$work/window"
    program=/Applications/openctrl.app/Contents/MacOS/openctrl
    data="$HOME/Library/Application Support/openctrl"
    # In KB, for every helper that runs now.
    memory() {
      while [ -e "$work/listening" ]; do
        ps -axo rss=,args= | awk '/ [-]-speech-helper / { print $1 }'
        sleep 0.5
      done
    }
    remove() { rm -rf /Applications/openctrl.app "$data"; }
    ;;
  MINGW*)
    end=.exe
    export RUSTFLAGS="-C target-feature=+crt-static" # as in build-programs.sh
    silent=(/VERYSILENT /SUPPRESSMSGBOXES /NORESTART)
    MSYS2_ARG_CONV_EXCL='*' "dist/openctrl-$version-windows-x64-setup.exe" "${silent[@]}"
    program=$(cygpath "$LOCALAPPDATA")/Programs/openctrl/openctrl.exe
    data=$(cygpath "$LOCALAPPDATA")/openctrl
    # shellcheck disable=SC2016 # $env and $_ belong to PowerShell, not to this script
    memory() {
      WAIT=$(cygpath -w "$work/listening") powershell -NoProfile -NonInteractive -Command 'while (Test-Path $env:WAIT) {
        Get-Process try-speech-helper -ErrorAction SilentlyContinue | ForEach-Object { [int]($_.PeakWorkingSet64 / 1KB) }
        Start-Sleep -Milliseconds 500 }' | tr -d '\r'
    }
    remove() {
      MSYS2_ARG_CONV_EXCL='*' "$(dirname "$program")/unins000.exe" "${silent[@]}"
      for _ in $(seq 60); do [ -e "$data" ] || return 0; sleep 1; done
      echo "error: the speech models are still there"
      return 1
    }
    ;;
  *) echo "error: there are no packages for this system yet"; exit 1 ;;
esac

SHERPA_ONNX_LIB_DIR=$(bash scripts/tool.sh engine)
export SHERPA_ONNX_LIB_DIR
listens=$(cargo test --locked --package openctrl-speech --features engine --test engine --no-run --message-format json \
  | jq -r 'select(.reason == "compiler-artifact" and .target.name == "engine") | .executable // empty' \
  | tr -d '\r' | tr '\134' '/')
# The test starts this helper. The installed openctrl takes its place: a link on a Mac, a copy on Windows.
helper=target/debug/try-speech-helper$end
rm "$helper"
ln -s "$program" "$helper"
cmp "$program" "$helper"

touch "$work/listening"
memory > "$work/memory" &
result=0
OPENCTRL_SPEECH_FOLDER=$data/speech "$listens" --ignored --nocapture || result=$?
rm "$work/listening"
wait
[ "$result" = 0 ] && echo "The installed openctrl understood every word."
echo "The most memory of its helper: $(sort -n "$work/memory" | tail -1 | awk '{ printf "%.0f MB", $1 / 1024 }')"
remove
exit "$result"
