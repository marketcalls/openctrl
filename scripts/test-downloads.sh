#!/usr/bin/env bash
# Tries how downloads are counted, with made-up numbers and without the internet. Usage: test-downloads.sh
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
wrong=0

# is NAME FILE TEXT: the file has a line with this text.
is() {
  if grep -qF -- "$3" "$work/$2"; then echo "ok     $1"; else
    echo "WRONG  $1: \"$3\" is not in $2:"
    sed 's/^/       /' "$work/$2"
    wrong=1
  fi
}
count() { scripts/count-downloads.sh "$work/rows" "$work/downloads.csv" 2027-03-20 "$work"; }

# Before the first release there is nothing to count, and the page of the project still needs its badges.
: > "$work/rows"
count
is "without a release it says 0" badges/downloads.json '"message": "0"'
is "and 0 for the month" badges/downloads-month.json '"message": "0/month"'
is "and the page says so" README.md "Nothing was released yet."

cat > "$work/rows" << 'ROWS'
v0.2.0,openctrl-0.2.0-macos-arm64.dmg,40,2027-03-12
v0.2.0,openctrl-0.2.0-windows-x64-setup.exe,300,2027-03-12
v0.2.0,openctrl-update-0.2.0-macos-arm64.tar.gz,5,2027-03-12
v0.2.0,openctrl-update-0.2.0-windows-x64.tar.gz,20,2027-03-12
v0.2.0,openctrl-latest,9000,2027-03-12
v0.2.0,SHA256SUMS.txt,70,2027-03-12
v0.1.0,openctrl-0.1.0-macos-arm64.dmg,100,2027-02-05
v0.1.0,openctrl-0.1.0-windows-x64-setup.exe,1000,2027-02-05
v0.1.0,openctrl-latest,5000,2027-02-05
ROWS
cat > "$work/downloads.csv" << 'CSV'
date,version,file,downloads_so_far
2027-02-10,v0.1.0,openctrl-0.1.0-macos-arm64.dmg,10
2027-02-10,v0.1.0,openctrl-0.1.0-windows-x64-setup.exe,100
2027-02-18,v0.1.0,openctrl-0.1.0-macos-arm64.dmg,60
2027-02-18,v0.1.0,openctrl-0.1.0-windows-x64-setup.exe,600
2027-02-18,v0.1.0,openctrl-latest,2000
2027-03-01,v0.1.0,openctrl-0.1.0-macos-arm64.dmg,90
2027-03-01,v0.1.0,openctrl-0.1.0-windows-x64-setup.exe,900
CSV
count
# 40 + 300 + 5 + 20 + 100 + 1000. Looking for a new version is no download, and neither is the list of checksums.
is "installers and updates count, the rest does not" badges/downloads.json '"message": "1.5k"'
# Everything of 0.2.0, which is younger than 30 days, and of 0.1.0 what came after 2027-02-18.
is "the last 30 days" badges/downloads-month.json '"message": "805/month"'
is "all of them" README.md "| All | 1,465 |"
is "the last 30 days on the page" README.md "| Last 30 days | 805 |"
is "by system: the Mac" README.md "| macOS | 145 |"
is "by system: Windows" README.md "| Windows | 1,320 |"
is "looks for a new version are told apart" README.md "14,000"
is "a version with its files" README.md "| v0.2.0 | 40 | 5 | 300 | 20 | 365 |"
is "a version without updates" README.md "| v0.1.0 | 100 | 0 | 1,000 | 0 | 1,100 |"
is "the day" README.md "2027-03-20"

# With a history that is shorter than 30 days, the oldest numbers are the beginning.
printf '%s\n' "date,version,file,downloads_so_far" "2027-03-10,v0.1.0,openctrl-0.1.0-macos-arm64.dmg,30" > "$work/downloads.csv"
printf '%s\n' "v0.1.0,openctrl-0.1.0-macos-arm64.dmg,31,2027-01-01" > "$work/rows"
count
is "a short history" badges/downloads-month.json '"message": "1/month"'
# The day after a release, what came on its first day still belongs to the month.
printf '%s\n' "v0.1.0,openctrl-0.1.0-macos-arm64.dmg,31,2027-03-10" > "$work/rows"
count
is "a new release" badges/downloads-month.json '"message": "31/month"'
# Today is in the history already when this runs a second time. It is nothing to compare with.
printf '%s\n' "date,version,file,downloads_so_far" "2027-03-20,v0.1.0,openctrl-0.1.0-macos-arm64.dmg,30" > "$work/downloads.csv"
printf '%s\n' "v0.1.0,openctrl-0.1.0-macos-arm64.dmg,31,2027-01-01" > "$work/rows"
count
is "today twice" badges/downloads-month.json '"message": "31/month"'

# How large numbers are written on a badge.
for pair in 999=999 1000=1k 1049=1k 1050=1.1k 11134=11.1k 999949=999.9k 999960=999.9k 1000000=1M 2340000=2.3M; do
  printf 'v0.1.0,openctrl-0.1.0-macos-arm64.dmg,%s,2027-03-10\n' "${pair%=*}" > "$work/rows"
  count
  is "${pair%=*} on a badge" badges/downloads.json "\"message\": \"${pair#*=}\""
done

[ "$wrong" -eq 0 ] && echo "The downloads are counted as they should be."
exit "$wrong"
