#!/usr/bin/env bash
# Everything that has to pass before a commit, in CI and before a cloud session may finish.
# Runs every check, then lists what failed.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
failed=()

run() {
  local name=$1
  shift
  echo "== $name"
  "$@" || failed+=("$name")
}

run "Repository" bash scripts/check-repo.sh

if command -v shellcheck > /dev/null; then
  run "Shell scripts" shellcheck scripts/*.sh .claude/hooks/*.sh
fi

if [ -f Cargo.toml ]; then
  run "Format" cargo fmt --all --check
  run "Lints" cargo clippy --workspace --all-targets --locked -- -D warnings
  run "Tests" cargo test --workspace --locked
else
  echo "== Rust: no code yet"
fi

if [ ${#failed[@]} -gt 0 ]; then
  echo
  printf 'FAILED: %s\n' "${failed[@]}"
  exit 1
fi
echo "All checks passed."
