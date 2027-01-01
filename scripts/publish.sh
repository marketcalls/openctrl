#!/usr/bin/env bash
# Puts the finished files of a version on the release page, where everybody can load them. CircleCI runs it, or a person with the
# files from there. Usage: publish.sh 0.1.0 folder-with-the-files
set -euo pipefail
version=${1:?usage: publish.sh 0.1.0 folder}
folder=$(cd "${2:?usage: publish.sh 0.1.0 folder}" && pwd)
cd "$(git rev-parse --show-toplevel)"
fail() { echo "error: $1"; exit 1; }

[ -f "$folder/openctrl-latest" ] || fail "nobody has signed the files in $folder"
if [ "${CI:-}" = true ] && [ -z "${GH_TOKEN:-}" ]; then
  fail "GH_TOKEN is missing. A person can publish these files instead, docs/releasing.md says how"
fi
sums=$folder/SHA256SUMS.txt
files=()
while read -r file; do
  case $(basename "$file") in
    openctrl-*) files+=("$file") ;;
    SHA256SUMS.txt) ;; # from an earlier try, and written again
    ._*) ;; # what a Mac has noted about the file of that name
    *) fail "$file does not belong to a release" ;;
  esac
done < <(find "$folder" -mindepth 1 -maxdepth 1 | sort)
for file in "${files[@]}"; do
  hash=$(openssl dgst -sha256 -r "$file" | cut -d' ' -f1)
  echo "$hash  $(basename "$file")"
done > "$sums"

gh=$(type -P gh || bash scripts/tool.sh gh)
# It stays a draft that nobody sees until every file is there.
"$gh" release create "v$version" "${files[@]}" "$sums" --verify-tag --title "openctrl $version" \
  --notes-file "docs/releases/$version.md" --repo marketcalls/openctrl
