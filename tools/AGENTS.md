# tools — native helpers guide

32-bit Windows binaries that run **inside the CrossOver bottle**. They are embedded into the launcher with
`include_bytes!` in `src-tauri/src/injector.rs` and written into the game folder at launch, so any change
here requires rebuilding the launcher. Details: `../ARCHITECTURE.md` §5.

| File | Built from | Rebuild |
|---|---|---|
| `injector.exe` | github.com/Mac-Andreas/omp-wine-injector | Replace the binary (it is only embedded; the launcher never downloads it) |
| `samp-loader/vorbisFile.dll` | `samp-loader/loader.c` + `loader.def` | `brew install mingw-w64 && make -C tools/samp-loader` (i686, static) |
| `vorbis-fast/vorbisFile.dll` | libogg 1.3.5 + libvorbis 1.3.7 (downloaded, SHA-256-pinned, `make`) + `qsort_shim.c` | `make -C tools/vorbis-fast` (i686, SSE2, kernel32 + UCRT api-sets; reproducible). Staged as `vorbisDec.dll`: drop-in for GTA's 2003 vorbisFile, ~52x faster decode. Exports = the 34 `ov_*` of `loader.def` |
| `vorbis-fast/bench/` | `bench.c`, `qs.c`, `abi.c`, `abi-*.txt` | Investigation sources only (decode benchmark, `OggVorbis_File` ABI check); no binaries, not built by CI. See its `README.md` |
| `omp-keyfix/omp-keyfix.dll` | `omp-keyfix/keyfix.c` | `make -C tools/omp-keyfix` (i686, static, kernel32-only; IAT-hooks `MapVirtualKey*` so VK→char (A-Z, 0-9, OEM punctuation) works on Cyrillic Mac layouts) |
| `windowedmode/windowedmode.dll`, `.ini` | github.com/Mac-Andreas/omp-windowedmode | Replace binary; the `.ini` defaults are rewritten by `fit_window` at launch |
| `omp-crowd/omp-crowd.dll` | not in this repo | Replace binary only |

## Rules

- Binaries are opaque to review: state the source commit/release and a SHA-256 when replacing one.
- `loader.def` must forward **every** `ov_*` export to `vorbisDec` (the launcher stages `vorbisDec.dll` as either the genuine decoder or `vorbis-fast/vorbisFile.dll`) — GTA imports them statically.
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
| `tools/samp-loader/vorbisFile.dll` | `6cc007cc80ca415ff94651cca1559b7eef63cfbd75c4272f55aa57b4483789dc` | built from `loader.c` + `loader.def` (`make`), mingw-w64 14.0.0 / GCC 16.2.0 (Homebrew, i686)  |
| `tools/vorbis-fast/vorbisFile.dll` | `a3ca5405f7ab5c95e7936943474e783ee5d522f767770db98e20712277d4fc49` | built by `tools/vorbis-fast/Makefile`, mingw-w64 14.0.0 / GCC 16.2.0 (Homebrew, i686); libogg-1.3.5.tar.gz `0eb4b4b9420a0f51db142ba3f9c64b333f826532dc0f48c6410ae51f4799b664`, libvorbis-1.3.7.tar.gz `0e982409a9c3fc82ee06e08205b1355e5c6aa4c36bca58146ef399621b0ce5ab` (from xiph `SHA256SUMS`, same on ftp.osuosl.org). ABI: `OggVorbis_File` layout identical to libvorbis 1.0.1 + libogg 1.1.2 (original is 20030909 = 1.0.1) |
| `src-tauri/extra/d3dx9_25.dll` | `4c54df27ce84d21b2924e64ff79b13e7876ce85d8e0c9c1d0abd8da73888187a` | unknown (commit "ship d3dx9_25.dll in repository for easier installer creation") — record on next update |
| `src-tauri/extra/MicrosoftEdgeWebview2Setup.exe` | `3c60fdbd71b468cf52fde6f780740a910c9d190e7023b1ac1217d427d794ccb1` | unknown — record on next update |
| `src-tauri/extra/win.exe` | `94d77389b86a248c0428ad196aa66eb93e5d2d97795ce96a35014c1f0febaabd` | unknown — record on next update |
| `src-tauri/nsis/nsis_tauri_utils.dll` | `5ef1f010f9a8be4ffe0913616f6c54acf403ee0b83d994821ae4b6716ec1d266` | unknown (Tauri NSIS helper plugin, inferred from name) — record on next update |
