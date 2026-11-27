# open.mp Launcher — macOS (Apple Silicon)

[![Download .pkg](https://img.shields.io/github/v/release/Mac-Andreas/omp-launcher-macOS?include_prereleases&label=Download%20.pkg&style=for-the-badge&logo=apple&color=000)](https://github.com/Mac-Andreas/omp-launcher-macOS/releases)
[![Star the repo](https://img.shields.io/github/stars/Mac-Andreas/omp-launcher-macOS?style=for-the-badge&logo=github&color=ffb400)](https://github.com/Mac-Andreas/omp-launcher-macOS/stargazers)

A native **macOS (Apple Silicon)** build of the
[open.mp launcher](https://github.com/openmultiplayer/launcher). Upstream is
Windows-only; this fork adds the bits needed to build, sign, and run it on a
Mac.

---

## What you need

| Thing | Why |
|---|---|
| **Mac with Apple Silicon** (M1 and above with latest MacOS) | Intel Macs are not supported. |
| **[CrossOver](https://www.codeweavers.com/crossover)** | Runs the Windows version of GTA: San Andreas on macOS. |
| **Rosetta 2** | CrossOver needs it to run the game; without it the game never starts. Install with `softwareupdate --install-rosetta --agree-to-license`. |
| **GTA: San Andreas v1.0** in a CrossOver bottle | SA-MP / open.mp only work with the **1.0** executable — Steam / Rockstar Launcher copies must be downgraded. |

Community guide: [GTA_SA_CROSSOVER_SETUP.md](GTA_SA_CROSSOVER_SETUP.md) covers running classic GTA SA in CrossOver with SilentPatch + Ultimate ASI Loader (single-player only; SA-MP/open.mp not verified).

The launcher cannot install the game or Windows for you — set the two above up
once, then the launcher handles everything else automatically.

---

## Screenshots

### Server browser

![Server browser](screenshots/02-server-browser-internet.png)

| Favorites | Partners |
|---|---|
| ![Favorites](screenshots/01-server-browser-favorites.png) | ![Partners](screenshots/03-server-browser-partners.png) |

| Joining a server | Light theme |
|---|---|
| ![Join server](screenshots/04-join-server.png) | ![Light theme](screenshots/12-light-theme.png) |

### Settings

| Overview | Preferences |
|---|---|
| ![Overview](screenshots/05-settings-overview.png) | ![Preferences](screenshots/06-settings-preferences.png) |

| Advanced | Privacy |
|---|---|
| ![Advanced](screenshots/07-settings-advanced.png) | ![Privacy](screenshots/08-settings-privacy.png) |

| Beta | Credits |
|---|---|
| ![Beta](screenshots/09-settings-beta.png) | ![Credits](screenshots/10-settings-credits.png) |

---

## Install

1. Download `omp-launcher_*_aarch64.pkg` from
   [Releases](https://github.com/Mac-Andreas/omp-launcher-macOS/releases) — the
   current build is a **beta (pre-release)**.
2. Double-click the .pkg. Accept the license, click through, enter your
   password when prompted.
3. Open **omp-launcher** from Applications.

The installer's postinstall step clears `com.apple.quarantine` and re-applies
the ad-hoc signature on the installed app, so the bundle launches without the
macOS "damaged" warning — no Terminal steps required after install.

### If macOS blocks the .pkg on first run

This is a free, unofficial build with no paid Apple Developer account, so the
`.pkg` itself isn't notarised. On a fresh Mac, Gatekeeper may refuse to open
it on double-click and show a *"could not be verified... was blocked to
protect your Mac"* dialog. This is expected, not a sign of anything being
wrong with the file.

To allow it through (one-time, per download):

1. Open **System Settings → Privacy & Security**.
2. Scroll down to the **Security** section.
3. Next to the `omp-launcher_*_aarch64.pkg` line, click **Open Anyway**.
4. Confirm with your password / Touch ID.
5. Re-run the `.pkg` — it will now launch normally.

![macOS Privacy & Security — Open Anyway for the .pkg](screenshots/11-gatekeeper-open-anyway.png)

After install, the launcher itself opens without further Gatekeeper prompts;
the postinstall step takes care of that.

---

## Updates

The launcher checks **this repo's GitHub releases** for updates, not the
upstream Windows channel. Versions are tagged `<upstream>-arm.N` (betas
`<upstream>-arm-beta.N`, e.g. `1.7.0-arm-beta.1`) — a Windows release like
`1.7.1` will **not** prompt this build to update. Only when a new `-arm` tag
ships here does the "Update available" badge appear.

| Tag pattern | Source | Triggers update prompt? |
|---|---|---|
| `1.7.0-arm.N` / `1.7.0-arm-beta.N` | This fork | Yes |
| `1.7.1` | Upstream Windows | No |

---

## Building from source

Requirements: Apple Silicon Mac, Xcode command-line tools (`xcode-select --install`), Rust >= 1.90
(CI pins `nightly-2026-08-08`; install the `aarch64-apple-darwin` target), Node.js 22 (what CI uses), and
Yarn 1 (`corepack enable`).

```bash
git clone https://github.com/Mac-Andreas/omp-launcher-macOS
cd omp-launcher-macOS
corepack enable
yarn
yarn pkg
```

`yarn pkg` (what CI runs) builds for `aarch64-apple-darwin`, ad-hoc signs the app, and writes
`dist/omp-launcher_<version>_aarch64.pkg`.

---

## Development

**What you need.** To only work on the UI (server browser, settings), the requirements above are enough.
To actually launch a game from a dev build you also need CrossOver (in `/Applications` or
`~/Applications`), a bottle with GTA: San Andreas 1.0, and Rosetta 2 — see [What you need](#what-you-need).

1. Install dependencies: `corepack enable && yarn`. (`npx -y yarn@1.22.22` also installs, but
   `yarn tauri dev` runs `yarn dev` internally, so a real `yarn` must be on `PATH`.)
2. Run `yarn tauri dev` (same as `yarn start`). It starts the Vite dev server on
   `http://localhost:8050` (localhost only, fixed port) with hot reload for `src/`, and rebuilds and
   restarts the Rust backend when `src-tauri/` changes. The first Rust build is slow.
3. Logs: `~/Library/Application Support/mp.open.launcher/omp-launcher.log`.
4. Devtools: in `yarn tauri dev` the context menu is not suppressed, so right-click -> Inspect Element works.
   `yarn dev` passes `--ompdebug`, which enables verbose frontend `Log.debug` output and performance
   logging; release/debug *builds* never set it, and they block the context menu.

Before a PR:

```bash
node_modules/.bin/tsc --noEmit -p .
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml    # 14 tests
```

Debug build without a bundle: `yarn tauri build --debug --no-bundle` ->
`src-tauri/target/debug/omp-launcher`. Windows-only code (`#[cfg(windows)]`) cannot be compiled on a Mac;
only CI (`.github/workflows/build.yml`) checks it.

**Content Security Policy.** Dev mode uses `app.security.devCsp` from `src-tauri/tauri.conf.json`;
builds use `csp`. A CSP problem can therefore show up only in a build — test with the debug build or
`yarn pkg`. A new external host for fetch/XHR must be added to `connect-src` in both `csp` and
`devCsp`; https images already work.

**Troubleshooting**

- `Port 8050 is already in use`: the dev port is fixed (`strictPort`); stop the other process.
- Starting the app does nothing while another launcher is running: a second instance only focuses the
  existing window (single-instance plugin, macOS). Quit the installed launcher first.
- Game does not start from a dev build: check the log above; CrossOver, the bottle and Rosetta are
  required.

---

## Credit

All launcher functionality is the work of the
[open.mp team](https://github.com/openmultiplayer/launcher). This fork only
adds the macOS build path. Support upstream:
<https://opencollective.com/openmultiplayer>

---

## Internationalization

Translations are stored in `src/locales/translations`. To update an existing
language, edit the matching file in that directory.

To add a new language:

1. Copy `src/locales/translations/en.ts` to a new file named after the language
   code, for example `src/locales/translations/fr.ts`.
2. Translate the string values while keeping the translation keys unchanged.
3. Register the new language in `src/locales/index.ts` by adding it to
   `loadTranslation`, `LanguageType`, and `LANGUAGE_METADATA`.
4. Check that the language appears in the launcher settings.

---

## Legal & disclaimer

- **You must own a legitimate copy of GTA: San Andreas.** This project does
  not distribute, link to, or assist in obtaining the game, its assets, or
  any Rockstar / Take-Two property. Use a copy you have lawfully purchased
  (Steam, Rockstar Games Launcher, retail disc, etc.).
- **No piracy.** This project does not endorse, condone, or support
  pirated copies of GTA: San Andreas, SA-MP, open.mp, CrossOver, Windows,
  or any other software. Requests for pirated material will not be
  entertained in issues, discussions, or any other channel.
- **Not affiliated.** This is an unofficial, community-built fork. It is
  not affiliated with, endorsed by, or sponsored by Rockstar Games,
  Take-Two Interactive, CodeWeavers (CrossOver), the SA-MP team, the
  open.mp team, or Apple. All trademarks and product names are the
  property of their respective owners.
- **Third-party tools used at your own risk.** Any external tools or
  procedures referenced in community guides (bottle setup, downgraders,
  patchers, etc.) are not part of this project. Use them at your own
  discretion and on copies you own.
- **No warranty.** The launcher is provided "as is", without warranty of
  any kind, express or implied. You are responsible for backups and for
  any consequences of running the software on your machine.
- **License.** Source code is distributed under the
  [Mozilla Public License 2.0](https://www.mozilla.org/en-US/MPL/2.0/),
  inherited from upstream. The "open.mp" name and logo remain subject to
  upstream's trademark policy.
