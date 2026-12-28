#!/usr/bin/env bash
# Whether the owner agreed to publish this version for this system without a signature that the system knows. The setting
# PUBLISH_UNSIGNED names both, such as "0.1.0 windows", so an old yes never counts for the next version.
# Usage: unsigned-ok.sh 0.1.0 macos | windows
set -euo pipefail
version=${1:?usage: unsigned-ok.sh 0.1.0 windows}
system=${2:?usage: unsigned-ok.sh 0.1.0 windows}
read -r agreed systems <<< "${PUBLISH_UNSIGNED:-}" || true
if [ "${agreed:-}" = "$version" ] && [[ " ${systems:-} " == *" $system "* ]]; then
  echo "Without a signature that $system knows, as agreed for $version."
else
  echo "error: the files for $system have no signature that $system knows, so it warns people about them or stops them."
  echo "       If $version should go out like that, set the variable PUBLISH_UNSIGNED. docs/releasing.md says how."
  exit 1
fi
