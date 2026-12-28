#!/usr/bin/env bash
# Stops a release whose tag, version and code do not belong together. Usage: check-release.sh v0.1.0
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tag=${1:?usage: check-release.sh v0.1.0}
fail() { echo "error: $1"; exit 1; }

[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "$tag is not a version tag such as v0.1.0"
[ -f Cargo.toml ] || fail "there is no app to release yet (no Cargo.toml)"
version=$(sed -nE '/^\[workspace\.package\]/,/^\[/ s/^version *= *"([^"]+)".*/\1/p' Cargo.toml | head -1)
[ -n "$version" ] || fail "Cargo.toml has no version under [workspace.package]"
[ "v$version" = "$tag" ] || fail "the tag is $tag, but Cargo.toml says $version"
[ -x scripts/package-macos.sh ] || fail "scripts/package-macos.sh is missing, so nothing can be packaged"
ls "docs/benchmarks/$version".md > /dev/null 2>&1 || fail "docs/benchmarks/$version.md is missing: the benchmark comes before the release"
git merge-base --is-ancestor "$tag" origin/main || fail "$tag is not on main"
echo "$tag is ready to be tested and built."
