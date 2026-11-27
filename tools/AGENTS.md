# tools — native helpers guide

32-bit Windows binaries that run **inside the CrossOver bottle**. They are embedded into the launcher with
`include_bytes!` in `src-tauri/src/injector.rs` and written into the game folder at launch, so any change
here requires rebuilding the launcher. Details: `../ARCHITECTURE.md` §5.

| File | Built from | Rebuild |
|---|---|---|
| `injector.exe` | github.com/Mac-Andreas/omp-wine-injector | Replace the binary and bump `BUNDLED_INJECTOR_VERSION` in `src/containers/LoadingScreen/index.tsx` |
| `samp-loader/vorbisFile.dll` | `samp-loader/loader.c` + `loader.def` | `brew install mingw-w64 && make -C tools/samp-loader` (i686, static) |
| `windowedmode/windowedmode.dll`, `.ini` | github.com/Mac-Andreas/omp-windowedmode | Replace binary; the `.ini` defaults are rewritten by `fit_window` at launch |
| `omp-crowd/omp-crowd.dll` | not in this repo | Replace binary only |

## Rules

- Binaries are opaque to review: state the source commit/release and a SHA-256 when replacing one.
- `loader.def` must forward **every** `ov_*` export to `vorbisFile_o` — GTA imports them statically.
- The loader's DLL order (windowedmode → samp → omp-client → crowd) mirrors the injector's list in
  `run_samp`; change both together.
- Anything newly staged into the bottle must also be removed by `uninstall_macos_samp_files`.
