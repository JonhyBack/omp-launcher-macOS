#!/bin/sh
# Stop / SubagentStop: there is no test suite, so tsc / cargo check are the safety net.
# Usage: typecheck-on-stop.sh [all|ts|rust]  (default all; workers pass their own side so a
# parallel worker's half-done edits on the other side don't block them).
# Runs only for sides with uncommitted changes; blocks on errors so the agent fixes them.
# cfg(windows) code is NOT checked here (no Windows target locally).
side=${1:-all}
input=$(cat)
# Already continuing because of this hook: don't loop.
[ "$(printf '%s' "$input" | jq -r '.stop_hook_active // false')" = "true" ] && exit 0
# Worktree-isolated workers run in their own checkout; CLAUDE_PROJECT_DIR stays at the main one.
cwd=$(printf '%s' "$input" | jq -r '.cwd // empty')
root=$(git -C "${cwd:-$CLAUDE_PROJECT_DIR}" rev-parse --show-toplevel 2>/dev/null) || exit 0
cd "$root" || exit 0

changed=$(git status --porcelain --untracked-files=all 2>/dev/null | cut -c4-)
errors=""

if [ "$side" != rust ] && printf '%s\n' "$changed" | grep -qE '^(src/.*\.tsx?|tsconfig.*\.json|package\.json)$'; then
  tsc=node_modules/.bin/tsc
  [ -x "$tsc" ] || tsc="$CLAUDE_PROJECT_DIR/node_modules/.bin/tsc"
  out=$("$tsc" --noEmit -p . 2>&1) || errors="$errors
tsc --noEmit failed:
$(printf '%s\n' "$out" | grep 'error TS' | head -30)"
fi

if [ "$side" != ts ] && printf '%s\n' "$changed" | grep -qE '^src-tauri/(src/.*\.rs|Cargo\.toml|tauri\.conf\.json|capabilities/.*)$'; then
  out=$(cargo check --quiet --manifest-path src-tauri/Cargo.toml --message-format short 2>&1) || errors="$errors
cargo check failed:
$(printf '%s\n' "$out" | grep -E '^(src|error)' | grep -v warning | head -30)"
fi

[ -z "$errors" ] && exit 0
jq -n --arg r "Type-check failed; fix before finishing:$errors" '{decision: "block", reason: $r}'
