# omp-launcher-macOS — agent guide

macOS (Apple Silicon) fork of the open.mp launcher (upstream `openmultiplayer/launcher`, still Tauri v1).
Tauri v2 app: Rust backend `src-tauri/`, React + TypeScript + Vite frontend `src/`. The game (GTA SA, a
32-bit Windows exe) runs inside a **CrossOver** bottle; the launcher injects SA-MP / open.mp into it.
The Windows launcher still builds from this tree.

Read `ARCHITECTURE.md` before non-trivial work. Subtree guides: `src-tauri/AGENTS.md` (Rust),
`src/AGENTS.md` (frontend), `tools/AGENTS.md` (native binaries) — read the one for the code you touch.

## Commands

`yarn` may not be installed: use `corepack enable` once, or `npx -y yarn@1.22.22 <args>`.

| Task | Command |
|---|---|
| Dev run | `yarn tauri dev` (= `yarn start`; Vite on localhost:8050, `devCsp`; needs a real `yarn` on PATH) |
| Frontend type-check | `node_modules/.bin/tsc --noEmit -p .` |
| Backend type-check | `cargo check --manifest-path src-tauri/Cargo.toml` |
| Rust tests (18, in `injector.rs`, `commands.rs`, `query.rs`, `samp.rs`) | `cargo test --manifest-path src-tauri/Cargo.toml` |
| Debug build, no bundle | `yarn tauri build --debug --no-bundle` → `src-tauri/target/debug/omp-launcher` |
| macOS .pkg (what CI runs) | `yarn pkg` → `dist/omp-launcher_<version>_aarch64.pkg` |
| Runtime log | `~/Library/Application Support/mp.open.launcher/omp-launcher.log` |

No frontend test suite. `tsc` + `cargo check` are the gate; for behaviour, run the debug build and read the log.

## Hard rules

1. **Verification limits — state them, never claim otherwise.** `#[cfg(windows)]` code (`wine.rs`,
   `wine_overlay.rs`, `deeplink/`, Windows branches elsewhere) cannot be compiled on a Mac; only
   `.github/workflows/build.yml` checks it. The UI cannot be screenshotted (`screencapture` denied).
2. **Minimal diffs.** Upstream is merged every few weeks; don't reformat or rename what you didn't change.
   33 files are not Prettier-clean (partly inherited) — leave them unless you own the change.
3. **Plugin permissions.** Any new frontend plugin call (`@tauri-apps/plugin-*`) needs its permission in
   `src-tauri/capabilities/default.json`, or it fails at runtime only. Never widen `fs:scope` or add
   shell execute permissions without saying so explicitly. A new external host for fetch/axios needs a
   CSP update in `tauri.conf.json` (`csp` **and** `devCsp`).
4. **CrossOver path:** always `constants::crossover_dir()` (it may be in `/Applications` or `~/Applications`).
5. **Version** lives in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` — change all
   three together. Tags: `v<upstream>-arm.N` / `v<upstream>-arm-beta.N`.
6. **Untrusted input:** server names/rules/extra info and downloaded files are untrusted. Never render
   server strings as HTML (the webview has filesystem-wide `fs` scope).
7. Don't commit, push, tag, or open PRs unless asked.

## Workflow without Claude hooks

Claude Code enforces these by hook; any other agent does them by hand.

- Before finishing: `node_modules/.bin/tsc --noEmit -p .` if `src/` changed, `cargo check --manifest-path
  src-tauri/Cargo.toml` if `src-tauri/` changed. No new errors; cargo has a baseline of 18 warnings.
- Prettier (`npx prettier --write <file>`) only on `src/**/*.ts(x)` files whose committed version was already
  clean: `git show HEAD:<file> | npx prettier --check --stdin-filepath <file>`.
- After any `cfg(windows)`, FFI (`audio.rs`, objc, COM) or capabilities change, self-review against
  `src-tauri/AGENTS.md` and state that it is unverifiable locally.

## Runbooks (plain Markdown, follow manually)

- `.claude/skills/upstream-sync/SKILL.md`: merge upstream Tauri v1 into this v2 fork, translating APIs, then verify.
- `.claude/skills/release-macos/SKILL.md`: bump the three version files, build the pkg, tag `v<upstream>-arm[-beta].N`.

## Tauri v1 → v2 (upstream merges arrive in v1 form)

`@tauri-apps/api/tauri` → `/core`; `api/{fs,shell,dialog,os,process,clipboard}` → `@tauri-apps/plugin-*`;
`appWindow` → `getCurrentWebviewWindow()`; `fs.createDir/removeFile/removeDir` → `mkdir/remove`;
`readDir` is non-recursive; `os.*()` sync and lowercase; events have no `windowLabel` (payload carries
`{from, payload}`); Rust `get_window` → `get_webview_window`, `tauri::Window` → `WebviewWindow`,
`path_resolver()` → `path()` (Result), `emit_all` → `emit` (+`Emitter`). Full table: `.claude/skills/upstream-sync/SKILL.md`.

## Known pitfalls

- `wine_overlay.rs` deliberately keeps `windows 0.39` / `webview2-com 0.19` and `transmute`s wry's
  `ICoreWebView2` across. Don't upgrade one side alone.
- `run_samp` is async but blocks (serial `cxstart reg` calls). Don't add more blocking work to it lightly.
- Rust ≥ 1.90 (Tauri v2). CI pins `nightly-2026-08-08`.
- Known bugs/debt are listed in `ARCHITECTURE.md` §10 — check there before "discovering" one.
