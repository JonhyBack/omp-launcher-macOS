# SA-MP / open.mp under CrossOver: investigation

Status 2026-11-28: **multiplayer WORKING.** After downgrading to 1.0 US HOODLUM the client connects to an open.mp
server (§10). AV1 (null ImFont*, §3.1) RESOLVED, user-confirmed by installing Windows fonts into the bottle.
Cyrillic RESOLVED via `LC_ALL=ru_RU.UTF-8` in the bottle's `cxbottle.conf`. Open, low priority: AV2 (shutdown only),
GL 0x506. Install guide: `GTA_SA_CROSSOVER_SETUP.md`.

Tags: PROVEN = read from local bytes/logs; INFERRED = deduced or from external sources.
`<game>` = `~/Library/Application Support/CrossOver/Bottles/OMP/drive_c/Program Files (x86)/Grand Theft Auto San Andreas`.
Pre-downgrade log (§2 facts): `<game>/omp-logs/session_2026-11-27_21-57-07.log` (22,171 lines; all 4 session logs
show the same pattern). Post-downgrade log (§3.1): `<game>/omp-logs/session_2026-11-27_23-04-15.log`.

## 1. Executive summary

Primary root cause (CONFIRMED by the downgrade, PROVEN by user run): the installed `gta_sa.exe` was a v1.01 SecuROM
build, not the 1.0 US build that `samp.dll`, `omp-client.dll`, `windowedmode.dll` and the injector crash-guard are
written for. Their hard-coded addresses landed mid-instruction, so omp-client faulted with `c000001d` during
`DLL_PROCESS_ATTACH`. After downgrading to 1.0 US HOODLUM, init succeeds and the client connects (§10).
Resolved since (user-confirmed 2026-11-28): (1) AV1, the null font pointer in omp-client's "omp_info" overlay
(`C:/Windows/Fonts/arial.ttf` missing), no longer occurs after Windows fonts were installed in the bottle
(CrossOver "Install a Windows Application", core-fonts set; exact font not isolated, arial.ttf inferred); (2) Cyrillic
mojibake, fixed by `"LC_ALL" = "ru_RU.UTF-8"` in `cxbottle.conf`; (3) multiplayer works. Still open, low priority: the
shutdown-only AV2 (cosmetic) and GL 0x506. Facts 1-17 in §2 describe the pre-downgrade exe.

## 2. Confirmed facts vs unresolved assumptions

