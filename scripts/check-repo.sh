#!/usr/bin/env bash
# Checks every tracked file for things that must never be published, and every link between documents.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
bad=0

secrets='sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY'
personal='/Users/[a-z]+|/home/[a-z]+/|C:\\Users\\[A-Za-z]+|[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z]{2,}'

# License texts and lock files hold addresses of other projects.
if git grep -nIE -e "$secrets" -- . ':!Cargo.lock'; then
  echo "error: something that looks like a key is in the files above"
  bad=1
fi
if git grep -nIE -e "$personal" -- . ':!LICENSE' ':!Cargo.lock' ':!.github/workflows'; then
  echo "error: an email address or a personal path is in the files above"
  bad=1
fi

while IFS= read -r file; do
  dir=$(dirname "$file")
  while IFS= read -r link; do
    target=${link%%#*}
    [ -z "$target" ] && continue
    if [ ! -e "$dir/$target" ]; then
      echo "error: $file links to $target, which does not exist"
      bad=1
    fi
  done < <(grep -oE '\]\([^)]+\)' "$file" | sed -E 's/^\]\(//; s/\)$//' | grep -vE '^(https?:|mailto:)' || true)
done < <(git ls-files '*.md')

[ "$bad" -eq 0 ] && echo "Repository check passed."
exit "$bad"
