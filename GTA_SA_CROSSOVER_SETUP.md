# GTA San Andreas + open.mp on Apple Silicon: CrossOver setup (evidence-based)

How classic GTA: San Andreas (32-bit, DirectX 9) runs in a CrossOver bottle on Apple Silicon, single-player (SilentPatch +
Ultimate ASI Loader) and multiplayer (this macOS open.mp launcher). Written 2026-11-28 from a working install.

Tags: **Confirmed (user)** = reported by the user, not independently reproduced. **Confirmed (evidence)** = read from
files, logs or registry on the working machine. **Unverified** = hypothesis or untested.

## Status

| Item | Status |
|---|---|
| SP launches with SilentPatch + ASI Loader, no dgVoodoo2/DXVK; "800x600x32 video mode" error gone | Confirmed (user) |
| After downgrading `gta_sa.exe` to 1.0 US, MP connects through the launcher (Z.O.N.A. 151.243.182.21:7777, open.mp) | Confirmed (user) |
| Cyrillic text correct after `LC_ALL=ru_RU.UTF-8` in the bottle's `cxbottle.conf` | Confirmed (user) |
| ESC/pause menu no longer crashes after Windows fonts were installed in the bottle | Confirmed (user) |
| Map/sound freezes seen with the classic `samp.exe` launcher do not occur with the OMP launcher | Confirmed (user); cause **unknown** |
| Which single font fixed ESC | Not isolated. `omp-client.dll` v0.4.0 loads only `C:/Windows/Fonts/arial.ttf` by path (strings) and crashed in the "omp_info" draw with an empty Fonts dir, so Arial is the font that matters (INFERRED) |
| Launcher's "Game text encoding" setting fixes Cyrillic in game | Unverified in game (`wine cmd /c chcp` gives 866 under `ru_RU.UTF-8`) |
| FPS / long-term stability | Not measured |
| Other Macs, CrossOver versions, game editions | Not verified |

## 1. Environment (read from the working machine)

| Component | Value | Source |
|---|---|---|
| Mac | MacBook Air M5, Apple Silicon | user |
| CrossOver | 26.3 (build 26.3.0.39832, 2026-07-15), `~/Applications/CrossOver.app`; ships Wine 11.0 (CrossOver 26 changelog) | Info.plist, bundle |
| Bottle | `OMP`, template `win11_64`, `WineArch=win64`, Windows 11 build 22000 | `cxbottle.conf`, `system.reg` |
| Launcher | `omp-launcher.app`, pkg id `mp.open.launcher`, **1.7.0-arm-beta.4**, installed in `/Applications` | `pkgutil`, Info.plist |
| Launcher source | this repo, fork `JonhyBack/omp-launcher-macOS` (`origin`); older tags may be under `Mac-Andreas/omp-launcher-macOS` | `git remote -v`, URL check |
| SA-MP client | 0.3.7-R5 `samp.dll`, SHA-256 `b72b5dbe725f8186...2553a2` (identical in the launcher cache and the game dir) | hash |
| open.mp client | `omp-client.dll` v0.4.0, SHA-256 `6c73f390a4935d03...b7ab` | hash |
| SilentPatch | `1.1-BUILD34.1-SA`; `SilentPatchSA.asi` SHA-256 `908e1d12e36ba809...b352b`, `.ini` `3a22886007620701...e1ff4` | hash |
| Ultimate ASI Loader | v10.0.5, 32-bit `dinput8.dll` (8,836,272 bytes), SHA-256 `fb4424b1927e447c...cbefa` | hash |
| Game exe | 1.0 US HOODLUM `gta_sa.exe`, 14,383,616 bytes, MD5 `c8a31567f7279889cff09e49f3b8ce7a`, SHA-256 `1d7c531fdc5128977aef31cdab163bc4e64aa128a19b479f3fc71c9ea4148ac8` | hash |

URL checks (2026-11-28, HTTP status): resolve (200): `github.com/Mac-Andreas/omp-launcher-macOS`,
`.../omp-wine-injector`, `forum.open.mp/showthread.php?tid=4251` ("[Tool] open.mp Launcher for MacOS", by Xyranaut,
May 2026; tested on CrossOver 26.1 with a Windows XP bottle), `open.mp/docs/client/ClientOnLinux`, both release zips
below, SilentPatch issue #416. **Does not resolve (404): `github.com/Mac-Andreas/omp-windowedmode`**; the windowed-mode
DLL cannot be traced to a public source.