| # | Claim | Tag |
|---|---|---|
| 1 | `gta_sa.exe` is 15,806,464 bytes, MD5 `a2929a61e4d63dd3c15749b2b7ed74ae`, SHA-256 `af63c3b85c5a30a1fb4318ede6add911933ccc63ddac2f57eb63b7fbe212b8e2` | PROVEN |
| 2 | Contains `:v1.01` and SecuROM 7 strings (`SecuROM User Access Service (V7)`, `SecuROM_Profiler`) | PROVEN |
| 3 | PE i386, base 0x400000, EP 0x825330, 11 sections, second RWX `.text` at 0x8b3000, `.dev1` (vsize 0xc4d000, entropy 7.01), `.dev2` = SecuROM wrapper | PROVEN |
| 4 | Not 1.0 US HOODLUM (14,383,616) nor compact (5,189,632) | PROVEN |
| 5 | VA 0x746225 (file 0x346225) = 0x54, mid-instruction (`746222: 7a 71 jp`, `746224: 8b 54 24 18 mov edx,[esp+18]`); WindowedMode expects 0x75, logs `[WindowedMode] image check FAILED (byte@0x746225 != 0x75) - not patching` (log :2418) | PROVEN |
| 6 | VA 0x727232 = `ff ff`, inside `72722f: e8 7c be ff ff call 0x7230b0` | PROVEN |
| 7 | `c000001d` at 00727232 (eip=00727232 eax=00727230), thread 01f0, during omp-client PROCESS_ATTACH (log :12729, :12835); omp-client base 79BA0000; handler returns continue-search; MODULE_InitDLL returns 0; :12857 `Initialization of L"omp-client.dll" failed`; unloaded | PROVEN |
| 8 | VA 0x7471F9 here = `8b 08 51 ff 15 b8 92 85 00` (valid code); earlier samp_debug crash reported Game Version UNKNOWN | PROVEN |
| 9 | wined3d `GL_INVALID_FRAMEBUFFER_OPERATION` 0x506 on glClear (:9427, :11542) | PROVEN |
| 10 | :17611 omp-crowd.dll load fails c0000135 (not staged in debug mode), thread 01f0 exits :17612; :22079 `fls_section` wait timed out in thread 025c, blocked by 01f0 (lock orphaned by the exited thread); in session 21-37-36 it chains into `loader_section` blocking the main thread | PROVEN (causal link INFERRED) |
| 11 | :2710 `FlsGetValue2` not found in kernelbase | PROVEN |
| 12 | Load order (debug vorbis-proxy, `tools/samp-loader/loader.c:75-84`): windowedmode, samp, Sleep(1500), omp-client, Sleep(500), omp-crowd, from a thread started in the vorbisFile.dll proxy DllMain: before WinMain, before dinput8/ASI loader (:13906) and SilentPatchSA.asi (:14261). Normal mode (`src-tauri/src/injector.rs:907-930`) uses `tools/injector.exe --spawn`, same DLL order | PROVEN |
| 13 | Game dir has user-installed `d3d9.dll` (sha b6cfa2..., identical to dxvk-1.10.3/x32/d3d9.dll) loaded at :14330, plus `dgVoodoo2_87_6/` and `dxvk-1.10.3/`: confounder vs the intended WineD3D config | PROVEN |
| 14 | `samp.dll` = 0.3.7-R5 by hash; staged files match `tools/` SHA-256s (`tools/AGENTS.md`) | PROVEN |
| 15 | user.reg: AppDefaults\gta_sa.exe DllOverrides only `d3dx9_25=builtin`; global `dinput8=native,builtin`; Direct3D csmt=0, MaxVersionGL=0x30002, OffscreenRenderingMode=backbuffer; SAMP PlayerName=Old. system.reg: Windows 11 build 22000. cxbottle.conf: `CX_GRAPHICS_BACKEND="wined3d"`, `WINEMSYNC="0"` | PROVEN |
| 16 | `<game>/backtrace.txt` (older): page fault in game-dir d3d9.dll +0x74668 from gta_sa+0x3f7084 (earlier dgVoodoo/DXVK experiment) | PROVEN |
| 17 | No single-player Wine log exists: no SP vs MP module diff | PROVEN (absence) |
| A1 | The 0x506 framebuffer error is secondary to the failed injection | unresolved |
| A2 | SilentPatch 34.1 contains the SA-MP/open.mp startup fix | INFERRED |
| A3 | A 1.0 US exe makes omp-client init succeed under CrossOver | unresolved |

## 3. Root-cause hypotheses ranked by evidence

