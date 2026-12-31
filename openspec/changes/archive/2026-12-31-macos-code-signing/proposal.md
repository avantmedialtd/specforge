# Sign macOS builds and install a release build locally

## Why

The maintainer runs `tauri dev` as their daily app: an unoptimised build that restarts whenever Rust code changes in the main checkout. The copy in `/Applications` is 0.0.2. Shipping work should leave the maintainer running that work as a release build.

That needs code signing. An ad-hoc signature changes with every build, so macOS treats each one as a new program and asks again for keychain access. Public macOS downloads are unsigned too, so Gatekeeper blocks their first launch.

## What Changes

- Add `bun run install:local`: build a release app from the main checkout, sign it with the team's Apple Development certificate, replace `/Applications/SpecForge.app`, and relaunch it.
- Make that command a step of this project's "ship it" flow, after the merge.
- Sign macOS releases with Developer ID and the hardened runtime, and notarize them: the app, the disk image, and the `specforge-tui` and `specforge-serve` binaries, including those published to npm. Windows and Linux stay unsigned.
- Turn public signing on with one committed constant, `FIRST_SIGNED_RELEASE`. While it is `null`, releases build as they do today. From the version it names, a release that cannot be signed fails.
- Add a manually started rehearsal workflow that signs and notarizes without publishing.
- Make the website, release notes and npm README state the signing status of the release they describe. Correct the Gatekeeper advice for macOS 15 and later.
- Find the Tailscale CLI when the app is started from the Dock or at login, where `PATH` lacks `/usr/local/bin`.

## Capabilities

### New Capabilities

- `local-release-install`: the developer command that builds, signs, installs and relaunches a release build on the maintainer's Mac.

### Modified Capabilities

- `release-pipeline`: macOS artifacts are signed and notarized from a named release onwards.
- `release-command`: the notes footer states the signing status of the release.
- `npm-distribution`: provenance is described separately from code signing.
- `marketing-site`: signing copy follows the advertised release.
- `web-ui`: Tailscale name discovery works without a shell's `PATH`.

## Impact

- `scripts/install-local.ts`, `scripts/macos-sign.sh`, `package.json`, `CLAUDE.md`, `AGENTS.md`
- `.github/workflows/release.yml`, new `sign-macos.yml` and `signing-rehearsal.yml`
- `site/`, `README.md`, `crates/specforge-tui/README.md`, `npm/build-packages.mjs`, `.claude/commands/release.md`, `releases/README.md`
- `crates/specforge-web/src/tailscale.rs`
- Needs from the maintainer before public signing can be switched on: a Developer ID Application certificate, an App Store Connect team API key, and a `release-signing` GitHub environment holding both.
