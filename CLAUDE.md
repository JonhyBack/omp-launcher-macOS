@AGENTS.md

# Claude Code specifics

## Instruction files

`AGENTS.md` files are the shared source (Codex reads them too); each `CLAUDE.md` only imports its sibling
`AGENTS.md` and adds Claude-only notes. Edit the `AGENTS.md`, not the import stub. Keep the root
`AGENTS.md` under 32 KiB (Codex's default cap). Subtree files load lazily when you touch files there —
subagents may not get them, so delegation prompts must restate the rules that matter.

## Hooks (`.claude/settings.json`)

- PostToolUse `Edit|Write`: Prettier on the edited `src/**/*.ts(x)` file, only if its committed version
  was already clean (`.claude/hooks/prettier-edited.sh`).
- Stop: `tsc` / `cargo check` for whichever side has uncommitted changes; blocks on errors
  (`.claude/hooks/typecheck-on-stop.sh`). Workers run the same script on their own side via frontmatter hooks.

## Skills

- `/upstream-sync` — merge upstream (Tauri v1) with the v1→v2 translation table and verification.
- `/release-macos <version>` — bump the three version files, build the pkg, tag after confirmation.

## Agents and orchestration

Design and usage: `.claude/agents/README.md`. Summary:

- Orchestrated session: `claude --agent orchestrator` (main thread plans, delegates, integrates; never edits).
- Workers: `rust-worker`, `frontend-worker`, `infra-worker` (edit within their area).
- Read-only: `verifier` (builds/checks/runs), `reviewer` (correctness), `platform-reviewer` (cfg/FFI/
  capabilities). Built-in `Explore` for codebase search.
- In a normal session you can still call these agents directly; after touching `cfg(windows)` or FFI code,
  run `platform-reviewer`.
