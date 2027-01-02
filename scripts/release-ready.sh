#!/usr/bin/env bash
# Looks for everything a release needs that takes a person to get, before the long build starts, and names all that is missing.
# Usage: release-ready.sh 0.1.0 [only for tests: the notes, the file with the public key, the changelog, and the orders]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: release-ready.sh 0.1.0}
notes=${2:-docs/releases/$version.md}
changes=${4:-docs/CHANGELOG.md}
orders=${5:-docs/design/orders.md}
ready=yes

bash scripts/public-key.sh ${3:+"$3"} > /dev/null || ready=no
if [ ! -s "$notes" ]; then
  echo "error: $notes is missing: people see it before they update"
  ready=no
elif grep -qi 'not final' "$notes"; then
  echo "error: $notes is marked as not final"
  ready=no
fi
# What stands under the heading of this version, such as "## 0.1.0 (2026-12-31)", up to the next one.
if ! awk -v version="$version" '
  /^## / { here = ($2 == version); next }
  here && /^- / { found = 1 }
  END { exit !found }' "$changes" 2> /dev/null; then
  echo "error: docs/CHANGELOG.md does not say what is new in $version"
  ready=no
fi
# How the owner wants openctrl to behave. A row that says "open" has no test yet.
if ! grep -q '^| Order ' "$orders" 2> /dev/null; then
  echo "error: $orders is missing: it says what holds the orders of the owner"
  ready=no
elif open=$(grep -E '\| *open *\|[[:space:]]*$' "$orders"); then
  echo "error: no test holds these orders of the owner yet, see $orders:"
  echo "$open"
  ready=no
fi
# There is no certificate for Windows yet. With one, this line goes, and package-windows.sh signs.
bash scripts/unsigned-ok.sh "$version" windows || ready=no
[ "$ready" = yes ] && echo "Version $version has everything it needs from a person."
[ "$ready" = yes ]
