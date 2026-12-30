#!/usr/bin/env bash
# Installs Rust on a computer of CI that comes without it. rust-toolchain.toml says which version. Prints the folder for PATH.
# A file with another hash is never run. For a newer installer, change the version and the three hashes together.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
[ "${CI:-}" = true ] || { echo "error: this installs Rust, so it only runs in CI" >&2; exit 1; }

version=1.29.4 end=
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) system=aarch64-apple-darwin hash=217d1f3386b158fa54c14e234bf59b060abfb955d511e2603e94ace0467796f8 ;;
  Linux-x86_64) system=x86_64-unknown-linux-gnu hash=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13 ;;
  MINGW*-x86_64) system=x86_64-pc-windows-msvc hash=0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b end=.exe ;;
  *) echo "error: no installer is known for $(uname -s) on $(uname -m)" >&2; exit 1 ;;
esac
file=$(mktemp -d)/rustup-init$end
curl -sSfL --retry 3 --connect-timeout 30 --max-time 300 -o "$file" \
  "https://static.rust-lang.org/rustup/archive/$version/$system/rustup-init$end"
if [ "$(openssl dgst -sha256 -r "$file" | cut -d' ' -f1)" != "$hash" ]; then
  echo "error: the installer of Rust is not the file we know" >&2
  exit 1
fi
chmod +x "$file"
"$file" -y --no-modify-path --profile minimal --default-toolchain none >&2
PATH="$HOME/.cargo/bin:$PATH" rustup toolchain install >&2 # the one from rust-toolchain.toml, with its parts
echo "$HOME/.cargo/bin"
