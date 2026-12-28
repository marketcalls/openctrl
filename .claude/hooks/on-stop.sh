#!/usr/bin/env bash
# In a cloud session, work is not finished until scripts/check.sh passes. Exit code 2 sends the session back to work.
# On the owner's computer this does nothing: hooks run outside the sandbox there.
[ "${CLAUDE_CODE_REMOTE:-}" = "true" ] || exit 0
cd "$CLAUDE_PROJECT_DIR" || exit 2

log=${TMPDIR:-/tmp}/openctrl-check.log
tries=${TMPDIR:-/tmp}/openctrl-check.tries

if bash scripts/check.sh > "$log" 2>&1 < /dev/null; then
  rm -f "$tries"
  exit 0
fi

# After three attempts the session may stop, so that a check that cannot pass does not keep it busy forever.
echo try >> "$tries"
if [ "$(wc -l < "$tries")" -gt 3 ]; then
  rm -f "$tries"
  echo '{"systemMessage": "scripts/check.sh still fails after three attempts"}'
  exit 0
fi

{
  echo "scripts/check.sh failed:"
  tail -n 80 "$log" | tail -c 8000
  echo "If a check is wrong or something is out of reach, say so instead of working around it."
} >&2
echo "Checks failed"
exit 2
