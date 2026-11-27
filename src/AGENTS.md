# src — frontend guide

Architecture: `../ARCHITECTURE.md` §4. React 18 + react-native-web (`StyleSheet`, `View`, `Text`),
zustand stores, i18next, Vite. Strict TypeScript (`noUnusedLocals/Parameters`).

## Map

`containers/` screens · `components/` primitives · `states/` stores · `utils/game.ts` launch flow ·
`utils/helpers.ts` fetch/sort/update · `utils/query.ts` server queries · `api/` HTTP · `locales/` i18n ·
`constants/app.ts` `IN_GAME`, `BUILD_VERSION`, file checksums.

## Rules

- **Two modes, one bundle.** `IN_GAME` (overlay window, `?attached_id=<pid>`) skips loading, updates,
  telemetry and window chrome. Any new boot-time side effect must decide which mode it belongs to.
- **Backend calls:** `invoke` from `@tauri-apps/api/core`; the command must exist in
  `src-tauri/src/main.rs` `generate_handler!` (argument names are camelCase in JS, snake_case in Rust).
  Plugin calls need a permission in `src-tauri/capabilities/default.json`.
- **CSP:** a new external host for `fetch`/axios/XHR needs a CSP update in
  `src-tauri/tauri.conf.json` — both `app.security.csp` and `devCsp` (`connect-src` is a host allow-list;
  `img-src` already allows any `https:`, `font-src` is `'self' data:`). Dev uses
  `devCsp`, so a missing `csp` entry only fails in a built app. Inline scripts are blocked in builds.
- **Tauri v2 APIs:** `getCurrentWebviewWindow()`; window helpers (`LogicalSize`, `currentMonitor`) from
  `@tauri-apps/api/window`; `fs.mkdir/remove`, non-recursive `readDir`; `os.*` are synchronous.
- **Stores:** persisted stores use `createJSONStorage(() => stateStorage)` (= localStorage). Cross-window
  sync: emit `{ from: appWindow.label, payload }` and `persist.rehydrate()` on receipt — reuse the
  existing `emitWithDelay`, don't add a new channel.
- **i18n:** add new keys to `locales/translations/en.ts` (many existing keys rely on `defaultValue` only —
  don't copy that pattern).
- **Logging:** `Log` from `utils/logger.ts` (`log_info/warn/error`), not `invoke("log")` (doesn't exist).
- **Untrusted text:** server-provided strings render as text only — never via HTML injection.
- **Size:** `General.tsx`, `JoinServerPrompt`, `game.ts`, `LoadingScreen` are 750–1300 LOC; add new
  logic in a new module rather than growing them.
- Prettier runs automatically on files that were already clean; match surrounding style elsewhere.

## Verify

`node_modules/.bin/tsc --noEmit -p .` (0 errors). For UI/boot behaviour: debug build, run, read the log.
