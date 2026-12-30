#!/usr/bin/env bash
# Tries what guards a release, with a key and files that are thrown away afterwards: what has to pass, and above all what has to
# stop. The workflow "Release" runs it first. Usage: test-release.sh
# shellcheck disable=SC2329 # passes and stops call these functions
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

# A key, and the line of the app that belongs to it.
new_key() {
  openssl genpkey -algorithm ed25519 -out "$work/$1.pem" 2> /dev/null
  local digits
  digits=$(openssl pkey -in "$work/$1.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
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
sign() { UPDATE_KEY=$(cat "$work/${1:-ours}.pem") bash scripts/sign-update.sh "$version" "$work/files" > /dev/null; }
check() { bash scripts/check-signed.sh "${1:-$version}" "$work/files" "$work/ours.rs"; }

new_key ours
new_key other
both=(macos-arm64 windows-x64)

release "${both[@]}"
sign
passes "a release that we signed can go out" check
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

echo "# openctrl 0.1.0" > "$work/final.md"
echo "Not final. # openctrl 0.1.0" > "$work/draft.md"
ready() { env PUBLISH_UNSIGNED="$1" bash scripts/release-ready.sh "$version" "$work/$2.md" "$work/$3.rs"; }
echo 'const KEY: Option<&str> = None;' > "$work/none.rs"
passes "a release with everything in place" ready "0.1.0 windows" final ours
stops "notes that are still a draft" "is marked as not final" ready "0.1.0 windows" draft ours
stops "notes that are missing" "is missing" ready "0.1.0 windows" nothing ours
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

# A try is started by hand, a release by a tag. So everything that signs, publishes or knows a secret asks for a pushed tag.
job() { sed 's/ *#.*//' "$1" | awk -v job="$2" '/^  [a-z]+:$/ { inside = ($1 == job ":") } inside'; }
only_for_a_tag() {
  local name jobs
  jobs=$(awk '/^jobs:/ { jobs = 1 } jobs && /^  [a-z]+:$/ { sub(":", "", $1); print $1 }' "$1")
  for name in $jobs; do
    if job "$1" "$name" | grep -qE 'secrets\.|: write|environment:|gh release' \
      && ! job "$1" "$name" | grep -qx "    if: github.event_name == 'push'"; then
      echo "$name could run in a try"
      return 1
    fi
  done
  [ "$(grep -c 'contents: write' "$1")" = 1 ] || { echo "not only one job may publish"; return 1; }
  job "$1" publish | grep -q 'contents: write'
}
# What a try does more than a release loads a large model and listens to a computer voice. Neither may hold up a release.
only_for_a_try() {
  local name
  if ! job "$1" speech | grep -qxF "    if: \${{ !failure() && !cancelled() && github.event_name == 'workflow_dispatch' }}"; then
    echo "speech would run in a release"
    return 1
  fi
  for name in ready test screen build sign check publish; do
    if job "$1" "$name" | grep '^    needs:' | grep -q speech; then
      echo "$name waits for speech"
      return 1
    fi
  done
}
# A try may leave the tests out, a release never. Those that press keys on a Windows screen are a workflow of their own.
# shellcheck disable=SC2016 # ${{ }} belongs to GitHub, not to this script
tests_first() {
  local pair file
  for pair in test:ci screen:windows-desktop; do
    file=${pair#*:}.yml
    job "$1" "${pair%:*}" > "$work/job"
    grep -qxF "    uses: ./.github/workflows/$file" "$work/job" || { echo "a release would never start $file"; return 1; }
    grep -qxF "    if: github.event_name == 'push'" "$work/job" || { echo "a release could go without $file"; return 1; }
  done
  job "$1" build | grep -qxF "    needs: [ready, test, screen]" || { echo "packages would not wait for the tests"; return 1; }
  # "Not failed" is not enough: a job that never got a computer from GitHub counts as cancelled, and what needs it could go on.
  job "$1" build | tr -s ' \n' ' ' | grep -qF " if: >- !cancelled() && needs.ready.result == 'success' && (github.event_name ==\
 'workflow_dispatch' || (needs.test.result == 'success' && needs.screen.result == 'success')) strategy:" \
    || { echo "packages would ignore the tests"; return 1; }
}
workflow=.github/workflows/release.yml
passes "a release is tested before it is built" tests_first "$workflow"
sed "s/^      !cancelled() \&\& /      always() \&\& /" "$workflow" > "$work/open.yml"
stops "a workflow in which packages ignore the tests" "would ignore the tests" tests_first "$work/open.yml"
for good in needs.ready.result needs.test.result needs.screen.result; do
  sed "s/$good == 'success'/$good != 'failure'/" "$workflow" > "$work/open.yml"
  stops "a workflow in which packages go on without $good" "would ignore the tests" tests_first "$work/open.yml"
done
for fewer in "ready" "[ready, test]" "[ready, screen]"; do
  sed "s/^    needs: \[ready, test, screen\]\$/    needs: $fewer/" "$workflow" > "$work/open.yml"
  stops "a workflow in which packages wait only for $fewer" "would not wait" tests_first "$work/open.yml"
done
for pair in test:ci screen:windows-desktop; do
  awk -v job="${pair%:*}" '/^  [a-z]+:$/ { inside = ($1 == job ":") } !inside' "$workflow" > "$work/open.yml"
  stops "a workflow without the job ${pair%:*}" "never start ${pair#*:}.yml" tests_first "$work/open.yml"
  awk -v job="${pair%:*}" '/^  [a-z]+:$/ { inside = ($1 == job ":") } !(inside && /^    if:/)' "$workflow" > "$work/open.yml"
  stops "a workflow in which the job ${pair%:*} has no condition" "could go without ${pair#*:}.yml" tests_first "$work/open.yml"
done
passes "a release does not wait for what only a try does" only_for_a_try "$workflow"
awk '/^  [a-z]+:$/ { inside = ($1 == "speech:") } !(inside && /^    if:/)' "$workflow" > "$work/open.yml"
stops "a workflow in which a release would try speech, too" "speech would run in a release" only_for_a_try "$work/open.yml"
sed 's/^    needs: \[ready, build\]$/    needs: [ready, build, speech]/' "$workflow" > "$work/open.yml"
stops "a workflow in which a release waits for speech" "sign waits for speech" only_for_a_try "$work/open.yml"
passes "a try can neither sign nor publish" only_for_a_tag "$workflow"
# And this check can fail.
for name in sign publish; do
  awk -v job="$name" '/^  [a-z]+:$/ { inside = ($1 == job ":") } !(inside && /^    if:/)' "$workflow" > "$work/open.yml"
  stops "a workflow in which a try could reach the job $name" "$name could run in a try" only_for_a_tag "$work/open.yml"
done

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