## 2. CrossOver bottle settings

| Setting | Value found | Note |
|---|---|---|
| Template | Windows 11, 64-bit | Confirmed (evidence). The forum thread used Windows XP; not compared |
| Graphics backend | `CX_GRAPHICS_BACKEND=""` (CrossOver default/auto) | Confirmed (evidence). **Not** forced to DXVK/D3DMetal. Intended: Wine (WineD3D). Set it explicitly in the bottle's Graphics setting if unsure |
| DXVK/D3DMetal | not selected; no `d3d9.dll` in the game dir (see section 3) | Confirmed (evidence) |
| High Resolution Mode | no `Mac Driver` `RetinaMode` key in `user.reg`, i.e. default (off) | Confirmed (evidence) |
| Sync | `WINEMSYNC="1"` (MSync on) | Confirmed (evidence). Not benchmarked against off |
| Wine Direct3D keys (written by the launcher at each launch) | `OffscreenRenderingMode=backbuffer`, `csmt=0`, `MaxVersionGL=0x30002` | Confirmed (evidence), `user.reg` + log |
| DLL overrides | global `dinput8 = native,builtin`; `gta_sa.exe`: `d3dx9_25 = builtin` | Confirmed (evidence) |
| `LC_ALL` | `ru_RU.UTF-8` in `[EnvironmentVariables]` (section 7) | Confirmed (evidence) |

## 3. Game install and downgrade to 1.0 US

SA-MP, open.mp's client and the windowed-mode DLL hardcode 1.0 US addresses. On a v1.01 SecuROM exe (15,806,464
bytes, SHA-256 `af63c3b8...b8e2`) omp-client faulted with `c000001d` at init; after the downgrade init succeeds.

1. Copy the game into the bottle, e.g. `C:\Program Files (x86)\Grand Theft Auto San Andreas`.
2. Back up the current exe first: `cp -p gta_sa.exe ~/gta_sa.v101.exe` (the downgrader left it as
   `gta_sa.exe.bck.exe`, same hash as above). No downgrader download is recommended here; use your own legal copy.
3. Put the 1.0 US exe in place and verify (file offset = VA - 0x401000 + 0x400):

```
stat -f %z gta_sa.exe                    # 14383616
md5 -q gta_sa.exe                        # c8a31567f7279889cff09e49f3b8ce7a
xxd -s 0x400 -l 4 gta_sa.exe             # e97b 1916
xxd -s 0x326630 -l 8 gta_sa.exe          # 8bc1 c700 0000 0000
```

All four match on the working machine (Confirmed, evidence). The launcher's crash dialog reports "Game Version: US 1.0".

4. Remove dgVoodoo2/DXVK files from the game dir. On the working machine the DXVK `d3d9.dll` was renamed to
   `d3d9.dll.bck.dll` (SHA-256 `b6cfa2cd62af73b8...56b6`, the DXVK 1.10.3 x32 `d3d9.dll`), so it is **not** loaded
   (Confirmed, evidence). **Leftovers still present:** folders `dgVoodoo2_87_6/` and `dxvk-1.10.3/`, plus
   `gta_sa.dxvk-cache`, `gta_sa_d3d9.log`, `gta_sa_d3d11.log`. They are inert unless a DLL is copied out; delete or move
   them for a clean install.

## 4. SilentPatch + Ultimate ASI Loader (single player)

