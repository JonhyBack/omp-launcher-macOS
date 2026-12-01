# vorbis-fast bench and ABI check (investigation sources, not built by CI)

Evidence for why `tools/vorbis-fast` exists. Build commands were not recorded; the notes below are inferred from the sources.

| File | What |
|---|---|
| `bench.c` | Win32 (i686, mingw) harness. `bench.exe <vorbisFile.dll> <file.ogg>`: `LoadLibraryExA`, then `ov_open_callbacks` (2003 ABI: 32-bit seek offset, memory callbacks), `ov_read` 4096-byte chunks to EOF, `ov_clear`; 3 iterations; prints ms per 786432 bytes of PCM (768 KB) and x realtime. `BDBG=1` traces the first callbacks. Run under Wine/CrossOver. |
| `qs.c` | `qsort` stand-in (shell sort) used when linking the bench-built DLL without a CRT `qsort`; the shipped equivalent is `../qsort_shim.c`. |
| `abi.c` | Prints `sizeof`/`offsetof` of `OggVorbis_File`, `ogg_sync_state`, `vorbis_info`, etc. via `const unsigned long abi_*` symbols (read them from the compiled object's symbol table, e.g. `nm`/assembly, as in `abi-*.txt`). Compile once against libvorbis 1.0.1 + libogg 1.1.2 headers (the original DLL is 20030909 = 1.0.1) and once against 1.3.7 + 1.3.5, both i686. |
| `abi-1.0.1.txt`, `abi-1.3.7.txt` | Results. Byte-identical: `OggVorbis_File` is 720 bytes with the same member offsets (`vd` 480, `vb` 592, `callbacks` 704), so the 1.3.7 DLL is a safe drop-in for GTA's static import. |

Test input was a game audio file (`test.ogg`); it is copyrighted and not stored. Use any 44.1 kHz stereo Ogg.

## Measured (2026-11-30, CrossOver, Apple Silicon)

Decoding 768 KB of PCM: original 2003 `vorbisFile.dll` 366-373 ms (x87); `tools/vorbis-fast` SSE2 build about 7 ms (~52x). The original's decode time exceeds a game frame budget many times over and caused the freezes during SA-MP audio streams. See `../../../SAMP_CROSSOVER_INVESTIGATION.md`.
