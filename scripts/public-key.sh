#!/usr/bin/env bash
# Prints the public key for updates that is built into the app, or stops. Usage: public-key.sh [another file, only for tests]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
file=${1:-crates/openctrl/src/update.rs}
key=$(tr -d ' \n' < "$file" | sed -nE 's/.*constKEY:Option<&str>=Some\("([0-9a-fA-F]{64})"\);.*/\1/p')
[ -n "$key" ] || { echo "error: the app has no public key for updates yet, see docs/releasing.md" >&2; exit 1; }
echo "$key"