Requirements: SilentPatch supports GTA SA 1.0 (all versions); newsteam r2 and the Rockstar Games Launcher build only
partially (bundled ReadMe). The **32-bit** ASI loader is required. Use **Build 34.1, not Build 34**: Build 34 breaks
SA-MP/open.mp startup (SilentPatch issue #416; reported by the user, not re-tested here).

| Component | Release page | Asset |
|---|---|---|
| SilentPatch (SA) | https://github.com/CookiePLMonster/SilentPatch/releases | `SilentPatchSA.zip` (`1.1-BUILD34.1-SA`): `SilentPatchSA.asi`, `SilentPatchSA.ini`, `ReadMe.txt` |
| Ultimate ASI Loader | https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases | `Ultimate-ASI-Loader.zip` (v10.0.5): only `dinput8.dll` |

- https://github.com/CookiePLMonster/SilentPatch/releases/download/1.1-BUILD34.1-SA/SilentPatchSA.zip
- https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases/download/v10.0.5/Ultimate-ASI-Loader.zip

Both URLs returned HTTP 200 on 2026-11-28. Asset naming: `Ultimate-ASI-Loader.zip` holds a PE32 (Intel 80386)
`dinput8.dll`; `Ultimate-ASI-Loader_x64.zip` is 64-bit. The `-NoPDB` variants were not inspected. Do **not** use `_x64`.
Later releases may rename assets.

Steps:

1. Extract `dinput8.dll`, `SilentPatchSA.asi`, `SilentPatchSA.ini` next to `gta_sa.exe`.
2. Wine Configuration for the bottle, Libraries tab: add `dinput8`, set **Native, then Builtin**.
3. Graphics backend Wine (not DXVK); High Resolution Mode off. Restart the bottle, launch `gta_sa.exe`.

CrossOver's menu labels vary by version; not checked against current CrossOver docs.

```
Grand Theft Auto San Andreas/
├── gta_sa.exe          (1.0 US)
├── dinput8.dll
├── SilentPatchSA.asi
├── SilentPatchSA.ini
└── ... original game files
```

How it works (from the READMEs): Ultimate ASI Loader installs as `dinput8.dll` and loads `*.asi` from the game root or
`scripts`/`plugins`/`update`; SilentPatch needs an ASI loader and, without a settings file, defaults to the desktop
resolution instead of 800x600x32. **Unverified:** that SilentPatch's video-mode handling is what avoids the video-mode
error under Wine; not isolated by testing.

Troubleshooting:

| Symptom | Cause / fix |
|---|---|
| No SilentPatch effect, video mode error | ASI not loaded: check the `dinput8` override and that `dinput8.dll` and the `.asi` sit beside `gta_sa.exe` |
| Crash on start / ASI ignored | `_x64` loader used; use the 32-bit zip |
| Crash in `d3d9.dll` | leftover dgVoodoo2/DXVK `d3d9.dll`/`d3d8.dll`/`ddraw.dll`/`dxgi.dll`; remove it |
| Odd behaviour on other exe builds | SilentPatch is 1.0-centric; use the 1.0 US exe |

## 5. Fonts (fixes the ESC/pause crash)

Symptom: ESC/pause menu crashes the game (the open.mp docs list "Game crashes when pausing" with the fix "There is a
missing font, fix by installing allfonts through winetricks" on https://open.mp/docs/client/ClientOnLinux; the page
names no exact command and does not mention corefonts or Arial).

Cause (log + strings, INFERRED link): `omp-client.dll` v0.4.0 hardcodes `C:/Windows/Fonts/arial.ttf`; with the bottle's
`drive_c/windows/Fonts` empty the ImGui font pointer stayed null and the "omp_info" draw read 0x10 at omp-client rva
0xDA7C (shown to the user as `0x79D2DA7C`, same rva).

What the working bottle contains now (`drive_c/windows/Fonts`, 31 files, dates 1998-2001): the Microsoft "Core fonts
for the Web" set, i.e. the CrossOver "Install a Windows Application" font package (exact package name not recorded
by CrossOver in `cxbottle.conf`; the user installed it via that dialog).

| Family | Files |
|---|---|
| Arial | `Arial.TTF` 275,572; `Arialbd.TTF` 286,620; `Arialbi.TTF` 224,692; `Ariali.TTF` 206,132 |
| Arial Black | `AriBlk.TTF` 117,028 |
| Others | Andale Mono, Comic Sans (2), Courier New (4), Georgia (4), Impact, Times New Roman (4), Trebuchet (4), Verdana (4), Webdings |
| Not present | **Tahoma** (and any `arial.ttf` in lower case; the files are `Arial.TTF`, resolved case-insensitively on APFS, INFERRED) |

Registry: `system.reg` `...\CurrentVersion\Fonts` maps `Arial (TrueType)` to `C:\windows\Fonts\Arial.TTF`. Confirmed
(evidence).