| Rank | Hypothesis | Evidence | Tag |
|---|---|---|---|
| 1 | Exe version mismatch (v1.01 SecuROM vs 1.0 US) | Facts 1-8: 1.0-US addresses are mid-instruction; WindowedMode check fails on the same exe | PROVEN symptoms, INFERRED cause |
| 2 | omp-client init failure then unload leaves an orphaned FLS lock (hang) | Facts 7, 10; openmultiplayer/launcher #452 describes a global `std::thread` whose dtor aborts on DLL_PROCESS_DETACH (medium) | INFERRED |
| 3 | Early injection (pre-WinMain) races SecuROM/ASI loader | Fact 12 | INFERRED |
| 4 | d3d9.dll (DXVK) confounder and wined3d 0x506 cause the black screen | Facts 9, 13 | INFERRED |
| 5 | SilentPatch 34.x regression with SA-MP/open.mp (#416) | Mac-side evidence absent; hotfix in "2026 Update Hotfix #1" | INFERRED |
| 6 | Rosetta/CrossOver-specific `c000001d` | No public reports; fault is in the exe image at a 1.0-US-relative address | INFERRED, lowest |

Rank 1 is confirmed by the downgrade (§10). Ranks 2-6 are superseded for the pre-downgrade symptoms.

### 3.1 Post-downgrade crash analysis

Log: `<game>/omp-logs/session_2026-11-27_23-04-15.log`. omp-client is mapped at 0x79BA0000-0x79DC4000 (:12793),
preferred base 0x10000000, no exports; imports VirtualProtect, SetUnhandledExceptionFilter, FlushInstructionCache.
Closed source v0.4.0.

**AV1: RESOLVED (user-confirmed 2026-11-28 after installing Windows fonts; was FATAL, PROVEN)**

| Item | Detail | Tag |
|---|---|---|
| Fault | log :149201, +117.78s, main thread 01ec. Read of 0x10 at eip 79BADA7C (rva 0xDA7C), edi=0 | PROVEN |
| Code | `1000d84f mov edi,[0x101db61c]` ... `1000da7c movss xmm0,[edi+0x10]`; `push edi`; `call 0x1007d370`. Function starts at rva 0xD820; draws ImGui window "omp_info" (flags 0x1AB) and text "v0.4.0"; no null check | PROVEN |
| Handlers | windowedmode VEH and omp-client EH thunks return ContinueSearch. gta_sa `_except_handler3` shows the SA-MP crash dialog (FindResourceExW from samp.dll, :149330), then global unwind, CRT exit, LdrShutdownProcess (:206252) | PROVEN |
| Earlier dialog | SA-MP "Exception At Address 0x798CDA7C" = same crash, same rva 0xDA7C, base 0x798C0000. Stack rvas 0x1F66C, 0x231D3, 0x1D1C1, 0x230B9, 0x1D5FF, 0x2F83D are omp-client event-dispatch calls; 0x79A0287D / 0x79A0290D are omp-client EH thunks (rvas 0x14287D / 0x14290D) | PROVEN |
| [0x101DB61C] | is an `ImFont*` (FontSize at +0x10), used as `AddText(font, font->FontSize, ...)` | INFERRED |
| Root cause | omp-client strings hardcode `C:/Windows/Fonts/arial.ttf` (and `ProggyClean.ttf, %dpx`, the ImGui default font). Bottle `drive_c/windows/Fonts` is **empty** (`ls`). ImGui `AddFontFromFileTTF` returns null for a missing file, so the font global stays null and the first "omp_info" draw dereferences it | PROVEN (strings, empty dir); causal link strong, INFERRED |
| Font source | macOS Arial: `/System/Library/Fonts/Supplemental/Arial.ttf` | PROVEN |
| Status | RESOLVED, user-confirmed: ESC/pause no longer crashes after a Windows fonts package was installed in the bottle. Bottle `drive_c/windows/Fonts` now holds the 31-file Microsoft core-fonts set (incl. `Arial.TTF` 275,572 bytes; no Tahoma). Which font fixed it was not isolated; arial.ttf is INFERRED from the hardcoded path + crash site. F-font (§6, copying macOS Arial) was not used | |

**AV2: not fatal, shutdown only (PROVEN)**

| Item | Detail | Tag |
|---|---|---|
| Fault | log :206306, +125.67s, thread 01ec, inside omp-client PROCESS_DETACH (:206301). Write to 0x576FEF in the CRT memcpy (rva 0xB9729): omp-client restores the original 5 bytes `e8 5c 5d 00 00` (`call 0x57CD50`) of its call hook at the start of `CMenuManager::ProcessMenuOptions` (0x576FE0, gta-reversed MenuManager.cpp) | PROVEN |
| Handling | ntdll's handler catches it; DllMain returns 0; shutdown continues | PROVEN |
| Patch helper | rva 0x4BC0 calls VirtualProtect(..., 0x40) and ignores the result. Enable/disable paths (rva 0x4D60 / 0x4EA3) write without VirtualProtect | PROVEN |
| Cause | SilentPatchSA.asi patches the same page (refs 0x576F8A, 0x576EBA, 0x576CCC) and loads later (+3.64s, :16888). SilentPatch's scoped unprotect probably restored the page to RX, so omp-client's unprotected restore faults. .text is mapped 0x60000020 (RX) (:1121) | INFERRED |
| Impact | cosmetic, at exit only | |
| Next test (optional) | `WINEDEBUG=+virtual`, grep NtProtectVirtualMemory for 0x576xxx; or one run without SilentPatch (§8 row 10) | |

**GL 0x506 (INFERRED, deprioritised):** log :9556 (+2.66s) and :11672 (+2.82s), thread 01ec, about 1s after DDRAW.DLL
loads (:7766) and before the game's d3d9 (:17445, +3.82s); 115s away from the AVs. The game ran and rendered
(screenshot). Probably harmless early probing.

**Older runs:** the 21:36/21:47/21:57 runs had no AVs. 21:37 had a different AV at rva 0xBB60E during
LdrShutdownThread, 0.5s after omp loaded. None reached 0xDA7C or 0xB9729.

## 4. Source locations & repo links

| Item | Location | Tag |
|---|---|---|
| Debug loader order | `tools/samp-loader/loader.c:75-84` | PROVEN |
| Normal injection | `src-tauri/src/injector.rs:907-930`, `tools/injector.exe --spawn` | PROVEN |
| Injector upstream | Mac-Andreas/omp-wine-injector@85ece9b `src/injector.c`: CreateProcessA CREATE_SUSPENDED (L180), patches 0x746924 only if 1.0 US bytes (L104-131), ResumeThread (L187), CreateRemoteThread+LoadLibraryA (L65-91), fallback wait for vorbis (L139-162) | INFERRED (external) |
| omp-windowedmode | Mac-Andreas/omp-windowedmode: repo 404/private, source not verifiable | unresolved |
| psSelectDevice | gta-reversed-modern@85bce0b `source/app/platform/win/WinPs.cpp:503` = 0x746190, so 0x746225 is a jnz inside it | INFERRED |
| 0x727230 | gta-reversed `source/game_sa/Sprite2d.cpp:16` CSprite2d::CSprite2d (1.0 US) | INFERRED |
| 0x7471F9 | near end of CGamma::Init (0x747180), `source/game_sa/Gamma.cpp:9-31` | INFERRED |
| ThirteenAG WindowedMode | III.VC.SA.WindowedMode@a3951f1 `source/GTASA.ixx:11-37`: pattern scans, version-agnostic | INFERRED |
| Version detection | DK22Pac/plugin-sdk@15f15b6 `shared/GameVersion.cpp:12-30`: dword @0x401000 = 0x53EC8B55 compact, 0x16197BE9 HOODLUM | INFERRED |
| open.mp client | closed source; openmultiplayer/launcher#452 (version check via 0x401000) | INFERRED |
| SilentPatch | issue #416 (Build 34 broke SA-MP/open.mp, regression from 3fbb695); open #522 (34.1 + Moonloader crash) | INFERRED |
| Raw extracts | scratchpad `gta_sa_pe.txt`, `gta_sa_disasm.txt`, `mp_c000001d_context.txt`, `mp_windowedmode_context.txt`, `mp_tail.txt` (may be cleared) | PROVEN |

## 5. Executable & plugin compatibility

| Component | Needs | Installed exe (v1.01 SecuROM) | After 1.0 US exe |
|---|---|---|---|
| samp.dll 0.3.7-R5 | 1.0 US | incompatible (INFERRED) | expected OK (A3) |
| omp-client.dll | 1.0 US (version check ~0x401000) | faults c000001d (PROVEN) | expected OK (A3) |
| windowedmode.dll | byte@0x746225 == 0x75 | check fails (PROVEN) | expected OK |
| injector crash-guard | patches 0x746924 on 1.0 US bytes only | skipped (INFERRED) | applies |
| SilentPatchSA.asi | any exe (pattern based) | loads (:14261) | re-test |
| dinput8.dll ASI loader | any | loads (:13906) | re-test |
| omp-crowd.dll | staged file | not staged in debug mode (c0000135) | stage or skip |

## 6. Proposed fixes with justification

| # | Fix | Justification |
|---|---|---|
| 1 | Back up the bottle and the current `gta_sa.exe` | everything later is reversible |
| 2 | DONE (user-run): downgraded the user's own copy to 1.0 US HOODLUM; the downgrader kept the v1.01 exe as `gta_sa.exe.bck.exe`. Verify (HOODLUM; .text VA 0x401000 is at raw 0x400, so file offset = VA - 0x401000 + 0x400, NOT VA - 0x400000): size 14,383,616; actual MD5 `c8a31567f7279889cff09e49f3b8ce7a`; `xxd -s 0x400 -l 4 gta_sa.exe` (VA 0x401000) = `e9 7b 19 16` (HOODLUM signature, plugin-sdk); `xxd -s 0x326630 -l 8 gta_sa.exe` (VA 0x727230) = `8b c1 c7 00 00 00 00 00` (CSprite2d ctor). Compact variant (5,189,632 bytes) not used | removes the primary root cause |
| F-font | SUPERSEDED: the user installed the Windows core fonts instead (§10). Reversible, local use with the user's own macOS font: `cp /System/Library/Fonts/Supplemental/Arial.ttf ~/Library/Application\ Support/CrossOver/Bottles/OMP/drive_c/windows/Fonts/arial.ttf`. Rollback: delete that file. Launcher follow-up (not implemented): stage arial.ttf into the bottle in `run_samp` if missing | fixes AV1 (§3.1), INFERRED |
| 3 | Move (not delete) game-dir `d3d9.dll` to a backup folder | forces the intended WineD3D builtin; removes DXVK confounder |
| 4 | Re-check SilentPatch 34.1 + ASI loader single-player | regression guard |
| 5 | MP test: SA-MP only (omp-client absent), then with omp-client | isolates which DLL fails |
| 6 | Windowed mode only after exe fix | its check depends on the exe. Unresolved (INFERRED): in the HOODLUM exe VA 0x746225 is file 0x345625 = `7e` (`jle`, after `cmp eax,edi`, edi=1), not 0x75, yet WindowedMode now reports success, so its check is evidently not a raw byte compare at that VA, or runs after another patch |
| L1 | Launcher (proposed, not implemented): pre-launch exe check (size / dword @0x401000) with a clear error instead of injecting | fail fast with an actionable message |
| L2 | Launcher (proposed): skip omp-crowd in the debug proxy when not staged | removes the c000001d-adjacent noise (c0000135) |

## 7. Reversible implementation steps

1. Quit CrossOver. `ditto "~/Library/Application Support/CrossOver/Bottles/OMP" "<backup dir>/OMP.bak"` (or a CrossOver archive).
2. `cp -p <game>/gta_sa.exe <backup dir>/gta_sa.v101.exe`; record `shasum -a 256`.
3. Place the downgraded exe as `<game>/gta_sa.exe`; verify size/MD5 and bytes per fix 2 (`xxd -s 0x400 -l 4`, `xxd -s 0x326630 -l 8`).
4. `mkdir <backup dir>/d3d9-backup && mv <game>/d3d9.dll <backup dir>/d3d9-backup/`.
5. Apply F-font (§6) if `drive_c/windows/Fonts/arial.ttf` is missing.
6. Run the test matrix below one row at a time; keep the Wine log for each row.

Process kill / escaping a captured display (all UNTESTED):

| Need | Command / action |
|---|---|
| Kill the game | `pkill -f gta_sa.exe` |
| Kill the bottle | `"<CrossOver>/Contents/SharedSupport/CrossOver/bin/wineserver" --bottle OMP -k` (to verify) |
| Or | CrossOver "Force quit" |
| Display captured, Cmd+Tab fails | ssh from another Mac and run the kill commands, or wait for the hang to time out |

## 8. Test matrix

One variable changed per row. Result column: not run.

| # | exe | d3d9 | SilentPatch | omp-client | windowedmode | Expected | Result |
|---|---|---|---|---|---|---|---|
| 0 | v1.01 (current) | DXVK present | on | on | on | baseline: c000001d (PROVEN) | reproduced in 4 logs |
| 1 | v1.01 | removed | on | on | on | still c000001d (INFERRED) | not run |
| 2 | 1.0 US | removed | on | off | off | SP starts; no regression | not run |
| 3 | 1.0 US | removed | on | off | on | WindowedMode check passes | not run |
| 4 | 1.0 US | removed | on | off | off | SA-MP (samp.dll) connects | not run |
| 5 | 1.0 US | removed | on | on | off | omp-client init OK, no fls hang | not run |
| 6 | 1.0 US | removed | on | on | on | full stack | not run |
| 7 | 1.0 US | removed | off | on | off | isolates SilentPatch | not run |
| 8 | 1.0 US, font missing (baseline) | n/a | on | on | on | AV1 at "omp_info" draw, crash (PROVEN, §3.1) | reproduced 23-04-15 |
| 9 | 1.0 US, Windows core fonts installed (instead of F-font) | n/a | on | on | on | no AV1 | no crash (user-confirmed 2026-11-28; no log reviewed) |
| 10 | 1.0 US, F-font applied | n/a | removed | on | on | tests the AV2 hypothesis | not run |

## 9. Rollback

| Change | Undo |
|---|---|
| exe swap | copy `gta_sa.v101.exe` (or the downgrader's `gta_sa.exe.bck.exe`) back to `<game>/gta_sa.exe`; verify SHA-256 above |
| F-font | delete `drive_c/windows/Fonts/arial.ttf` |
| d3d9.dll move | move it back from `d3d9-backup` |
| whole bottle | quit CrossOver, restore `OMP.bak` (or the CrossOver archive) |
| launcher-injected files | launcher `uninstall_macos_samp_files` restores `vorbisFile.dll` |

## 10. Confirmed results & remaining blockers

PROVEN, user-run 2026-11-27, after downgrading to 1.0 US HOODLUM:

| Result | Tag |
|---|---|
| WindowedMode hooks applied | PROVEN |
| omp-client PROCESS_ATTACH returns 1; no c000001d; no fls_section timeouts | PROVEN |
| SilentPatch and the ASI loader load | PROVEN |
| Client connected to open.mp server 151.243.182.21:7777 (Z.O.N.A.); chat showed "Connected to an open.mp server" | PROVEN |
| SA-MP crash dialog reports "Game Version: US 1.0" | PROVEN |

User-confirmed 2026-11-28 (not independently reproduced):

| Result | Tag |
|---|---|
| Multiplayer works through the macOS launcher on 1.0 US (Z.O.N.A. 151.243.182.21:7777) | WORKING, user-confirmed |
| ESC/pause crash (AV1) gone after installing Windows fonts in the bottle | RESOLVED, user-confirmed |
| Cyrillic dialogs correct after adding `"LC_ALL" = "ru_RU.UTF-8"` to `[EnvironmentVariables]` in `cxbottle.conf` (CrossOver restarted) | RESOLVED, user-confirmed |
| Freezes at some map locations/sounds seen with classic `samp.exe` do not occur with the OMP launcher | user-confirmed; cause unknown |

Cyrillic: the launcher's own setting Settings -> Beta -> "Game text encoding" also sets LC_ALL/LANG per launch. PROVEN:
`wine --bottle OMP cmd /c chcp` gives 866 under ru_RU.UTF-8 and 437 under en_US.UTF-8. In-game effect of the launcher
setting alone is NOT verified: the launcher's `gameLocale` is `ru_RU.UTF-8` and the conf line is set too, so both
apply and the fix cannot be attributed (PROVEN from the settings and `cxbottle.conf`).

State read 2026-11-28 (PROVEN, read-only): bottle conf has `CX_GRAPHICS_BACKEND=""` and `WINEMSYNC="1"`, which differs
from fact 15 (wined3d / WINEMSYNC=0). The DXVK `d3d9.dll` is now `d3d9.dll.bck.dll` (not loaded; fact 13's confounder
is gone; `dgVoodoo2_87_6/` and `dxvk-1.10.3/` folders remain). Launcher settings: windowedMode off, localCrowd off,
debug off.

Remaining (all low priority):
- AV2 (shutdown only, cosmetic): SilentPatch interaction hypothesis untested (§8 row 10).
- GL 0x506: deprioritised (game renders).
- Unresolved: how WindowedMode's check passes at VA 0x746225 on the HOODLUM exe (§6 fix 6). omp-windowedmode source unavailable (repo URL 404).
- Unknown: cause of the freezes absent with the OMP launcher; which single font fixed AV1.

## In-game stutter with server audio streams (Fast audio decoding)

Audio fix writes `HKCU\Software\Wine\DirectSound` `DefaultSampleRate=48000` + `DefaultBitsPerSample=16`. Its real purpose: the 48 kHz/16-bit pin avoids the mmdevapi exit-3 assert. It does not fix the stutter (an earlier version also wrote `HardwareAcceleration=Emulation`; dropping that changed nothing).

Correction: the earlier "RESOLVED (Audio fix + Render fix on): no stutter" was wrong. In that confirmation run GTA's radio volume was 0, and SA-MP never starts server audio streams at radio volume 0 (no "Audio stream:" line, no HTTP request). Nothing was streaming, so there was nothing to stutter.

Root cause (PROVEN, 2026-11-30 logs with `+dsound,+file`): while a SA-MP stream plays, GTA's stream thread re-opens `AUDIO\STREAMS\AMBIENCE` every ~0.45 s. Each time it reads ~340 KB (the reads are instant) and decodes it into its 768 KB DirectSound buffer, taking ~0.345 s between Lock and Unlock. The game's main thread is blocked for exactly that window. The time is CPU decode in GTA's 2003 Vorbis DLLs (libVorbis I 20030909 = 1.0.1).

Benchmark inside the bottle: original DLLs 366-373 ms per 786432 PCM bytes (~12x realtime) vs an SSE2 build of libogg 1.3.5 + libvorbis 1.3.7 at ~7 ms (~630x), a 52x gap. Likely cause: x87 floating point under Rosetta (INFERRED, not isolated).

ABI check: sizeof(OggVorbis_File) = 720, and 29 sizes/offsets were identical between the 1.0.1 and 1.3.7 headers. gta_sa.exe imports 7 ov_* functions.

Ruled out: bass.dll version, network (sektor.myarena.ru answers in ~0.35 s), csmt, the Audio fix, the Keyboard layout fix. Also the 1.01 -> 1.0 exe-only swap (audio data is the original Feb 2005 data, all 1,922 TrakLkup entries in range). The macOS `sample` tool is useless under Rosetta.

Latent risk, not the cause here: samp.dll 0.3.7-R5 waits on the game thread for the previous stream worker (Sleep(2) loop at 0x10066590; NET_TIMEOUT 10000, no READTIMEOUT).

Fix: opt-in Settings -> Beta -> "Fast audio decoding" (`tools/vorbis-fast`, staged with backup `vorbisFile_o.dll`, restored when off).
Status: RESOLVED: user-confirmed 2026-11-30: the freeze is gone with it on.

Debugging: developer env override `OMP_WINEDEBUG` (works with debug mode on), e.g.
`OMP_WINEDEBUG='err+all,fixme-all,+fps,+d3d_perf,+dsound,+seh,+loaddll' /Applications/omp-launcher.app/Contents/MacOS/omp-launcher`
