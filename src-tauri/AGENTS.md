# src-tauri — Rust backend guide

Architecture: `../ARCHITECTURE.md` §3. Module map and platform gating:

| Module | Compiles on | Notes |
|---|---|---|
| `main.rs` | all | Command table (`generate_handler!`), plugin registration, inline non-Windows stubs for `wine`/`wine_overlay` |
| `commands.rs` | all | Most commands; many come in `#[cfg]` pairs — add the stub for the other platform too |
| `injector.rs` | split | macOS `run_samp` (CrossOver) vs Windows `run_samp`/`inject_dll`; embedded `tools/` binaries |
| `ipc.rs`, `query.rs`, `helpers.rs`, `constants.rs`, `errors.rs`, `cli.rs`, `validation.rs` | all | |
| `samp.rs` | split | |
| `audio.rs` | macOS | raw CoreAudio FFI |
| `wine.rs`, `wine_overlay.rs`, `deeplink/` | Windows | **not compilable on a Mac** |

## Rules

- **New command:** add `#[tauri::command]`, register it in `main.rs` `generate_handler!`, and provide a
  stub for every platform where it can't work (return `Err("unsupported")`-style, matching neighbours).
  App commands need no capability entry; plugin calls do.
- **Errors to the frontend:** most commands return `Result<_, String>` with prefixes the UI matches on
  (`need_admin`, `game_not_found:` …). Grep `src/` for the prefix before changing one.
- **cfg hygiene:** imports used under one cfg must be gated with the same cfg. After any change under a
  Windows cfg, grep for leftover v1 APIs (`path_resolver`, `get_window(`, `emit_all`, `tauri::api`,
  `tauri::Window\b`) and ask for a `platform-reviewer` pass — the Mac compiler never sees that code.
- **HWND/COM boundary:** Tauri v2 `hwnd()` is `windows` 0.6x `HWND(*mut c_void)`; `windows-sys` wants
  `isize` (`.0 as isize`); 32-bit ids `.0 as usize as u32`. `wine_overlay.rs` stays on `windows 0.39` /
  `webview2-com 0.19`; new values crossing from wry need an explicit conversion.
- **Blocking:** `run_samp` and sync commands already block; prefer `spawn_blocking` / threads for new
  long work, and never block in code that runs on the main thread except where AppKit requires it.
- **Bottle writes:** go through `cxstart --bottle <name>`; resolve paths via `crossover_dir()` and
  `BOTTLE_GAME_SUBPATHS`. Uninstall (`uninstall_macos_samp_files`) must remove anything new you stage.
- **Logging:** `log::info!` with a `[module]` tag; frontend logs arrive via `log_info/warn/error`.

## Verify

`cargo check --manifest-path src-tauri/Cargo.toml` (no new warnings) and `cargo test …` if you touched
`injector.rs`, `query.rs`, `samp.rs` or `commands.rs` (the files with tests). Behaviour: `yarn tauri build --debug --no-bundle`, run, read the log.
