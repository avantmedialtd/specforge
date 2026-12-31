# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Product vs format naming

This project has two distinct names that must not collapse:

- **SpecForge** — the product (this desktop app). Used for the app name, window title, tray menu, bundle ID `com.avantmedia.specforge`, the Tauri crate `crates/specforge/`, and the published npm package `@avantmedia/specforge`. That package is **scoped**: the unscoped `specforge` on the public registry belongs to an unrelated project, so the scope is what preserves the product name as the published identity.
- **OpenSpec** — the *format* the app reads. Used for the on-disk layout (`openspec/`, `openspec/changes/`, `openspec/changes/archive/`), the `openspec-core` crate, workspace-validation errors, and file-picker prompts that ask the user for an OpenSpec workspace.

When editing user-visible copy, errors, dialogs, or path segments, pick deliberately. The `product-identity` spec at `openspec/specs/product-identity/spec.md` is the source of truth.

## Commands

Package manager is **bun**. Tauri dev/build commands are invoked through bun scripts (the Tauri config calls `bun run dev` / `bun run build`).

| Action | Command |
|---|---|
| Run the dev app on this worktree's slot (side-by-side) | `bun run wt:dev` (see *Concurrent worktrees* below) |
| Install the shipped `master` as this Mac's SpecForge | `bun run install:local` from the main checkout (see *Shipping* below); `--print` shows the plan, `--build-only` builds a signed app in any checkout and installs nothing |
| Run dev with WebView devtools auto-opened | `bun run tauri:devtools` (or set `SPECFORGE_OPEN_DEVTOOLS=1`) |
| Lint the frontend (what CI gates on) | `bun run lint` — oxlint, type-aware; rules and the reason for each in `.oxlintrc.json` |
| Lint + format-check Rust (what CI gates on) | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check`; extra lints in `[workspace.lints.clippy]` |
| Run Rust tests (workspace) | `bun install && bun run build` **once per fresh worktree**, then `cargo test` |
| Line coverage of the headless crates (what CI gates on) | `bun run coverage` — `cargo llvm-cov` over `openspec-core` + `openspec-app`, then `scripts/coverage-gate.ts` (install: `cargo install --locked cargo-llvm-cov`) |
| Update the third-party notices after changing a dependency (CI gates on them) | `bun run licences` — what it covers and what fails it is at the top of `scripts/third-party-notices.ts` |
| Mutation-test your changes (what CI gates on) | `git fetch origin master && git diff $(git merge-base origin/master HEAD) HEAD > /tmp/sf.diff && cargo mutants --in-diff /tmp/sf.diff` (install: `cargo install --locked cargo-mutants`) |
| Open the component workbench (Storybook) | `bun run storybook` — port 6006; `bun run storybook:build` is what CI builds (see `src/CLAUDE.md`) |
| Run the marketing site in dev mode | `bun run site:dev` (see *The marketing site* below) |
| Run the marketing site's e2e suite | `bun run site:test` |

**`cargo test` fails workspace-wide in a fresh worktree until `dist/` exists.** It is gitignored, and both Tauri's `generate_context!` and specforge-web's `RustEmbed` need it at compile time — the failure surfaces as an opaque proc-macro error about a missing directory, not as a missing bundle. A *stale* `dist/` is the other half of the trap: debug builds of `specforge-web` read it from disk per request, so re-run `bun run build` before trusting a UI check.

Provider requests (BitBucket, GitHub, usage quota) ignore an exported `HTTPS_PROXY` unless Settings → Integrations → *Use the environment's proxy* is on; detail in `crates/CLAUDE.md`.

`bun run dev` is Vite + HMR on 1420 and proxies `/api` (invoke + SSE) to a **running** `specforge-serve` (default port 4317, override with `SPECFORGE_WEB_PORT`). Start that server first and commands and events work in a plain browser tab with no Tauri shell; without it, `bun run dev` is markup/CSS only. Use `bun tauri dev` when the native shell itself — tray, dock badge, notifications, window lifecycle — is what you are verifying.

### Concurrent worktrees (dev slots)

`bun tauri dev` binds vite on a fixed `port: 1420` with `strictPort: true`, so a second worktree's dev server collides with the main checkout's the moment both run. `bun run wt:dev` solves this by giving each worktree a stable **slot**.

State is **shared by design**: every instance resolves the same `config_dir()` (from the `com.avantmedia.specforge` identifier), so a worktree's app opens showing the main checkout's registered workspaces. The trade-off is that concurrent instances co-write window-state and `review-progress.json`, while the activity log persists from one instance at a time (whichever holds the `activity.lock` lease; the others keep their achievements for their own session); a future change could isolate state by adding an `identifier` override in the same `--config`. Any worktree-setup flow should use `bun run wt:dev` rather than scouting a free port by hand.

### The marketing site

`site/` is the Vike + React static site published at `specforge.avantmedia.uk`. It is deliberately isolated from the root workspace; its guidance lives in `site/CLAUDE.md`. Two parts bite from the root:

- **A master push publishes.** `.github/workflows/site.yml` is live: a push to master touching `site/**` or `releases/**` — a release commit or a corrected release note included — deploys the public site within about a minute. Say so when reporting such a push; detail in `site/CLAUDE.md`.
- **The root `bunfig.toml` is load-bearing.** `bun test` matches `*.spec.ts` as well as `*.test.ts`, so without `[test] pathIgnorePatterns` the root test job collects the site's Playwright specs and dies on the first `test.describe()`. Discovery grows with every new `*.test.ts(x)`, so a count proves nothing. If the root test job dies on `test.describe()`, or discovery suddenly picks up files under `site/`, check that file first.

## Architecture

Five crates in two library layers and three frontends:

- **`openspec-core`** — pure primitives: parsing, the registry, the cache, filesystem watching, git, and the data shapes that cross the IPC boundary.
- **`openspec-app`** — the headless application service. Owns the stateful brain neither frontend should duplicate: `AppService`, the file-backed `SettingsStore`, dashboard assembly, watcher lifecycle, the shared config directory, and every event name and payload shape.
- **`specforge`** (Tauri desktop), **`specforge-tui`** (ratatui terminal), **`specforge-web`** (browser, standalone binary `specforge-serve`) — three thin frontends over the same service.

A user-visible change usually has to land in more than one frontend. Logic that ends up inside a frontend crate is invisible to the other two.

`specforge-web` is also a **distribution channel**: its `specforge-serve` binary ships on npm as `@avantmedia/specforge` (a wrapper) plus five `@avantmedia/specforge-<platform>` packages, assembled from the `npm/` tree and published by `release.yml`'s `publish-npm` job on every `v*` tag — a prerelease tag lands on the `next` dist-tag, a final one on `latest`. Changing the binary's CLI surface or the supported platform matrix means updating `npm/packaging.mjs` in the same change — `npm/README.md` is the maintainer runbook.

Per-layer detail lives next to the code it describes: `crates/CLAUDE.md` (Rust workspace) and `src/CLAUDE.md` (frontend, including the four places a new command must be registered).

## OpenSpec workflow

This repo dogfoods OpenSpec: each active change directory under `openspec/changes/` may contain `proposal.md`, `design.md`, `tasks.md`, and a `specs/<capability>/spec.md` subtree — the same four-artifact structure SpecForge browses for any registered workspace. When adding or modifying behaviour, check the relevant capability spec for the contract you're working against.

## Shipping

"Ship it" has one more step in this repo. Once the work is merged and the main checkout is on the updated `master`, run `bun run install:local` from the main checkout, before the final report. It replaces `/Applications/SpecForge.app` with a signed release build of what just shipped, or says the installed app is already current.

- Run it in the background: a release build takes minutes.
- It may quit the installed app and the main checkout's `tauri dev`. That is expected and needs no further go-ahead, but an unsent review comment is lost. Apps from other worktrees are left alone.
- Report the outcome: installed, running, and web UI answering are separate lines. If the web UI is silent, a keychain dialog may be waiting for the user.
- A failed install is reported and never undoes the merge.
- `drain-openspec` runs it once, at the end of the run, not after each change.

## Conventions

- **Start every task in a git worktree.** Before implementing a change *or* exploring an idea/spike, create and enter a dedicated worktree rather than working directly on `master`. This keeps the main checkout clean, lets parallel work and reviews proceed without collision, and makes throwaway explorations free to discard. Enter the worktree *before* running `openspec new change <name>`, so the scaffolded `openspec/changes/<id>/` files land in the right checkout instead of having to be moved across afterwards.
- Avoid `cd` in shell commands; use absolute paths or `cargo` / `bun` flags that target the right crate/package.
- **Suppressions must earn their place, and both linters check that they still do.** In Rust write `#[expect(lint, reason = "…")]`, never `#[allow]` (`clippy::allow_attributes` rejects it): an expectation that stops firing fails the build. oxlint reports an unused disable directive as an error. A `react-hooks/exhaustive-deps` directive must be the line *directly above the deps array*: put the reason in a comment above the directive, because a reason that wraps onto a second `//` line moves the directive's target onto that comment line, and it suppresses nothing.
- Rust types crossing the IPC boundary use `#[serde(rename_all = "camelCase")]`. TypeScript mirrors live in `src/types.ts` — there's no codegen, so keep both sides matched.
- For UI changes that need visual verification, start the app yourself rather than asking the user to run it. The browser loop (`specforge-serve` + `bun run dev`) is the lighter default; reach for `bun tauri dev` when the native shell is what's under test.
- **Mutation testing gates on changed lines.** `.github/workflows/mutants.yml` runs `cargo mutants --in-diff` against `origin/master` on every push, scoped to `openspec-core` + `openspec-app` (`.cargo/mutants.toml`). A survivor means a line you changed can be broken without any test noticing — add the assertion, or exclude the mutant in `.cargo/mutants.toml` with a written reason. Never reach for `--baseline=skip` to get past a failing test: with a red baseline every mutant's test run also fails, so every mutant reports as caught and the score is meaningless. Fix the test instead — and if its assertion depends on machine speed, make it deterministic rather than widening the margin (see `watcher.rs`'s `recompute_gate` for the pattern).
- **A nightly sweep gates every mutant, not just the diff.** `.github/workflows/mutants-full.yml` runs the whole scope in eight shards and fails on any survivor or timeout; it skips a night when nothing in scope changed since the last green sweep. So a survivor is never "backlog": kill it or exclude it with a reason.
- **Line coverage of those two crates is held at 100%.** The `coverage` job in `ci.yml` fails on any production line no test runs (`#[cfg(test)]` items are exempt). A line no test *can* run is wrapped in `// coverage:off — <reason>` … `// coverage:on`; the reason is mandatory, and a block whose lines are all covered fails as stale. "Laborious" is not a reason — extract the decision from the I/O function and test it. rustfmt may move a trailing `// coverage:on` onto a closing brace's line, which the gate accepts. The rule and its rationale are at the top of `scripts/coverage-gate.ts`.
- **Only those two crates are gated.** A diff touching only `crates/specforge/`, `crates/specforge-tui/` or `crates/specforge-web/` short-circuits the Mutants job — it reports green in seconds without running anything. Green there means "not run", not "covered"; cover those crates with ordinary tests.
- After every `git push` to upstream, monitor the GitHub build (`gh run watch` or `gh run list --branch <branch>` then `gh run view <id> --log-failed` on failure) and report the outcome.
