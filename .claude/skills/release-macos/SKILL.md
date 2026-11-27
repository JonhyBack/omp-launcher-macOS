---
name: release-macos
description: Cut a macOS release - bump the version in all three files, verify the pkg builds, tag v<upstream>-arm[-beta].N to trigger the release workflow.
argument-hint: "<version, e.g. 1.7.0-arm-beta.5 or 1.7.0-arm.1>"
disable-model-invocation: true
---

# macOS release

Target version: `$ARGUMENTS` (if empty, propose the next one from the current version and ask).

Format: `<upstream>-arm.N` (stable) or `<upstream>-arm-beta.N` (beta), e.g. `1.7.0-arm-beta.5`.
`<upstream>` is the upstream launcher version this fork is based on. The tag is `v` + version;
pushing a `v*-arm*` tag runs `.github/workflows/release-macos.yml`, which builds with `yarn pkg`
and publishes a GitHub **pre-release** with `.github/macos-release-notes.md`. The workflow's first step
fails the run if the tag (minus `v`) differs from the version in any of the three files, so step 2 must be
committed and pushed together with the tag.

## Steps

1. Preconditions — stop and report if any fails:
   - on `master` (or the user names another branch), tree clean, up to date with `origin`;
   - tag `v<version>` does not exist locally or on origin (`git ls-remote --tags origin`).
2. Bump the version in **all three** (they must match; the pkg name and release title read `package.json`):
   - `package.json` → `"version"`
   - `src-tauri/tauri.conf.json` → `"version"`
   - `src-tauri/Cargo.toml` → `[package] version` (then `cargo check` to refresh `Cargo.lock`)
3. Verify: `node_modules/.bin/tsc --noEmit -p .`, `cargo check --manifest-path src-tauri/Cargo.toml`,
   then `yarn pkg` and confirm `dist/omp-launcher_<version>_aarch64.pkg` exists. (`yarn` missing →
   `npx -y yarn@1.22.22`.)
4. Show the user the diff and the release-notes template; ask for confirmation.
5. On confirmation only: commit `Release <version>`, `git tag v<version>`, then
   `git push origin <branch> v<version>`.
6. `gh run watch` the triggered `macOS release` run and report the release URL, or the failing step.

Never move or delete an existing tag. Never push without the confirmation in step 4.
