#!/usr/bin/env bash
# Writes one file with the licenses of everything that ends up in the programs, made from the lock file. It stops at a license
# that is not on the list in packaging/licenses/about.toml.
# Usage: licenses.sh x86_64-pc-windows-msvc THIRD-PARTY.txt [only for tests: the list, and the folder with more texts]
set -euo pipefail
target=${1:?usage: licenses.sh target file}
mkdir -p "$(dirname "${2:?usage: licenses.sh target file}")"
out=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
cd "$(git rev-parse --show-toplevel)"
allowed=${3:-packaging/licenses/about.toml}
more=${4:-packaging/licenses/more}
# Nobody can read out of the libraries of the engine for speech what is in them. So a new version needs a person.
engine=$(sed -n '/^name = "sherpa-onnx"/{n;s/^version = "\([^"]*\)".*/\1/p;}' Cargo.lock)
if ! grep -qE "^sherpa-onnx ${engine//./\\.}"$'\r?$' "$more/sherpa-onnx.txt" 2> /dev/null; then
  echo "error: $more says nothing about sherpa-onnx $engine: look at everything that it brings along" >&2
  exit 1
fi
# What lies in this repository comes from no package store, and the list below only has what does.
for folder in third-party/*/; do
  name=$(basename "$folder")
  if [ ! -s "$more/$name.txt" ]; then
    echo "error: $more says nothing about $name, which is in $folder" >&2
    exit 1
  fi
done
notices=$(bash scripts/tool.sh engine-notices)
about=$(bash scripts/tool.sh cargo-about)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export LC_ALL=C

# Only what is on this computer, so that the same lock file always gives the same text. It wants to see the parts of the other
# systems, too, before it leaves them out.
cargo fetch --locked --quiet
for program in openctrl openctrl-agent; do
  with=(--manifest-path "crates/$program/Cargo.toml")
  [ "$program" = openctrl ] && with+=(--features engine) # the same as in build-programs.sh
  if ! "$about" about generate --frozen --fail --config "$allowed" --target "$target" --format json "${with[@]}" \
    --output-file "$work/$program.json" 2> "$work/problems"; then
    cat "$work/problems" >&2
    echo "error: the licenses of $program cannot be read, or one of them is not on the list, see above" >&2
    exit 1
  fi
done
json() { jq -r "$@" "$work/openctrl.json" "$work/openctrl-agent.json" | tr -d '\r'; }
slashes() { tr '\134' '/'; } # also for the names of files on Windows

# Every text that comes with a part, word for word, because the names of its authors are in there.
json '.crates[].package | select(.source != null) | [.name + " " + .version, .manifest_path] | join("\t")' \
  | slashes | sed 's|/Cargo.toml$||' | sort -u > "$work/parts"
folders=()
while IFS=$'\t' read -r _ folder; do folders+=("$folder"); done < "$work/parts"
find "${folders[@]}" -type f \( -iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'copyright*' -o -iname 'notice*' \
  -o -iname 'unlicense*' -o -iname 'third*party*' \) ! -iname '*.spdx' ! -iname '*.rs' ! -iname '*.py' ! -iname '*.go' \
  -print0 | xargs -0 -n 100 openssl dgst -sha256 -r | tr -d '\r' > "$work/found" # Windows takes no longer lines
# One line for each: its hash, the part and the file.
awk -F'\t' -v without="$work/without" '
  NR == FNR { part[$2] = $1; next }
  { hash = substr($0, 1, 64); file = $0; sub(/^[0-9a-f]+ \*?/, "", file)
    for (folder = file; sub(/\/[^\/]*$/, "", folder);) if (folder in part) break
    print hash "\t" part[folder] "\t" file; has[folder] = 1 }
  END { for (folder in part) if (!(folder in has)) print part[folder] > without }' "$work/parts" "$work/found" \
  | sort > "$work/texts"

line='--------------------------------------------------------------------------------'
{
  echo "openctrl is made with the parts below. Each of them belongs to its authors and comes under its own license."
  echo "openctrl itself is under the Apache License 2.0, see the license next to this file."
  printf '\n%s\nThe parts, their licenses and their source code\n%s\n\n' "$line" "$line"
  json '.crates[].package | select(.source != null)
    | "\(.name) \(.version): \(.license // "see its text")\n  https://crates.io/crates/\(.name)/\(.version)"' \
    | paste - - | sort -u | tr '\t' '\n'

  # Each text stands only once, below all the parts that come with it.
  awk -F'\t' -v line="$line" '
    function show(   text, read) {
      if (file == "" || lost) return
      print "\n" line "\n" names "\n" line "\n"
      while ((read = (getline text < file)) > 0) { sub(/\r$/, "", text); print text }
      if (read < 0) { print "error: " file " cannot be read" > "/dev/stderr"; lost = 1; exit 1 }
      close(file)
    }
    $1 != hash { show(); hash = $1; file = $3; names = last = $2; width = length(names); next }
    $2 == last { next }
    { last = $2; width += length(last) + 2; names = names (width > 110 ? ",\n" : ", ") last }
    width > 110 { width = length(last) }
    END { show() }' "$work/texts"

  if [ -f "$work/without" ]; then
    printf '\n%s\nThese parts name their license, but come without a text. This is the usual one.\n%s\n' "$line" "$line"
    # shellcheck disable=SC2016 # $without and $words belong to the query, not to this script
    json --rawfile without "$work/without" --slurp '($without | split("\n")) as $without
      | [.[].licenses[] | {name, text, by: [.used_by[].crate | "\(.name) \(.version)" + (if .authors == [] then "" else
          " by " + (.authors | map(sub(" *<.*"; "")) | join(", ")) end) as $words
          | select("\(.name) \(.version)" | IN($without[])) | $words]}
        | select(.by != [])]
      | group_by(.name)[] | "\n\(.[0].name), for:\n" + ([.[].by[]] | unique | map("  " + .) | join("\n")) + "\n\n" + .[0].text'
  fi

  # Its makers keep this list for everything in the standard library. Here each text stands only once.
  printf '\n%s\nThe standard library of Rust\n%s\n\n' "$line" "$line"
  awk '/<pre>/ { inside = 1; text = ""; sub(/.*<pre>/, "") }
    inside && /<\/pre>/ { sub(/<\/pre>.*/, ""); text = text $0 "\n"; inside = 0
      if (text in first) print "(the same text as for " first[text] ")"; else { first[text] = part; print text } next }
    inside { text = text $0 "\n"; next }
    { title = /<h3>/; gsub(/<[^>]*>|\360\237\223\246/, ""); sub(/^[ \t]+/, "") }
    title { part = $0 }
    $0 != ""' \
    "$(rustc --print sysroot | slashes)/share/doc/rust/COPYRIGHT-library.html" \
    | tr -d '\r' | sed -e 's/&#60;/</g; s/&#62;/>/g; s/&lt;/</g; s/&gt;/>/g; s/&#34;/"/g; s/&quot;/"/g' \
      -e 's/&#39;/'"'"'/g; s/&amp;/\&/g; s/&#38;/\&/g'

  # Parts that are not written in Rust bring their texts themselves.
  for file in "$more"/*.txt "$notices"; do
    printf '\n%s\n%s\n%s\n\n' "$line" "$(basename "$file" .txt)" "$line"
    tr -d '\r' < "$file"
  done
} > "$out"
echo "Wrote $out: $(wc -l < "$work/parts" | tr -d ' ') parts"
