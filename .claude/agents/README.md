# Agent orchestration

How Claude Code agents are organised for this repo. Codebase architecture is in `/ARCHITECTURE.md`;
rules every agent follows are in the `AGENTS.md` hierarchy.

## 1. Topology

```mermaid
flowchart TB
  U([User]) <--> O
  subgraph main["Main thread: claude --agent orchestrator"]
    O[orchestrator<br/>plans · delegates · integrates<br/>no Edit/Write]
  end
  O -->|search| EX[Explore]
  O -->|"implement (own paths)"| RW[rust-worker<br/>src-tauri/src]
  O -->|"implement (own paths)"| FW[frontend-worker<br/>src/]
  O -->|"implement (own paths)"| IW[infra-worker<br/>scripts · CI · config · tools · docs]
  O -->|"check"| V[verifier<br/>tsc · cargo · run + log]
  O -->|"review (fresh eyes)"| R[reviewer<br/>correctness]
  O -->|"review (risk areas)"| PR[platform-reviewer<br/>cfg · FFI · capabilities]
```

A single **orchestrator-worker** hierarchy, two levels deep. Workers write code; verifier and reviewers are
read-only and independent of the workers that produced the change.

| Agent | Model | Tools | Writes | Why this shape |
|---|---|---|---|---|
| `orchestrator` | inherit | `Agent(<roster>)`, SendMessage, AskUserQuestion, Read/Grep/Glob/Bash | no | Keeps the main context for planning and integration; can only spawn the roster |
| `rust-worker` | inherit | Read/Edit/Write/Grep/Glob/Bash, context7 | `src-tauri/src` | FFI, `unsafe`, unverifiable Windows code — needs the strongest model |
| `frontend-worker` | sonnet | same | `src/` | Routine React/TS; `tsc` catches most mistakes |
| `infra-worker` | sonnet | same + WebFetch | scripts, CI, config, `tools/`, docs | Config and docs; must look up current tool docs |
| `verifier` | sonnet | Read/Grep/Glob/Bash, Edit/Write denied | — | Mechanical checks; reports evidence, never fixes |
| `reviewer` | inherit | same | — | Judgement-heavy; independent of the author |
| `platform-reviewer` | inherit | same | — | The only check for `cfg(windows)` before CI |
| `Explore` (built-in) | — | read-only | — | Broad search without filling the orchestrator's context |

No worker has the `Agent` tool, so delegation never nests below the workers.

## 2. Why these choices (documented behaviour they rely on)

- **Main-thread orchestrator via `--agent`.** `tools: Agent(a, b, …)` restricts which subagent types can be
  spawned *only* when the agent runs as the main thread (`claude --agent orchestrator`); inside a subagent
  definition the list is ignored. The agent's body replaces Claude Code's default system prompt, so
  `orchestrator.md` carries its own complete operating rules.
- **Not set as the default.** `"agent": "orchestrator"` in `settings.json` would make every session in this
  repo an orchestrator. Opt in per session instead.
- **Workers have no `Agent`.** Subagents can nest (default depth 3); omitting `Agent` keeps the tree flat
  and costs predictable.
- **Self-contained delegation.** Subagents receive only their prompt + the launch-time CLAUDE.md hierarchy;
  they do not see the conversation, and subtree `AGENTS.md` files are not guaranteed to load for them. So
  the orchestrator's prompt template restates context, scope, interfaces and done-criteria, and every worker
  is told to read its subtree `AGENTS.md` first.
- **Read-only reviewers with `disallowedTools: Edit, Write`.** Enforced by Claude Code, not by prompt. A fresh
  context that never saw the implementation reasoning is the point; "skip style" keeps them from padding.
- **Per-side Stop hooks.** In agent frontmatter a `Stop` hook runs when that subagent finishes. Each worker
  type-checks only its own side (`typecheck-on-stop.sh rust|ts|all`), so two workers editing Rust and TS in
  parallel don't block each other on half-finished edits. The hook blocks the worker until its side compiles.
- **Models.** Default subagent model is the parent's; `sonnet` is set where the work is routine and a
  compiler backs it. Judgement-heavy roles inherit.

## 3. Execution model

