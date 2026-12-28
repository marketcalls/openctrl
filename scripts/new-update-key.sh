#!/usr/bin/env bash
# Makes the key that signs updates. Needed once, by the owner, on their own computer: every later update needs the same key.
# Usage: new-update-key.sh folder, for example new-update-key.sh ~/openctrl-key
set -euo pipefail
folder=${1:?usage: new-update-key.sh folder}
mkdir -p "$folder"
folder=$(cd "$folder" && pwd -P)
repository=$(cd "$(dirname "$0")/.." && pwd -P)
file=$folder/openctrl-update-key.pem
fail() { echo "error: $1"; exit 1; }
[[ $folder/ != "$repository"/* ]] || fail "never keep the key in the repository, choose a folder outside of it"
[ ! -e "$file" ] || fail "there is a key already. With another one, no installed app would accept an update"

umask 077
if ! openssl genpkey -algorithm ed25519 -out "$file" 2> /dev/null; then
  rm -f "$file"
  fail "this needs OpenSSL 3 or later. On a Mac: brew install openssl@3"
fi
digits=$(openssl pkey -in "$file" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
cat << TEXT
KEY READY

The secret half is in $file
Nobody else may see it. docs/releasing.md says where it goes.

The public half goes into crates/openctrl/src/update.rs and is no secret:

const KEY: Option<&str> = Some("$digits");
TEXT
