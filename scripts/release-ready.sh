#!/usr/bin/env bash
# Looks for everything a release needs that takes a person to get, before the long build starts, and names all that is missing.
# Usage: release-ready.sh 0.1.0 [only for tests: the notes and the file with the public key]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: release-ready.sh 0.1.0}
notes=${2:-docs/releases/$version.md}
ready=yes

bash scripts/public-key.sh ${3:+"$3"} > /dev/null || ready=no
if [ ! -s "$notes" ]; then
  echo "error: $notes is missing: people see it before they update"
  ready=no
elif grep -qi 'not final' "$notes"; then
  echo "error: $notes is marked as not final"
  ready=no
fi
# There is no certificate for Windows yet. With one, this line goes, and package-windows.sh signs.
bash scripts/unsigned-ok.sh "$version" windows || ready=no
[ "$ready" = yes ] && echo "Version $version has everything it needs from a person."
[ "$ready" = yes ]
