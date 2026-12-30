#!/usr/bin/env bash
# Shows how often each released file was downloaded. The hosting service counts this by itself, the app reports nothing.
#   downloads.sh            show the totals so far
#   downloads.sh --record   also bring the "stats" branch up to date: today's totals in downloads.csv, the badges of the README
#                           and a page with tables (done every six hours on the hosting service)
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
repo=${GITHUB_REPOSITORY:-$(gh repo view --json nameWithOwner --jq .nameWithOwner)}
today=$(date -u +%Y-%m-%d)

# shellcheck disable=SC2016 # $tag and $day belong to the query, not to this script
rows=$(gh api --paginate "repos/$repo/releases?per_page=100" --jq \
  '.[] | select(.draft | not) | [.tag_name, .published_at[:10]] as [$tag, $day] | .assets[]
    | [$tag, .name, .download_count, $day] | join(",")')
# Installed apps load the list "openctrl-latest" to look for a new version, so it counts as neither.
[ -n "$rows" ] || echo "No released files yet."
[ -z "$rows" ] || echo "$rows" | awk -F, '
  { printf "%-12s %-48s %8d\n", $1, $2, $3 }
  $2 ~ /^openctrl-update-/ { updates += $3 }
  $2 ~ /(\.dmg|-setup\.exe)$/ { installs += $3 }
  END { printf "\nInstallers: %d   Updates from inside the app: %d\n", installs, updates }'
[ "${1:-}" = "--record" ] || exit 0

top=$PWD
work=$(mktemp -d)
trap 'cd "$top"; git worktree remove --force "$work/stats" 2> /dev/null || true; rm -rf "$work"' EXIT
if git fetch -q origin stats 2> /dev/null; then
  git worktree add -q --detach "$work/stats" FETCH_HEAD
else
  git worktree add -q --detach "$work/stats"
  git -C "$work/stats" checkout -q --orphan stats-new
  git -C "$work/stats" rm -rfq .
fi

cd "$work/stats"
[ -f downloads.csv ] || echo "date,version,file,downloads_so_far" > downloads.csv
grep -v "^$today," downloads.csv > "$work/new.csv" || true
echo "$rows" | awk -F, -v day="$today" 'NF { print day "," $1 "," $2 "," $3 }' >> "$work/new.csv"
mv "$work/new.csv" downloads.csv
echo "$rows" | sed '/^$/d' > "$work/rows"
"$top/scripts/count-downloads.sh" "$work/rows" downloads.csv "$today" .
git add downloads.csv badges README.md
if git diff --cached --quiet; then
  echo "Nothing changed since the last time."
  exit 0
fi
git commit -q -m "Download totals for $today"
git push -q origin HEAD:refs/heads/stats
echo "Recorded for $today."
