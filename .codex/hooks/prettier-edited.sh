#!/bin/sh
# PostToolUse(Edit|Write): prettier the edited src/*.ts(x) file, but only if its
# committed version was already clean. 33 files are not prettier-clean (some from
# upstream); reformatting them whole would bury real changes and upstream merges.
f=$(jq -r '.tool_input.file_path // .tool_response.filePath // empty')
[ -n "$f" ] && [ -f "$f" ] || exit 0
# Resolve the checkout that owns the file (main checkout or a worker's worktree).
root=$(git -C "$(dirname "$f")" rev-parse --show-toplevel 2>/dev/null) || exit 0
rel=${f#"$root"/}
case "$rel" in
  src/*.ts|src/*.tsx) ;;
  *) exit 0 ;;
esac
cd "$root" || exit 0
p=node_modules/.bin/prettier
[ -x "$p" ] || p="$CLAUDE_PROJECT_DIR/node_modules/.bin/prettier"
[ -x "$p" ] || exit 0
# New (untracked) files have no committed version: format them.
if git cat-file -e "HEAD:$rel" 2>/dev/null; then
  git show "HEAD:$rel" | "$p" --check --stdin-filepath "$rel" >/dev/null 2>&1 || exit 0
fi
"$p" --write --log-level warn "$f"
