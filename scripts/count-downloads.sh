#!/usr/bin/env bash
# Turns the numbers of the download page into the two badges of the README and a page with tables. Asks nobody for anything.
# Usage: count-downloads.sh ROWS HISTORY DAY FOLDER
#   ROWS     what the page counts now, one line per file: version,file,downloads,day of the release
#   HISTORY  downloads.csv of the "stats" branch, with the totals of each day before
#   DAY      today, as 2027-03-20
#   FOLDER   where badges/ and README.md go
set -euo pipefail
usage="usage: count-downloads.sh ROWS HISTORY DAY FOLDER"
rows=${1:?$usage} history=${2:?$usage} day=${3:?$usage} folder=${4:?$usage}
[ -f "$history" ] || history=/dev/null

# The two kinds of date do not understand each other.
before=$(date -u -d "$day -30 days" +%Y-%m-%d 2> /dev/null || date -j -u -v-30d -f %Y-%m-%d "$day" +%Y-%m-%d)
mkdir -p "$folder/badges"

awk -F, -v day="$day" -v before="$before" -v folder="$folder" '
  # Which column a file belongs to. Installed apps load "openctrl-latest" to look for a new version, which is no download.
  # The checksums count as nothing.
  function kind(file) {
    if (file ~ /^openctrl-update-.*macos/) return "mac-update"
    if (file ~ /^openctrl-update-.*windows/) return "windows-update"
    if (file ~ /\.dmg$/) return "mac"
    if (file ~ /-setup\.exe$/) return "windows"
    if (file == "openctrl-latest") return "look"
    return ""
  }
  # 11134 is 11.1k on a badge, and 11,134 in a table.
  function short(n) {
    if (n < 1000) return n ""
    # What would round up to 1000k stays below it.
    return n < 1000000 ? tenth(n / 1000, "k") : tenth(n / 1000000, "M")
  }
  function tenth(n, unit,   text) {
    text = sprintf("%.1f", int(n * 10 + 0.5) / 10)
    if (text + 0 >= 1000) text = "999.9"
    sub(/\.0$/, "", text)
    return text unit
  }
  function long(n,   text) {
    text = n ""
    while (text ~ /[0-9][0-9][0-9][0-9]($|,)/) text = one_comma(text)
    return text
  }
  function one_comma(text) {
    match(text, /[0-9][0-9][0-9]($|,)/)
    return substr(text, 1, RSTART - 1) "," substr(text, RSTART)
  }
  function badge(name, label, message) {
    printf "{\"schemaVersion\": 1, \"label\": \"%s\", \"message\": \"%s\", \"color\": \"blue\"}\n", label, message \
      > (folder "/badges/" name ".json")
  }

  # The day to compare with: the last one that is at least 30 days old, or the first one there is.
  FILENAME == ARGV[1] {
    if ($1 !~ /^[0-9]/ || $1 >= day) next
    if (!($1 in days)) { days[$1] = 1; if (first == "" || $1 < first) first = $1 }
    if ($1 <= before && $1 > base) base = $1
    earlier[$1, $2, $3] = $4
    next
  }
  FNR == 1 && base == "" { base = first }
  {
    if (!($1 in versions)) { versions[$1] = 1; order[++count] = $1 }
    what = kind($2)
    if (what == "") next
    if (what == "look") { looks += $3; next }
    of[$1, what] += $3
    of[$1, "all"] += $3
    sum[what] += $3
    all += $3
    # All downloads of a release that is younger than 30 days belong to them.
    month += $3 - ($4 > before || base == "" ? 0 : earlier[base, $1, $2])
  }
  END {
    badge("downloads", "downloads", short(all + 0))
    badge("downloads-month", "downloads", short(month + 0) "/month")
    page = folder "/README.md"
    print "# Downloads of openctrl\n" > page
    if (!count) {
      print "Nothing was released yet." > page
      exit
    }
    print "How often the files of each release were downloaded, read on " day " (UTC). The download page counts this. The app" > page
    print "reports nothing.\n" > page
    print "| | Downloads |\n|---|---:|" > page
    print "| All | " long(all + 0) " |" > page
    print "| Last 30 days | " long(month + 0) " |" > page
    print "| macOS | " long(sum["mac"] + sum["mac-update"]) " |" > page
    print "| Windows | " long(sum["windows"] + sum["windows-update"]) " |\n" > page
    print "Installed apps looked for a new version " long(looks + 0) " times. That is no download, so no number above has it.\n" \
      > page
    print "| Version | macOS | macOS update | Windows | Windows update | All |" > page
    print "|---|---:|---:|---:|---:|---:|" > page
    for (i = 1; i <= count; i++) {
      v = order[i]
      print "| " v " | " long(of[v, "mac"] + 0) " | " long(of[v, "mac-update"] + 0) " | " long(of[v, "windows"] + 0) \
        " | " long(of[v, "windows-update"] + 0) " | " long(of[v, "all"] + 0) " |" > page
    }
    print "\nEvery day by itself: [downloads.csv](downloads.csv)" > page
  }
' "$history" "$rows"
