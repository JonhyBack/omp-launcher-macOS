# tools — native helpers guide

32-bit Windows binaries that run **inside the CrossOver bottle**. They are embedded into the launcher with
`include_bytes!` in `src-tauri/src/injector.rs` and written into the game folder at launch, so any change
here requires rebuilding the launcher. Details: `../ARCHITECTURE.md` §5.

| File | Built from | Rebuild |
|---|---|---|
| `injector.exe` | github.com/Mac-Andreas/omp-wine-injector | Replace the binary (it is only embedded; the launcher never downloads it) |
| `samp-loader/vorbisFile.dll` | `samp-loader/loader.c` + `loader.def` | `brew install mingw-w64 && make -C tools/samp-loader` (i686, static) |
| `omp-keyfix/omp-keyfix.dll` | `omp-keyfix/keyfix.c` | `make -C tools/omp-keyfix` (i686, static, kernel32-only; IAT-hooks `MapVirtualKey*` so VK→char (A-Z, 0-9, OEM punctuation) works on Cyrillic Mac layouts) |
| `windowedmode/windowedmode.dll`, `.ini` | github.com/Mac-Andreas/omp-windowedmode | Replace binary; the `.ini` defaults are rewritten by `fit_window` at launch |
| `omp-crowd/omp-crowd.dll` | not in this repo | Replace binary only |

## Rules

- Binaries are opaque to review: state the source commit/release and a SHA-256 when replacing one.
- `loader.def` must forward **every** `ov_*` export to `vorbisFile_o` — GTA imports them statically.
- The loader's DLL order (windowedmode → keyfix → samp → omp-client → crowd) mirrors the injector's list in
  `run_samp`; change both together.
- Anything newly staged into the bottle must also be removed by `uninstall_macos_samp_files`.

## Provenance

SHA-256 of the committed binaries (`shasum -a 256`). Update the row whenever a binary changes.

| Path | SHA-256 | Source |
|---|---|---|
| `tools/injector.exe` | `3bcea2bdacdde0457721a72d7d7ed92c2de055ba4ec2fe9941f5aec062c17950` | Mac-Andreas/omp-wine-injector (per docs); release/version unknown — record on next update |
| `tools/omp-crowd/omp-crowd.dll` | `901f5a669eee6415bcedc50af270024a78455f77c295b7166743f0d385103a74` | unknown (not in repo) — record on next update |
| `tools/windowedmode/windowedmode.dll` | `ec395bbd62ae2a1deb736948235b6d6380bc225f8b3b739ec07b67d1ed88273f` | Mac-Andreas/omp-windowedmode (per docs); release unknown — record on next update |
| `tools/omp-keyfix/omp-keyfix.dll` | `37d72ae17cb2e37b0653f3946b30a2b3338a011d8f1e7ca4fbafc9abadd3a400` | built from `tools/omp-keyfix/keyfix.c` (`make`), mingw-w64 14.0.0 / GCC 16.2.0 (Homebrew, i686) |
| `tools/samp-loader/vorbisFile.dll` | `c4b5ff53d195cfc012df30419287f3a6528aa6e6d76a11c5aa6aa224e00538bc` | built from `loader.c` + `loader.def` (`make`), mingw-w64 14.0.0 / GCC 16.2.0 (Homebrew, i686)  |
| `src-tauri/extra/d3dx9_25.dll` | `4c54df27ce84d21b2924e64ff79b13e7876ce85d8e0c9c1d0abd8da73888187a` | unknown (commit "ship d3dx9_25.dll in repository for easier installer creation") — record on next update |
| `src-tauri/extra/MicrosoftEdgeWebview2Setup.exe` | `3c60fdbd71b468cf52fde6f780740a910c9d190e7023b1ac1217d427d794ccb1` | unknown — record on next update |
| `src-tauri/extra/win.exe` | `94d77389b86a248c0428ad196aa66eb93e5d2d97795ce96a35014c1f0febaabd` | unknown — record on next update |
| `src-tauri/nsis/nsis_tauri_utils.dll` | `5ef1f010f9a8be4ffe0913616f6c54acf403ee0b83d994821ae4b6716ec1d266` | unknown (Tauri NSIS helper plugin, inferred from name) — record on next update |
