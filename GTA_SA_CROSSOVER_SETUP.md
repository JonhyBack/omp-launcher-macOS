# Running classic GTA San Andreas on Apple Silicon with CrossOver

A tested method for launching classic GTA: San Andreas (32-bit, DirectX 9) in a CrossOver bottle on Apple Silicon
using **SilentPatch** and **Ultimate ASI Loader**, without dgVoodoo2 or DXVK.

## Status

| Item | Status |
|---|---|
| Game launches in CrossOver with SilentPatch + Ultimate ASI Loader (steps below) | **Confirmed** |
| "Cannot find 800x600x32 video mode" error resolved by this setup | **Confirmed** |
| Good FPS (subjective; no measurements taken) | **Confirmed** (not measured) |
| Why SilentPatch fixes the video mode error | Not verified (assumption, see "How it works") |
| SA-MP / open.mp compatibility | **Not verified** |
| MSync / ESync | Not verified, optional, not required |
| Other Mac models, CrossOver versions, game editions | Not verified |

## Tested environment

- MacBook Air M5 (Apple Silicon), macOS
- [CrossOver](https://www.codeweavers.com/crossover) with a Windows 11 bottle
- Classic GTA SA (32-bit, DirectX 9)

## Requirements

- SilentPatch supports GTA SA 1.0 (all versions); newsteam r2 and the Rockstar Games Launcher build only partially
  (from its bundled ReadMe). Check your `gta_sa.exe` version if something fails.
- The **32-bit** ASI loader (the game is a 32-bit exe).

## Downloads (versions current when written)

| Component | Release page | Asset to take |
|---|---|---|
| SilentPatch (SA) | https://github.com/CookiePLMonster/SilentPatch/releases | `SilentPatchSA.zip` (release `1.1-BUILD34.1-SA`); contains `SilentPatchSA.asi`, `SilentPatchSA.ini`, `ReadMe.txt` |
| Ultimate ASI Loader | https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases | `Ultimate-ASI-Loader.zip` (v10.0.5); contains only `dinput8.dll` |

Direct links:
- https://github.com/CookiePLMonster/SilentPatch/releases/download/1.1-BUILD34.1-SA/SilentPatchSA.zip
- https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases/download/v10.0.5/Ultimate-ASI-Loader.zip

Asset naming: the release notes do not label which zip is Win32. I inspected them: `Ultimate-ASI-Loader.zip`
holds a `dinput8.dll` that is a 32-bit (PE32, Intel 80386) DLL; `Ultimate-ASI-Loader_x64.zip` is the 64-bit one. The
`-NoPDB` variants are the same without debug symbols (not inspected). Do **not** use the `_x64` zips.
Later releases may rename assets; verify on the release page.

## Procedure

1. In CrossOver, create a **Windows 11** bottle.
2. Install or copy GTA SA into the bottle (e.g. under `C:\Program Files\...\Grand Theft Auto San Andreas`).
3. Remove any previously installed dgVoodoo2 and third-party DXVK files from the game folder (`d3d8.dll`,
   `d3d9.dll`, `ddraw.dll`, `dgVoodoo.conf`, `dgVoodooCpl.exe`, DXVK `dxgi.dll`, etc., if present).
4. Download `SilentPatchSA.zip`.
5. Download `Ultimate-ASI-Loader.zip` (the 32-bit build).
6. Extract `dinput8.dll`, `SilentPatchSA.asi` and `SilentPatchSA.ini` next to `gta_sa.exe`.
7. Open **Wine Configuration** for the bottle, then the **Libraries** tab.
8. Add a `dinput8` override and set it to **Native, then Builtin** (Edit, then choose that option).
9. Set the bottle's graphics backend to **Wine** (not DXVK).
10. Disable **High Resolution Mode** for the bottle.
11. Restart the bottle and launch `gta_sa.exe`.

CrossOver's exact menu labels vary by version; I did not verify them against current CrossOver docs.

Expected layout:

```
Grand Theft Auto San Andreas/
├── gta_sa.exe
├── dinput8.dll
├── SilentPatchSA.asi
├── SilentPatchSA.ini
└── ... original game files
```

## How it works

- Confirmed from the loader README: Ultimate ASI Loader is installed as `dinput8.dll` in the game directory and
  loads `*.asi` files from the game root or from `scripts`, `plugins` or `update` subfolders (plus direct subfolders
  of those by default).
- Wine loads the native `dinput8.dll` (the ASI Loader proxy) instead of its builtin one because of the
  "Native, then Builtin" override.
- SilentPatch's ReadMe says SA does not load ASI files by itself and requires an ASI loader. It also states that,
  without a settings file, the game defaults to the desktop resolution instead of 800x600x32 (and lists
  16:9 resolutions being selectable and video-settings fixes).
- **Assumption (not verified):** SilentPatch's video-mode handling is what avoids the
  "Cannot find 800x600x32 video mode" error under Wine on Apple Silicon. I did not test which part is responsible.

## Troubleshooting

- **Video mode error persists / no SilentPatch effect:** the ASI did not load. Check the `dinput8` override is
  present and set to Native, then Builtin, and that `dinput8.dll` and `SilentPatchSA.asi` are in the same folder as `gta_sa.exe`.
- **Crash on start or ASI ignored, wrong loader:** you used the `_x64` loader. Use the 32-bit `Ultimate-ASI-Loader.zip`.
- **Leftover `d3d9.dll` (or `d3d8.dll`/`ddraw.dll`/`dxgi.dll`) from dgVoodoo2/DXVK:** delete it; it overrides the
  graphics stack and reproduces the crash below.
- **Unsupported exe version:** SilentPatch targets 1.0 (full) and newsteam r2/Rockstar Launcher (partial). Other
  or modified executables may fail; try a 1.0 exe.
- **DXVK backend selected:** switch back to Wine as in step 9.

## Unsuccessful approaches

| Approach | Result |
|---|---|
| UTM with dgVoodoo2 | Game launched, about 3 FPS |
| CrossOver + dgVoodoo2, Wine backend | Reproducible page fault in `d3d9.dll` at offset `0x74668` |
| CrossOver + dgVoodoo2, DXVK backend | Same page fault |
| Standalone DXVK | "Cannot find 800x600x32 video mode" persisted |

Reference projects: https://github.com/dege-diosg/dgVoodoo2, https://github.com/doitsujin/dxvk

## Rollback

1. Delete `dinput8.dll`, `SilentPatchSA.asi`, `SilentPatchSA.ini` (and `ReadMe.txt` if extracted) from the game folder.
2. In Wine Configuration, Libraries, remove the `dinput8` override.

## Back up the working bottle

Use CrossOver's bottle export/archive function (menu wording varies by version; not verified here), or copy the
bottle folder while CrossOver is closed:

```
~/Library/Application Support/CrossOver/Bottles/<bottle name>
```

## SA-MP / open.mp

Not verified. This guide covers only the single-player game. SilentPatch's release notes mention an SA-MP startup
crash fix, but I have not tested SA-MP or open.mp in this setup.

## Optional, unverified

MSync/ESync was not part of the tested setup. It is not required; the setup above worked without relying on it.
