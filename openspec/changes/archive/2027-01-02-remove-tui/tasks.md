# Tasks

## 1. Rust workspace

- [x] 1.1 Delete `crates/specforge-tui/`, drop it from `Cargo.toml`, update `Cargo.lock`
- [x] 1.2 Remove `silence_report` and its switch from `openspec-app`'s `trust_roots.rs`, and any other shared code left without a caller
- [x] 1.3 Update comments and user-visible text in the remaining crates and `src/`
- [x] 1.4 Update `.cargo/mutants.toml`
- [x] 1.5 Run `bun run licences`

## 2. Packaging

- [x] 2.1 Remove the terminal binary from `build-macos.yml` and `release.yml` (`release-pipeline`)
- [x] 2.2 Remove it from `scripts/macos-sign.sh` and `scripts/install-local.ts`
- [x] 2.3 Update `.claude/commands/release.md` and `npm/build-packages.mjs`

## 3. Docs and site

- [x] 3.1 Update `README.md`, `CLAUDE.md`, `crates/CLAUDE.md`, `AGENTS.md`, `openspec/config.yaml` (`product-identity`)
- [x] 3.2 Remove `/docs/terminal-ui` and every mention in `site/`, with its tests (`marketing-site`)

## 4. Specs

- [x] 4.1 Write the deltas, and update each affected spec's Purpose
- [x] 4.2 Delete the dropped scenarios from the main specs

## 5. Verification

- [x] 5.1 `cargo test`, clippy, fmt, coverage, mutants on the diff
- [x] 5.2 `bun test`, `bun run lint`, `bun run build`, notices `--check`
- [x] 5.3 Site build and e2e
- [x] 5.4 `macos-sign.sh --ad-hoc` against a release build
- [x] 5.5 Start the release build of `specforge-serve`; the start page and Settings address answer
