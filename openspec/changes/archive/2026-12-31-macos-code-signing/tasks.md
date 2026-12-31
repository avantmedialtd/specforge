# Tasks

## 1. Local release install

- [x] 1.1 Write the pure core of `scripts/install-local.ts` with `scripts/install-local.test.ts`: options, preflight verdicts, identity choice, expiry warning, skip decision, process matching, build config and environment, launch environment
- [x] 1.2 Write the I/O shell: preflight, build, verify, stop, swap with rollback, relaunch, report
- [x] 1.3 Add `install:local` to `package.json`; document it and the "ship it" step in `CLAUDE.md` and `AGENTS.md`

## 2. Tailscale discovery

- [x] 2.1 Fall back to the known macOS install locations in `tailscale.rs`, with tests

## 3. Public signing

- [x] 3.1 Add `FIRST_SIGNED_RELEASE` (`null`) and the comparison to `site/src/site-config.ts`, with tests
- [x] 3.2 Write `scripts/macos-sign.sh` and `.github/workflows/sign-macos.yml`
- [x] 3.3 Wire signing into `release.yml`: decide, check secrets, hand over, publish
- [x] 3.4 Add `.github/workflows/signing-rehearsal.yml`
- [x] 3.5 Write the maintainer's setup and switch-on steps in `docs/macos-signing.md`

## 4. Copy

- [x] 4.1 Make site signing copy follow the advertised release, and update its tests
- [x] 4.2 Update `README.md`, `crates/specforge-tui/README.md`, `npm/build-packages.mjs`, `.claude/commands/release.md` and `releases/README.md`

## 5. Verification

- [x] 5.1 Lint, root tests, site checks and tests, Rust tests, clippy and fmt
- [x] 5.2 `bun run install:local --build-only` produces a verified signed app; two builds share a designated requirement
- [x] 5.3 The swap and rollback work against a scratch applications directory
- [x] 5.4 The unsigned release path is unchanged while `FIRST_SIGNED_RELEASE` is `null`
