# Tasks

## 1. Rust workspace

- [ ] 1.1 Delete `crates/specforge-tui/`, drop it from `Cargo.toml`, update `Cargo.lock`
- [ ] 1.2 Remove `silence_report` and its switch from `openspec-app`'s `trust_roots.rs`, and any other shared code left without a caller
- [ ] 1.3 Update comments and user-visible text in the remaining crates and `src/`
- [ ] 1.4 Update `.cargo/mutants.toml`
- [ ] 1.5 Run `bun run licences`

## 2. Packaging

- [ ] 2.1 Remove the terminal binary from `build-macos.yml` and `release.yml` (`release-pipeline`)
- [ ] 2.2 Remove it from `scripts/macos-sign.sh` and `scripts/install-local.ts`
- [ ] 2.3 Update `.claude/commands/release.md` and `npm/build-packages.mjs`

## 3. Docs and site

- [ ] 3.1 Update `README.md`, `CLAUDE.md`, `crates/CLAUDE.md`, `AGENTS.md`, `openspec/config.yaml` (`product-identity`)
- [ ] 3.2 Remove `/docs/terminal-ui` and every mention in `site/`, with its tests (`marketing-site`)

## 4. Specs

- [ ] 4.1 Write the deltas, and update each affected spec's Purpose
- [ ] 4.2 Delete the dropped scenarios from the main specs just before archiving

## 5. Verification

- [ ] 5.1 `cargo test`, clippy, fmt, coverage, mutants on the diff
- [ ] 5.2 `bun test`, `bun run lint`, `bun run build`, notices `--check`
- [ ] 5.3 Site build and e2e
- [ ] 5.4 `macos-sign.sh --ad-hoc` against a release build
- [ ] 5.5 Run the browser UI and open Settings
