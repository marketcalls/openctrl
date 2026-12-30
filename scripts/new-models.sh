#!/usr/bin/env bash
# Brings the models and prices in third-party/models.dev up to date. Do it before every release.
# Usage: new-models.sh [only for tests: a file instead of the public list]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)/third-party/models.dev"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [ $# -gt 0 ]; then
  cp "$1" "$work/list.json"
else
  curl --fail --silent --show-error --max-time 60 --output "$work/list.json" https://models.dev/api.json
fi
grep -v '^#' services.tsv > "$work/services"
# Whoever changes that list must not be able to send keys somewhere else. So the addresses stay, and a person looks.
jq --raw-output --rawfile services "$work/services" '
  def plain: rtrimstr("/") | rtrimstr("/chat/completions");
  . as $list | $services | rtrimstr("\n") | split("\n")[] | split("\t") as [$id, $name, $address]
  | $list[$id] as $there
  | if $there == null then "\($name) is no longer in the list"
    elif ($there.api // "") != "" and $id != "google" and ($there.api | plain) != $address
    then "\($name) has another address in the list: \($there.api)" else empty end
' "$work/list.json" > "$work/look"
if [ -s "$work/look" ]; then
  cat "$work/look" >&2
  echo "error: look at these services and change services.tsv yourself" >&2
  exit 1
fi
{
  echo "# Made by scripts/new-models.sh from https://models.dev on $(date -u +%F). The newest models come first."
  echo "# = the service, then for each model: id, name if it is another, whether it sees pictures, dollars for a million tokens"
  echo "# (sent, known, kept, received), and above how many sent tokens these cost how many times as much (sent, received)."
  jq --raw-output --rawfile services "$work/services" '
    def times($more; $less): if ($less // 0) > 0 and $more != null then $more / $less else 1 end;
    . as $list | $services | rtrimstr("\n") | split("\n")[] | split("\t") as [$id, $name, $address]
    | "= \($name)\t\($id)\t\($address)",
      ([$list[$id].models[]
          # Only with these can openctrl work an app.
          | select(.tool_call and (.modalities.output | index("text")) and .status != "deprecated")]
        | sort_by(.release_date, .id) | reverse[]
        | (.cost // {}) as $cost
        # A plan or a mistake looks like this, too, so it does not mean that it costs nothing.
        | (if ($cost.input // 0) + ($cost.output // 0) > 0 then
            [$cost.input // 0, $cost.cache_read // $cost.input // 0, $cost.cache_write // $cost.input // 0, $cost.output // 0]
          else ["", "", "", ""] end) as $prices
        | ([$cost.tiers[]? | select(.tier.type == "context")]) as $tiers
        | (if $tiers == [] or $prices[0] == "" then ["", "", ""] else
            [($tiers | map(.tier.size) | min), ($tiers | map(times(.input; $cost.input)) | max),
              ($tiers | map(times(.output; $cost.output)) | max)] end) as $long
        | [.id, (if .name == .id then "" else .name end), (if .modalities.input | index("image") then "sees" else "" end)]
          + $prices + $long | map(tostring | gsub("[\t\n]"; " ")) | join("\t") | sub("\t+$"; ""))
  ' "$work/list.json"
} > "$work/models.tsv"
mv "$work/models.tsv" models.tsv
echo "$(grep -c '^= ' models.tsv) services, $(grep -vc '^[=#]' models.tsv) models"
