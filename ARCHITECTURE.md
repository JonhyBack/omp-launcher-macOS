# Architecture

macOS (Apple Silicon) fork of the open.mp launcher ([upstream](https://github.com/openmultiplayer/launcher)).
It browses SA-MP / open.mp servers and launches **GTA: San Andreas** — a 32-bit Windows game — inside a
**CrossOver** bottle, injecting the SA-MP and open.mp client DLLs. The same tree still builds the Windows
launcher (i686) that upstream ships.

> State as of branch `tauri-v2` (Tauri v2 migration). Upstream is still on Tauri v1.
> Line references are approximate; grep the symbol, not the line.

## 1. System context

```mermaid
flowchart LR
  user([Player]) --> app

  subgraph mac[macOS host]
    app["omp-launcher.app<br/>Tauri v2: Rust core + WKWebView UI"]
    audio[(CoreAudio<br/>default output)]
    subgraph cx["CrossOver.app (/Applications or ~/Applications)"]
      cxstart[cxstart / wine]
      subgraph bottle["Bottle ~/Library/Application Support/CrossOver/Bottles/&lt;name&gt;"]
        game["gta-sa.exe (32-bit)<br/>+ samp.dll, omp-client.dll,<br/>windowedmode.dll, omp-crowd.dll"]
        reg[(Wine registry)]
      end
    end
  end

  app -- "cxstart reg add/delete" --> reg
  app -- "cxstart omp-injector.exe --spawn" --> cxstart --> game
  app -- "UDP SA-MP query" --> servers[(Game servers)]
  game -- "TCP 127.0.0.1:45791 line protocol" --> app
  app -- route fix / aggregate device --> audio
  app -- HTTPS --> apis["api.open.mp · assets.open.mp<br/>GitHub releases · Supabase"]
```

| Runtime piece | Where | Notes |
|---|---|---|
| Launcher process | `src-tauri/` (Rust, tokio) | One binary, `omp-launcher`. Bundle id `mp.open.launcher`. |
| Launcher UI | `src/` (React + react-native-web, Vite) | Window `main`, 1000×700 min, transparent, `titleBarStyle: Overlay`. |
| In-game overlay UI | Same bundle, `index.html?attached_id=<pid>` | Window `omp_overlay_window:<pid>`. Attached only for the Windows launcher under Wine; on macOS the game always gets `overlay_window_id:0` *(inferred: inert)*. |
| Game | CrossOver bottle | Started via `omp-injector.exe` (normal) or a vorbisFile proxy (debug). |
| Native helpers | `tools/` (prebuilt PE32 binaries) | Embedded into the Rust binary with `include_bytes!`, written into the bottle at launch. |

## 2. Repository layout

| Path | What | Guide |
|---|---|---|
| `src-tauri/src/` | Rust backend, ~5.9k LOC, 16 modules | `src-tauri/AGENTS.md` |
| `src-tauri/capabilities/default.json` | Tauri v2 permissions (plugins) for `main` + overlay windows | §8 |
| `src-tauri/tauri.conf.json` | Window, bundle, identity, version | |
| `src-tauri/nsis/`, `src-tauri/extra/` | Windows installer templates and payloads | |
| `src/` | React/TS frontend, ~22.6k LOC incl. translations | `src/AGENTS.md` |
| `tools/` | Prebuilt Win32 helpers + `samp-loader` C source | `tools/AGENTS.md` |
| `scripts/` | `copy-pkg.mjs` (CI pkg), `build-macos.sh` (local productbuild pkg), `pkg-scripts/` | §9 |
| `.github/workflows/` | `build.yml` (Windows, push/PR), `release-macos.yml` (tag `v*-arm*`) | §9 |
| `.claude/` | Agent definitions, skills, hooks for Claude Code | `.claude/agents/README.md` |

## 3. Backend (Rust, `src-tauri/src`)

| Module | Platforms | Responsibility |
|---|---|---|
| `main.rs` | all | Entry: logging, CLI fast path, plugin registration, command table, window setup. Declares inline no-op `wine`/`wine_overlay` stubs for non-Windows. |
| `cli.rs`, `validation.rs` | all | gumdrop CLI (`--host -p -P -n -g --no-omp`) and its input validation. |
| `commands.rs` | all (per-command `cfg` pairs) | Most `#[tauri::command]`s; macOS traffic lights and `focus_game_window` via objc. |
| `injector.rs` | split | `run_samp`: macOS/Linux CrossOver path; Windows spawn + `dll-syringe`. Staging of all helper DLLs. Launch lock/cancel. |
| `ipc.rs` | all | TCP line protocol with the in-game client; overlay window lifecycle. |
| `query.rs` | all | SA-MP UDP query client (`query_server`). |
| `samp.rs` | split | Windows: registry + `USERDATA.DAT`. macOS: bottle scan for `gta-sa.exe`. |
| `audio.rs` | macOS | Raw CoreAudio FFI: output info, sample rate, reroute / aggregate device. |
| `helpers.rs` | all | Charset decoding, process kill/detect (`sysinfo`), DNS, recursive copy. |
| `constants.rs`, `errors.rs` | all | Constants, `crossover_dir()`, `LauncherError`. |
| `wine.rs`, `wine_overlay.rs` | Windows | Windows launcher running *under Wine*: detection, WebView2 args, overlay frame capture to shared memory. |
| `deeplink/` | Windows | `omp://` / `samp://` URL handler registration + single-instance forwarding. |

### 3.1 Startup

1. `main()` (`#[tokio::main]`): macOS `--restore-audio-after-game` helper mode (§3.6) first, before CLI parsing and single-instance; then Windows deeplink `prepare` → file logging → Windows console handling.
2. `handle_cli_args`: if host/port/name/game path are all given, launch the game directly and `exit(0)`
   (no window). An `omp://`/`samp://` argv is stashed in `URI_SCHEME_VALUE`.
3. Windows: WebView2 pre-flight (`wry::webview_version`) — v2 panics in setup instead of returning `Err`.
4. `run_tauri_app`: single-instance (macOS, first), then plugins `upload, shell, fs, dialog, os, process,
   clipboard-manager`; `setup_tauri_app` sets logical min size, hides traffic lights for the splash,
   centres, creates the app data dir, registers Windows deeplinks, stores the `AppHandle` for IPC.

### 3.2 Command surface

| Concern | Commands |
|---|---|
| Launch / process | `inject`, `kill_game`, `is_game_running`, `is_process_alive`, `focus_game_window`, `rerun_as_admin` |
| Discovery | `get_macos_health`, `list_bottles`, `get_gtasa_path_for_bottle`, `get_gtasa_path_from_samp` |
| Files | `extract_7z`, `copy_files_to_gtasa`, `get_checksum_of_files`, `prepare_macos_samp_files`, `uninstall_macos_samp_files`, `clear_samp_user_cache`, `open_in_finder`, `request_documents_access` |
| SA-MP data | `get_nickname_from_samp`, `get_samp_favorite_list`, `get/set_model_cache_folder` (Windows) |
| Audio (macOS) | `get_audio_output_info`, `set_audio_output_sample_rate`, `apply_audio_route_fix`, `restore_audio_route`, `open_audio_midi_setup` |
| Window chrome | `set_traffic_lights`, `realign_traffic_lights` |
| Misc | `query_server`, `send_message_to_game`, `get_uri_scheme_value`, `is_wine`, `resolve_hostname`, `log_info/warn/error` |

Hardening: `extract_7z` rejects entries whose path escapes the output dir; `copy_files_to_gtasa` only
skips locked `.ttf` files (any other copy error fails); `open_in_finder` opens existing plain folders only
(not files or `.app` bundles).

Errors: most commands return `Result<_, String>` with ad-hoc prefixes (`game_not_found:`, `need_admin`, …)
that the frontend matches on. `LauncherError` (serialised as its `Display`) is used by `query_server`.
`AccessDenied` (OS error 5/740) becomes the `need_admin` sentinel.

### 3.3 Game launch on macOS (`inject` → `injector::run_samp`)

```mermaid
sequenceDiagram
  participant UI as Frontend (game.ts)
  participant R as run_samp
  participant CX as cxstart (CrossOver)
  participant G as gta-sa.exe
  UI->>R: invoke("inject", {ip, port, name, flags…})
  R->>R: LAUNCH_LOCK, LAUNCH_GEN snapshot
  R->>R: kill old game, place samp.dll / omp-client.dll
  R->>R: bottle = nearest ancestor with drive_c
  R->>CX: ~15× `cxstart --bottle B reg add/delete …` (blocking)
  alt debug off (normal)
    R->>R: stage omp-injector.exe (+windowedmode, keyfix, crowd)
    R->>CX: omp-injector.exe --spawn gta-sa.exe "<args>" -- dlls…
  else debug on
    R->>R: stage vorbisFile proxy (loader.c) + session log
    R->>CX: --cx-log <log> --debugmsg <channels> gta-sa.exe args
  end
  CX->>G: start
  UI->>R: poll is_game_running / focus_game_window
```

- **Cancel:** `kill_game` bumps `LAUNCH_GEN`; `launch_still_wanted(gen)` aborts just before spawning.
- **Vorbis proxy restore:** `restore_vorbis_proxy` (shared with `uninstall_macos_samp_files`) renames
  `vorbisFile_o.dll` over `vorbisFile.dll` atomically, so a failed rename leaves the proxy, never no DLL.
  The debug proxy forwards every `ov_*` to `vorbisDec.dll`, staged on every debug launch (the fast build or a
  copy of `vorbisFile_o.dll`); a failure there aborts the launch. Normal launches delete `vorbisDec.dll`.
- **Registry writes** (into the bottle): `HKCU\Software\SAMP` (exe, PlayerName); Wine `Drivers\Audio=coreaudio`;
  DirectSound 48 kHz/16-bit format pin (audio fix; `HardwareAcceleration=Emulation` was dropped, it caused stutter); Direct3D `OffscreenRenderingMode`/`csmt`/`MaxVersionGL`
  (render fix); font smoothing + `d3dx9_25=builtin` DllOverride (text fix).
- **Windowed mode:** `windowedmode.dll/.ini` (forced `mode=1`, fitted to the smallest display) and a patch of
  the saved video mode in `gta_sa.set` (unit-tested).
- **Keyfix:** opt-in (Settings → Beta → "Keyboard layout fix"). When on, `omp-keyfix.dll` is staged and
  injected after windowedmode, before `samp.dll` (both modes; the vorbis proxy loads it if present); when off
  it is deleted from the game dir. It IAT-hooks `MapVirtualKeyA`, which winemac breaks for A-Z under a
  Cyrillic input source; harmless with Latin layouts. Removed on uninstall.
- **Fast audio decoding:** opt-in (Settings → Beta, macOS). GTA's genuine 2003 `vorbisFile.dll` decodes ~52x
  slower under Rosetta (0.34 s freezes while SA-MP audio streams play). When on, the SSE2 drop-in
  `tools/vorbis-fast/vorbisFile.dll` (same 34 `ov_*` exports, self-contained) replaces it: normal mode writes
  it as `vorbisFile.dll` after the same one-time `vorbisFile_o.dll` backup as the proxy (failure → warning,
  genuine restored, launch continues); debug mode writes it as `vorbisDec.dll`. When off, both modes use the
  genuine DLL. `verify_launch_setup` logs whether `vorbisFile.dll` / `vorbisDec.dll` hold the expected bytes.
- **No CrossOver `cxstart`:** falls back to plain `wine` with `WINEPREFIX`; no injection when debug is off.
- **Windows path:** spawn the exe, inject `samp.dll` → `omp-client.dll` → crowd via `dll-syringe` with retries;
  waits for `vorbis` to be loaded (bounded: 60 polls ≈ 30 s, errors if the game exits or never loads it).
  Flags (fixes, windowed) are ignored.

### 3.4 IPC and overlay (`ipc.rs`, `wine_overlay.rs`)

- `TcpListener 127.0.0.1:45791`, started lazily by `inject` (`ensure_listening`); a thread per connection.
- Inbound lines: `init:<pid>`, `pos:x,y,w,h,pid`, `show_overlay:<pid>`, `hide_overlay:<pid>`, `get_overlay_window_id`.
  Outbound: `overlay_window_id:<n>`; the UI can push any line via `send_message_to_game` (`connectv2:…`,
  `reconnect`, `close_overlay`).
- `GAME_CLIENTS: pid → {stream, overlay_window_id, connection_id}`; `connection_id` stops a stale
  connection from clobbering a reconnect. `send_message_to_game` clones the stream under the lock and
  writes outside it, so a stuck client can't block other IPC users.
- Under Wine (Windows build) the overlay WebView is captured (`CapturePreview` → WIC → BGRA, ≤30 fps) into
  shared memory `Local\omp_overlay_frame_<pid>` (magic `OMPF`, seqlock header) that `omp-wine.dll` reads.

### 3.5 Server query (`query.rs`)

SA-MP UDP query: `"SAMP" + ip + port + opcode` (`i` info, `c` players, `r` rules, `o` open.mp extra, `p` ping).
tokio `UdpSocket`; blocking socket via `spawn_blocking` under Wine. `recv(expected)` runs under one 2 s
deadline and skips (not parses) any datagram without the `SAMP` header and the expected opcode. Players
and rules text encoding is detected once per packet (`helpers::detect_encoding` over all strings), not per string. Per-server rate limit (1 s),
`o` at most every 3 s, one cached socket. Returns a JSON string whose fields are themselves JSON strings.

### 3.6 macOS-specific subsystems

- **Audio (`audio.rs`):** on CrossOver 26 / macOS 26 / Apple Silicon, the game's 48 kHz stream on the
  built-in speakers crashes CoreAudio (game exit code 3). `apply_audio_route_fix` switches output to an
  external device or a private aggregate device; `restore_audio_route` undoes it after the game exits. If a crash left our aggregate as the default
  output, `apply_audio_route_fix` first switches back to the built-in output and destroys the stale aggregate.
  `audio::cleanup_stale_aggregate()` also runs on a background thread at launcher startup if the game is not
  running. On `RunEvent::Exit`, if our aggregate exists, the launcher spawns itself as a detached helper
  (`--restore-audio-after-game`, own process group; handled at the top of `main()` before CLI parsing and
  single-instance). The helper waits ≤60 s for `gta_sa.exe` to appear, then while it runs (24 h cap: exits
  without cleanup); bails without cleanup if another launcher instance (same process name, `omp-launcher`, not exe path: sysinfo
  reports a relative argv[0] as `exe()` on macOS; excluding its own pid, its parent and other helpers) is running; otherwise cleans up. Never cleaned up directly on exit: Cmd+Q while the game
  boots would pull its route.
- **Traffic lights (`commands.rs`, objc):** the overlay title bar breaks if `decorations` toggle at runtime,
  so buttons are hidden/shown and offset 7 pt via `standardWindowButton:`; positions re-derived after relayout.
- **Focusing the game:** `NSRunningApplication` + `yieldActivationToApplication:` (macOS 14+).

### 3.7 Concurrency model

tokio `main`; Tauri's async runtime runs async commands; sync commands run on the main thread (required by
the AppKit code). `run_samp` is `async` only for `LAUNCH_LOCK` — its body blocks (serial `Command::status()`,
`thread::sleep`). Plain `std::thread`s serve IPC, session-log finalisers, Windows deeplinks and overlay
capture. Globals: `Lazy`/`OnceLock`/atomics; `tokio::sync::Mutex` for `LAUNCH_LOCK` and `CACHED_QUERY`.

## 4. Frontend (React, `src`)

| Folder | Contents |
|---|---|
| `App.tsx`, `main.tsx` | Boot, window sizing, telemetry/update hooks, lazy containers. |
| `containers/` | Screens: `LoadingScreen`, `WindowTitleBar`, `NavBar`, `MainBody/{ServerList,ServerInfo,BottomBar}`, `JoinServerPrompt`, `Settings/Tab/*`, `LaunchOverlay`, `AddThirdPartyServer`, `ExternalServerHandler`, modals. |
| `components/` | Presentational primitives (`Text`, `Icon`, `StaticModal`, `TabBar`, …). |
| `states/` | zustand stores. |
| `utils/` | `game.ts` (launch flow), `helpers.ts` (fetch/sort/filter/update), `query.ts`, `telemetry.ts`, `logger.ts`. |
| `api/` | axios (`api.open.mp`) and `fetch` (GitHub releases) clients. |
| `locales/` | i18next; English bundled, 32 languages lazy-loaded. |
| `constants/` | `IN_GAME`/`IN_GAME_PROCESS_ID` (from `?attached_id`), `BUILD_VERSION`, SA-MP file MD5s, themes. |

### 4.1 Boot

`App` resizes to a 250×300 splash → `LoadingScreen` validates/downloads resources into `appLocalDataDir`:
`samp_clients.7z` → `extract_7z` → MD5 check of every file (recursive walk) → `omp/omp-client.dll` (MD5 from
`api.open.mp/launcher`) → `omp-wine.dll` (Wine only). Downloads are awaited; a failed validation triggers at
most one re-download (then an error for SA-MP files; for omp-client the mismatching DLL is deleted).
In parallel: server list fetch and update check. Then the window returns to its saved size and traffic lights appear.
The in-game overlay skips all of this and instead polls `is_process_alive(pid)`.

### 4.2 State

| Store | Persisted (localStorage key) |
|---|---|
| `useSettings` — nickname, game path, bottle, fixes, debug, auto-retry, telemetry | `settings-storage` |
| `usePersistentServers` — favorites, recently joined, per-server settings | `favorites-and-recentlyjoined-storage` |
| `useGenericPersistentState` — side lists, language, column width | `generic-state-storage` |
| `useTheme` | `theme-storage` |
| `useServers`, `useAppState`, `useGameLaunch`, UI flag stores | no |

**Cross-window sync:** mutators emit `{ from: appWindow.label, payload }` after 200 ms; other windows
`persist.rehydrate()` from the shared localStorage (Tauri v2 events carry no source window).

### 4.3 Join flow (`utils/game.ts::startGame`)

Server row / context menu / deeplink → `JoinServerPrompt` (SA-MP version detection, per-server nickname,
password) → `startGame`: resolve game path (bottle autodetect) → install SA-MP files into the bottle if missing
(`get_macos_health`, `copy_files_to_gtasa`, `prepare_macos_samp_files`) → **audio gate** (built-in output →
offer route fix) → `invoke("inject")` → poll `is_game_running` (30 s) → `focus_game_window` →
**auto-retry** up to 3× if the game dies within 20 s → `restore_audio_route` on exit.
Guards: `startGame` returns if `useGameLaunch.launching` is already set; cancelling clears it, which stops the
poll and any retry; address-resolve/`inject` errors show a "couldn't start" dialog, reset the launching state
and restore the audio route.

### 4.4 Server list

`api.open.mp/servers/full` → `useServers`; favorites first. Background `basic` queries in batches of 2 every
2 s, as one chained, cancellable timer per list type (a newer run supersedes it); the selected server is
pinged every 1 s with a full query every 5th tick. Results fan out to every list via `updateServerEveryWhere`;
`useServers.updateServer` buffers updates and flushes them in one `set` every 250 ms (`getPendingServer`
lets readers see unflushed data).

### 4.5 External services

| Endpoint | Purpose |
|---|---|
| `api.open.mp/servers/full`, `/launcher` | Server list; omp-client checksum/URL per `BUILD_VERSION` |
| `assets.open.mp/samp_clients.7z`, `/omp-wine.dll` | SA-MP client files, Wine overlay hook |
| GitHub releases: this fork, `omp-wine-injector`, upstream launcher | Update check (fork `-arm` tags), injector updates, upstream version display |
| Supabase `functions/v1/telemetry`, REST `feedback_*` | Daily telemetry summary (opt-out, default on); feedback campaigns |

## 5. Native helpers (`tools/`)

| File | Role | Source |
|---|---|---|
| `injector.exe` | Spawns the game and injects the DLL list (normal launch) | [Mac-Andreas/omp-wine-injector](https://github.com/Mac-Andreas/omp-wine-injector) (bundled only; never downloaded at runtime) |
| `samp-loader/vorbisFile.dll` | Proxy for GTA's `vorbisFile.dll` (forwards `ov_*` to `vorbisDec.dll`); on `-c` loads windowedmode → keyfix → samp → omp-client → crowd (debug launch) | `samp-loader/loader.c`, built by hand with mingw (`make`) |
| `windowedmode/windowedmode.dll` + `.ini` | Bordered windowed mode | [Mac-Andreas/omp-windowedmode](https://github.com/Mac-Andreas/omp-windowedmode) |
| `omp-keyfix/omp-keyfix.dll` | `MapVirtualKeyA` IAT hook: A-Z keys under a Cyrillic macOS input source | `omp-keyfix/keyfix.c` (`make`) |
| `omp-crowd/omp-crowd.dll` | "Local crowd" beta; inert without its `.ini` | not in repo |

All are 32-bit PE files embedded via `include_bytes!` in `injector.rs`. Changing one means rebuilding the launcher.

## 6. Data on disk

| Location | Contents |
|---|---|
| `~/Library/Application Support/mp.open.launcher/` | `omp-launcher.log`, `samp/` (client files), `omp/omp-client.dll` |
| WebView localStorage | All persisted settings and lists (§4.2), telemetry anonymous id |
| Bottle game dir | `samp.dll`, `omp-client.dll`, `omp-injector.exe`, `windowedmode.*`, `omp-keyfix.dll`, `omp-crowd.*`, `vorbisFile_o.dll` (debug / fast audio), `vorbisDec.dll` (debug), `omp-logs/session_*.log` |
| Bottle `drive_c/users/*/Documents/GTA San Andreas User Files/` | `gta_sa.set` (video mode patch), SA-MP user cache |
| Bottle registry | §3.3 |
| Host CoreAudio | Default output may be switched; aggregate device `mp.open.launcher.audiofix.aggregate` |

## 7. Platform matrix

| Concern | macOS (this fork's product) | Windows (upstream product, same tree) |
|---|---|---|
| Game start | CrossOver `cxstart` + `omp-injector.exe` | `CreateProcess` + `dll-syringe` |
| Game discovery | Bottle scan (`BOTTLE_GAME_SUBPATHS`) | `HKCU\Software\SAMP` |
| Deeplinks | Not wired (no `CFBundleURLTypes`) | Registry handler + local socket forward |
| Overlay | Window created but never attached *(inferred)* | WebView2 capture under Wine |
| Verified locally | `cargo check`, `tsc`, run | **Only in CI** (`build.yml`) — no Windows target on dev Macs |

## 8. Security model

- Tauri capability `default` covers `main` and `omp_overlay_window:*`. App commands are allowed by default;
  plugins need explicit permissions. The `fs` scope is `**` (inherited from v1): the app writes into
  arbitrary bottle and game paths. Any script execution in the webview therefore implies full filesystem
  access — never render server-supplied strings as HTML.
- A CSP is set in `tauri.conf.json` (`csp`; `devCsp` adds the Vite dev origin and `unsafe-inline` scripts);
  `connect-src` lists the allowed hosts. Capabilities were trimmed to the permissions actually used
  (`upload:allow-download`, narrow `fs`/`core:window`/`os` entries). New external hosts need a CSP update.
- Server data (names, rules, extra info) is untrusted and is length-capped in `query.rs`; the UI only
  links server-supplied URLs that pass `validateWebUrl`.
- Downloads are integrity-checked by MD5 (SA-MP files, omp-client, omp-wine); `injector.exe` is the bundled
  `tools/` binary (no runtime download).
- Telemetry is anonymous (random UUID) and opt-out; server IPs are not sent.

## 9. Build and release

| Flow | Command | Output |
|---|---|---|
| Dev | `yarn tauri dev` (`yarn start`; Vite :8050, localhost only; `devCsp`) | |
| macOS pkg (CI) | `yarn pkg` = `tauri build --target aarch64-apple-darwin` + `scripts/copy-pkg.mjs` (`pkgbuild`) | `dist/omp-launcher_<ver>_aarch64.pkg`; non-relocatable (`BundleIsRelocatable=false`, always installs to /Applications); preinstall quits running `omp-launcher` processes except the audio-restore helper |
| macOS pkg (local, legacy) | `scripts/build-macos.sh` (productbuild, license, postinstall) | repo root `.pkg` — broken, see debt list; README uses `yarn pkg` |
| Windows | `yarn release` (i686) + `yarn installer` (NSIS) | CI artifacts, optional SignPath |

Version lives in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`. Tag `v<upstream>-arm[-beta].N`
→ `release-macos.yml` publishes a GitHub pre-release. The in-app update check reads this fork's releases only.
Rust: ≥ 1.90 (Tauri v2), CI pins `nightly-2026-08-08` in both workflows. `release-macos.yml` fails early when
the tag (minus `v`) differs from any of the three version files. Workflow actions are pinned by commit SHA;
the Windows job in `build.yml` has `actions: read`, `contents: read` only.

## 10. Known issues and technical debt

Verified in code unless marked *(inferred)*.

| Area | Issue |
|---|---|
| Frontend | `invoke("log")` in `LoadingScreen` — no such command (the call always fails). Use `log_info`. |
| Frontend | Telemetry consent version is never set, so `consentPending` is always true and the first-run SA-MP setup prompt (`App.tsx`) never shows. |
| Frontend | 153 of 258 i18n keys used in code are missing from `en.ts` (English-only via `defaultValue`). |
| Frontend | `DEBUG_MODE` reads `process.argv` replaced at build time *(inferred: fixed per build)*. |
| Frontend | Every query result persists favorites/recent and emits a cross-window event *(inferred: hot path cost)*. |
| Frontend | ~15 unused components/exports; oversized files: `General.tsx` 1.3k, `JoinServerPrompt` 1.1k, `game.ts` 960. |
| Backend | `actix-web` used only for the `Buf` trait; `actix-rt`, `actix-cors`, `regex`, `lazy_static` unused. |
| Backend | `run_samp` blocks inside async (≈15 serial `cxstart` calls). |
| Backend | `query.rs` error fallback literals have a stray `"` (invalid JSON; only on serialiser failure). |
| Backend | macOS deeplinks not registered; overlay inert on macOS *(inferred from code paths)*. |
| Build | `build-macos.sh` expects `Open Multiplayer.app` but the bundle is `omp-launcher.app`; `pkg-scripts/preinstall` kills `Open Multiplayer` (no such process). |
| Build | `nsis/installer.nsi` is a v1-era template, unverified against the v2 bundler. `extra/upx.js` + UPX binaries are dead. |
| Docs | `CROSSOVER-BUG-REPORT.md` referenced in `game.ts` does not exist. README links a different GitHub repo than `origin`. |
| Security | `fs:scope` `**` for both window kinds (§8), unchanged. A CSP is now set (`app.security.csp` + `devCsp`, `dangerousDisableAssetCspModification: ["style-src"]`) and capabilities are trimmed to the permissions in use. |
