#!/usr/bin/env bash
# Puts what the app needs to understand speech at once into a package. Stops if something of it is missing, because such an app
# would only look finished. Usage: pack-speech.sh folder-with-it folder-in-the-package
set -euo pipefail
from=${1:?usage: pack-speech.sh from to}
to=${2:?usage: pack-speech.sh from to}
mkdir -p "$to"
for file in small-en-es-it-pt/en-es-it-pt.tzf detector/silero_vad.onnx; do
  folder=$(dirname "$file")
  for part in "$file" "$folder/LICENSE" "$folder/openctrl.txt"; do
    if [ ! -s "$from/$part" ]; then
      echo "error: $from/$part is missing, so the app would not understand speech. scripts/tool.sh speech gets it"
      exit 1
    fi
  done
  cp -R "$from/$folder" "$to/"
done