Reproduce: CrossOver, bottle `OMP`, **Install a Windows Application**, search for the Windows core fonts package and
install it; or `winetricks corefonts` / `allfonts` if you use winetricks. Minimal alternative, **Unverified**: copy
`/System/Library/Fonts/Supplemental/Arial.ttf` to `drive_c/windows/Fonts/arial.ttf` (proposed in the investigation,
never run). The exact font was not isolated by testing.

## 6. Launcher install and settings

Install: the `.pkg` (`yarn pkg`, `dist/omp-launcher_<version>_aarch64.pkg`) installs `omp-launcher.app` to
`/Applications` (pkg location `Applications`). Runtime log: `~/Library/Application Support/mp.open.launcher/omp-launcher.log`.

Settings in use (read from the launcher's WebKit localStorage key `settings-storage`, copied read-only; nickname omitted):

| Setting | Value | Default in `src/states/settings.ts` |
|---|---|---|
| Bottle | `OMP` | "" (falls back to "Rockstar Games Launcher") |
| Game path | the `OMP` bottle's game dir | "" |
| SA-MP version | `037R5_samp.dll` (0.3.7-R5) | `custom` |
| audioFix / renderFix / textFix | all on | on |
| windowedMode | **off** | on |
| localCrowd | **off** | on |
| gameLocale | `ru_RU.UTF-8` | "" (system) |
| debugMode / debugDetailed | off / off | off / off |
| autoRetry | on | on |

Last runs in the log (2026-11-28 00:01-00:07): `cxstart bottle='OMP' injector=...omp-injector.exe exe=...gta_sa.exe
debug=off`, `game locale LC_ALL/LANG=ru_RU.UTF-8`, `omp-client.dll` placed from the launcher cache, the launcher's
`reg add` lines (audio coreaudio, DirectSound emulation, Direct3D keys, `d3dx9_25=builtin`). The last run did not
stage `windowedmode.dll`, matching windowedMode off (an older copy remains in the game dir). Injected DLLs are not
listed in the log, so the exact list per run is not shown.

Troubleshooting:
- Server audio streams need GTA's radio volume > 0 (at 0 SA-MP never starts them).
- If the game freezes while a server stream plays, turn on Settings -> Beta -> "Fast audio decoding".
- With a Cyrillic macOS input source, turn on "Keyboard layout fix". T does not open chat under the Russian layout (as on Windows); use F6, which on a Mac is Fn+F6 unless "Use F1, F2... as standard function keys" is enabled.
- The launcher log shows `[inject] settings:` and `[verify]` lines to confirm the fixes were applied.

Performance notes: keep **debug mode off** (it enables Wine debug logging and the vorbis-proxy loader, slower and large
logs). Anti-aliasing and draw distance are personal preference. No FPS numbers were measured.

## 7. Cyrillic text

Symptom: Cyrillic server dialogs show CP1252 mojibake (e.g. `Âõîä` instead of `Вход`).

**Fix used (Confirmed, user):** add to the bottle's `cxbottle.conf`:

```
[EnvironmentVariables]
"LC_ALL" = "ru_RU.UTF-8"
```

Edit it via CrossOver, bottle, Open C: Drive, Cmd+Up, `cxbottle.conf` in TextEdit, or
`open -e "$HOME/Library/Application Support/CrossOver/Bottles/OMP/cxbottle.conf"`. Restart CrossOver and the launcher.
The existing `[EnvironmentVariables]` section already holds other keys; add the line there rather than a second section.
The user kept a copy, `cxbottle.conf.before-cyrillic-locale`; the only difference is this line (Confirmed, evidence).

**Alternative (launcher, not yet user-tested in game):** Settings, Beta, "Game text encoding", Cyrillic (Windows-1251);
sets `LC_ALL`/`LANG` per launch. Verified only by `wine cmd /c chcp` giving 866.

**Caveat:** on this machine both are active (the launcher's `gameLocale` is `ru_RU.UTF-8` and the conf has `LC_ALL`),
so the in-game fix cannot be attributed to either one. To test the launcher setting alone, remove the conf line first.

## 8. Back up, export, rollback

Backup (CrossOver closed): `ditto "$HOME/Library/Application Support/CrossOver/Bottles/OMP" <dest>/OMP.bak`, or
CrossOver, Bottle, Export/Archive (menu wording not verified). Not done yet.

Before deleting the bottle: the bottle's `drive_c/users/crossover/Documents` is a symlink to `~/Documents`, so
`~/Documents/GTA San Andreas User Files` (`gta_sa.set`, `SAMP/sa-mp.cfg`, `chatlog.txt`) lives outside the bottle
and survives deletion; copy it anyway. `<game dir>/omp-logs/` (launcher session logs) is inside the bottle: copy it
out if you want it. An older full export exists at `~/Documents/GTA-SA-OMP-Working.cxarchive` (5.3 GB, 2026-11-28 01:01;
predates Fast audio decoding and the keyboard fix, so those files are re-staged by the launcher).

### Reference hashes of the last working install (2026-12-01)

Game dir: `drive_c/Program Files (x86)/Grand Theft Auto San Andreas` in bottle `OMP`. SHA-256 (size):

| File | SHA-256 | Note |
|---|---|---|
| `gta_sa.exe` | `1d7c531fdc5128977aef31cdab163bc4e64aa128a19b479f3fc71c9ea4148ac8` (14383616) | 1.0 US, working |
| `gta_sa.exe.bck.exe` | `af63c3b85c5a30a1fb4318ede6add911933ccc63ddac2f57eb63b7fbe212b8e2` (15806464) | v1.01 backup |
| `vorbisFile_o.dll` | `a08923479000cec366967fb8259e0920b7aa18859722c7dda1415726bed4774f` (65536) | ORIGINAL 2003 decoder; required for Fast audio staging |
| `vorbisFile.dll` | `a3ca5405f7ab5c95e7936943474e783ee5d522f767770db98e20712277d4fc49` (206336) | = `tools/vorbis-fast` build (Fast audio on, installed at last check) |
| `vorbisDec.dll`, `vorbisHooked.dll`, `d3d9.dll` | absent | `d3d9.dll.bck.dll` `b6cfa2cd...56b6` is a leftover dgVoodoo backup |
| `samp.dll` | `b72b5dbe725f81864ca3f78bc7063bda56cc05fc7188af822fa7a754432553a2` (1204224) | SA-MP 0.3.7-R5 |
| `dinput8.dll` | `fb4424b1927e447c64d097bd78db0ce5805ae1e4b28307cabdb92a037edcbefa` | ASI Loader |
| `SilentPatchSA.asi` | `908e1d12e36ba809a8ce584be0bd29239349968259a5de593f9b0cc71dbb352b` | + `SilentPatchSA.ini` |
| `omp-client.dll` | `6c73f390a4935d03dd0c4fb15da58a573954121fe7d30924d2ac951db499b7ab` | launcher-staged |
| `omp-keyfix.dll` | `37d72ae17cb2e37b0653f3946b30a2b3338a011d8f1e7ca4fbafc9abadd3a400` | = `tools/omp-keyfix` |
| `omp-injector.exe` | `3bcea2bdacdde0457721a72d7d7ed92c2de055ba4ec2fe9941f5aec062c17950` | = `tools/injector.exe` |
| `winmm.dll` | `c79ac9445b514ada6245ce12051f4aa57b421d221b91973058ee2abdc259059d` | |
| `vorbis.dll` / `ogg.dll` | `fefda850...0db0` / `4a4f6542...f063` | stock 2003 |
| `bass.dll` | `3f04620d6627abe5c3b4747faf26603ab7a006c81b2021ab4689bdd7033bb4cd` | |

Non-stock in the game root: `dinput8.dll`, `SilentPatchSA.asi/.ini` + `SilentPatchSA/`, `samp.dll/.exe`, `SAMP/`
(img/ide/ipl), `samp.saa`, `omp-client.dll`, `omp-injector.exe`, `omp-keyfix.dll`, `omp-logs/`, `windowedmode.ini`,
`imgui.ini`, `winmm.dll`, `bass.dll(.247.bak)`, `dgVoodoo2_87_6/`, `dxvk-1.10.3/`, `*.dxvk-cache`, `gta_sa_d3d*.log`. No `scripts/` dir.

`cxbottle.conf` `[EnvironmentVariables]`: `"LC_ALL" = "ru_RU.UTF-8"`, `"CX_BOTTLE_CREATOR_APPID" = "com.codeweavers.unknown"`,
`"WINEMSYNC" = "1"`, `"CX_GRAPHICS_BACKEND" = "wined3d"`. Backup of the pre-locale conf: `cxbottle.conf.before-cyrillic-locale`.

| Change | Rollback |
|---|---|
| exe downgrade | copy `gta_sa.exe.bck.exe` (v1.01, SHA-256 above) back over `gta_sa.exe` |
| SilentPatch + loader | delete `dinput8.dll`, `SilentPatchSA.asi/.ini`; remove the `dinput8` override |
| Fonts | delete the added files in `drive_c/windows/Fonts` |
| `LC_ALL` | delete the line (or restore `cxbottle.conf.before-cyrillic-locale`) |
| launcher-injected files | the launcher's `uninstall_macos_samp_files` restores `vorbisFile.dll` |
| whole bottle | quit CrossOver, restore `OMP.bak` |

## 9. Unsuccessful approaches

| Approach | Result |
|---|---|
| UTM + dgVoodoo2 | launched, about 3 FPS |
| CrossOver + dgVoodoo2, Wine backend | page fault in `d3d9.dll` +0x74668 |
| CrossOver + dgVoodoo2, DXVK backend | same page fault |
| Standalone DXVK | "Cannot find 800x600x32 video mode" persisted |
| SilentPatch Build 34 | breaks SA-MP startup (issue #416); use 34.1 |
| v1.01 SecuROM exe + SA-MP/open.mp | omp-client `c000001d` at init; fixed by the 1.0 US exe |
| Classic SA-MP launcher (`samp.exe`) | freezes at some map locations/sounds; absent with the OMP launcher, cause unknown |

Reference: https://github.com/dege-diosg/dgVoodoo2, https://github.com/doitsujin/dxvk. Details and logs:
`SAMP_CROSSOVER_INVESTIGATION.md`.

## 10. Verification checklist

- [x] Game launches (Confirmed, user)
- [x] Single player works (Confirmed, user)
- [x] MP connects to an open.mp server (Confirmed, user)
- [x] 1.0 US recognised: size, MD5 and bytes verified; "Game Version: US 1.0" (Confirmed, evidence)
- [x] Cyrillic correct (Confirmed, user)
- [x] ESC/pause works (Confirmed, user)
- [x] Freezes gone with the OMP launcher (Confirmed, user)
- [x] No freeze during server audio streams with "Fast audio decoding" on, radio volume > 0 (Confirmed, user, 2026-11-30)
- [ ] Bottle exported
- [ ] Long-term stability
- [ ] Benchmark / FPS
- [ ] Shutdown-only access violation in omp-client (rva 0xB9729) still low priority, open

## 11. Clean-bottle reproduction (ordered)

1. CrossOver 26.x; new bottle `OMP`, Windows 11 64-bit; graphics Wine/default, High Resolution off.
2. Install the Windows core fonts package into the bottle (section 5).
3. Copy GTA SA to `C:\Program Files (x86)\Grand Theft Auto San Andreas`; downgrade to 1.0 US; verify the four checks.
4. Add `dinput8.dll` (ASI Loader v10.0.5, 32-bit), `SilentPatchSA.asi/.ini` (Build 34.1); `dinput8` = native,builtin.
5. Test single player.
6. Install the launcher `.pkg` (`/Applications`); Settings: bottle `OMP`, game path, SA-MP 0.3.7-R5; debug off.
7. Add `"LC_ALL" = "ru_RU.UTF-8"` to `[EnvironmentVariables]` if you need Cyrillic; restart CrossOver and the launcher.
8. Connect to an open.mp server; test ESC.
9. Export the bottle.

Reinstall gotchas:

- The fresh install must contain the ORIGINAL `vorbisFile.dll` (or `vorbisFile_o.dll`); Fast audio staging refuses otherwise. Do not overwrite it by hand.
- Launcher Settings: enable Fast audio decoding and Keyboard layout fix.
- SA-MP audio streams need GTA radio volume > 0.
- Chat under Russian input: F6 (keyboard fix restores the GTA keys).
- Hashes of the previous working install: section 8.

## Evidence gaps

Not verifiable from the files: the exact fonts package name, the effective graphics backend (empty setting, not run),
MSync effect, and the cause of the fewer freezes.
