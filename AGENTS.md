# SpecForge agent guidance

## Workflow and contracts

- Start coding **and exploration** in a dedicated git worktree. Enter it before `openspec new change <name>` so scaffolding lands in the right checkout; use tool working directories rather than shell `cd`.
- **A request to implement new or changed product behavior starts the full OpenSpec workflow.** Invoke the skills yourself; the user need not name them or prompt each step. Read the relevant live spec (`openspec/specs/<capability>/spec.md`) and continue a matching active change or create one in the worktree.
- Write the proposal, spec deltas, design and tasks before coding (`openspec-ff-change`; artifact rules in `openspec/config.yaml`). Implement with `openspec-apply-change`, run the relevant checks, verify with `openspec-verify-change`, then archive with `openspec-archive-change` so the live specs reflect the implementation.
- Commit the implementation, updated specs and archive together on the change branch, push it and open a PR against the default branch. Include the OpenSpec change ID and verification results. Leave the PR open for review unless the user asks to land it.
- **Bug fixes skip OpenSpec** unless the intended fix conflicts with a live spec. Check the relevant spec first; if the fix would contradict it, use the full workflow above to change the contract explicitly.
- Read the relevant layer guide before editing: `crates/CLAUDE.md`, `src/CLAUDE.md`, or `site/CLAUDE.md`.
- **SpecForge** is the product; **OpenSpec** is the format and `openspec/` layout. The published npm wrapper is `@avantmedia/specforge`, never unscoped `specforge` (an unrelated package). See `openspec/specs/product-identity/spec.md`.

## Where logic belongs

- `crates/openspec-core` owns parsers, registry, cache, watchers and git primitives. Shared state/orchestration belongs in `crates/openspec-app/src/service.rs` (`AppService`) and `crates/openspec-app/src/settings.rs` (`SettingsStore`).
- `specforge` (Tauri), `specforge-tui`, and `specforge-web` are thin adapters over that service. The same React bundle runs in desktop and browser through `src/api.ts`; frontend-local domain logic does not reach the other hosts.
- SpecForge reads workspace files and local git state without changing them. Desktop and browser can merge pull requests through the provider (`crates/openspec-app/src/pull_request_actions.rs`); the terminal does not submit reviews.

## Build and verification

- Fresh worktree: `bun install --frozen-lockfile`. Frontend CI runs `bun run lint`, `bun test`, then `bun run build` (typecheck + bundle). Focus one file with `bun test ./path/to/file.test.ts`. Keep `bunfig.toml`'s site exclusion or Bun collects Playwright specs.
- Build the frontend **before workspace Rust checks**: Tauri and `specforge-web` both need gitignored `dist/` at compile time. CI runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the shell smoke build `bun tauri build --debug --no-bundle`. Linux system dependencies are in `.github/workflows/ci.yml`.
- Core/app tests need no frontend build. Run one integration suite with `cargo test -p openspec-core --test parser`; append a test-name substring to narrow it further. Git integration tests spawn real `git`.
- Mutation CI covers only changed Rust source in `openspec-core` and `openspec-app`. For a committed branch, fetch `origin/master`, save `git diff origin/master...HEAD` to a file, then run `cargo mutants --no-shuffle -j2 --in-diff <diff-file>`. Fix a failing baseline rather than skipping it.
- Rust suppressions use `#[expect(lint, reason = "...")]`, not `#[allow]`. Oxlint also rejects unused disable directives; an exhaustive-deps disable must sit directly above the dependency array.

## Running and inspecting the UI

- Browser loop, after building: start `cargo run -p specforge-web --bin specforge-serve`, then `bun run dev` in another process. Vite's strict port 1420 proxies `/api` to 4317; set `SPECFORGE_WEB_PORT` consistently if changing the backend port. Vite alone has no working backend.
- For native tray/window/notification checks, use `bun run wt:dev`, not competing fixed-port `bun tauri dev` instances. `bun run wt:dev --print` shows the assigned slot without launching. Run visual checks yourself.
- Worktree apps and the standalone server share the **real** `com.avantmedia.specforge` config directory; they are not state-isolated sandboxes. Debug web serving reads `dist/` from disk per request: rebuild before trusting a served UI check.
- Preserve the explicit `vite.config.ts` build target on upgrades: the macOS 11 shell needs Safari 14 compatibility, and Vite also uses this target for CSS.

## IPC and permissions

- A shared command needs the wrapper in `src/api.ts`, handler in `crates/specforge/src/commands.rs`, `generate_handler!` entry in `crates/specforge/src/lib.rs`, and web arm in `crates/specforge-web/src/dispatch.rs`. Also sync `crates/specforge/build.rs`'s `APP_COMMANDS` and grant only the required window capabilities; do not edit or commit generated `crates/specforge/permissions/autogenerated/`.
- Do **not** add web parity for desktop host-opening operations or credential setters. Their web refusals/absent dispatch arms are deliberate security boundaries, pinned by tests.
- Review actions are served on both transports, but their web arms live in `crates/specforge-web/src/review.rs`, consulted before the table, never in `dispatch.rs`. They answer only on a loopback bind and only for a request carrying an `Origin`. There are two, `get_review_action_state` and `act_on_pull_request`: nothing is drafted, and a comment, a reply and a review outcome are each one immediate action.
- Event names/payloads belong in `crates/openspec-app/src/events.rs`; keep the TypeScript mirror and desktop forwarding/web SSE behavior aligned.
- Rust IPC types are hand-mirrored in `src/types.ts`. Preserve wire casing: `rename_all` on an enum renames variants; `rename_all_fields` controls their named fields. Extend the fixtures and run `cargo test -p openspec-app --test wire_shape` when changing payloads.

## Separate site and distribution

- `site/` has its own install, lockfile and toolchain; root install/build/typecheck do not cover it. Run site commands with cwd `site/` or use root `site:*` scripts: plugins resolve and write paths relative to cwd. `site/site-kit/` is a vendored fork, not a package dependency.
- Site E2E uses preview: run `bun run site:build`, install Chromium with `bunx playwright install chromium` in `site/`, then `bun run site:test` from root. A master push touching `site/**`, `releases/**` or `.github/workflows/site.yml` can deploy the public site, including release-note-only edits.
- CLI/platform changes to `specforge-serve` must also update `npm/packaging.mjs`; read `npm/README.md`. Published manifests are generated, not committed; focused checks are `bun test npm/`.
- Release versions come from `v*` tags; tracked manifest `0.1.0` values are intentional. Read `.claude/commands/release.md` before releasing: versioned notes and `site/src/site-config.ts` must match the tag.
- After "ship it" has merged and the main checkout is on updated `master`, run `bun run install:local` from the main checkout, in the background. It installs a signed release build as `/Applications/SpecForge.app` and may quit the running app and the main checkout's `tauri dev`, losing an unsent review comment. Report the outcome; a failure never undoes the merge. When draining several changes, run it once at the end. `--print` shows the plan.
- After any upstream push, monitor the GitHub workflows (`gh run list --branch <branch>`, `gh run watch <id>`); inspect failures with `gh run view <id> --log-failed` and report the result.
