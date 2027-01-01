<div align="center">

<img src="crates/specforge/icons/app-icon.png" alt="SpecForge" width="120" height="120" />

# SpecForge

**Follow spec-driven work across all your repositories, from proposal to pull request.**

[![CI](https://github.com/avantmedialtd/specforge/actions/workflows/ci.yml/badge.svg)](https://github.com/avantmedialtd/specforge/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/avantmedialtd/specforge?sort=semver)](https://github.com/avantmedialtd/specforge/releases/latest)
[![npm](https://img.shields.io/npm/v/@avantmedia/specforge?label=npm&color=CB3837)](https://www.npmjs.com/package/@avantmedia/specforge)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app)

</div>

---

SpecForge is a companion for **spec-driven development**. It follows every change in flight across your repositories and their worktrees: the proposal, design, specs and tasks, the commits and diffs behind them, and, once you opt in, the GitHub or BitBucket pull request each change became, with your review progress kept per hunk. It runs as a desktop app with the active-change count in your menu bar (macOS), system tray (Windows) or status area (Linux), as a terminal UI, or as a local web server any browser can open. The spec format it reads today is [OpenSpec](https://github.com/Fission-AI/OpenSpec); this repository is itself an OpenSpec workspace ([`openspec/`](openspec/)) if you want a live example.

> SpecForge is in early, active development (`v0.x`) — expect rough edges. Grab the newest build from the [latest release](https://github.com/avantmedialtd/specforge/releases/latest).

<div align="center">

![SpecForge browsing a change's tasks, with the workspace tree on the left and the commit-graph rail on the right](docs/screenshot.png)

</div>

## Why

Peeking at your spec-driven-development state across multiple workspaces today means opening your editor and navigating away from the version-control view to a separate panel. That context switch is heavy enough that the state goes unchecked between deliberate visits — which defeats the whole point of *ambient* awareness.

SpecForge keeps that state in one place, from the count in your menu bar to the pull request a change became, so you can check any registered workspace without bouncing through an IDE. Its boundary is deliberate: it **never changes local work or git state** — it does not edit specs or toggle task checkboxes — and it **never merges a pull request**. The **desktop app and the browser skin** can post a pull-request review, and only after explicit confirmation; the **terminal never posts reviews**. GitHub and BitBucket access stays off until you configure it.

## Features

- **Three-pane browser.** A resizable workspace tree (left) → artifact or file preview (center) → git commit-graph rail (right).
- **Repository files.** Select a repository to browse tracked and unignored files across its worktrees. Preview Markdown, UTF-8 source and text, SVG and common raster images up to 5 MiB. Unsupported files stay visible in the tree.
- **Full workspace tree.** Git repositories group their worktrees automatically; a change open in multiple branches expands to one instance per worktree, each with its branch name, a task-progress meter, a relative "modified" time, and `[diverged]` / `[stale]` labels when a branch's copy drifts from the default branch.
- **Rich markdown.** Proposals, designs, specs, and `tasks.md` render with GitHub-Flavored Markdown and syntax-highlighted code blocks. Click a section or task to jump straight to it. Task checkboxes render but are inert.
- **Live commit graph.** A faithful `git log --all` DAG with lanes, branch/merge topology, ref decorations, and commits grouped into day bands (*Today*, *Yesterday*, weekday names, then absolute dates). Click a commit to see its changed files and diffs.
- **Dashboard.** The home screen rolls every registered workspace into one overview: summary metrics, today's ships, and a commit garden of each repository's commits for the day.
- **Pull requests (opt-in).** The workspace tree lists your open GitHub and BitBucket pull requests under their repository and branch, beside the changes they carry. Open one to read its description, conversation, checks and a syntax-highlighted diff inside SpecForge. Mark files and hunks as viewed, and after a new push SpecForge shows what changed since. In the desktop app and the browser skin you can also draft and submit a review — comments, replies, an approval or a request for changes — but only after you explicitly confirm the exact draft. The terminal never posts a review, and SpecForge never merges a pull request. Tracking is off by default; each provider needs a token, and provider reads are separate from confirmed review writes.
- **Image diffs.** A changed PNG, JPEG, GIF, WebP, ICO, BMP or AVIF file renders as a side-by-side or stacked comparison, with its dimensions and size, instead of "Binary file not shown".
- **Always live.** Badges, tree, detail pane, and commit graph update automatically as files change on disk — there's no refresh button.
- **One badge for every project.** The tray/menu-bar badge counts non-archived *logical* changes across all tracked workspaces. A change being worked on in several git worktrees counts once, not N times. Hidden at zero.
- **Desktop notifications.** Fire only when a change first appears or is archived — never on ordinary file edits. Toggleable.
- **macOS Dock badge** mirroring the tray count, visible in the Dock and ⌘-Tab switcher.
- **Per-workspace personalization.** Inline display-name rename and a curated tint-color swatch per workspace, persisted across restarts — along with your expand/collapse state and window geometry.
- **Native feel.** Automatic light/dark theme following the OS, an indigo accent system, vendored Inter + JetBrains Mono fonts (no network), and a hidden-inset macOS title bar.
- **Claude usage quota (opt-in).** A small gauge — in the desktop sidebar footer and the terminal UI's title bar — showing your Claude 5-hour and weekly utilization, colored green → orange (≥70%) → red (≥90%), with a reset countdown when a window is spent. Each bar carries a time axis — the 5-hour window split into 5 hour segments, the weekly into 7 day segments, with a live "now" marker at the elapsed point — so you read *pace* at a glance: budget spent (the fill) against time elapsed (the marker), not a per-hour history. **Off by default** — flip it on from **Settings** in either the desktop app or the terminal UI; when enabled it reads your local Claude Code login (read-only, never modified) to query Anthropic's usage endpoint and talks to nothing else. Like SpecForge's other network features (the ChatGPT gauge, and GitHub and BitBucket pull-request tracking), it is off by default, and with its toggle off nothing is read or sent.
- **ChatGPT usage quota (opt-in).** The same gauge, for your ChatGPT plan — rendered beside the Claude one, in the desktop sidebar footer and a second title-bar group in the terminal UI, with the identical green → orange → red grammar and reset countdown. The time axis is data-driven: segment count and length come from the window length ChatGPT's usage endpoint reports for each window (hours for windows up to 24h, days beyond), falling back to 5 hours / 7 days only when the response omits it. **Off by default**, independent of the Claude toggle; when enabled it reads your local [Codex CLI](https://github.com/openai/codex) login (read-only, never modified) to query ChatGPT's usage endpoint and talks to nothing else.

## Download & install

Three frontends over one core, so there are three ways in. The **browser UI** is on npm — nothing to download, and no Gatekeeper or SmartScreen prompt to clear:

```bash
cd ~/some-openspec-workspace
npx @avantmedia/specforge      # serves the UI on http://127.0.0.1:4317
```

The **desktop app** and the **terminal UI** are prebuilt bundles from the [**latest release**](https://github.com/avantmedialtd/specforge/releases/latest):

| Platform | Download |
|---|---|
| **macOS** (11.0+, Apple Silicon & Intel) | Universal `.dmg` |
| **Windows** (x64) | NSIS installer `.exe`, or a single-file portable `.exe` |
| **Linux** (x64) | `.deb` or `.AppImage` |

Windows and Linux downloads are **unsigned**, and so are the macOS ones unless their release notes say they are signed and notarized. For an unsigned download:

- **macOS** — Gatekeeper blocks the first launch. On macOS 15 and later, try to open the app once, then choose **Open Anyway** in **System Settings → Privacy & Security**. Before macOS 15, right-click the app → **Open**, then confirm.
- **Windows** — SmartScreen may warn; choose **More info → Run anyway**. The **portable** `.exe` relies on the system **WebView2 runtime** (preinstalled on current Windows; install it manually on older machines). The installer handles this for you.
- **Linux** — install the `.deb` with your package manager, or `chmod +x` the `.AppImage` and run it.

Prefer the keyboard? The same release ships the **terminal UI** as a standalone download — `specforge-tui_<version>_macos-universal.tar.gz`, `_linux-x64.tar.gz`, or `_windows-x64.zip`. Extract and run `./specforge-tui`. On macOS, clear the quarantine flag first if the release is unsigned: `xattr -dr com.apple.quarantine specforge-tui`. Press `5` for a **Settings** screen that toggles the two quota gauges (Claude, ChatGPT) and pull-request tracking for both providers (BitBucket, GitHub) — and adds, removes, renames, and recolours workspaces — straight from the terminal. It does not store provider credentials or submit reviews. See [the TUI README](crates/specforge-tui/README.md).

### The browser UI, from npm

The `npx` line above fetches [`@avantmedia/specforge`](https://www.npmjs.com/package/@avantmedia/specforge) — a thin wrapper around `specforge-serve`, the standalone web server with the UI embedded in a single binary, and the same server the desktop app runs internally. Exactly one platform binary is downloaded per install (macOS arm64/x64, Linux x64/arm64, Windows x64), selected by npm's own `os`/`cpu` fields. There is no `postinstall` and nothing is fetched from outside the registry, so the channel survives `--ignore-scripts`, offline caches, and private mirrors. And because files extracted by a package manager aren't flagged the way browser downloads are, **there's no quarantine step on macOS**.

It's as useful on your own machine as on a headless box reached over SSH. `npx` re-resolves the package on every invocation, though, so for a server you intend to leave running, install it instead:

```bash
npm install -g @avantmedia/specforge
specforge-serve
```

Pass `--bind 0.0.0.0` (or another interface address) to publish it on the network instead — **unauthenticated**, so only do this on a network you trust. A server published this way offers no review actions. Run `specforge-serve --help` for the full flag/env-var reference.

On the default loopback bind, which is also what Tailscale Serve connects to, the browser can draft and submit pull-request reviews. The server has no login of its own: any program on the machine running it, and any Tailscale login you admit, can review as the configured account. Provider credentials are never entered in the browser.

If you'd rather not involve npm, the same release ships `specforge-serve` as a standalone archive — `specforge-serve_<version>_macos-universal.tar.gz`, `_linux-x64.tar.gz`, `_linux-arm64.tar.gz`, or `_windows-x64.zip` (on macOS, an unsigned release needs the quarantine flag cleared on that route: `xattr -dr com.apple.quarantine specforge-serve`). The Linux builds are statically linked against musl, so one binary covers Alpine and containers as well as current and older glibc distributions.

## Getting started

1. Launch SpecForge. Its active-change count appears in your menu bar / system tray.
2. Click that icon to open the main window.
3. Open **Settings** (the gear in the sidebar footer) and choose **+ Add workspace**.
4. Pick any folder that contains an `openspec/` directory, or any git repository. A repository without OpenSpec is useful in a multi-repo project whose specs live in a sibling repository: it gets a tree row marked *no OpenSpec*, its file browser, its commit history, and links from its pull requests to your local worktrees. Picking a subfolder of a repository without OpenSpec registers the repository's root. A folder that is neither is rejected as *"neither an OpenSpec workspace nor a git repository."*

That's it — the badge starts counting, and the tree fills in. If the workspace is a git repository, SpecForge also discovers its sibling worktrees automatically. Closing the window only hides it; the app keeps running so the count stays current. Quit from the **Quit SpecForge** menu item or ⌘-Q.

## Architecture

A two-layer split keeps all the logic testable without a GUI:

```
┌─────────────────────────────────────────────────────────┐
│  React + TypeScript frontend (src/)                      │  pure consumer:
│  three-pane UI · markdown · commit graph · settings      │  invoke() + listen()
└───────────────────────────┬─────────────────────────────┘
                            │  Tauri commands / events (camelCase IPC)
┌───────────────────────────┴─────────────────────────────┐
│  specforge — Tauri 2 shell (crates/specforge/)           │  tray · dock badge ·
│  commands · events · tray · notifications · settings     │  notifications · window
└───────────────────────────┬─────────────────────────────┘
                            │
┌───────────────────────────┴─────────────────────────────┐
│  openspec-core — headless Rust core (crates/openspec-…)  │  no Tauri dependency,
│  registry · parser · cache · watcher · git · graph · …   │  fully unit-testable
└──────────────────────────────────────────────────────────┘
```

- **`openspec-core`** owns all state and filesystem logic — the workspace registry (with git-worktree auto-discovery), the OpenSpec parser, an in-memory cache, a debounced filesystem watcher, git/commit-graph reading, and the aggregation that turns raw changes into the repo-grouped, logical-change view the UI renders. It has no Tauri dependency and is exercised entirely from `cargo test`.
- **`specforge`** is the thin Tauri shell: the system tray and badge, desktop notifications, settings, autostart, the window lifecycle, and the `#[tauri::command]` handlers and events that bridge the core to the frontend.
- The **React frontend** holds no domain state of its own — every byte of data arrives over Tauri commands and events.

Types crossing the IPC boundary use `#[serde(rename_all = "camelCase")]` on the Rust side and are mirrored by hand in `src/types.ts` — there's no codegen, so the two sides are kept in sync deliberately.

## Project layout

```
.
├── crates/
│   ├── openspec-core/        # headless core: registry, parser, cache, watcher,
│   │   ├── src/              #   git, graph, repo_view, presentation, types
│   │   └── tests/            # integration suites + a shared fixture workspace
│   └── specforge/            # Tauri 2 shell
│       ├── src/             #   lib, commands, events, tray, notifications, settings
│       ├── icons/           #   app icon (app-icon.png) + tray glyph SVGs
│       ├── capabilities/    #   Tauri capability grants
│       └── tauri.conf.json
├── src/                      # React + TypeScript frontend
│   ├── components/           #   SplitPane, WorkspaceTree, DetailPane, GraphRail, …
│   ├── hooks/                #   useWorkspaces, useCommitGraph
│   ├── api.ts                #   wrapped Tauri commands + events
│   └── types.ts              #   hand-maintained mirrors of the Rust IPC types
├── openspec/                 # this project's own OpenSpec workspace (dogfooded)
├── scripts/                  # bump-version.ts
└── .github/workflows/        # ci.yml + release.yml
```

## Building from source

### Prerequisites

- **[Bun](https://bun.sh)** — the package manager and task runner (CI uses the latest release; no version is pinned).
- **Rust** (stable toolchain) with `rustfmt` and `clippy`.
- **Tauri 2** tooling is pulled in via `bun install` (`@tauri-apps/cli`); no global install needed.
- **Linux only** — the usual Tauri system libraries:

  ```bash
  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
                   libayatana-appindicator3-dev librsvg2-dev
  ```

Then install JavaScript dependencies:

```bash
bun install
```

### Run it

```bash
bun tauri dev
```

The frontend-only `bun run dev` (plain Vite) also works for CSS/markup tweaks, but Tauri commands won't function without the Rust shell — use `bun tauri dev` for anything real.

## Development

| Action | Command |
|---|---|
| Run the desktop app in dev mode | `bun tauri dev` |
| Run dev with WebView devtools auto-opened | `bun run tauri:devtools` (or set `SPECFORGE_OPEN_DEVTOOLS=1`) |
| Type-check + build the frontend bundle | `bun run build` |
| Build the production app bundle | `bun tauri build` |
| Fast Rust smoke build (no bundle) | `bun tauri build --debug --no-bundle` |
| Run all Rust tests | `cargo test` |
| Run one integration suite | `cargo test -p openspec-core --test parser` (also: `cache`, `registry`, `watcher`, `self_write`, `recompute_concurrency`, …) |
| Run a single test by name | `cargo test -p openspec-core <name_substring>` |
| Format check | `cargo fmt --all -- --check` |
| Lint (warnings as errors) | `cargo clippy --workspace --all-targets -- -D warnings` |
| Line coverage of the headless crates (what CI gates on) | `bun run coverage` (needs `cargo install --locked cargo-llvm-cov`) |
| Update the third-party notices after changing a dependency (what CI gates on) | `bun run licences` |
| Mutation-test your changes (what CI gates on) | `git fetch origin master && git diff $(git merge-base origin/master HEAD) HEAD > /tmp/sf.diff && cargo mutants --in-diff /tmp/sf.diff` |
| List every mutant in scope (instant, no build) | `cargo mutants --list` |
| Mutation-test one file | `cargo mutants -f crates/openspec-core/src/git.rs` |
| Sweep every mutant in scope (what the nightly job runs, in eight shards) | `cargo mutants --no-shuffle -j2` |

A few things worth knowing:

- TypeScript is **strict** with `noUnusedLocals` / `noUnusedParameters`. `bun run build` checks the app and tests before bundling. `bun run storybook:build` runs the full type check, including stories and `.storybook/`, before building the workbench.
- Some Rust tests shell out to the real `git` binary (`git init`, `git worktree add`, …), so **git must be on `PATH`**.
- Any Rust job that compiles the `specforge` crate needs the frontend built first — Tauri 2's `generate_context!` validates `frontendDist` at compile time. CI runs `bun run build` before `cargo`.

### Continuous integration

`.github/workflows/ci.yml` runs on every push and pull request, with these parallel jobs on `ubuntu-latest`:

| Job | What it does |
|---|---|
| **lint** | `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets -- -D warnings` + `bun run licences --check` |
| **test** | `cargo test --workspace` |
| **coverage** | `cargo llvm-cov` over `openspec-core` + `openspec-app`, then `scripts/coverage-gate.ts`: every production line covered or excused in writing |
| **frontend** | `bun install --frozen-lockfile` + `bun run lint` + `bun test` + `bun run build` + `bun run storybook:build` |
| **smoke** | `bun tauri build --debug --no-bundle` |

`.github/workflows/mutants.yml` and `.github/workflows/mutants-full.yml` are **separate** workflows — see below. They are kept out of `ci.yml` because a mutation run takes minutes to hours rather than seconds, and `ci.yml` cancels in-progress runs on every new push.

### Line coverage

Every production line of `openspec-core` and `openspec-app` is run by a test, and the `coverage` job keeps it that way: `bun run coverage` measures with [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov) and hands the report to [`scripts/coverage-gate.ts`](scripts/coverage-gate.ts), which fails on any line no test runs. Items behind `#[cfg(test)]` are not measured.

A line no test *can* run — the one real HTTPS request, the wall clock, a poller that never returns — is excused where it stands, and has to say why:

```rust
// coverage:off — the one real HTTPS request; every decision it feeds is made
// in `fetch_snapshot_with`, tested over an injected transport
fn send(...) { ... }
// coverage:on
```

The reason is mandatory, and an exclusion has to earn its place the way `#[expect]` does: a block whose lines are all covered fails the gate as stale. "Laborious to test" is not a reason; pull the decision out of the I/O function and test that. The Linux runner's verdict is the authority — a macOS run is a close preview, because platform-conditional code differs.

Coverage says a line ran, not that anything checked what it did. That is the next section's job.

### Mutation testing

Tests can run a line without asserting anything about it, and coverage cannot tell the difference. [`cargo-mutants`](https://mutants.rs/) can: it injects small behavioural bugs — flip a comparison, drop a `!`, return `Default::default()` — and reports the ones no test notices. Each survivor is a line that can be broken with the whole gate still green.

Scope is `openspec-core` + `openspec-app`, configured in [`.cargo/mutants.toml`](.cargo/mutants.toml) so a bare `cargo mutants` is already correct. The shell crates are excluded: `specforge` and `specforge-web` cannot build in a mutation scratch tree at all (both need the gitignored `dist/`), and `specforge-tui`'s largest module has no direct tests. Every exclusion in that file carries a written reason.

Two workflows hold the line at **no surviving mutant**. Install with `cargo install --locked cargo-mutants`.

- **`mutants.yml` gates each push on the lines that push changed.** Commits touching no in-scope Rust skip in seconds.
- **`mutants-full.yml` sweeps every mutant in scope each night**, in eight parallel shards, and fails on any survivor or timeout. It catches what an incremental gate cannot: a mutant that starts surviving on a line nobody touched, or a branch whose own run was cancelled. A night with nothing in scope changed since the last green sweep is skipped.

A survivor is resolved one of two ways: an assertion that catches it, or an entry in `.cargo/mutants.toml` saying why no test can (an equivalent mutant, the real clock, another platform). The most recent recorded sweep:

| Sweep | Scope | Mutants | Caught | Missed | Timeout | Unviable | Catch rate |
|---|---|---|---|---|---|---|---|
| 2026-12-13 (rustc 1.100.1, eight shards on `ubuntu-latest`) | `openspec-core`, `openspec-app` | 4564 | 3762 | 0 | 0 | 802 | **100%** of viable |

To reproduce it locally (hours on a laptop; the nightly job is the practical way):

```bash
cargo mutants --no-shuffle -j2
```

Never use `--baseline=skip` to get past a failing test. With a red baseline every mutant's test run also fails, so every mutant is reported as caught and the tool shows a perfect score forever.

## Releases

Releases are tag-driven: pushing a `v*` tag runs `.github/workflows/release.yml`, which builds the macOS, Windows, and Linux bundles and publishes them to [Releases](https://github.com/avantmedialtd/specforge/releases). To cut one:

```bash
bun run version <patch|minor|major|x.y.z>   # create an annotated v<x.y.z> tag
git push origin v<x.y.z>                     # CI builds and publishes the release
```

## Contributing

The codebase has a couple of load-bearing conventions, captured in [`CLAUDE.md`](CLAUDE.md):

- **Keep the layers separate.** Watchers, registries, and parsers belong in `openspec-core` (so they stay testable from `cargo test`), not in the Tauri crate.
- **Keep IPC types in sync by hand.** Rust types crossing the boundary use `#[serde(rename_all = "camelCase")]`; their mirrors live in `src/types.ts`. There's no codegen — update both sides together.
- **Mind the two names.** Use *SpecForge* for product-facing copy and *OpenSpec* for the format and on-disk paths. The `product-identity` spec is the source of truth.
- **Run `cargo fmt` and `clippy -D warnings` before pushing** — CI fails on either.

## License

[MIT](LICENSE) © 2026 Avant Media LTD
