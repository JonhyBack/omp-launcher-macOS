---
name: upstream-sync
description: Merge openmultiplayer/launcher (Tauri v1) into this Tauri v2 macOS fork, translating v1 APIs and verifying the result.
disable-model-invocation: true
---

# Upstream sync

Upstream `openmultiplayer/launcher` is on **Tauri v1**; this fork is on **v2**. Every merge needs
v1 → v2 translation. Goal: upstream's behaviour, this fork's APIs, minimal diff.

## 1. Prepare

1. Working tree must be clean (`git status`). If not, stop and ask.
2. Ensure the remote: `git remote get-url upstream || git remote add upstream https://github.com/openmultiplayer/launcher.git`
3. `git fetch upstream` and show `git log --oneline HEAD..upstream/master` to the user; confirm before merging.
4. Branch: `git switch -c sync/upstream-$(date +%Y-%m-%d)`.

## 2. Merge

`git merge --no-ff upstream/master`. For conflicts, keep upstream's *logic* and this fork's *API*.

### Translation table (v1 → v2)

| v1 (upstream) | v2 (this fork) |
|---|---|
| `import { invoke } from "@tauri-apps/api"` / `"@tauri-apps/api/tauri"` | `"@tauri-apps/api/core"` |
| `import { path } from "@tauri-apps/api"` | unchanged (root re-exports `path`) |
| `@tauri-apps/api/{fs,shell,dialog,os,process,clipboard}` | `@tauri-apps/plugin-{fs,shell,dialog,os,process,clipboard-manager}` |
| `tauri-plugin-upload-api` | `@tauri-apps/plugin-upload`; progress cb is `({ progress, total }) =>` |
| `appWindow` from `@tauri-apps/api/window` | `const appWindow = getCurrentWebviewWindow()` from `@tauri-apps/api/webviewWindow` |
| `LogicalSize`, `PhysicalPosition`, `currentMonitor`, … | still `@tauri-apps/api/window` |
| `fs.createDir` / `fs.removeFile` / `fs.removeDir` | `fs.mkdir` / `fs.remove` / `fs.remove` |
| `fs.readDir(p, { recursive: true })` + `FileEntry.children/path` | non-recursive `DirEntry { name, isDirectory }`; walk + `path.join` yourself |
| `os.type()/arch()/platform()/version()` (async) | synchronous; values are lowercase (`"macos"`, not `"Darwin"`) |
| `ev.windowLabel` on events | absent; payload carries `{ from: appWindow.label, payload }` |
| Rust `app.get_window(..)`, `tauri::Window` | `get_webview_window(..)`, `tauri::WebviewWindow` |
| `WindowBuilder` / `WindowUrl` | `WebviewWindowBuilder` / `WebviewUrl` |
| `app.path_resolver().x()` (Option) | `app.path().x()` (Result) — needs `use tauri::Manager` |
| `tauri::api::path::*` | `app.path()` or the `dirs` crate |
| `emit_all` | `emit` (needs `use tauri::Emitter`) |
| `impl From<_> for tauri::InvokeError` | `impl serde::Serialize` for the error type |
| `tauri.conf.json` `tauri.allowlist` | `src-tauri/capabilities/default.json` permissions |
| `"fileDropEnabled"` | `"dragDropEnabled"` |
| `Cargo.toml` `tauri = "1"`, `features = [...-all]`, git v1 plugins | keep fork's v2 versions; drop v1 features |
| `package.json` `@tauri-apps/*@^1` | keep fork's `^2` entries; never take upstream's lockfile hunks — regenerate |

Lockfiles: resolve `yarn.lock` / `Cargo.lock` by taking ours, then regenerate
(`npx -y yarn@1.22.22 install`, `cargo check`).

New plugin API used by upstream → add the plugin (Rust crate + `.plugin(...)` in `main.rs` +
JS package) **and** its permission in `capabilities/default.json`.

## 3. Verify (all required)

1. `grep -rnE 'from "@tauri-apps/api/(tauri|fs|shell|dialog|os|process|clipboard)"|tauri-plugin-upload-api|windowLabel|get_window\(|emit_all|path_resolver' src src-tauri/src` → must be empty.
2. `node_modules/.bin/tsc --noEmit -p .` → 0 errors.
3. `cargo check --manifest-path src-tauri/Cargo.toml` → no errors, no new warnings.
4. `yarn tauri build --debug --no-bundle`, launch it ~12 s, then check
   `~/Library/Application Support/mp.open.launcher/omp-launcher.log` for `error|denied|not allowed|panic`.
5. If upstream touched `cfg(windows)` code: say plainly it is unverified locally; Windows CI decides.

## 4. Report

List: upstream commits merged, conflicts and how each was translated, verification results,
anything unverified. Do not push or open a PR unless the user asks.