1. **Understand** — `Explore` for unknown code (parallel for independent areas).
2. **Plan** — tasks owned by exactly one worker; same file ⇒ same worker. Plans over ~3 tasks are shown to
   the user first.
3. **Delegate** — independent tasks in one message (concurrent). Interfaces fixed up front (e.g. a Rust
   command's exact signature) so backend and frontend workers can run in parallel.
4. **Verify** — `verifier` on the combined tree.
5. **Review** — `reviewer` for logic changes; `platform-reviewer` for risk areas (below); in parallel.
6. **Iterate** — confirmed findings back to the owning worker (SendMessage resumes it with context);
   max 2 rounds, then escalate to the user.
7. **Report** — diff stat, evidence, unverified items, skipped work.

Risk areas that always get `platform-reviewer`: `cfg(windows)` code, `wine*.rs`, `deeplink/`, `injector.rs`,
`audio.rs`, objc code, `capabilities/default.json`.

## 4. Parallelism and isolation

| Situation | Mode |
|---|---|
| Disjoint areas (Rust + TS + CI) | Shared checkout, concurrent workers |
| Two tasks on the same file | Same worker, sequential |
| Competing approaches / speculative spike | `isolation: "worktree"` on that Agent call |
| Dirty tree + worktree needed | Commit first (user decision) — worktrees don't carry uncommitted changes |

Settings that support this (`.claude/settings.json`): `worktree.baseRef: "head"` (worktrees start from the
current commit, not `origin/master`, which is still Tauri v1) and `worktree.symlinkDirectories` for
`node_modules` and `src-tauri/target` (no 2 GB rebuild per worktree; concurrent cargo builds serialise on
cargo's lock). Kept worktrees live in `.claude/worktrees/` (gitignored); merging one back is proposed by the
orchestrator and approved by the user. Keep ≤ 3–4 writing agents at once.

**Constraint of shared dependency dirs:** a worktree is only valid if its base commit has the same
`package.json` / `Cargo.toml` as the main checkout, and a worktree worker must not change dependencies
(it would mutate the shared install). Observed while testing: a worktree cut from the pre-migration commit
fails `tsc` against the shared Tauri v2 `node_modules`.

## 5. Instruction files

```
AGENTS.md              shared rules (Claude Code + Codex), < 32 KiB
CLAUDE.md              @AGENTS.md + Claude-only notes
src-tauri/AGENTS.md    backend rules      src-tauri/CLAUDE.md → @AGENTS.md
src/AGENTS.md          frontend rules     src/CLAUDE.md       → @AGENTS.md
tools/AGENTS.md        native helpers     tools/CLAUDE.md     → @AGENTS.md
ARCHITECTURE.md        system description (referenced, not auto-loaded)
```

- Claude Code loads ancestor `CLAUDE.md` files at launch and subtree ones lazily when it touches files there.
  When any `CLAUDE.md` exists it stops reading `AGENTS.md` directly, so each `CLAUDE.md` imports its sibling.
- Codex reads `AGENTS.md` from the repo root down to its working directory and merges them root-first.
- Edit the `AGENTS.md`; the `CLAUDE.md` stubs only import it.

## 6. Alternatives considered

| Option | Verdict |
|---|---|
| **Agent teams** (peer teammates, shared task list) | Experimental and off by default; higher token cost; useful for debate-style work (e.g. competing designs for the overlay). Not enabled. Enable with `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` if needed — the same agent files work as teammate definitions. |
| **Saved Workflow** (`.claude/workflows/*.js`) | Deterministic fan-out with scripted verification; worth it for repeated large jobs (e.g. reviewing an upstream merge across many dimensions). Not added until such a job recurs. |
| **One agent per module** | Too fine: most changes cross 2–3 modules on one side; coordination cost exceeds benefit. |
| **Orchestrator that also edits** | Faster for trivial changes but blurs accountability and fills the main context; for trivial work just use a normal session. |

## 7. Usage

```bash
claude --agent orchestrator            # orchestrated session
claude                                 # normal session; agents still callable, e.g. "use platform-reviewer on the diff"
```

Check per-agent cost with `/usage`. Agent definitions load at session start — restart after editing them.
