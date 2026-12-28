#!/usr/bin/env bash
# Loads one file and checks its size and its hash:
#   load.sh model <language or "multi"> <folder>     the maker's file
#   load.sh recordings <language> <folder>           the sentences and the recordings for testing (FLEURS, CC BY 4.0)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
what=$1 language=$2 folder=$3
models=https://objectstore.e2enetworks.net/indicconformer/models
recordings=https://huggingface.co/datasets/google/fleurs/resolve/70bb2e84b976b7e960aa89f1c648e09c59f894dd/data
mkdir -p "$folder"

load() {
  local from=$1 to=$2 size=$3 hash=$4 found
  curl --fail --location --silent --show-error --retry 5 --retry-all-errors --retry-delay 10 --output "$to" "$from"
  found=$(stat -c %s "$to")
  if [ "$found" != "$size" ]; then
    echo "error: $from has $found bytes and not $size" >&2
    exit 1
  fi
  found=$(sha256sum "$to" | cut -d ' ' -f 1)
  echo "$(basename "$to"): $size bytes, SHA-256 $found"
  if [ "$hash" = "?" ]; then
    echo "::warning::$(basename "$to") is not known yet. Its SHA-256 is $found"
  elif [ "$found" != "$hash" ]; then
    echo "error: $from has another SHA-256 than the one in this repository" >&2
    exit 1
  fi
}

row() {
  awk -F '\t' -v language="$language" '$1 == language { print $2, $3, $4 }' "$here/$1"
}

case $what in
  model)
    read -r name size hash < <(row models.tsv)
    load "$models/$name" "$folder/$name" "$size" "$hash"
    ;;
  recordings)
    read -r name size hash < <(row languages.tsv)
    load "$recordings/$name/audio/test.tar.gz" "$folder/test.tar.gz" "$size" "$hash"
    # The fixed version above already says which sentences these are.
    curl --fail --location --silent --show-error --retry 5 --retry-all-errors --output "$folder/test.tsv" "$recordings/$name/test.tsv"
    ;;
  *)
    echo "error: say model or recordings" >&2
    exit 1
    ;;
esac
