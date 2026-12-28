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

SHERPA_ONNX_LIB_DIR=$(bash scripts/tool.sh engine)
export SHERPA_ONNX_LIB_DIR
cargo build --release --package openctrl --package openctrl-agent --features openctrl/engine
version=$(cargo pkgid --package openctrl | sed -E 's/.*[#@]//')
bash scripts/bundle-macos.sh "$app" io.github.marketcalls.openctrl.dev "openctrl (development)" "$version" "$certificate"
echo "Built and signed $app"
echo "Start it with 'open', not directly: otherwise macOS asks about your terminal instead of openctrl. For example:"
echo "  open -n -W --stdout /tmp/openctrl.txt $app --args --permissions; cat /tmp/openctrl.txt"
