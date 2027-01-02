#!/usr/bin/env bash
# Tries what guards a release, with a key and files that are thrown away afterwards: what has to pass, and above all what has to
# stop. The job "ready" runs it first. Usage: test-release.sh
# shellcheck disable=SC2329,SC2317 # passes and stops call these functions. The second number is the one of older versions.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
version=0.1.0
wrong=0

passes() {
  local name=$1
  shift
  if "$@" > "$work/said" 2>&1; then echo "ok     $name"; else tell "$name"; fi
}
# It has to stop for the right reason, so the second word is a part of what it says.
stops() {
  local name=$1 reason=$2
  shift 2
  if "$@" > "$work/said" 2>&1 || ! grep -qF -- "$reason" "$work/said"; then tell "$name"; else echo "ok     $name"; fi
}
tell() {
  echo "WRONG  $1"
  sed 's/^/       /' "$work/said"
  wrong=1
}

openssl=$(bash scripts/tool.sh openssl)
# A key, and the line of the app that belongs to it.
new_key() {
  "$openssl" genpkey -algorithm ed25519 -out "$work/$1.pem" 2> /dev/null
  local digits
  digits=$("$openssl" pkey -in "$work/$1.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
  echo "const KEY: Option<&str> = Some(\"$digits\");" > "$work/$1.rs"
}
# A folder with a finished release in it. The files are nothing but a few letters.
release() {
  rm -rf "$work/files"
  mkdir "$work/files"
  local system
  for system in "$@"; do echo "openctrl for $system" > "$work/files/openctrl-update-$version-$system.tar.gz"; done
  echo "the installer" > "$work/files/openctrl-$version-macos-arm64.dmg"
}
sign() { UPDATE_KEY=$("$openssl" base64 -A -in "$work/${1:-ours}.pem") bash scripts/sign-update.sh "$version" "$work/files" > /dev/null; }
check() { bash scripts/check-signed.sh "${1:-$version}" "$work/files" "$work/ours.rs"; }

new_key ours
new_key other
both=(macos-arm64 windows-x64)

release "${both[@]}"
sign
passes "a release that we signed can go out" check
# The one that comes with a Mac cannot sign with this kind of key. It must not matter that it is found first, for nothing.
mkdir "$work/old"
printf '#!/bin/sh\necho "unknown option"\nexit 1\n' > "$work/old/openssl"
chmod +x "$work/old/openssl"
rm "$work/files/openctrl-latest"
with_an_old_one_first() { PATH="$work/old:$PATH" sign; }
passes "signing where an old openssl is found first" with_an_old_one_first
passes "that release can go out, too" check
stops "a list about another version" "about 0.1.0" check 0.2.0
stops "an app without a public key, which could never check an update" "no public key" \
  bash scripts/check-signed.sh "$version" "$work/files" <(echo 'const KEY: Option<&str> = None;')
echo "more" >> "$work/files/openctrl-update-$version-windows-x64.tar.gz"
stops "a file that was changed after it was signed" "openctrl-update-$version-windows-x64.tar.gz: NotOurs" check

release "${both[@]}"
sign other
stops "a list that somebody else signed" "macos-arm64: NotOurs" check
stops "a release without a key" "the private key is missing" \
  env -u UPDATE_KEY bash scripts/sign-update.sh "$version" "$work/files"
stops "a key with its line breaks, of which a service may lose some" "UPDATE_KEY is not a key in base64" \
  env UPDATE_KEY="$(cat "$work/ours.pem")" bash scripts/sign-update.sh "$version" "$work/files"
rm "$work/files/openctrl-latest"
stops "a release without a signed list" "openctrl-latest is missing" check

release macos-arm64
sign
stops "a release that forgot Windows" "nothing for windows-x64" check
release "${both[@]}"
sign
echo "late" > "$work/files/openctrl-update-$version-linux-x64.tar.gz"
stops "an update file that is not in the list" "linux-x64.tar.gz is not in the signed list" check
rm "$work/files/openctrl-update-$version-linux-x64.tar.gz"
head -c 70000 /dev/zero >> "$work/files/openctrl-latest"
stops "a list that is longer than the app reads" "longer than" check

# Stands in for the program that talks to the release page, and writes down what it was asked to do.
release "${both[@]}"
sign
mkdir "$work/page"
printf '#!/bin/sh\necho "$@" > "%s/asked"\n' "$work" > "$work/page/gh"
chmod +x "$work/page/gh"
publish() { env -u CI -u GH_TOKEN PATH="$work/page:$PATH" "$@" bash scripts/publish.sh "$version" "$work/files"; }
passes "a person who publishes the files" publish
everything_is_there() {
  local file
  for file in "$work"/files/*; do grep -qF "/$(basename "$file")" "$work/asked" || { echo "without $file"; return 1; }; done
  grep -q "^release create v$version .*--verify-tag .*--notes-file docs/releases/$version.md" "$work/asked" || { cat "$work/asked"; return 1; }
  [ "$(wc -l < "$work/files/SHA256SUMS.txt")" -eq 4 ] || { echo "not 4 checksums"; return 1; }
  (cd "$work/files" && shasum -a 256 -c SHA256SUMS.txt)
}
passes "with every file and its checksum" everything_is_there
passes "publishing the same files once more" publish
passes "also then without a checksum of the checksums" everything_is_there
passes "a computer of CI that may publish" publish CI=true GH_TOKEN=x
touch "$work/files/._openctrl-$version-macos-arm64.dmg"
passes "files that a Mac has handed on" publish CI=true GH_TOKEN=x
only_what_belongs_there() { if grep -qF "/._" "$work/asked"; then echo "the stray file went out, too"; return 1; fi; }
passes "without the stray one beside them" only_what_belongs_there
rm "$work/files/._openctrl-$version-macos-arm64.dmg"
rm "$work/asked"
stops "a computer of CI that may not" "GH_TOKEN is missing" publish CI=true
touch "$work/files/notes.txt"
stops "a file that does not belong there" "notes.txt" publish
rm "$work/files/notes.txt" "$work/files/openctrl-latest"
stops "files that nobody signed" "nobody has signed" publish
[ ! -e "$work/asked" ] || { echo "WRONG  one of them went out"; wrong=1; }

echo "# openctrl 0.1.0" > "$work/final.md"
echo "Not final. # openctrl 0.1.0" > "$work/draft.md"
printf '# Changelog\n\n## 0.1.0 (2026-12-31)\n\n- The first one.\n\n## 0.0.9\n' > "$work/changes.md"
printf '# Changelog\n\n## 0.0.9 (2026-12-30)\n\n- Before 0.1.0.\n\n## 0.1.01\n' > "$work/old.md"
printf '# Changelog\n\n## 0.1.0 (2026-12-31)\n\n## 0.0.9\n\n- Something.\n' > "$work/empty.md"
ready() {
  env PUBLISH_UNSIGNED="$1" \
    bash scripts/release-ready.sh "$version" "$work/$2.md" "$work/$3.rs" "$work/${4:-changes}.md" \
    "$work/${5:-orders}.md"
}
printf '| Order | What exactly | Held by |\n|---|---|---|\n| No open questions | Never | a test |\n' > "$work/orders.md"
{ cat "$work/orders.md"; echo '| The mouse | Never | open |'; } > "$work/open.md"
echo 'const KEY: Option<&str> = None;' > "$work/none.rs"
passes "a release with everything in place" ready "0.1.0 windows" final ours
stops "notes that are still a draft" "is marked as not final" ready "0.1.0 windows" draft ours
stops "notes that are missing" "is missing" ready "0.1.0 windows" nothing ours
stops "a version that the changelog does not know" "CHANGELOG" ready "0.1.0 windows" final ours old
stops "a version of which the changelog says nothing" "CHANGELOG" ready "0.1.0 windows" final ours empty
stops "a changelog that is missing" "CHANGELOG" ready "0.1.0 windows" final ours nothing
stops "an order of the owner that no test holds" "| The mouse | Never | open |" ready "0.1.0 windows" final ours changes open
stops "a list of orders that is missing" "is missing" ready "0.1.0 windows" final ours changes nothing
stops "an app without a public key, before anything is built" "no public key" ready "0.1.0 windows" final none
stops "a setup without a signature that nobody agreed to" "PUBLISH_UNSIGNED" ready "" final ours
stops "a yes that was for another version" "PUBLISH_UNSIGNED" ready "0.0.9 windows" final ours
stops "a yes that was for another system" "PUBLISH_UNSIGNED" ready "0.1.0 macos" final ours

apple() { env -u APPLE_CERTIFICATE -u APPLE_CERTIFICATE_PASSWORD -u APPLE_NOTARY_KEY -u APPLE_NOTARY_KEY_ID \
  -u APPLE_NOTARY_ISSUER "$@" bash scripts/sign-macos.sh "$version" "$work"; }
stops "an unsigned app for the Mac that nobody agreed to" "PUBLISH_UNSIGNED" apple PUBLISH_UNSIGNED="0.1.0 windows"
passes "an unsigned app for the Mac after a clear yes" apple PUBLISH_UNSIGNED="0.1.0 macos windows"
stops "a certificate without its password, also after a yes" "APPLE_CERTIFICATE_PASSWORD is missing" \
  apple PUBLISH_UNSIGNED="0.1.0 macos windows" APPLE_CERTIFICATE=x
# Stands in for the program that changes the keychains, so that this test never touches the ones of a person.
mkdir "$work/keychain"
printf '#!/bin/sh\necho "the keychain was asked"\nexit 1\n' > "$work/keychain/security"
chmod +x "$work/keychain/security"
with_all_five() { apple CI=true PATH="$work/keychain:$PATH" APPLE_CERTIFICATE=eA== APPLE_CERTIFICATE_PASSWORD=x \
  APPLE_NOTARY_KEY="$1" APPLE_NOTARY_KEY_ID=x APPLE_NOTARY_ISSUER=x; }
stops "a key from Apple with its line breaks, before a keychain is changed" "APPLE_NOTARY_KEY is not a key in base64" \
  with_all_five "$(cat "$work/ours.pem")"
stops "a key from Apple in one line, but only at the keychain" "the keychain was asked" \
  with_all_five "$("$openssl" base64 -A -in "$work/ours.pem")"

# The engine for speech is not written in Rust, so its notices are written down by hand and could stay behind.
engine=$(sed -n '/^name = "sherpa-onnx"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)
notices() { bash scripts/licenses.sh x86_64-pc-windows-msvc "$work/THIRD-PARTY.txt" packaging/licenses/about.toml "$1"; }
cp -R packaging/licenses/more "$work/more"
sed "s/^sherpa-onnx $engine\$/sherpa-onnx 0.0.1/" packaging/licenses/more/sherpa-onnx.txt > "$work/more/sherpa-onnx.txt"
stops "a new engine for speech with the notices of an old one" "says nothing about sherpa-onnx $engine" notices "$work/more"
rm "$work/more/sherpa-onnx.txt"
stops "an engine for speech without its notices" "says nothing about sherpa-onnx $engine" notices "$work/more"
cp packaging/licenses/more/sherpa-onnx.txt "$work/more/"
rm "$work/more/tinyasr.txt"
stops "a part in this repository without its notices" "says nothing about tinyasr" notices "$work/more"

# An app without what it needs to understand speech would still start, and only the person would notice.
for file in small-en-es-it-pt/en-es-it-pt.tzf detector/silero_vad.onnx; do
  mkdir -p "$work/speech/$(dirname "$file")"
  for part in "$file" "$(dirname "$file")/LICENSE" "$(dirname "$file")/openctrl.txt"; do echo x > "$work/speech/$part"; done
done
passes "a package with what it needs to understand speech" bash scripts/pack-speech.sh "$work/speech" "$work/packed"
passes "that is all there" diff -r "$work/speech" "$work/packed"
rm "$work/speech/detector/silero_vad.onnx"
stops "a package without a part of it" "detector/silero_vad.onnx is missing" \
  bash scripts/pack-speech.sh "$work/speech" "$work/packed-2"

# What a push starts, what a person starts to try something, and what a tag starts are three workflows in one file.
# Prints one of its blocks without comments: part workflows release, or part jobs sign.
part() {
  sed -E 's/(^| +)#( .*|$)//' "$1" | awk -v top="$2" -v name="$3" '
    /^[a-z]/ { inside = ($1 == top ":"); next }
    /^  [a-z]/ { block = (inside && $1 == name ":") }
    block && NF'
}
# Each job of a workflow with what it waits for and the keys that it gets, one per line.
order() {
  part "$1" workflows "$2" | awk '
    /^      - / { if (job) print job; job = $2; sub(":", "", job); next }
    /^          (requires|context|type|name|when|filters):/ { sub(/^ +/, ""); job = job " " $0 }
    END { if (job) print job }'
}
# A release waits for every test, for the yes of the owner and for the check of the finished files, one after the other. The
# keys are there only after that yes, and only for the job that needs them.
# Every job has to name the tag itself, or CircleCI leaves it out.
a_release_in_order() {
  [ "$(part "$1" workflows release | sed -n 's/^    when: //p')" = 'pipeline.git.tag matches /^v[0-9]+\.[0-9]+\.[0-9]+$/' ] \
    || { echo "something else than a version tag could start a release"; return 1; }
  diff <(order "$1" release) - << 'END' || { echo "a release would not go in this order"; return 1; }
ready filters: &version-tag pipeline.git.tag matches /^v[0-9]+\.[0-9]+\.[0-9]+$/
check-linux requires: [ready] filters: *version-tag
check-mac requires: [ready] filters: *version-tag
check-windows requires: [ready] filters: *version-tag
build-mac requires: [check-linux, check-mac, check-windows] filters: *version-tag
build-windows requires: [check-linux, check-mac, check-windows] filters: *version-tag
the-owner-says-yes type: approval requires: [build-mac, build-windows] filters: *version-tag
sign context: [release-keys] requires: [the-owner-says-yes] filters: *version-tag
check-signed requires: [sign] filters: *version-tag
publish context: [release-page] requires: [check-signed] filters: *version-tag
END
  part "$1" workflows release | grep -qx '          release: true' || { echo "it would not look whether all is ready"; return 1; }
}
# The two lines that hand out keys are the ones above.
no_keys_elsewhere() {
  [ "$(sed -E 's/(^| +)#( .*|$)//' "$1" | grep -cw context)" = 2 ] || { echo "another job could get the keys"; return 1; }
}
# Those that press keys on a Windows screen are a part of the check on Windows.
the_screen_too() {
  part "$1" jobs check-windows | grep -qF 'cargo test --locked -p openctrl-desktop windows:: -- --ignored' \
    || { echo "a release could go without the tests on the screen"; return 1; }
}
# Every branch can keep something for later runs. It must not get into a package, or next to the keys.
nothing_from_before() {
  local name
  for name in ready build-mac build-windows sign check-signed publish; do
    [ -n "$(part "$1" jobs "$name")" ] || { echo "there is no job $name"; return 1; }
    if part "$1" jobs "$name" | grep -E 'cache|earlier'; then echo "$name takes something from an earlier run"; return 1; fi
  done
}
# A computer of CI has no Rust of its own. Next to the keys nothing gets compiled, because that would run code of others there.
rust_where_it_is_needed() {
  local name
  while read -r name; do
    if part "$1" jobs "$name" | grep -qE '^      - rust(-and-earlier-work:)?$'; then
      case $name in sign | publish) echo "$name could compile something next to the keys"; return 1 ;; esac
    else
      case $name in sign | publish) ;; *) echo "$name has no Rust"; return 1 ;; esac
    fi
  done < <(sed -n '/^jobs:/,/^workflows:/s/^  \([a-z-]*\):$/\1/p' "$1")
}
# Whether that kind of computer can sign at all has to be known before the owner says yes.
signing_is_tried() {
  part "$1" jobs build-mac | grep -qF 'bash scripts/test-release.sh' || { echo "nobody tries whether it can sign"; return 1; }
  [ "$(part "$1" jobs build-mac | grep executor)" = "$(part "$1" jobs sign | grep executor)" ] \
    || { echo "another kind of computer signs"; return 1; }
}
workflow=.circleci/config.yml
passes "a release in the right order" a_release_in_order "$workflow"
passes "keys only for the two jobs that need them" no_keys_elsewhere "$workflow"
passes "a release with the tests on the screen" the_screen_too "$workflow"
passes "packages without anything from earlier runs" nothing_from_before "$workflow"
passes "Rust for all jobs that need it, and not next to the keys" rust_where_it_is_needed "$workflow"
passes "a try of the signing before the owner says yes" signing_is_tried "$workflow"
# And these checks can fail.
changed() { sed "$1" "$workflow" > "$work/open.yml"; ! cmp -s "$workflow" "$work/open.yml"; }
for change in 's/requires: \[check-linux, check-mac, check-windows\]/requires: [check-linux, check-mac]/' \
  's/requires: \[the-owner-says-yes\]/requires: [build-mac, build-windows]/' 's/requires: \[check-signed\]/requires: [sign]/' \
  's/context: \[release-page\]/context: [release-page, release-keys]/' '/^          type: approval$/d' \
  '/^      - publish:$/,$ { /filters: /d; }' '/^          filters: &version-tag/d'; do
  passes "a changed order to test with" changed "$change"
  stops "a workflow after $change" "not go in this order" a_release_in_order "$work/open.yml"
done
passes "a changed start to test with" changed 's/^    when: pipeline.git.tag matches .*/    when: pipeline.git.branch == "main"/'
stops "a release that a push to main starts" "something else than a version tag" a_release_in_order "$work/open.yml"
passes "a try with keys to test with" changed 's/^          release: false$/&\n          context: [release-keys]/'
stops "a try that gets the keys" "another job could get the keys" no_keys_elsewhere "$work/open.yml"
passes "a check without a screen to test with" changed '/openctrl-desktop windows::/d'
stops "a release without the tests on the screen" "without the tests on the screen" the_screen_too "$work/open.yml"
passes "packages with earlier work to test with" changed '/^  build-mac:$/,/- rust$/ s/- rust$/- rust-and-earlier-work:\n          of: check-mac/'
stops "packages with something from an earlier run" "build-mac takes something" nothing_from_before "$work/open.yml"
passes "a job without Rust to test with" changed '/^  build-windows:$/,/- rust$/ s/- rust$/- checkout/'
stops "a job that needs Rust and has none" "build-windows has no Rust" rust_where_it_is_needed "$work/open.yml"
passes "a signing job with Rust to test with" changed '/^  sign:$/,/- checkout$/ s/- checkout$/- rust/'
stops "Rust next to the keys" "sign could compile something" rust_where_it_is_needed "$work/open.yml"
passes "a build that does not try to sign to test with" changed '/^  build-mac:$/,/^  build-windows:$/ { /test-release/d; }'
stops "a computer that nobody tried to sign with" "nobody tries whether it can sign" signing_is_tried "$work/open.yml"
passes "another computer that signs to test with" changed '/^  sign:$/,/executor/ s/executor: mac/executor: linux/'
stops "a computer that signs and was not tried" "another kind of computer signs" signing_is_tried "$work/open.yml"

# In a build with the feature "benchmark", a program can say yes for a person. So whatever builds something for people must not
# even have the word, or it could come in through a variable. And no other feature may bring it along.
only_a_person_answers() {
  local manifest=$1 file found
  shift
  for file in "$@"; do
    found=$(sed -E 's/(^| )#.*//' "$file" | grep -wE 'benchmark|all-features' || true)
    [ -z "$found" ] || { echo "$file could build it: $found"; return 1; }
  done
  found=$(sed 's/ *#.*//' "$manifest" | grep -w benchmark || true)
  [ "$found" = "benchmark = []" ] || { echo "another feature brings it: $found"; return 1; }
}
manifest=crates/openctrl/Cargo.toml
builders=()
# In CI only the command "more-checks" may name it, and nothing that builds packages uses that one.
awk '/^  [a-z]/ { more = ($1 == "more-checks:") } !more' "$workflow" | grep -v '^      - more-checks$' > "$work/config.yml"
builders+=("$work/config.yml")
for name in build-mac build-windows try-windows; do
  part "$workflow" jobs "$name" | grep -q more-checks && { echo "WRONG: $name uses more-checks"; wrong=1; }
done
for file in scripts/*.sh scripts/*.ps1 .github/workflows/*.yml; do
  case "$file" in
    scripts/check.sh | .github/workflows/ci.yml) ;; # only test
    scripts/check-release.sh | scripts/test-release.sh) ;; # only look
    *) builders+=("$file") ;;
  esac
done
passes "nothing that people get lets a program answer for them" only_a_person_answers "$manifest" "${builders[@]}"
# And this check can fail.
for more in "cargo build --features benchmark" "features=engine,benchmark" "cargo build --all-features"; do
  { cat scripts/build-programs.sh; echo "$more"; } > "$work/build.sh"
  stops "packages with $more" "could build it" only_a_person_answers "$manifest" "$work/build.sh"
done
for more in 'default = ["benchmark"]' 'other = ["engine", "benchmark"]'; do
  awk -v more="$more" '{ print } /^\[features\]$/ { print more }' "$manifest" > "$work/Cargo.toml"
  stops "a feature with $more" "another feature" only_a_person_answers "$work/Cargo.toml" "${builders[@]}"
done

# Should such a program get here all the same, it says so itself.
sentence=$(sed -nE 's/^const MARK: &str = "(.*)";$/\1/p' crates/openctrl/src/benchmark/run.rs)
printf 'some program\0%s\0more' "$sentence" > "$work/answers"
printf 'some program\0more' > "$work/asks"
passes "a program that asks a person" bash scripts/for-people.sh "$work/asks"
stops "a program that lets another one answer" "not for people" bash scripts/for-people.sh "$work/asks" "$work/answers"
stops "a program that is not there" "is not there" bash scripts/for-people.sh "$work/nothing"
passes "every program in a package was looked at" grep -q 'bash scripts/for-people.sh "target/release/' scripts/build-programs.sh

[ "$wrong" = 0 ] && echo "Everything that has to stop a release stops it."
exit "$wrong"
