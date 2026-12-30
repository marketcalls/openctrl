#!/usr/bin/env bash
# Prints where a tool for the packages is, and loads it first if it is not here yet. It stays in target/tools/, nothing gets
# installed. A file with another hash is never used. For a newer version, change the version and the hash together.
# Usage: tool.sh cargo-about | inno-setup | engine | engine-notices | speech | gh | openssl
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tools=$PWD/target/tools

load() {
  local address=$1 hash=$2 file=$3
  curl -sSfL --retry 3 --connect-timeout 30 --max-time 600 -o "$file" "$address"
  if [ "$(openssl dgst -sha256 -r "$file" | cut -d' ' -f1)" != "$hash" ]; then
    rm -f "$file"
    echo "error: $address is not the file we know" >&2
    exit 1
  fi
}

cargo_about() {
  local version=0.9.3 system hash folder
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) system=aarch64-apple-darwin hash=45520df8680978a6e7c4023ace0e3f311c73efc208cd68e5a7f4ed4822fa0349 ;;
    Linux-x86_64) system=x86_64-unknown-linux-musl hash=3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4 ;;
    MINGW*-x86_64) system=x86_64-pc-windows-msvc hash=9e2942533ef1c592c4a70bdb384cae1550a3f5fc9ae40379b6662e3d2f16fe02 ;;
    *) echo "error: there is no cargo-about for this computer" >&2; exit 1 ;;
  esac
  folder=cargo-about-$version-$system
  if [ ! -d "$tools/$folder" ]; then
    load "https://github.com/EmbarkStudios/cargo-about/releases/download/$version/$folder.tar.gz" "$hash" "$tools/about.tar.gz"
    tar xzf "$tools/about.tar.gz" -C "$tools"
  fi
  echo "$tools/$folder/cargo-about"
}

inno_setup() {
  local version=6.7.4 folder
  folder=$tools/inno-setup-$version
  if [ ! -f "$folder/ISCC.exe" ]; then
    load "https://github.com/jrsoftware/issrc/releases/download/is-${version//./_}/innosetup-$version.exe" \
      a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c "$tools/innosetup.exe"
    # A copy in this folder only, without entries in the registry or the Start menu.
    MSYS2_ARG_CONV_EXCL='*' "$tools/innosetup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /PORTABLE=1 \
      "/DIR=$(cygpath -w "$folder")" >&2
  fi
  echo "$folder/ISCC.exe"
}

# The libraries that recognize speech, as the folder for SHERPA_ONNX_LIB_DIR. Our own code loads them and knows their hashes.
engine() { cargo run --quiet --locked --package openctrl-speech --example engine-files -- "$tools/engine"; }

# What the app brings along to understand speech at once. Our own code loads it, and compares its hashes every time.
speech() {
  cargo run --quiet --locked --package openctrl-speech --example packed-files -- "$tools/speech" >&2
  echo "$tools/speech"
}

# What ONNX Runtime brings along, in the words of its makers. Not in this repository, because it has addresses of people in it.
engine_notices() {
  local version=1.28.2 file
  file=$tools/onnxruntime-$version-notices.txt
  if [ ! -f "$file" ]; then
    load "https://raw.githubusercontent.com/microsoft/onnxruntime/v$version/ThirdPartyNotices.txt" \
      0e07b95f3a8d6230037707c5c4a2b554d12c4cb67369669ac255635528ffcee2 "$file.part"
    mv "$file.part" "$file"
  fi
  echo "$file"
}

# Puts a release on its page. The computers of CI do not have it.
gh() {
  local version=2.108.0 folder
  folder=gh_${version}_linux_amd64
  if [ ! -d "$tools/$folder" ]; then
    load "https://github.com/cli/cli/releases/download/v$version/$folder.tar.gz" \
      09e70fd99387e52be0194131aafbac111d3404970ccc0a936f77654bba5f691e "$tools/gh.tar.gz"
    tar xzf "$tools/gh.tar.gz" -C "$tools"
  fi
  echo "$tools/$folder/bin/gh"
}

# One that can sign updates. The one that comes with a Mac cannot, so this one is not loaded but looked for.
openssl_that_signs() {
  local one
  while read -r one; do
    if [[ $("$one" pkeyutl -help 2>&1 || true) == *-rawin* ]]; then echo "$one"; return; fi
  done < <(type -ap openssl; ls /opt/homebrew/opt/openssl@3/bin/openssl 2> /dev/null)
  echo "error: this needs OpenSSL 3 or later. On a Mac: brew install openssl@3" >&2
  exit 1
}

mkdir -p "$tools"
case ${1:-} in
  cargo-about) cargo_about ;;
  inno-setup) inno_setup ;;
  engine) engine ;;
  engine-notices) engine_notices ;;
  speech) speech ;;
  gh) gh ;;
  openssl) openssl_that_signs ;;
  *) echo "usage: tool.sh cargo-about | inno-setup | engine | engine-notices | speech | gh | openssl" >&2; exit 1 ;;
esac
